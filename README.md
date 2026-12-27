# Fanqie Novel Export Pipeline

中英双语入口：[`README.zh-CN.md`](README.zh-CN.md) · [`README.en.md`](README.en.md) · [`CHANGELOG.md`](CHANGELOG.md) · 正式流程报告：[`docs/2026-08-24_fanqie-export-pipeline-report.md`](docs/2026-08-24_fanqie-export-pipeline-report.md) · Release 草稿：[`docs/release-draft.zh-CN.md`](docs/release-draft.zh-CN.md) / [`docs/release-draft.en.md`](docs/release-draft.en.md) · Branding：[`docs/public-branding.md`](docs/public-branding.md)

这是一个可复现的“分享链接 → 目录 → 本地单章正文 → 去重 → 官方封面 → TXT/EPUB → 校验 → manifest → 服务器幂等导入”流程。2026 年 12 月起旧批量正文接口已停用，正文由随包单章客户端按当前 App 协议获取；旧本地服务继续负责目录。仓库只放流程代码、接口契约、配置模板和脱敏示例；小说正文、章节缓存、服务器数据库、Cookie、设备标识、注册密钥及 APK/SO 运行时资源均不入库。

## Pipeline at a glance

```mermaid
flowchart LR
  classDef src fill:#e8f1ff,stroke:#4c7ff0,color:#16325c
  classDef proc fill:#eefbf3,stroke:#2f9e5b,color:#154b2f
  classDef check fill:#fff6dd,stroke:#d9a404,color:#5c4500
  classDef ship fill:#f5ecff,stroke:#8a4bdb,color:#47216e

  subgraph Input[Input and resolution]
    share[Share URL or numeric book ID]:::src
    resolve[Resolve canonical book ID]:::proc
  end

  subgraph Fetch[Catalog and single-chapter fetch]
    catalog[Local catalog API]:::proc
    cache[Resumable per-chapter cache]:::proc
    single[Single-chapter client<br/>current app signing]:::proc
    rotate{Device rejected?}:::check
    recover[Refresh key or rotate device]:::proc
  end

  subgraph Build[Normalization and export]
    clean[Normalize XHTML and text]:::proc
    dedup[Deduplicate by item_id<br/>and verify title]:::check
    cover[Fetch official cover<br/>and verify image type]:::proc
    export[Write TXT and EPUB 3]:::ship
    verify[Validate CRC, mimetype,<br/>container, chapter count]:::check
  end

  subgraph Ship[Server import]
    manifest[Generate manifest.json]:::ship
    import[Idempotent import job]:::ship
    shelf[Verify final bookshelf state]:::check
  end

  share --> resolve --> catalog --> cache --> single --> rotate
  rotate -- no --> clean
  rotate -- yes --> recover --> single
  clean --> dedup --> cover --> export --> verify --> manifest --> import --> shelf
```

## Import handshake

```mermaid
sequenceDiagram
  autonumber
  participant U as Operator
  participant P as Python exporter
  participant J as Local Java service
  participant N as Single-chapter client
  participant C as Cache
  participant S as Server import job
  participant B as Bookshelf / DB

  U->>P: Start export(book ID or share URL)
  P->>J: GET /api/fqsearch/directory/{bookId}
  J-->>P: Ordered catalog
  loop Missing chapters only
    P->>C: Read cached <item_id>.json
    alt cache miss or invalid
      P->>N: Fetch missing chapter (full/v)
      N-->>P: Decrypted chapter payload
      P->>C: Atomic cache write
    end
  end
  P->>J: Read official cover URL from catalog metadata
  P->>P: Fetch cover, verify JPEG/PNG, embed in EPUB
  P->>P: Normalize + deduplicate + build TXT/EPUB
  P->>P: Validate EPUB and emit manifest.json
  U->>S: Upload EPUB + manifest
  S->>B: Import by title
  alt title already exists
    B-->>S: Skip and remove staging copy
  else new title
    B-->>S: Insert record and chapters
  end
  S-->>U: Final title / chapter-count state
```

更多 Mermaid 源文件见 [`docs/homepage-flow.mmd`](docs/homepage-flow.mmd) 与 [`docs/homepage-sequence.mmd`](docs/homepage-sequence.mmd)。

## Quick start

```bash
cd fanqie-novel-export-pipeline
python3 -m venv .venv && . .venv/bin/activate
python -m pip install requests

# 1) Start the local Java service separately (see service/README.md).
# 2) Build the host-native single-chapter client into bin/ (requires Rust).
./scripts/build_chapter_client.sh

# 3) Export by numeric ID or share URL; official cover is fetched by default.
python scripts/export_fanqie_reader.py '<book-id-or-share-url>' \
  --app-api http://127.0.0.1:9999 \
  --output-root outputs --cache-root cache

# Optional: skip cover fetching only when you explicitly do not want it.
python scripts/export_fanqie_reader.py '<book-id-or-share-url>' \
  --app-api http://127.0.0.1:9999 \
  --output-root outputs --cache-root cache --skip-cover

# 4) Build an import manifest for one output directory.
python scripts/make_manifest.py outputs/<channel>/<title> --channel '<channel>'
python scripts/validate_epub.py outputs/<channel>/<title>/<title>.epub
```

导入服务器时只复制 EPUB 和 `manifest.json`，使用 `scripts/upload_and_import.example.sh` 的环境变量契约；不要把真实主机、SSH 密钥或远程绝对路径写进仓库。

## Repository map

- `scripts/`：导出、官方封面抓取、内置 EPUB writer、EPUB 校验、manifest 和上传示例。
- `service/`：Spring Boot + Unidbg 本地签名/章节服务；运行时二进制资源需自行准备。
- `native/chapter-client/`：当前单章协议的新版签名、匿名设备注册与解密客户端（Rust 源码与测试向量）。
- `tests/`：Python 离线回归，覆盖单章客户端接入、断点续传与 TXT/EPUB 生成。
- `docs/`：数据流、架构、双语故障排查和正式流程报告。
- `examples/`：不含真实 ID/凭据的请求和 manifest 示例。
- `docs/release-draft.*.md`：可直接复制到 GitHub Release 的中英草稿说明。
- `docs/public-branding.md`：公开仓库 description、topics、social preview 文案建议。

## Configuration boundary

- Python：`FANQIE_APP_API`、`FANQIE_PUBLIC_USER_AGENT`、`FANQIE_CHAPTER_CLIENT`、`FANQIE_CHAPTER_INTERVAL_MS` 或 CLI 参数。
- Java：`FANQIE_API_*`、`FANQIE_DEVICE_*`、`FANQIE_REGISTRATION_KEY`；默认 `FANQIE_API_ENABLED=false`。
- 真实配置放在环境变量、密钥管理器或未跟踪 `application-local.yml`。提交前执行敏感扫描：

```bash
rg -n -I -S 'install_id|device_id|cdid|Cookie|Bearer|Authorization|registration-key|/Users/|/home/' .
```

扫描结果中的协议字段和占位符可以保留，真实值必须删除。

## Reproducibility notes

- 章节按 30 章一组管理缓存与校验，缺失章节通过单章客户端串行请求；默认每章间隔 1300 毫秒，客户端遇到设备拒绝会自动刷新密钥或轮换匿名设备。
- 每个章节以 `<chapter-id>.json` 原子写入 cache，可中断后继续。
- 设备与正文密钥保存在 `<cache-root>/device-v2.json`（权限 `0600`），不进 Git、不打印到日志。
- 去重键是目录 `item_id`；标题必须与目录归一化匹配；正文过短会失败而不会生成半成品。
- 默认抓取目录返回的官方封面，只接受 JPEG/PNG，并把封面写入 EPUB 与 `verification.json`。
- EPUB 校验 ZIP CRC、未压缩 `mimetype`、容器文件和章节数。
- 服务导入按书名幂等：已存在的书应删除暂存副本并跳过，最终以数据库/书架状态核验。

## 2026-12 正文接口迁移

- 旧 `reader/batch_full/v` 已停用并返回 HTTP 200 + `code=110`；目录接口正常时，正文仍会全部失败。
- 先执行 `./scripts/build_chapter_client.sh` 生成 `bin/fanqie-chapter-client`，导出器会自动优先使用单章路径；`bin/` 属于本机构建产物，不入库。
- 原理、构建、验证和排障详见 [`docs/2026-12-27-single-chapter-migration.zh-CN.md`](docs/2026-12-27-single-chapter-migration.zh-CN.md)。

## Backfill covers

- 如果服务器里已有无封面的书，重新运行导出即可；章节 cache 会复用，额外只会补抓官方封面。
- 然后重新上传新的 EPUB 和对应 `manifest.json`，再走一次导入链路。
- 最终以服务器书架/数据库状态确认封面是否出现；不要只看本地导出成功。

## Troubleshooting

- `429 Too Many Requests`：等待退避，复用已有 cache；不要并行重试完整书籍。
- `official cover URL not found`：目录元数据没有返回封面；如仅需正文可临时使用 `--skip-cover`。
- `ILLEGAL_ACCESS` / `code=110`：确认已执行 `./scripts/build_chapter_client.sh` 并用上单章路径；旧批量接口已停用。若匿名设备被拒，保留缓存后重试，客户端会自动换新设备；不要把错误响应当正文。
- `empty response`：检查本地服务和运行时资源；只清理损坏批次的 cache。
- `cover payload too small` / `unsupported JPEG/PNG`：通常拿到的是错误页或风控页，先退避后再重试。
- `EPUB CRC/mimetype`：重新生成该 EPUB，确认未被传输工具改写。

更多中文和英文细节见 [`README.zh-CN.md`](README.zh-CN.md) 与 [`README.en.md`](README.en.md)。版本变更记录见 [`CHANGELOG.md`](CHANGELOG.md)。发版时可直接参考 [`docs/release-draft.zh-CN.md`](docs/release-draft.zh-CN.md) 或 [`docs/release-draft.en.md`](docs/release-draft.en.md)。

## 许可

本项目的原创内容采用 [MIT + NO CLAUDE（MITNC-1.0）](LICENSE)，不向 Anthropic 及第 2 条所列的其他主体授权。
