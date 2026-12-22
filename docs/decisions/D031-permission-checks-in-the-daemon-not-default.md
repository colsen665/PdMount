# D031 — Permission checks in the daemon, not `default_permissions`
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-20
- **Context:** §11.2 asked for two things at once: denied writes in `ro` subtrees return EROFS (D019), and `getattr`
  clears the write bits there with `default_permissions` enforcing them in the kernel. With `default_permissions`, the
  kernel checks the cleared bits itself and answers EACCES ("Permission denied") before PdMount sees the request, so
  `rsync` and `git` never report "Read-only file system". Found while writing scenario A1.
- **Decision:** Mount without `default_permissions`. The engine checks permissions itself, from the owner bits of
  the stored (unmasked) mode: read for opening to read and for `opendir`; write for opening to write and for
  truncation; write and search on a directory to change its entries; search for lookups; write on a directory moved
  to another parent. Only the mounting user reaches the mount (no `allow_other`, D020), so the owner bits are the ones
  that apply. EROFS for `ro` subtrees comes first, as on a read-only file system. `access(2)` is answered the same way.
- **Alternatives:**
  - Keep `default_permissions` and give up the cleared write bits: tools no longer see read-only before they try.
  - Keep both and accept EACCES: contradicts D019.
- **Consequences:** The daemon carries POSIX permission semantics for the owner. M2.9's pjdfstest subset checks them.
- **Refs:** docs/design/11-access-control.md §11.2; crates/pdmount-core/src/engine.rs (`ensure_allowed`); D019. Accepted by user 2026-10-20.
