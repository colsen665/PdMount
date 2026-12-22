# D053 — keep-remote is refused for a local-only conflict copy
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-26
- **Context:** The pre-M4 review (B9) found that `conflicts resolve keep-remote` on a `name_taken` conflict whose copy is
  local-only (`.pdignore`, §7.7) waited for an upload that never happens, and timed out after 120 s every time.
  keep-remote removes the copy only once it is uploaded, so the removed content stays recoverable from the trash; a
  local-only copy never gets there.
- **Decision:** keep-remote is refused at once for a local-only copy, with a message that names the cause and the two ways
  out: delete the copy by hand, or use keep-both.
- **Alternatives:** Remove the copy directly: the user asked to drop it, but its content would be gone for good, with no
  copy in the trash.
- **Consequences:** Dropping a local-only copy is the user's own `rm`; keep-remote keeps its guarantee that nothing it
  removes is lost.
- **Refs:** docs/design/10-multi-device-conflicts.md §10.8; `crates/pdmount-core/src/engine/surface.rs` (`resolve_keep_remote`);
  `target/pre-m4-review/report.md` B9.
