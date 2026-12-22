# 8. Namespace operations

## 8.1 Local-first create and mkdir

- A new inode gets a fresh `ino` and `link_id = NULL`. The parent directory must be fully listed: the first touch of an unlisted
  directory lists it first (slow path).
- `O_CREAT|O_EXCL` returns EEXIST against the merged local view (remote-known, pending, and local-only entries).
- Mode = requested mode & ~umask. Owner = mounting user.

## 8.2 Journal as desired-state reconciliation

- Each inode row holds the **desired** state (`parent_ino`, `name`, generations, `deleted`). The `remote` table holds the **last
  known remote** state (`parent_link`, `name`, `name_hash`, `active_rev`, `size`, `mtime`, `mode`).
- The executor diffs desired against remote per inode and derives work items: CreateDir, CreateFile, UploadRevision, Rename/Move,
  Trash. Sequences coalesce naturally. For example, create → write → rename → unlink before the first upload produces nothing remotely.
- **Dependencies are by inode.** A create or move waits until the parent's `link_id` is known. A rename or trash waits until its own
  `link_id` is known. A blocked entry records what it waits for; the executor has one wake signal and rechecks a blocked entry after 5 s at the latest. No remote ids are captured at enqueue time.
  A step can also find a dependency (a folder's trash, §8.4): the entry records it and is planned again when that entry
  finishes a step or leaves, otherwise after a back-off by its waits in a row (1 s → 5 min; D116). Waits are not failed
  attempts, and a wait found while the entry changed, or was retried or forced, changes nothing (D121). An entry made
  only because something waits for it, and that leaves at its first look without a change or a step, wakes nothing:
  its node is as the waiting entry saw it, and may have nothing to do ever (D121). An entry that starts to wait for such
  a waiting entry makes it look again at once, since it may be what that entry waits for (D117). A step's success, a
  replan, the leaving of a dependency that had changes of its own, and `queue drop` still wake at once. Waits in a row
  reset with a success, a local change or `retry`. `sync` of a folder whose trash waits forces the child's entry too.
- **Listings are merged, not copied:** a node follows its remote placement and attributes only while it has no pending
  local change of that kind; local nodes the server does not know are kept; a node removed remotely while something below
  it changed locally is reported as vanished and, once the server confirms it is gone, only the minimal chain of pending
  items and their folders is created again (10-multi-device-conflicts.md §10.5, D040).
- **Name reservation:** before creating or moving a node to `(P, N)` remotely, any remote occupant that the local state has moved or
  deleted is processed first. Cycles are broken through a temporary `.pdmount-swap-<ino>` name in the node's remote folder
  (D117): a node with a remote place whose occupant (or, while its folder has no link yet, that folder) leads back to it,
  following for each node the folder it goes into while that has no link or else the occupant of its target name, moves
  there first. This covers a swap of two names, a rotation of three or more, and a folder created at the old name of a
  node moved into it. The walk ends at a tombstone, a node that waits for nothing, or after 4096 steps. Steps run one
  at a time and each plan sees the last step, so one node of a cycle moves aside, not all. A cycle through a deleted folder is broken by the folder's trash (§8.4). A temporary name never
  becomes a node's local name, also when the reply to the move aside is lost (§8.3).
- **Backoff and parking:** transient errors back off exponentially (1 s → 5 min with jitter). Permanent errors (typed, P8) park
  the item with a reason, at once for quota, size, permission, too-many-children, nesting-too-deep and unsupported errors, after 5 attempts for the others.
  Nothing is retried in a tight loop, and parked items never grow without bound (one entry per inode).
- **Where the journal lives:** the entries (schedule, attempts, parked reasons) are in RAM; what is pending is derived from
  the inode rows at mount (new nodes, tombstones, generations, placements that differ from the remote ones). The `journal`
  table of 13-storage.md §13.2 is not used.
- **Stale plans:** every local change bumps the entry's generation; a plan made from an older generation does not defer,
  block or remove the entry, so a change made while the executor plans is never dropped.
- **Draining:** `unmount` (`--wait` is the default) makes everything eligible at once and waits up to 10 minutes for the
  queue to empty; what remains continues at the next mount. `reset --keep-login` refuses while changes are pending.

**Queue tooling (D061).** `pdmount queue` works on journal entries, named by inode number:

- `list` shows id, kind (`upload`, `create-folder`, `move`, `trash`, `metadata`), state (`waiting`, `running`, `backoff until T`,
  `parked: reason`), attempts, age and path; `show` adds the last error, the base revision and what the entry waits for. A deleted
  file's entry is listed, and selected, at the place of its remote file; a deleted folder moved aside to a temporary name (§8.4)
  under its own name, the one it had remotely before the move, stored with its tombstone row; the export of a gone share
  (`pdmount-orphaned.json`, 14-cli-socket-operations.md §14.5.3) uses it too (D121). An entry the planner is about to remove is left out.
- `retry` clears park and back-off and forces the entry.
- `park` holds an entry with the reason `parked by user`. Unlike an automatic park, a local change does not resume it; `retry` or
  the next mount does. A step that is running finishes.
- `drop --yes` discards the local intent. A node with a remote counterpart goes back to its remote revision, attributes and place,
  and its parent is listed again; a delete is undone and the file comes back from the listing; a node that never reached the server
  is removed, with its subtree (`.pdignore`d files in it too; there is no other copy). The whole command is refused while a step of a
  selected entry runs. A node that cannot go back now (its old name is held by a node not dropped, its folder is deleted too, a
  name swap is half done) is reported, stays queued, and the command exits 1. No executor step starts on a selected entry meanwhile.

## 8.3 rename

fuser routes RENAME and RENAME2 to `rename(.., flags)` (`fuser/lib.rs:536`).

| Case | Result |
|---|---|
| `RENAME_NOREPLACE` and target exists | EEXIST |
| `RENAME_EXCHANGE`, `RENAME_WHITEOUT` | EINVAL |
| Source equals target | no-op success |
| File over directory / directory over file | EISDIR / ENOTDIR |
| Directory over non-empty directory | ENOTEMPTY (unlisted target directories are listed first) |
| Access rule violation (11-access-control.md §11) | EROFS |
| Within the same parent (remote) | `rename_node` (`sdk/client.rs:1170`) |
| Across parents (remote) | `move_node(.., Some(name))` (P10; `sdk/node/operations.rs:364`), one call |

Before each remote rename or move the executor fetches the node fresh (`get_nodes`, one call) and decides (D040):

- **Gone or trashed:** the node is settled like any vanished one (10-multi-device-conflicts.md §10.5), then planned again.
- **At its own `.pdmount-swap-<ino>` in the folder it is known in remotely:** this device's move aside (§8.2) took effect,
  but its reply was lost (a timeout, a 5xx after the commit, the SDK's resend answered with `NameConflict`) or a crash
  did not commit its row. Only the node's remote state takes the temporary name; its local placement stays, the move
  aside counts as done, and the plan goes on to the local name. No record is written. A listing (09-sync-engine.md §9) that shows the node
  there does the same: the node does not follow to its own temporary name (D117 amended, V-7).
- **Moved or renamed remotely** since the plan was made (the remote committed first): the inode follows the remote placement
  and a `RenameRename` record is written. If it cannot follow (the folder is not shown here, the name is taken locally),
  the local placement is kept and pushed at the next plan, with a record saying so. A remote move to the very target
  of ours is no conflict.
- **Unchanged:** the rename carries the name hash just read as its precondition (`OriginalHash`, 10-multi-device-conflicts.md §10.4). If the server
  still refuses it (code 2000, `NameConflict`), the node is fetched again and treated as above; an unchanged node with a
  refused hash is parked.
- `InvalidMove` (the server refuses a move into the node's own subtree because another device moved things): the server's
  placement is kept, a `MoveCycle` record is written; if the inode cannot follow, the item is parked.
- `AlreadyExists` (a remote node unknown to us holds the target name): our node yields to its conflict name (10-multi-device-conflicts.md §10.7), the
  target folder is listed, and a `NameTaken` record is written.
- `NotFound`: settled like a vanished node.

The server answers all of the refusals above with one code, 2000. The adapter tells them apart by the node's state, as
C#'s `NodeMoveOperation` reads the node again (M6.0.9, parity N2): it reads the node fresh (gone or trashed:
`NotFound`; another name hash than the one sent: `NameConflict`), for a move the target folder and its ancestors up to
the root (the node among them: `InvalidMove`; the target gone: `NotFound`), then the target folder's children (another
node with the new name: `AlreadyExists`); none of these is `NameConflict`. Only when one of these reads fails, or a node
on the way cannot be decrypted, does the English message decide ("out of date", "sub-folder"), as before.

The server enforces the hash (M3.1, Q1b), so a race inside the pre-check's round trip is caught too. Were it not enforced,
a rename race would be last writer wins; a test documents that case.

## 8.4 unlink and rmdir

- `unlink` removes the name. If the inode is open, it becomes an **orphan** (`parent_ino = NULL`). Staging and cache pins are kept until the
  last release and `nlookup == 0` (forget); meanwhile `fstat` reports `nlink` 0. A remote node gets a Trash work item; the per-node result map is checked
  (`sdk/client.rs:1179`). A never-uploaded file cancels its pending work.
- `rmdir` returns ENOTEMPTY if any child exists, including pending and local-only children. An unlisted directory is listed first, so a directory
  with unknown remote children is never trashed blindly.
- Deletion is always to the Proton trash (recoverable). Nothing in v1 deletes permanently.
- **Trash pre-check (10-multi-device-conflicts.md §10.5):** the executor fetches the batch's nodes fresh before trashing (one `get_nodes` per batch).
  A file whose active revision differs from the one the local delete was based on (or that is marked `remote_newer`) is
  not trashed: the tombstone is forgotten, the parent is listed so that the file reappears, and `LocalDeleteRemoteEdit` is
  recorded. A folder is listed uncached (`list_children`): a child that moves out locally but has not moved remotely yet,
  or a child folder deleted locally and not trashed yet (its own check lists it), makes the folder wait for that
  child's entry (§8.2; a deep tree goes one level per executor turn, D116). If a local node is placed where such a
  folder still is remotely, the folder first moves to `.pdmount-swap-<ino>` in its remote folder and is trashed under that
  name: the node may be the very child the folder waits for, or wait for one (D117). An unknown child, a child that cannot be
  decrypted (`list_children_checked`, D132), a child file that changed, or a
  child moved into a local-only folder (07-write-path.md §7.7: it never leaves this folder remotely, and the trash would take it along; D121) keeps the
  folder (`LocalDeleteRemoteChildren`, with the count) and the folder comes back with them. Known, unchanged children
  are trashed through their own entries. A write that lands between the check and the trash call ends up in the
  trash with the file (recoverable, no server precondition).

## 8.5 setattr

| Attribute | Behaviour |
|---|---|
| mode | Stored `& 0o7777`. Sent as XAttr `pdmount.mode` on the next revision |
| uid / gid | Accepted only when equal to the mounting user; otherwise EPERM |
| size | Truncate (07-write-path.md §7.2). Through a handle opened for writing (`ftruncate`) the write bit is not checked again |
| mtime (`TimeOrNow::Now` or a value) | Stored. Sent as `ModificationTime` on the next revision |
| atime | Local only (`inodes.atime_ns`); never set (0), it is reported as mtime |
| ctime | Updated locally on every change |

A mode or mtime change bumps `meta_gen`. On a dirty file it folds into the pending upload. On a clean file it creates a
**metadata-only revision** (the protocol has no metadata-only update, so the content is re-uploaded from cache or staging).
These are coalesced over 30 s and governed by `upload.meta_revision = always | max_size:<bytes> | never` (default `always`,
required by R5 and G5).

## 8.6 Directory attributes

Directory mode and mtime are stored locally. The creation-time mtime is sent with P5. No folder update API is known (TODO.md Q2;
decision D013), so on a fresh client
directories show their creation time. Scenario R1 therefore uses `--omit-dir-times` in `fresh`/`second` modes until an API exists.

## 8.7 Unsupported operations

| Operation | Reply | Why |
|---|---|---|
| `link` | EPERM | git's object finalization falls back from `link()` to `rename()` on errors other than EEXIST. Not yet verified against git source (TODO.md Q3) |
| `symlink`, `mknod` | EPERM | git `init` probes and sets `core.symlinks=false` |
| `setxattr` | ENOTSUP | — |
| `getxattr` / `listxattr` | ENODATA, except the read-only `user.pdmount.*` attributes below | Introspection |
| `fallocate` | EOPNOTSUPP | glibc `posix_fallocate` falls back |
| `copy_file_range` | ENOSYS (fuser default) | The kernel falls back to a generic copy |
| locks (`getlk`/`setlk`, flock) | Not implemented; the kernel provides local locking | Not shared across devices |

The `user.pdmount.*` attributes come from RAM only (`Engine::xattr`, `xattr_names`; hot path). A name with no value for the inode is
absent from the list and answers ENODATA. `getxattr` and `listxattr` follow the usual size protocol (size 0 returns the length, a
smaller buffer ERANGE); `setxattr` stays ENOTSUP, `removexattr` ENODATA.

| Name | Value |
|---|---|
| `user.pdmount.state` | The first that holds: `local-only` (`.pdignore`d, 07-write-path.md §7.7), `conflict` (an unresolved conflict names the inode, 10-multi-device-conflicts.md §10.8), `remote-newer` (a newer remote revision under dirty content, 10-multi-device-conflicts.md §10.2), `parked` (the journal gave up for now, 07-write-path.md §7.8), `uploading`, `pending` (queued, or changed since the last upload), `clean` |
| `user.pdmount.link_id`, `user.pdmount.rev` | The remote link and active revision; absent before the first upload |
| `user.pdmount.conflict` | `<id> <kind> <path of the other copy>` of the newest unresolved conflict of the inode, on both copies (`-` when the other copy is gone) |
| `user.pdmount.access` | `ro` or `rw` (11-access-control.md §11) |

## 8.8 Names and inode numbers

- Names must be valid UTF-8 (otherwise EILSEQ) and at most 255 bytes (otherwise ENAMETOOLONG). That also satisfies Proton's limit of 255 UTF-16 code units
  (`cs/client/js/src/internal/nodes/validations.ts:5`). Names are case-sensitive and not normalized.
- Inode numbers are allocated from a persistent monotonic counter, one per `link_id` (or per local inode before upload), and never
  reused. Generation is 0. This keeps the git index stat cache and rsync stable across remounts.
