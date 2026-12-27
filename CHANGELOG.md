# Changelog

This project follows a simple Keep a Changelog-style format for workflow and documentation changes.

## [0.2.0] - 2026-12-27

### Fixed

- Replaced the retired `reader/batch_full/v` chapter request path with the current single-chapter `reader/full/v` protocol and new request signing.
- Added automatic anonymous-device and key rotation when upstream rejects a device, while retaining partial batch progress in the atomic chapter cache.
- Kept the existing TXT, EPUB, manifest, verification, and resumable-cache contracts unchanged.

### Added

- Native Rust chapter client in `native/chapter-client/` with reference test vectors, MIT attribution, and a reproducible build script (`scripts/build_chapter_client.sh`).
- Offline Python regression tests for single-chapter integration, partial-batch resume, cache ordering, and TXT/EPUB generation.
- Migration notes and troubleshooting updates for HTTP 200 with `code=110`.

## [0.1.0] - 2026-08-24

### Added

- Reproducible export pipeline from share URL or numeric `book_id` to TXT/EPUB output.
- Resumable per-chapter cache with range-first batch fetching and `chapterIds` fallback.
- Official cover fetch, local cover artifact output, and EPUB cover embedding with verification metadata.
- Built-in EPUB writer, EPUB validator, manifest generator, and upload/import shell example.
- Spring Boot + Unidbg local service sample with sanitized configuration templates.
- Bilingual README files, architecture notes, troubleshooting guides, and the formal workflow report.
- Homepage-friendly Mermaid flowchart and sequence diagram for public repository presentation.
- Bilingual release draft templates for GitHub Releases.

### Security

- Sanitized logs, examples, keys, device identifiers, and short-link handling before publication.
- Excluded novels, chapter caches, build artifacts, runtime assets, cookies, and deployment secrets from version control.

## Versioning notes

- Use `vMAJOR.MINOR.PATCH` tags such as `v0.1.0`.
- Increase `PATCH` for documentation-only or non-breaking workflow fixes.
- Increase `MINOR` for new pipeline capabilities or import/export features.
- Increase `MAJOR` only when command contracts or expected deployment behavior change incompatibly.
