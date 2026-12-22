# Appendix A. Error mapping

| Condition | errno / behaviour |
|---|---|
| `NotFound` (2501) | ENOENT; the cached node is invalidated |
| `AlreadyExists` (2500) | create: conflict naming (10-multi-device-conflicts.md §10.6); journal: re-reconcile |
| `PermissionDenied` (2011) | EACCES |
| `KeyMaterialChanged` (a write's node has other key material than the tree knows; nothing sent; 06-read-path.md §6.3, D146 amended) | EACCES when the node is then refused (the step parks; the next `close` or `fsync` of the node answers it); otherwise the write is sent once more |
| A node whose signatures do not verify, in a tree in `refuse` mode and not accepted: open (also a folder's), rename, move, delete, replace, chmod, truncate, utimes; a create in, a move into or a rename within a folder whose key did not verify (06-read-path.md §6.3, D132) | EACCES; `stat` and listings work |
| `Quota` (200001, 200002, 200100, 200101) | ENOSPC (deferred to flush/fsync/close for async uploads) |
| `FileTooLarge` (200003) | EFBIG |
| A write or truncation of a remote file larger than `MAX_STAGED_SIZE` (4 TiB, 07-write-path.md §7.1) | EFBIG |
| Code 2000 on a rename or move | Decided by the node's state (08-namespace-operations.md §8.3): `NotFound`, `NameConflict`, `InvalidMove` or `AlreadyExists`; by the message ("out of date", "sub-folder") only when the reads fail |
| `NameConflict` (code 2000: a rename or move with a stale `OriginalHash`, or an unchanged node whose hash was refused) | The journal fetches the node again (08-namespace-operations.md §8.3); never an errno |
| `InvalidMove` (code 2000: a folder moved into itself or a descendant) | EINVAL (not retryable) |
| Commit refused because the draft was removed (code 2511) | `Transient`: the retry creates a new draft. A 2511 whose revision is already active or obsolete (an earlier attempt went through, its answer lost) is a successful commit in the fork (P22), with the draft's revision id, which step 7 of 07-write-path.md §7.4 records in `own_revisions` |
| `TooManyChildren` (200300) | EMLINK (parked) |
| Nesting too deep (200301) | ENOSPC (parked, plus a conflict record) |
| `RateLimited` (429), `Transient` (5xx, timeouts) | Retried with backoff; EIO only when an interactive deadline expires |
| Connection refused, DNS or connect failure (`reqwest::Error::is_connect`, also inside `reqwest_middleware::Error`) | `Offline` (retryable, never parks a journal item) |
| Request timeout; a connection that breaks before the answer is complete (`is_request`, `is_body`, `is_decode`); block transfer 408, 425, 5xx | `Transient` |
| Block transfer 429 (`TooManyRequestsException`, `HttpTransferError`) | `RateLimited` with the `Retry-After` delay |
| HTTP 401, or `Code` 401 in a 2xx body (`ApiError`, block transfer) | `Unauthorized` |
| `Offline`, uncached read | EIO after `timeouts.offline_read` |
| `Unauthorized` after refresh failure | `needs_login`; EIO for network-bound requests |
| Active user keys that no stored passphrase unlocks (the SDK's message, no error type; D085) | `Unauthorized` |
| An address whose primary key does not unlock (P28: no other key signs in its place; the SDK's message) | `Other`: changes that sign (uploads, folders, renames) are parked after five attempts |
| `Integrity` (hash or signature mismatch; a block that decrypts to another size than claimed) | EIO; nothing cached; ERROR log |
| `Integrity` in an upload (a block that fails its check before upload twice, `IntegrityException`, P20; a size or checksum mismatch at the commit) | the journal retries with backoff and parks the entry after five attempts, as other permanent errors |
| Invalid UTF-8 / name > 255 bytes | EILSEQ / ENAMETOOLONG |
| link, symlink, mknod, chown to another user | EPERM |
| `RENAME_EXCHANGE`, `RENAME_WHITEOUT` | EINVAL |
| Write in a `ro` subtree | EROFS |
| setxattr / missing xattr | ENOTSUP / ENODATA |
| fallocate | EOPNOTSUPP |
| Local disk full | ENOSPC |
| Panic in a handler | EIO (Reply drop); the mount stays up |
