# Third-party notices

Portions of `src/appsign.rs` and `src/crypto.rs`, together with the device registration flow in `src/main.rs`, are adapted from:

- **fanqie-desktop** by MoYiC6 and contributors — <https://github.com/MoYiC6/fanqie-desktop> — MIT License, Copyright (c) 2026 fanqie-desktop contributors. Full license text: `LICENSE.reference`.
- The upstream project notes that its new request signing implementation is a byte-for-byte port of `fanqie_all.py` by Daniel4871695, made available under the Apache License 2.0.

The original Fanqie application and its service interfaces belong to their respective rights holders. This helper only adapts the existing local anonymous-device export flow to the current single-chapter endpoint.
