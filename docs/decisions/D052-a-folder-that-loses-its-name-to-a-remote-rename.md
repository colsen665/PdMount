# D052 — A folder that loses its name to a remote rename keeps only its pending items
- **Status:** accepted
  Accepted by user 2026-10-26.
- **Decided by:** claude
- **Date:** 2026-10-25
- **Context:** The M3.21 run of `two_devices_and_an_app_converge` at 10 000 cases found a divergence: device B had a
  pending file in folder `d` and a pending file `a`; device A renamed `d` to `a`. B's listing applied the rename onto its
  used name (`Tree::lose_name`, D040): `d` has pending items, so it became a new local folder, and its whole subtree went
  with it, clean child `b` included. `b` stayed bound to its link, whose remote parent is the renamed folder, and nothing
  moved it back, so B showed `/d/b` while the drive had `/a/b`. Replay: `concurrent_regression_cases`.
- **Decision:** Such a folder goes through the same minimal re-creation as a folder trashed remotely
  (`Tree::keep_pending`, shared with `resurrect_minimal`): pending items and the folders that lead to them become nodes to
  create again, and the clean rest is removed locally; it is still in the remote folder and returns with it once the name
  is free. Unlike the trash case, a node moved into the folder from outside keeps its link and its pending move, which
  now goes to the new folder; its subtree stays as it is (still bound, in the moved node's remote folder). Renames inside
  the folder that are the only pending change lose, as for a clean folder, and each is recorded as `RenameRename`.
- **Alternatives:** Keep the whole subtree and move the clean children on the drive into the new folder (takes the other
  device's files out of the folder it renamed); move the clean children back under the remote folder's later inode (the
  folder is not in the tree until the name is free).
- **Consequences:** Clean files of such a folder disappear locally until the name is free (B's own pending `a` yields when
  it uploads, §10.6), then return under the folder's new name. A pending content edit of a clean-bound file is uploaded as
  a new file in the new folder, as before.
- **Refs:** docs/design/09-sync-engine.md §9.3; `crates/pdmount-core/src/vfs.rs` (`lose_name`, `keep_pending`); D040, D046.
