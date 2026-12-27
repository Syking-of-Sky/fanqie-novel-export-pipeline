# Troubleshooting (English)

| Symptom | Response |
| --- | --- |
| `429 Too Many Requests` | Wait for backoff, reuse cache, and reduce batch frequency; do not rerun the whole book in parallel. |
| `ILLEGAL_ACCESS` / `code=110` | The legacy `batch_full` body endpoint was retired in December 2026; retrying it will not help. Run `./scripts/build_chapter_client.sh` at the repository root and confirm the exporter is using the single-chapter `full/v` path through `bin/fanqie-chapter-client`. Existing chapter cache is preserved; the client rotates anonymous devices after a rejection. See [`2026-12-27-single-chapter-migration.zh-CN.md`](2026-12-27-single-chapter-migration.zh-CN.md). |
| `empty response` | Verify the local service, runtime assets, and upstream state; retry only the missing batch. |
| Title mismatch | Treat the catalog title as authoritative; delete the suspect batch and fetch it again. |
| EPUB CRC/mimetype error | Regenerate the EPUB and confirm the transfer path did not rewrite the ZIP. |
| Duplicate import on server | Query final bookshelf/database state by title; remove the staging copy and keep `manifest.json` next to the EPUB. |
