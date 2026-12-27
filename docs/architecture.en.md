# Architecture (English)

```mermaid
sequenceDiagram
  participant E as Exporter
  participant S as Local Java service
  participant N as Single-chapter client
  participant U as Upstream API
  participant C as Local cache
  participant I as Server import job

  E->>S: GET directory(bookId)
  S->>U: Signed catalog request
  U-->>S: catalog(item_id,title)
  S-->>E: Local catalog response
  E->>C: Read completed chapters
  E->>N: Fetch missing chapters one by one (full/v)
  N->>U: Current app-signature request with anonymous device
  U-->>N: Encrypted chapter payload
  N-->>E: Locally decrypted rawContent
  E->>C: Atomically write item_id.json
  E->>E: Normalize, verify titles, deduplicate
  E->>E: TXT/EPUB + CRC/mimetype validation
  E->>I: EPUB + manifest
  I-->>E: Final title/chapter state
```

The Java service owns the directory endpoint and legacy-compatible routes. The single-chapter client owns the current chapter protocol, anonymous device lifecycle, and decryption. The exporter owns resumable state, deduplication, and file validation. The server import job owns final title-idempotent state. Runtime binaries and deployment secrets remain outside Git.
