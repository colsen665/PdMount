# D045 — Conflicts are resolved through the namespace operations; xattrs come from RAM
- **Status:** accepted
  Accepted by user 2026-10-26.
- **Decided by:** claude
- **Date:** 2026-10-22
- **Context:** M3.14 lets the user settle the conflicts of §10.5 (`conflicts resolve`) and see sync state in the file
  manager (`user.pdmount.*`). Resolving could edit the registry and the tree directly, or reuse what the kernel's own
  operations do.
- **Decision:**
  - `resolve keep-local` renames the conflict copy over the other copy, `keep-remote` removes the conflict copy once it
    is uploaded, and the "local delete, remote edit" kind removes the file that came back. They are `Engine::rename`,
    `unlink` and `rmdir` with current paths, so access rules, the journal, the trash and the atomic-save adoption
    (§7.6) apply as for any user action. Only the registry state is set by the resolver (durably).
  - Notices (`rename_rename`, `move_cycle`, …) are dismissed with `keep-both`; `keep-local` and `keep-remote` are
    refused for them, because there is nothing to choose.
  - The xattrs are computed from the tree, the journal and the registry in RAM (hot path): no network, no store read.
    `state` is the first match of `local-only`, `conflict`, `remote-newer`, `parked`, `uploading`, `pending`, `clean`.
  - `status` counts only conflicts in state `open`; notices show in `conflicts list`.
- **Alternatives:** A resolver that edits the tree and the remote state itself (a second path to the same results, with its
  own races); xattrs read from the store (a disk read on the hot path).
- **Consequences:** `keep-remote` waits up to 120 s for the upload of the copy, so the content is in the trash and not
  lost; it fails with a timeout when the upload cannot finish (offline), and nothing has changed then. A notice stays in
  `conflicts list` until it is dismissed.
- **Refs:** docs/design/08-namespace-operations.md §8.7, docs/design/10-multi-device-conflicts.md §10.8, docs/design/14-cli-socket-operations.md §14.2; docs/plans/m3.md M3.14; `crates/pdmount-core/src/engine/surface.rs`.
