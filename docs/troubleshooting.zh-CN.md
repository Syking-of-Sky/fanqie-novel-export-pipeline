# 故障排查（中文）

| 症状 | 处理 |
| --- | --- |
| `429 Too Many Requests` | 等待退避，复用 cache，降低批次频率；不要并行重跑整本书。 |
| `ILLEGAL_ACCESS` / `code=110` | 2026-12 起旧批量正文接口 `batch_full` 已停用，反复重试同一接口无效。确认已在仓库根目录执行 `./scripts/build_chapter_client.sh`，且导出器正在使用 `bin/fanqie-chapter-client` 的单章 `full/v` 路径；已有章节缓存会保留，设备拒绝时客户端会自动轮换匿名设备。详见 [`2026-12-27-single-chapter-migration.zh-CN.md`](2026-12-27-single-chapter-migration.zh-CN.md)。 |
| `empty response` | 检查本地服务、运行时资源和上游状态，只重试缺失批次。 |
| 标题不一致 | 目录标题是权威值；删除疑似错误批次并重新获取。 |
| EPUB CRC/mimetype 错误 | 重新生成 EPUB，确认传输工具没有改写 ZIP。 |
| 服务器重复导入 | 以标题查最终书架/数据库状态；删除暂存副本并保持 manifest 与 EPUB 同目录。 |
