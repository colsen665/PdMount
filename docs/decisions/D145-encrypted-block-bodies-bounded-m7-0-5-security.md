# D145 — Encrypted block bodies bounded (M7.0.5, security review V-11): a fixed cap of 8 MiB, not retried and no config key; a storage error's body cut at 64 KiB
- **Status:** accepted (user, 2026-12-15)
- **Decided by:** claude (the cap's value, and a fixed value rather than a config key, chosen by the user, 2026-12-15)
- **Date:** 2026-12-15; consolidated 2026-12-22
- **Context:** the fork read a block's or thumbnail's encrypted body whole into memory before its hash check, so a
  server, or anyone in the middle with a valid certificate, could make the client hold any amount (security review
  2026-11-18, V-11). Every official client writes 4 MiB plaintext blocks, and encryption adds well under 1 %. The
  largest block the storage accepts was not tested.
- **Decision:**
  - The fork reads the body of a block or thumbnail it downloads up to 8 MiB (`MAX_ENCRYPTED_BLOCK_SIZE`, a constant):
    a larger `Content-Length` fails before the body is read, a chunked body as soon as it crosses the cap.
  - The failure is a `DataIntegrityException` naming the block and the cap, without the URL or the token (P16).
    Neither the fork nor PdMount retries it: another fetch gets the same answer. PdMount answers EIO and does not
    cache.
  - PdMount's own reader of Photos thumbnails has a lower cap, 1 MiB, encrypted or decrypted (`MAX_THUMBNAIL_BYTES`).
  - The body of a storage error (download and upload) is read up to 64 KiB and cut there (M7.0.7a): it was read whole,
    for a retryable 5xx up to five times.
- **Alternatives:**
  - A config key: no known client writes larger blocks, so nobody would set it, and a wrong value reopens the gap or
    breaks reads; a fork commit can change the constant.
  - 16 MiB: doubles what a hostile server can make each block in flight hold, and reads no real block that 8 MiB does
    not.
  - The listed block size: the listing carries none, and the sizes in a revision's extended attributes are the
    uploader's claim and optional; more code and a failure mode of its own for little gain.
- **Consequences:** a block download holds at most 8 MiB plus one network chunk. Should Proton ever write a larger
  block, it is unreadable (EIO) until the constant changes. The one retry of a hash mismatch (P2) is unchanged.
- **Refs:** `docs/security/2026-11-18-review/verification.md` V-11; `docs/plans/m7.md`, M7.0.5; D135.
- **Specified in:** docs/design/06-read-path.md §6.3.1; `docs/sdk-patches.md` P2 (M7.0.5, M7.0.7a).
