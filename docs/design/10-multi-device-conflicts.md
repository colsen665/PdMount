# 10. Multi-device and conflicts (RQ3)

## 10.1 Assumptions

- Several devices mount the same account, possibly at the same time, and the official apps (web, desktop, mobile) also edit the tree.
- Concurrent edits to the same file **will** happen. The system must never lose any version that any device acknowledged to an application.

## 10.2 Device identity and tracking

- Config `device.name` (default: hostname) and `device.id` (UUID, generated on first run, stored in `meta`).
  The SDK client uid is `pdmount-<device.id>`, which becomes the `ClientUID` on drafts (`sdk/node/draft.rs:196`).
- Per inode: `base_rev` (the revision local edits derive from) and `remote_rev` (the newest revision seen remotely).

## 10.3 The identical-content rule

If the snapshot's SHA-1 equals the remote active revision's claimed SHA-1, there is **no conflict**. The engine adopts the remote revision as
the new base and skips the upload. git objects and packs are content-addressed, and rsync re-runs write identical bytes, so neither produces
conflict copies.

A revision that claims no SHA-1 (the official apps may leave it out) is compared by content: same size, at most 16 MiB
(`IDENTICAL_PROBE_MAX`), and the SHA-1 of the remote revision, read through the block cache at readahead priority, equals the
snapshot's. Above 16 MiB without a claimed SHA-1 the versions are treated as different and a conflict copy is made (D040).

## 10.4 Edit/edit detection, in three layers

1. **Listing or event:** a listing that shows another revision for an inode with unuploaded content sets `remote_newer` and
   sends a notification. Local content is untouched. The planner then skips the upload debounce for that file (unless a
   writer is open), so the conflict is settled within seconds instead of after the quiet period.
2. **Pre-check:** before upload, `get_nodes([link])`. If `active_rev != base_rev` → the cases of 07-write-path.md §7.4 step 5: metadata-only
   changes adopt the other client's content, identical content moves the base, anything else is a conflict.
3. **Draft:** `upload_revision` sends `CurrentRevisionID = base_rev` (F11) when it creates the revision draft. A rejection is
   mapped to `RevisionConflict` (P11). If the fresh `active_rev` still equals `base_rev`, another client's draft is open and
   the upload is retried later; otherwise → conflict.

Server behaviour, verified on the real API in M3.1 (TODO.md Q1, Q6; docs/plans/m3.md, "M3.1 outcomes"):
- `CurrentRevisionID` is checked when the draft is created, not at commit. Revision drafts are exclusive per file: while
  one client's draft is open, another client's draft is refused (HTTP 409, code 2500, `Details.ConflictDraftClientUID`),
  so uploads of two clients cannot interleave. A version restore by another client can land inside our draft window and
  is then replaced by our commit; its revision stays in the history. There is no post-check (D043, 17-risks.md §17).
- A draft left by a crashed client blocks other clients' drafts on that file until the same client UID uploads again
  (P11 removes its own stale draft) or the server collects it.
- `OriginalHash` is enforced on rename and on move (code 2000, "This file or folder was out of date, … failed."); the
  caller supplies the hash it last saw (P14, D038).

## 10.5 Policy: keep both; the first committer keeps the name

| Situation | Resolution |
|---|---|
| Edit/edit | The server version stays at the name. Local content is uploaded as a new file with the conflict name. Locally, the dirty inode is renamed to the conflict name (open fds follow it), and the server version appears at the original name as a new inode |
| Remote delete, local edit | **Resurrect**: upload the local content as a new file at the same path, recreating missing ancestors with new links (conflict name if the path is now occupied). This also holds for an edit that comes after the delete removed the clean file locally, through a handle opened before (a write or truncate on the detached node): the file comes back with the removed folders above it that are still in memory, each with only the chain to it; the topmost goes into the nearest folder still shown, under its old name or its conflict name, or into the root if that folder is no longer known (D128). A file removed by a local `unlink` or `queue drop` does not come back |
| Local delete, remote edit | Before trashing, check `active_rev == base_rev` (08-namespace-operations.md §8.4). If not, **do not trash**: the newer remote revision reappears locally and a `LocalDeleteRemoteEdit` record is written. Trash has no server precondition, so a small window remains: a revision written inside it is in the trash with the file. The trash is recoverable, which mitigates it |
| Remote delete, local clean rename | The delete wins (content is in the Proton trash). Recorded. This holds for a node whose remote placement is inside the deleted folder. A node renamed into the deleted folder from outside it is not deleted on the drive: its rename loses, and it returns to its remote placement (`adopt_remote_placement`; a rename step whose destination folder is gone settles the folder, not the node) |
| Rename/rename (same node, different targets) | Fresh pre-check, then the `OriginalHash` precondition (enforced, §10.4; 08-namespace-operations.md §8.3). The first committer wins: the inode moves to the remote name, and a `RenameRename` record is written |
| Move cycles rejected by the server | Keep the server's placement, write a `MoveCycle` record (park if the inode cannot follow) |
| Remote folder trashed, local pending descendants | Resurrect a minimal chain of folders containing only the pending items. Clean descendants are removed locally |
| Local folder delete, remote has unknown/newer children | Re-enumerate the folder uncached before trashing (08-namespace-operations.md §8.4). Trash only the children known and unchanged, and keep the folder with the rest (`LocalDeleteRemoteChildren`). Children that were moved out locally but not yet remotely, and child folders deleted locally but not trashed yet, make the folder wait |

The tree carries the pure steps of these resolutions (`vfs.rs`, unit-tested; the listing rules and `resolve_vanished` call them since M3.8, the journal from M3.9 on, including its rename and trash steps since M3.11):
`split_conflict` (edit/edit: the local inode takes the conflict name, the server version becomes a new inode at the original name),
`yield_name` (a local rename to a free conflict name), `unbind_tombstone`, `adopt_remote_placement` (refuses cycles, unlisted
folders and taken names), `resurrect_minimal` (keeps the pending items and the folders that lead to them as nodes to create
again, removes the rest, and reports the removed nodes whose clean rename lost), and `bring_back` (a removed file written through an open handle, D128). `Changes` also carries `vanished`, `clashes`,
`notes` and `remote_newer` for them.

**A kept file whose content is the drive's** (D151). A file kept for re-creation whose own pending change is to its
attributes or its place, not its content, has no staging: its content is still the revision it had on the drive
(`Content::Remote` with no remote state; the rename case of `lose_name` keeps one the same way). It reads that revision,
from the trash after a delete, and its upload as a new file materializes it into a staging file first (07-write-path.md
§7.4). Its store row keeps the revision (`inodes.content_link`, `content_rev`, 13-storage.md §13.2), so a restart loads
it as that revision again, with its size, and never as an empty staged file. When the revision can no longer be read
(the trash emptied, a share gone, a download refused with `NotFound`), the upload parks with "content only in the
emptied trash" and nothing is uploaded; the file keeps its size and its reads fail. A gone share's export lists it as
`metadata` without content, before and after a restart alike (14-cli-socket-operations.md §14.5.3, D150).
A staging of such a file is its content only once its row says so, or once it holds all of the revision on disk
(D151, review rounds 2 to 4): the upload and the export stage it without marking it while they materialize it, so its
row keeps the revision; once all of it is materialized, the staging is synced and its sidecar records it complete
(07-write-path.md §7.1), and then the file is marked staged and its row stored so, by the upload's snapshot (so the
export's) and the local-only fetch alike (07-write-path.md §7.7): from then on it reads its staging, before any
restart too, and uploads it as any staged file (an upload's commit gives the file its new revision); a write or a
truncate before that marks it and stores the row before it is answered. The start keeps the staging of a row that
still names the revision (a stop after the record but before that row's commit) only when its sidecar records that
revision at the row's `content_gen`, at the staging's own size, and stores the row as staged before it serves
anything; it drops any other (one an upload left partly materialized, or whose data may not have reached the disk):
the file reads the revision and is staged again. A crash after the record keeps the staging with every write and
truncate in it, answered or not, whatever the size (review round 4). The first sync of a staging made from the
revision (an `fsync`, or recording it complete) also syncs the staging directory, once, so the staging's files are
found after a power loss. A gone share's export lists such a file as `metadata` without content while it has no
staging recorded complete, and as the upload with the staging's content once it has one, so the same before and after
a restart. Once a write has staged it, the staging's base takes over and the export lists the upload, with the error
if the base is unreadable.
Such a file that never uploads, because it becomes local-only (renamed to an ignored name, moved into a local-only
folder) or is kept inside a local-only folder at any depth (also in an uploaded folder moved there), has its revision
fetched into its staging in the background (07-write-path.md §7.7, D151 amended).

## 10.6 Create/create

The server refuses a create whose name is taken (`AlreadyExists`, 2500, with the holder's link when it names one; otherwise
the parent is listed to find it). The executor looks at the holder (`get_nodes`, fresh) and decides:

| Local node | Remote holder | Resolution |
|---|---|---|
| File | File with the same content (claimed SHA-1, or a read of at most 16 MiB, §10.3) | No conflict: the local node is bound to the remote file and builds on its revision. Mode and mtime that differ go up as a metadata revision |
| Folder | Folder | Merge: the local node is bound to the remote folder, which is listed to pick up its children. The same rules apply per child, recursively |
| Anything else | Anything else | The local node **yields**: it is renamed to its conflict name (§10.7; open descriptors follow), a `CreateCreate` record is written (state open), the parent is listed so that the remote node appears at the original name (the record then names it as the other copy), and the node is created under the conflict name |
| Local-only (`.pdignore`d) | Any | The listing moves the local node aside at once (`NameTaken`); it never uploads (§10.5, D040) |

A holder that is a draft or gone, or that another attached inode knows, is a transient failure (retried); the next plan
blocks on that inode. The record comes before the listing, so a stop that cuts the listing short leaves an open conflict
whose other copy is missing from the tree; at start, the folders of such `CreateCreate` and `NameTaken` conflicts are
listed again, and a failed listing goes to the relist queue (D055). A tombstone or detached inode that knows the remote node is unbound first. A parent folder that is
gone (`NotFound`) is settled like any vanished node (§10.5).

A clash whose local node leaves the name before it uploads (unlinked, or renamed away) has its folder listed again in
the background, so the hidden remote node appears (D046). The relist queue is kept in the store (`meta` key `relist`)
from the change that asks for a listing until a listing of that folder succeeds; at start, the folders it names that are
still listed are listed again, so a stop or crash in between hides nothing (D069). The journal counts these listings,
a merged folder's and that of a folder that received a node moved remotely (§10.5), from the request until the listing
ends, fails or is aborted; the property tests' quiescence waits for none to run, and for no refresh (09-sync-engine.md
§9.4), D154. Prefetch's listings (05-low-latency.md §5.3) are not counted: they list only folders never listed,
which any lookup lists itself.

## 10.7 Conflict names

```
<stem> (conflict <device> <YYYY-MM-DD HH-MM-SS UTC>)<.ext>
e.g.  report (conflict laptop 2026-10-19 14-03-27 UTC).odt
```

- `<device>` is the device whose content goes into the copy (`device.name`, or `remote` if unknown). `/`, parentheses and control characters become `_`, and the label is cut at 64 bytes (at a character boundary).
- The extension is split at the last dot, except for leading-dot names (`.bashrc` → `.bashrc (conflict …)`).
- On a collision, ` 2`, ` 3`, … is appended inside the parentheses. The stem is truncated at a UTF-8 boundary to keep the name ≤ 255 bytes; an extension too long to leave room for the suffix is treated as part of the stem.
- Names are deterministic for a fixed clock and device, which property tests rely on. The engine takes both as options (`EngineOptions::device`, `clock`); the tree's `Namer` turns them into names, and `Tree::pick_conflict_name` takes the first attempt that is free locally, remotely and for the caller's own reservations.

## 10.8 Surfacing

- Each conflict gets a row in the `conflicts` table: kind, ino, the second inode if any, link, original name, conflict name,
  both revisions, the local device, time, free-text detail, and state.
  - Kinds (`ConflictKind`, snake_case in the table): `edit_edit`, `create_create`, `name_taken`, `remote_delete_local_edit`,
    `remote_delete_local_rename`, `local_delete_remote_edit`, `local_delete_remote_children`, `rename_rename`, `move_cycle`.
    `interleaved_revision`, reserved for the revision post-check that D043 dropped, was removed; a stored row of a kind
    this version does not know is skipped at load, and its id stays taken.
  - States: `open` (the user has something to review: `edit_edit`, `create_create`, `name_taken`,
    `local_delete_remote_edit`), `notice` (the engine settled it: the other kinds), `resolved`.
  - The registry (`Conflicts` in `conflicts.rs`) is loaded at mount; `Engine::record_conflict` numbers a conflict (ids never
    repeat), queues its row like the tree rows (group commit, so a crash may lose the record but never the conflict copy),
    logs it at WARN level and sends a `ConflictNotice` to `Engine::subscribe_conflicts`. Its mutex is a leaf lock (04-concurrency.md §4.3).
  - `Engine::set_conflict_state` changes a state (what `conflicts resolve` uses) and queues the row. A stored row whose kind or
    state this version does not know (written by a newer one) is skipped with a warning at load, and its id stays taken.
- CLI: `pdmount conflicts list [--all] [<path>]` (unresolved ones; `--all` adds the resolved), `conflicts show <id|path>`,
  `conflicts resolve keep-both|keep-local|keep-remote <id|path>`. A target of all digits is an id; any other is a path (`./2024`
  for a file of that name), which names the newest unresolved conflict that has the file as either copy. `status` prints
  `Conflicts:  N open` while N conflicts are in state `open`. The daemon answers through `Request::ConflictsList|Show|Resolve`;
  the work is `Engine::conflicts_list`, `conflict_show` and `conflict_resolve` (`engine/surface.rs`).
- Resolution goes through the ordinary namespace operations, with current paths, so the journal does the remote side. The copy
  that has a conflict name is `ino`; the other copy is `other_ino`, or the node now bound to the conflict's link:

  | Kind | keep-both | keep-local | keep-remote |
  |---|---|---|---|
  | `edit_edit`, `create_create`, `name_taken` | mark resolved | `rename` of the conflict copy over the other copy (replace): a copy never uploaded becomes a new revision of the other file (07-write-path.md §7.6), otherwise the other file goes to the trash | wait until the copy is uploaded (up to 120 s), then remove it: its remote node goes to the trash, recoverable |
  | `local_delete_remote_edit` | dismiss | remove the file that came back (trash) | dismiss |
  | other kinds (notices) | dismiss | refused: "not applicable to <kind>; use keep-both to dismiss" | refused |

  A copy that is gone is refused with "the other copy no longer exists; use keep-both". keep-remote is refused when the
  conflict copy is local-only (07-write-path.md §7.7): it never uploads, so it would never reach the trash (the user deletes it or uses
  keep-both; D053). A resolved conflict is refused. The state change is written durably.
- WARN-level log, an INFO line with the command that shows the conflict (a further tree's line names the tree: `conflict
  recorded in a further tree`), and for an `open` conflict a desktop notification (next item). The xattrs of 08-namespace-operations.md §8.7 mark both copies.
- **Desktop notifications (M6.2, D077, D139; `crates/pdmount/src/notify/conflicts.rs`).** Only conflicts in state `open` notify;
  `notice` ones stay in the log and `conflicts list`. One `Announcer` per daemon takes the conflicts of every tree
  (`Announcer::follow` for My Files and each further tree, a Shared root's trees included), so the limits are the profile's:
  - *When:* a conflict is looked up when its turn comes (`Engine::conflict_view`) and sent only while still `open`. Up to three
    notifications of their own per 30 s (`notify::client::Burst`); the rest wait and go out as one when the window has room, summary
    "PdMount: conflicts", body "N more conflicts; see `pdmount conflicts list`" (a held conflict resolved meanwhile is not
    counted; a sum of one is that conflict's own notification; conflicts a lagging receiver missed are counted unseen). The
    sum counts as one of the three. Over D-Bus (14-cli-socket-operations.md §14.4, `notify/client.rs`): with no bus or no notification server nothing is sent.
  - *The text:* summary "PdMount: conflict"; body two lines: the file's path in its tree (the original name in the folder of the
    conflict copy; for `local_delete_remote_edit` the file that came back), prefixed with "My Files: " or the tree's name (a
    share's) when the profile has further roots, then what happened: `edit_edit` "Changed here and on another device; both
    copies kept.", `create_create` "Created here and on another device; both copies kept.", `name_taken` "Another device created
    a file of this name while a file here that is not uploaded had it; both copies kept, the one here renamed.",
    `local_delete_remote_edit` "Deleted here but changed on another device; the changed file was brought back." Names come from
    other devices (D070): the first line (path and tree) is cleaned by the one rule for names in notifications
    (`notify::client::clean_name`, 14-cli-socket-operations.md §14.4: control, separator, bidirectional formatting and invisible characters, blanks that are
    letters and slash look-alikes become U+FFFD), and the body is escaped for a server with `body-markup` (`notify/client.rs`). With `notify.conflict_names = false` the body is the
    second line only (no file, no tree); with `notify.conflicts = false` nothing is sent (appendix-b-configuration.md).
  - *The **Show** action:* offered when the server has `actions` and a copy is in the tree: the conflict copy (for
    `local_delete_remote_edit`, the file that came back; for a shared single file, the file in `Shared files`). The announcer
    subscribes to `ActionInvoked` and `NotificationClosed` (`notify::client::subscribe`) only while notifications with **Show** are
    open (at most 64 remembered; one is forgotten at its `NotificationClosed`). The action calls
    `org.freedesktop.FileManager1.ShowItems([<file:// URI>], "")` on the bus the notification went to (a connection through
    the user check of 14-cli-socket-operations.md §14.4, 10 s for a file manager that D-Bus starts); the URI percent-encodes every byte but `A-Z a-z 0-9
    - . _ ~ /`; a further mount's only tree (a `test` root with one tree) is at the mountpoint itself, not in a folder of its
    name. When a bus that passed the check answers the call with an error (no file manager: `ServiceUnknown`, a failed
    activation), `xdg-open <folder of the copy>` runs with `DBUS_SESSION_BUS_ADDRESS` set to that bus and the `DISPLAY`,
    `XAUTHORITY` and `WAYLAND_DISPLAY` of the last attach (those it did not send removed; the daemon's own without an attach,
    or once the attached bus was dropped, D102), in a process group of its own, in `/`, without `NOTIFY_SOCKET`, not waited
    for; `xdg-open` is looked up in the absolute directories of `PATH` only. Both are logged at INFO. A bus that cannot be
    reached or is not this user's, and one whose connection fails during the call or that does not answer within the 10 s,
    gets neither (logged at WARN; the latter is dropped when it no longer answers `GetId`): its address does not go to a
    program (M6.5 V-6). **Show** acts once per notification: a second `ActionInvoked` for it opens nothing (M6.5 V-9).
  - *Notified:* a conflict counts as notified when the server took the notification that names or sums it
    (`notify::conflicts::notified`): the row's `notified_at` (13-storage.md §13.2, schema 6, D140) is set, so it is shown at most once (a
    `kill -9` between the answer and the commit may show it once more). A send the server did not take (none, a timeout, an
    error) marks nothing and leaves the window (`Burst::retract`), and is tried again 60 s later: the retry takes every followed
    tree's unshown conflicts as a service's appearance does, a sum that failed keeps its held conflicts and its count of missed
    ones for the next try, and the held ones wait for the retry. A failed retry sets the next one; a service that appears
    meanwhile ends the wait.
  - *Missed conflicts (M6.3, D140):* when the daemon starts, and whenever a notification service appears, the `open`
    conflicts that are not marked go out, each tree from its own store (My Files, shares, test trees; a tree followed while a
    service is up does so at once). The signal is `notify/watch.rs`: a task on the bus notifications are routed to (the
    attached bus, else the process's own, 14-cli-socket-operations.md §14.4; when neither owns the name, whichever exists) that runs a callback when
    `org.freedesktop.Notifications` is owned or activatable at connect time and on every `NameOwnerChanged` with a new
    owner; the bus is chosen again every 60 s and at once after an attach or a drop, and a daemon with no reachable bus tries
    to connect every 60 s, quietly (debug-level log). A conflict resolved meanwhile is not shown. Up to three go out on their
    own, as live ones; more than three in one notification "PdMount: conflicts", "N conflicts were recorded while no desktop
    was listening; see `pdmount conflicts list`", counted as one of the window's three (with the window full, they are held
    for its "N more conflicts"). With `notify.conflicts = false` the conflicts are marked without a notification (at the
    start, as they are recorded, and every tree's unshown ones when a lagging receiver missed some) so that turning the
    setting on later shows nothing old, and no watcher runs. Rows from before schema 6 count as shown.

## 10.9 git and rsync on shared trees

- **One writer per git working tree at a time.** Reading from other devices is fine. Two devices committing to the same working tree cannot be
  made safe by any sync filesystem.
- **A bare repository on the mount is a reasonable shared remote** when pushes are sequential. Objects and packs are content-addressed (§10.3).
- If a conflict does hit `.git`:

  | Part of `.git` | Outcome |
  |---|---|
  | objects / packs | No conflicts (identical-content rule) |
  | refs | The conflict copy name (`main (conflict …)`) is not a valid ref name; git warns and ignores it, and the server's ref wins |
  | index | The loser's copy is ignored; `git status` or `git reset` recovers |

  After any conflict notice under `.git`, run `git fsck`.
- **rsync:** use one writer per destination tree. Re-runs are idempotent because of the identical-content rule.
