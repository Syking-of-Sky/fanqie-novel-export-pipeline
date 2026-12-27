# 番茄小说导出流程（中文）

## 项目用途

本项目把一次已验证的小说整理流程做成可复现工具链：输入数字 `book_id` 或分享链接，读取本地 Java 服务暴露的目录，通过单章客户端获取正文，按章节 ID 去重，清理正文，补抓官方封面，输出 TXT/EPUB，生成校验报告和服务器导入清单。

> 2026-12 正文接口迁移：旧 `reader/batch_full/v` 已停用（HTTP 200 + `code=110`）；请先构建随包单章客户端，再执行导出。说明见 [`docs/2026-12-27-single-chapter-migration.zh-CN.md`](docs/2026-12-27-single-chapter-migration.zh-CN.md)。

正式流程报告见 `docs/2026-08-24_fanqie-export-pipeline-report.md`。

首页展示用流程图和时序图见 `README.md`，对应 Mermaid 源文件在 `docs/homepage-flow.mmd` 与 `docs/homepage-sequence.mmd`。如果要直接写 GitHub Release，可先复制 `docs/release-draft.zh-CN.md`。版本变更记录统一写在 `CHANGELOG.md`。

仓库是**流程仓库，不是内容仓库**。不会提交任何整本小说、章节 JSON 缓存、服务器数据库、Cookie、设备 ID、会话 UUID、注册密钥、SSH 信息或 APK/SO/rootfs 运行时资源。

## 前置依赖

- Python 3.9+ 与 `requests`。
- Rust 工具链（`cargo`/`rustc`），用于把 `native/chapter-client/` 构建为 `bin/fanqie-chapter-client`。
- Java 8+、Maven Wrapper；服务运行需要部署者自行准备匹配版本的 Unidbg 资源。
- 可选：Node.js（服务器已有 `import-with-manifest.js` 时使用）。

```bash
python3 -m venv .venv
. .venv/bin/activate
python -m pip install requests
./scripts/build_chapter_client.sh
```

## 完整流程

1. **解析输入**：接受数值 ID 或 `changdunovel.com/t/...`、`fanqienovel.com/page/...` 链接；数值 ID 直接使用，非数值短链由上游页面/已知解析器补全后再执行。
2. **读取目录**：调用本地 `GET /api/fqsearch/directory/{bookId}`，建立有序 `(item_id, title)` 列表。
3. **单章读取正文**：每 30 章为一组检查缓存；缺失章节由 `bin/fanqie-chapter-client` 按当前 App 协议调用单章 `reader/full/v`。客户端默认每章间隔 1300 毫秒，设备被拒绝时会刷新密钥或轮换匿名设备。
4. **断点续传**：成功章节写入 `cache/app/<book_id>/<item_id>.json`，临时文件原子替换；再次运行只补缺失或不合格章节。
5. **清理与去重**：去 HTML/XHTML 标签、实体、尾注和异常字符；以 `item_id` 去重并核验标题，避免重复章节混入导出。
6. **补抓官方封面**：优先使用目录/页面元数据中的 `coverUrl`/`thumbUrl`，仅接受 JPEG/PNG，并把封面写入导出目录与 EPUB。
7. **导出**：生成带书籍元数据的 TXT 和一个章节一个 XHTML 的 EPUB 3。
8. **验证**：执行 CRC、`mimetype`、容器文件和章节数检查，并在 `verification.json` 记录 SHA-256 与封面信息。
9. **导入**：生成 `manifest.json`，与 EPUB 放在同一暂存目录，通过服务器导入脚本按标题幂等处理。
10. **最终核验**：以服务器数据库/书架的最终书名、章节数、总书数和封面状态为准，不以 `scp` 成功或脚本中间日志为准。

## 使用命令

```bash
python scripts/export_fanqie_reader.py '<book-id-or-share-url>' \
  --app-api "${FANQIE_APP_API:-http://127.0.0.1:9999}" \
  --output-root outputs --cache-root cache

# 只在明确不需要封面时使用
python scripts/export_fanqie_reader.py '<book-id-or-share-url>' \
  --app-api "${FANQIE_APP_API:-http://127.0.0.1:9999}" \
  --output-root outputs --cache-root cache --skip-cover

python scripts/make_manifest.py outputs/<频道>/<书名> --channel '<频道>'
python scripts/validate_epub.py outputs/<频道>/<书名>/<书名>.epub
```

`--workers` 只为兼容旧命令保留；当前流程刻意串行，避免触发上游频控。`--skip-cover` 仅在明确不需要封面时使用。如果本机没有 `bin/fanqie-chapter-client`，导出器会退回旧本地服务路径，但旧批量正文接口已停用，因此正常使用前必须先执行 `./scripts/build_chapter_client.sh`。

## Java 服务

```bash
cd service
cp application.example.yml application-local.yml
# 在 application-local.yml 或环境变量中填写部署配置
export SPRING_PROFILES_ACTIVE=dev,local
./mvnw spring-boot:run
```

默认只监听本机，且 `FANQIE_API_ENABLED=false`。真实的 `FANQIE_API_BASE_URL`、`FANQIE_COOKIE`、设备字段和 `FANQIE_REGISTRATION_KEY` 必须通过部署配置注入。Unidbg 所需 `apk/`、`lib/`、`rootfs/`、`other/` 目录不在仓库中。Java 服务在 2026-12 之后继续承担目录查询；导出器的正文请求改由随包单章客户端处理，其匿名设备状态写入 `cache/device-v2.json`（权限 `0600`，不入库）。

## manifest 导入

示例格式：

```json
{
  "示例书名.epub": {
    "title": "示例书名",
    "channel": "示例频道"
  }
}
```

服务器导入约定：manifest 与 EPUB 同目录；按 `title` 幂等去重；已存在的书删除暂存副本并跳过；导入后查询最终数据库/书架状态，并确认封面已落到最终书架。

## 给已有无封面书补封面

- 重新运行同一本书的导出命令即可；已有 `cache/app/<book_id>/` 会复用，不需要重拉全部章节。
- 新版导出会额外抓取官方封面，把封面文件、带封面的 EPUB 和更新后的 `verification.json` 一起写到输出目录。
- 重新上传 EPUB 与 `manifest.json` 后，再执行一次服务器导入。
- 最终以服务器书架/数据库中的封面状态为准，不以本地存在 `cover.jpg` 或 `cover.png` 为准。

## 限流和错误

- **429**：等待 `Retry-After` 或指数退避，复用 cache，不重复下载整本书。
- **找不到官方封面 URL**：说明目录/页面元数据没有返回 `coverUrl`/`thumbUrl`；如果只是临时导正文，可加 `--skip-cover`。
- **ILLEGAL_ACCESS / code=110**：先确认本机已构建可执行的 `bin/fanqie-chapter-client`，并且导出器已使用单章路径；旧批量正文接口已停用。若是设备被拒，保留缓存后重试，客户端会自动换新匿名设备；不要并发重跑整本书。
- **空响应**：确认本地服务健康、运行时资源完整，再只重试缺失批次。
- **封面过小或格式不对**：通常拿到的是错误页、风控页或占位资源；先退避，再重试该书。
- **EPUB 校验失败**：删除该 EPUB 后重生成，检查上传过程是否压缩/改写 ZIP。

补充故障排查见 `docs/troubleshooting.zh-CN.md`，英文版见 `docs/troubleshooting.en.md`。

## 发布备注

- GitHub 首页展示建议直接使用根目录 `README.md` 的 Mermaid 图。
- 发版文案模板见 `docs/release-draft.zh-CN.md`；英文对应 `docs/release-draft.en.md`。
- 首个正式 tag 建议使用 `v0.1.0`，对应当前公开发布的流程基线。

## 隐私与发布边界

提交前确认 `git status --ignored` 中只出现预期的 `bin/`、`outputs/`、`cache/`、`target/`。如果日志里出现 Cookie、签名头、设备标识或真实密钥，先删除并轮换后再保存日志。`bin/` 是主机相关编译产物，`cache/device-v2.json` 保存本机匿名设备与正文密钥，两者都不提交。

## 许可

本项目的原创内容采用 [MIT + NO CLAUDE（MITNC-1.0）](LICENSE)，不向 Anthropic 及第 2 条所列的其他主体授权。
