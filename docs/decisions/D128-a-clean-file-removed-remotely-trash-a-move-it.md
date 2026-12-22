# D128 — A clean file removed remotely (trash, a move it cannot follow) and then written or truncated through a handle opened before comes back as a new local node with its removed folders still in memory, under its old name or a conflict name, into the root if its folder is no longer known; `RemoteDeleteLocalEdit` recorded; a locally unlinked file stays gone
- **Status:** accepted (user, 2026-11-17)
- **Decided by:** claude, accepted by user
- **Date:** 2026-11-16
- **Context:** the 10 000-case run of `two_devices_and_an_app_converge` (M5.8) lost content device A had acknowledged.
  The app trashed folder `/d`, which held A's clean file `/d/d`. A's event pass (its own folder creation inside `/d`
  failed, so the folder was resolved as vanished) kept `/d` for A's pending folder and removed the clean `/d/d`
  (§10.5, D040: clean descendants are removed locally). The removal came between the write's lookup of `/d/d` and the
  write itself, so the write went to the detached node: it succeeded, the content was readable through the inode, and
  the journal had nothing to do for a node that is in no folder. When the last reference went, the node was dropped
  and the content was gone from the drive and from the disk. The race needs the event to land in that window, so the
  replay failed in about 2 of 5 runs. Through FUSE the same happens to any process that holds a file open (or opens it
  through a dentry the kernel cached before the invalidation) when another device trashes the file or its folder or
  moves it where this tree cannot follow, and that writes afterwards: the write is acknowledged and lost, against RQ3.
- **Decision:**
  - A node that a listing or a resolution removes because of the remote (`Tree::remove_subtree`: trashed, moved away
    where it cannot follow, a clean node that lost its name) is marked `removed_remotely` (memory only, like the handles
    that keep it). Placing it anywhere clears the mark; `queue drop` clears it for what it removes.
  - A write or a truncate (also `O_TRUNC`) on such a detached node brings it back (`Tree::bring_back`) as a new local
    node, the rule "remote delete, local edit: resurrect" (§10.5) applied after the removal: its removed folders above
    it that are still in memory come back with it, each with only the chain to it; the topmost goes into the nearest
    attached folder under its old name, or its conflict name (§10.7) when a local or remote node holds that name, or
    into the root when its folder is no longer known. A `RemoteDeleteLocalEdit` record is written, and the journal
    creates the folders and uploads the file (its content from the staging, unmaterialized ranges from the old
    revision, as for a resurrected file).
  - A file removed locally (`unlink`, `queue drop`) does not come back: a write to it after the unlink is discarded,
    as POSIX has it.
- **Alternatives:**
  - Keeping a clean file that has open writable handles when its folder is removed remotely: it would undo the other
    device's delete for every file an editor merely holds open, and still lose a write through a handle opened just
    after the removal through a cached dentry.
  - Refusing the write (`ENOENT`, `ESTALE` or `EIO`): no content is lost, but a program writing to a file it holds open
    fails because of another device; the conflict rules keep both instead (§10.5).
  - Recording the path at the removal, to recreate folders the tree has dropped already: needs inode numbers and
    folder creations on the write's hot path; the kernel keeps the folders above an open file referenced, so the root
    fallback is rare.
- **Consequences:**
  - A program that keeps writing to a file another device deleted keeps its content on the drive, at its old place or
    a conflict name, with a conflict record; the other device sees the file come back.
  - A chmod or touch alone on such a file does not bring it back (no content is at stake).
  - The case of the property test is replayed by `a_write_into_a_folder_the_app_trashed_survives` (20 runs).
- **Refs:** docs/design/09-sync-engine.md §9.3, docs/design/10-multi-device-conflicts.md §10.5; D040; `crates/pdmount-core/src/vfs.rs` (`Node::removed_remotely`, `remove_subtree`,
  `bring_back`), `engine/io.rs` (`write_local`, `truncate`, `brought_back`); tests: `engine/tests/brought_back.rs`,
  `engine/proptests.rs` (`a_write_into_a_folder_the_app_trashed_survives`).
