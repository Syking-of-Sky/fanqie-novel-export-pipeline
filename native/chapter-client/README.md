# 番茄章节单章客户端

这个本机命令行程序是导出助手的章节获取后端。它替代已停用的批量正文接口，出口仍是导出器熟悉的 JSON 结构，因此缓存、断点续传、TXT 与 EPUB 完整性校验都无需改变。

## 协议修正

2026 年 12 月起，批量正文接口 `reader/batch_full/v` 对番茄 App 请求统一返回 HTTP 200 和 `{"code":110,"message":"ILLEGAL_ACCESS"}`。目录接口不受影响，所以表现为“目录正常、正文缓存为 0”。

本客户端做了三件事：

1. 为导出助手注册并持久化一个独立的匿名设备；设备与正文密钥保存在导出缓存目录的 `device-v2.json`，文件权限为 `0600`。
2. 使用当前 App 协议的新版请求签名，按单章接口 `reader/full/v` 取正文；该实现沿用现有匿名设备模式，不使用浏览器 Cookie 或用户账号。
3. 仍在本地用 AES-128-CBC 解密并解压正文，再以原 `chapters[itemId].chapterName/rawContent` 结构返回。请求之间默认间隔 1300 毫秒；设备被拒、响应为空或密钥失效时自动刷新，最多连续轮换 3 台匿名设备。

## 构建与验证

```bash
cargo test
cargo build --release
```

默认从 crates.io 获取依赖；国内网络可自行配置 Cargo 镜像。仓库根目录的 `scripts/build_chapter_client.sh` 会在本机编译并把产物复制到 `bin/fanqie-chapter-client`（该目录是构建产物，不提交到 Git）。

```bash
bin/fanqie-chapter-client fetch \
  --state cache/device-v2.json \
  --book 7500896904809565209 \
  --ids 7501216173778813502
```

成功时 stdout 只有一行 JSON：`{"ok":true,"chapters":{...}}`；失败时仍尽量保留已获取的章节，并把错误放在 `error` 字段。诊断信息只写 stderr，不输出密钥、签名或请求头。

## 来源与许可

新版签名与密码学实现来自 MIT 许可的 [MoYiC6/fanqie-desktop](https://github.com/MoYiC6/fanqie-desktop) 的 `src-tauri/src/appsign.rs`、`crypto.rs` 与设备注册流程；原项目注明其签名逐字节移植自 Daniel4871695/- 的 `fanqie_all.py`（Apache-2.0）。本目录保留原作者版权与 MIT 许可全文，见 `LICENSE.reference` 和 `THIRD_PARTY_NOTICES.md`。
