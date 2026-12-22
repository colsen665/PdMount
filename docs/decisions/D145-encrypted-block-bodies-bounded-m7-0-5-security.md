# D145 — Encrypted block bodies bounded (M7.0.5, security review V-11): a fixed cap of 8 MiB on the encrypted body of a block or thumbnail the fork downloads (P2 amended; PdMount's own Photos thumbnail reader caps at 1 MiB), checked against `Content-Length` before the body is read and while it is read; over it, a `DataIntegrityException` that is not retried; no config key (value chosen by the user, 2026-12-15); a storage error's body bounded at 64 KiB (M7.0.7a)
- **Status:** accepted (user, 2026-12-15)
- **Decided by:** claude (the cap's value and its form, a fixed value rather than a config key, chosen by the user on
  2026-12-15)
- **Date:** 2026-12-15
- **Context:** security review M6.0.3, V-11 (`docs/security/2026-11-18-review/verification.md`): the fork read a block's
  encrypted body whole into memory before its hash check (`block/download.rs:79`, `node/download.rs:387` at `5cc72a7`),
  and the thumbnail downloads did the same, so a server, or anyone in the middle with a valid certificate, could make
  the client hold any amount. The largest block the storage accepts was not tested. Every official client writes
  4 MiB plaintext blocks (C# `RevisionWriter.DefaultBlockSize`, `cs/v0.34.0`), and encryption adds well under 1 %.
- **Decision:**
  - The fork reads a storage blob's body (a block's or a thumbnail's that it downloads) up to
    `MAX_ENCRYPTED_BLOCK_SIZE`, 8 MiB (8 388 608 bytes), a constant: the fork's limit. A `Content-Length` above it
    fails before the body is read; a body is read as a stream into a buffer that stops at the cap, so a chunked body
    fails as soon as it crosses it. PdMount's own Photos thumbnail reader (`download_thumbnail`, `proton.rs`) has a
    lower cap of its own, `MAX_THUMBNAIL_BYTES`, 1 MiB, encrypted or decrypted.
  - The failure is a `DataIntegrityException` naming the block index (or "a thumbnail") and the cap, without the URL
    or the token (P16). It is not retried, by the fork or by PdMount: another fetch of the same target gets the same
    answer. PdMount maps it to `Integrity` (EIO, the block not cached, logged at ERROR) without a code change.
  - Implementation: fork P2 amended (`docs/sdk-patches.md`, P2, M7.0.5).
  - The body of a storage error (an answer that is not a success, on download and upload) is read up to 64 KiB and
    cut there (P2 amended again, M7.0.7a, review finding 2): before, it was read whole, and a retryable 5xx up to five
    times.
- **Alternatives:**
  - A config key: no known server or client writes larger blocks, so nobody would set it, and a wrong value either
    reopens the gap or breaks reads; the constant can change with a fork commit if Proton ever writes larger blocks.
  - 16 MiB: doubles what a hostile server can make each block in flight hold (several are in flight at once:
    downloads in parallel and readahead, docs/design/04-concurrency.md §4, docs/design/06-read-path.md §6), and reads no real block that 8 MiB does not.
  - The listed block size: the block listing (`BlockDto`) carries no size, and the block sizes in a revision's extended
    attributes are the uploader's claim and optional; a cap per block from them adds code and a failure
    mode of its own for little gain over a fixed bound at twice the largest block.
- **Consequences:** memory held per block download is bounded at 8 MiB plus one network chunk. A block over 8 MiB,
  should Proton ever write one, is unreadable (EIO) until the constant changes. The hash mismatch's one retry (P2,
  M6.0.4.12) is unchanged; the fork now handles it where the hash is checked, not by its error type.
- **Refs:** `docs/security/2026-11-18-review/verification.md` V-11; `docs/sdk-patches.md` P2; `docs/plans/m7.md`,
  M7.0.5; docs/design/06-read-path.md §6.3.
