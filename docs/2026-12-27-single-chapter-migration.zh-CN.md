# 2026-12-27：批量正文接口下线后的单章协议迁移

## 现象与根因

2026 年 12 月起，旧版批量正文接口 `reading/reader/batch_full/v` 对番茄 App 请求停止返回正文，即使 HTTP 状态仍为 200，响应体也是：

```json
{"code":110,"message":"ILLEGAL_ACCESS","data":null}
```

目录接口当时仍正常，因此故障表现为“目录能解析、本地 Java 服务正常、正文缓存始终为 0”。重复请求旧接口或仅刷新密钥无法恢复；GitHub 上原有导出代码没有涉及这个上游协议的变更。

## 修复方案

仓库新增 `native/chapter-client/`，构建产物安装在 `bin/fanqie-chapter-client`（不入库）：

1. 为导出流程注册独立的匿名设备，并把设备标识与正文密钥保存在本地缓存目录的 `device-v2.json`，文件权限为 `0600`。仓库不包含任何真实设备标识或密钥。
2. 使用当前 App 协议的新版请求签名，按单章调用 `reader/full/v`，不再使用已下线的 `batch_full`。
3. 在本地完成 AES-128-CBC 解密与 GZIP 解压，以原有 `chapterName`/`rawContent` 结构返回给 Python 导出器。
4. 默认每章间隔 1300 毫秒；遇到空响应、`code=110` 或密钥失效时自动刷新密钥或轮换匿名设备，单个进程最多连续替换 3 台。
5. 导出器仍以 30 章为一组管理缓存和校验，但只把缺失章节交给单章客户端；成功一章即原子写入章节缓存。批次中途失败时，已取得的章节会保留，下一次运行续传。

Java 服务继续提供目录、搜索等本地能力，不再承担当前导出器的正文请求。旧 `/api/fqnovel/chapters/batch` 代码为了兼容历史部署保留；当本机找不到单章客户端时，Python 导出器仍可回到旧路径。

## 新版本签名与来源

`native/chapter-client/` 中的新版签名与密码学模块来自 MIT 许可的 [MoYiC6/fanqie-desktop](https://github.com/MoYiC6/fanqie-desktop)，设备注册流程也参考了该项目；来源许可和完整声明见 `native/chapter-client/LICENSE.reference` 与 `THIRD_PARTY_NOTICES.md`。这些代码在本地执行，不需要浏览器 Cookie 或用户登录态。

## 构建

需要 Rust 工具链（`cargo`/`rustc`），macOS 或 Linux 上可在仓库根目录运行：

```bash
./scripts/build_chapter_client.sh
```

该脚本执行 `cargo build --release --locked`，并把适合当前主机的二进制复制到 `bin/fanqie-chapter-client`。默认从 crates.io 获取依赖；国内网络可自行配置 Cargo 镜像。Windows 可在 `native/chapter-client/` 下执行：

```powershell
cargo build --release --locked
mkdir ..\..\bin
copy target\release\fanqie-chapter-client.exe ..\..\bin\fanqie-chapter-client.exe
```

`bin/` 与 `target/` 已被 Git 忽略，发布包或本机应用需自行构建并附带相应主机的二进制。

## 验证

```bash
cd native/chapter-client
cargo test
cd ../..
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests -v
```

- Rust 参照向量 3/3 通过：SM3、历史签名、新版签名。
- Python 离线回归 5/5 通过：客户端调用、部分成功后的原子缓存与续传、缓存顺序、TXT/EPUB 生成。
- 真实长篇样本验证：958/958 章完成导出；独立校验确认目录顺序、正文块、ZIP CRC、mimetype、章节 XHTML 数、manifest 与 SHA-256 全部一致。
- 冷启动复用缓存重新生成约 23 秒完成，设备注册计数没有增加，确认不会重复拉取正文。
- 本次修复没有修改其他历史书的章节缓存。

## 相关配置

- `FANQIE_CHAPTER_CLIENT`：覆盖单章客户端路径，默认 `<repo>/bin/fanqie-chapter-client`。
- `FANQIE_CHAPTER_INTERVAL_MS`：可选请求间隔覆盖（毫秒），默认 1300；不建议调低。
- 设备状态：`<cache-root>/device-v2.json`，仅本机使用，应保持 `0600` 权限并排除在版本控制之外。

## 故障排查

- **仍收到 code 110**：先确认本机已成功构建 `bin/fanqie-chapter-client` 且可执行；然后检查客户端是否使用了旧缓存进程或旧版脚本。
- **设备多次被拒绝**：保留已有章节缓存，稍后重试；程序会换新匿名设备，连续失败达到上限时停止，不会把空响应写入正文缓存。
- **密钥刷新失败**：无需删除全部章节，只删除设备状态文件后重试即可重新注册；已有章节缓存仍然复用。
- **标题不一致或正文过短**：导出器会停止该批次，不会生成残缺 TXT/EPUB；核对目录是否更新后只重试缺失章节。
