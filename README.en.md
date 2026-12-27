# Fanqie novel export pipeline (English)

## Overview

This repository turns a verified workflow into a reproducible toolchain: accept a numeric `book_id` or share URL, read the directory from the local Java service, fetch one chapter per request through the bundled native client, deduplicate by chapter ID, normalize the text, fetch the official cover, write TXT/EPUB, validate the EPUB, create a manifest, and run a title-idempotent server import.

> December 2026 chapter-API migration: the retired `reader/batch_full/v` endpoint returns HTTP 200 with `code=110`. Build the native single-chapter client before exporting. See [`docs/2026-12-27-single-chapter-migration.zh-CN.md`](docs/2026-12-27-single-chapter-migration.zh-CN.md) for protocol details and verification.

The formal release report lives in `docs/2026-08-24_fanqie-export-pipeline-report.md`.

For a homepage-friendly diagram view, use the Mermaid sections in `README.md`. The source files live in `docs/homepage-flow.mmd` and `docs/homepage-sequence.mmd`. For GitHub Releases, start from `docs/release-draft.en.md`. Track version history in `CHANGELOG.md`.

This is a **workflow repository, not a content mirror**. It intentionally excludes novels, chapter caches, server databases, cookies, device IDs, session UUIDs, registration keys, SSH details, and Unidbg APK/SO/rootfs assets.

## Prerequisites

- Python 3.9+ and `requests`.
- A Rust toolchain (`cargo`/`rustc`) to build `native/chapter-client/` into `bin/fanqie-chapter-client`.
- Java 8+ and the Maven Wrapper. The deployer supplies matching Unidbg runtime resources.
- Optional Node.js for the existing server-side `import-with-manifest.js` job.

```bash
python3 -m venv .venv
. .venv/bin/activate
python -m pip install requests
./scripts/build_chapter_client.sh
```

## End-to-end flow

1. **Resolve input**: accept a numeric ID or a share URL. Resolve short links outside this repository when necessary.
2. **Read the catalog**: call local `GET /api/fqsearch/directory/{bookId}` and build an ordered `(item_id, title)` list.
3. **Fetch chapters**: inspect cache in groups of 30 and fetch missing chapters through `bin/fanqie-chapter-client`, which uses the current app signing scheme and the single-chapter `reader/full/v` endpoint. Requests are spaced 1300 ms apart by default; rejected devices trigger a key refresh or anonymous-device rotation.
4. **Resume safely**: atomically write `cache/app/<book_id>/<item_id>.json`; reruns fetch only missing or invalid chapters.
5. **Normalize and deduplicate**: remove HTML/XHTML noise, entities, footers, and private-use characters; use `item_id` as the uniqueness key and verify titles.
6. **Fetch the official cover**: prefer `coverUrl`/`thumbUrl` from catalog or page metadata, accept JPEG/PNG only, and embed the cover into the output directory and EPUB.
7. **Export**: write metadata-rich TXT and EPUB 3 (one XHTML document per chapter).
8. **Validate**: check ZIP CRC, uncompressed `mimetype`, container metadata, and chapter count; record SHA-256 plus cover metadata in `verification.json`.
9. **Import**: create `manifest.json`, place it next to the EPUBs, and invoke the server import job.
10. **Verify final state**: query the server database/bookshelf for title, chapter count, total count, and cover state; do not treat a successful copy as final success.

## Commands

```bash
python scripts/export_fanqie_reader.py '<book-id-or-share-url>' \
  --app-api "${FANQIE_APP_API:-http://127.0.0.1:9999}" \
  --output-root outputs --cache-root cache

# Use only when you explicitly want a no-cover export.
python scripts/export_fanqie_reader.py '<book-id-or-share-url>' \
  --app-api "${FANQIE_APP_API:-http://127.0.0.1:9999}" \
  --output-root outputs --cache-root cache --skip-cover

python scripts/make_manifest.py outputs/<channel>/<title> --channel '<channel>'
python scripts/validate_epub.py outputs/<channel>/<title>/<title>.epub
```

`--workers` remains a compatibility flag; requests are intentionally serialized to reduce rate-limit pressure. Use `--skip-cover` only when a coverless export is intentional. Without `bin/fanqie-chapter-client`, the exporter falls back to the legacy Java batch route; because that upstream endpoint is retired, run `./scripts/build_chapter_client.sh` before the first export.

## Java service

```bash
cd service
cp application.example.yml application-local.yml
# Fill local configuration via the ignored file or environment variables.
export SPRING_PROFILES_ACTIVE=dev,local
./mvnw spring-boot:run
```

The safe default binds locally and keeps upstream calls disabled. Supply `FANQIE_API_BASE_URL`, `FANQIE_COOKIE`, device fields, and `FANQIE_REGISTRATION_KEY` only at deployment time. Unidbg `apk/`, `lib/`, `rootfs/`, and `other/` assets are intentionally external. After December 2026, the Java service remains the directory backend; chapter bodies go through the native client, whose anonymous device state lives in `cache/device-v2.json` with mode `0600` and is never committed.

## Manifest import

```json
{
  "Example title.epub": {
    "title": "Example title",
    "channel": "Example channel"
  }
}
```

The server contract is: keep manifest and EPUBs together; deduplicate by title; remove the staging copy when a title already exists; verify the final database/bookshelf state and confirm the cover is present.

## Backfill covers for existing books

- Re-run the export for the same title; the existing `cache/app/<book_id>/` directory lets the pipeline reuse chapters and fetch only the official cover.
- The refreshed export writes the cover file, a cover-embedded EPUB, and updated `verification.json` metadata.
- Upload the new EPUB and `manifest.json`, then rerun the server import.
- Confirm success from the authoritative bookshelf/database cover state, not only from the local output files.

## Troubleshooting

- **429 Too Many Requests**: honor `Retry-After` or exponential backoff, reuse cache, and do not restart a full-book download.
- **Official cover URL not found**: catalog/page metadata did not return `coverUrl`/`thumbUrl`; use `--skip-cover` only if a text-only export is acceptable.
- **ILLEGAL_ACCESS / code=110**: confirm `bin/fanqie-chapter-client` was built and is executable, and that the exporter is using the single-chapter route. The old batch body endpoint is retired. If the anonymous device is rejected, keep the cache and retry; the client rotates devices automatically. Do not run duplicate exports concurrently.
- **Empty response**: verify local service health and runtime assets, then retry only missing batches.
- **Small cover payload / unsupported format**: you likely received an error page, rate-limit page, or placeholder asset; back off and retry later.
- **EPUB validation failure**: regenerate the EPUB and ensure the transfer path does not rewrite the ZIP.

See `docs/troubleshooting.en.md` for the expanded troubleshooting table.

## Release notes

- Use the Mermaid sections in the root `README.md` for the public repository landing page.
- Reuse `docs/release-draft.en.md` for release text; the Chinese companion lives at `docs/release-draft.zh-CN.md`.
- Use `v0.1.0` as the first formal public tag for the current reproducible workflow baseline.

## Security and privacy

Before committing, review `git status --ignored` and scan for identifiers, cookies, bearer values, registration keys, and absolute paths. `bin/` contains host-specific build artifacts and `cache/device-v2.json` contains the local anonymous device and content key; neither belongs in Git. Keep deployment secrets in a secret manager, environment, or ignored local profile; rotate any value that was accidentally logged.

## License

Original work is licensed under [MIT + NO CLAUDE (MITNC-1.0)](LICENSE). Section 2 excludes Anthropic and the other parties defined there.
