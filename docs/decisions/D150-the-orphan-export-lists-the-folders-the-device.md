# D150 — The orphan export lists the folders the device created on the path of what it exports, whichever mechanism notices the share's going first; `status` lists the trees opened so far while a root is mounting
- **Status:** accepted (user, 2026-12-22); amended 2026-12-16 (review: every listed change pulls in its created folders; a created folder's own move listed as `create-folder`; the manifest promised only as far as both orders agree: every exported content in `files/`; the record bounded; the user left the order-dependent cases as they are)
- **Decided by:** claude
- **Date:** 2026-12-16
- **Context:** two gaps found while x16 was made reliable (commit "x16: waits that see the change before its drain").
  (1) A gone share's export (D114) listed the folders queued for creation only. `mkdir` is not debounced, so a new folder
  `d` holding a queued file is on the drive at once and is no queued change. At a revocation, an event pass whose check
  of missing nodes noticed `d` gone first brought it back as a folder to create (`remote_delete_local_edit`), and the
  manifest listed `/d` as `create-folder`; when the shared-with-me listing noticed first, or an event pass's refresh
  ended with "the tree's root is gone", `/d` was left out. The manifest depended on a race: in a probe, 5 of 8
  revocations left `/d` out, and x16 failed 4 of 12 runs under load on its `/d` assertion. (2) While a further root is
  `mounting`, `status` listed no tree lines, although a Shared root's shares take writes as soon as each is open; their
  pending counts were not visible, and `wait_queue_of` in the scenarios had to treat `mounting` as not drained.
- **Decision (the user's choices, 2026-12-16: "the daemon lists the folders"; "list opened trees"):**
  - The export also lists, as `create-folder` with its place under `files/`, every folder on the path of an attached
    entry of the export (any change; first decided for an exported file or folder only, one with content written or
    listed with an error, amended below) that this device created on the drive in that tree, each once and in inode
    order with the other entries. "Created" means: the engine's create-folder step for it
    succeeded (not a merge into a folder of that name already there) since the tree's engine was opened, that is since
    the mount opened the share; the record is in memory only (`Engine::created_folders`). A folder created but not
    uploaded yet is a queued change and was listed already. Folders the device did not create are not listed;
    local-only folders are never created on the drive and are not listed. The manifest is so the same whichever
    mechanism notices the revocation first, except for the moves, renames and trashes stated in the third review's
    amendment (below).
  - Restoring from `orphaned/`: every exported file sits under `files/` at its path in the share, so `files/` holds all
    its parent folders, created or not; a `create-folder` entry says that the folder was this device's own new folder,
    not one the share had before. Copying `files/` into a folder restores the structure; nothing else is needed.
  - While a further root is `mounting`, its `Root:` line keeps that state and the tree lines of the trees opened so far
    follow it, in the format of a mounted root's: a Shared root's shares as each opens (the root's view is published
    after each share, not only at the end of a listing), a `test` root's trees as each opens. `wait_queue_of` keeps
    treating `mounting` as not drained.
- **Alternatives:**
  - A persistent "created by this device" flag in the store: also covers folders created in an earlier mount, at the
    cost of a store migration; a folder uploaded in an earlier mount with no change since is no change of this mount,
    and its files still bring their parent folders under `files/`.
  - Recording the folders at `mkdir` instead of at the upload: a folder merged into one already on the drive would count
    as created; one not uploaded yet is a queued change anyway.
  - Leaving `/d` out in both orders (dropping a brought-back folder from the manifest): a queued change missing from the
    export, contrary to D114; and the folder the device made would not be named.
  - Listing every folder on the path of an exported file: the manifest would name the share's own folders as changes.
  - Showing the trees only once the root is `mounted`: the pending counts of shares that take writes stay hidden.
- **Consequences:**
  - A share revoked after a remount lists only the folders created since that mount; older ones show only as the
    parents of their files under `files/`.
  - A folder of the share itself (not created by this device) that an event pass finds gone with a queued file in it is
    still brought back as a folder to create and so listed, while the listing's order leaves it out: the rule makes the
    manifest the same for the device's own folders only (inference: such a folder needs another member's change to it
    shortly before the revocation, as the missing-node check looks at nodes with recent events).
  - `status` may list a share during `mounting` that the end of the first listing drops again (a failed open is still
    listed with its reason only at the end).
- **Amended (claude, 2026-12-16, the first independent review of this entry):**
  - Correction: "the same whichever mechanism notices first" did not hold when a created folder's only queued change
    inside has no content: a metadata-only change (it waits 30 s) or a queued move. In a probe with `d/f.txt` uploaded
    and then `chmod`ed, the listing's order gave `[/d/f.txt metadata]`, the event pass's
    `[/d create-folder, /d/f.txt upload]`, the upload with neither content nor error (`incomplete()` 0).
  - The created folders on the path of every attached entry of the export are listed, whatever its change, not only
    those of entries with content or an error.
  - A file the event pass keeps for re-creation (docs/design/10-multi-device-conflicts.md §10.5) whose content is still
    the drive's revision (no remote, content not staged) queues an upload of that revision; its own change was to its
    attributes, so the export lists it as `metadata` with no content, as the listing's order does. Every entry now has
    its content, an error, or a change that needs no content.
  - The exception (corrected in the second review, superseded by the third review's rule, below): a queued move or rename of a node with a remote place into
    or within such a folder. The event pass undoes it (the rename loses against the folder's remote delete, §10.5) and
    lists neither the move nor the folder; the listing's order lists both. Making them equal would change §10.5's rule
    for a folder gone by a revocation (the user left it so, below).
  - A created folder now local-only or below a local-only folder is not listed: it is not at that place on the drive
    (07-write-path.md §7.7); `files/` holds it as the parent of its files.
  - `Engine::created_folders` is recorded only in a tree on another user's volume (`remote_ignore` off), the only kind
    a share's going orphans; My Files and the user's other trees record nothing. Folders that left the tree are dropped
    when a recorded folder brings the set to max(64, twice the count the last pruning kept), so it never holds more
    (corrected in the third review: records made while a pruning reads the tree may pass the mark for that while;
    corrected in the second review: it does not stay within twice the created folders still in the tree, since
    folders that leave the tree, however many at once, stay in the set until a later record reaches that mark);
    inodes are never reused, so one left over names no other node meanwhile.
  - Alternatives: exporting the drive's revision of such a file as an `upload` (more content saved, but a manifest that
    again depends on the order, and an error when the gone share's blocks were not cached); pruning at every removal
    path (several call sites for the same bound).
- **Amended (claude, 2026-12-16, the second independent review; the user's choice the same day):**
  - Correction: the exception above is wider. Observed in probes, with `d` created and `d/f.txt` uploaded before the
    change was queued: renaming `d` to `e` lists `[/e move]` by the listing's order, nothing by the event pass's; moving
    `d/f.txt` out to `/f.txt` lists `[/f.txt move]` and nothing; a queued trash of `d/f.txt` lists `[/d/f.txt trash]`
    and `[(inode <f>) trash]`, neither `/d` (a trashed node is not attached). The exception, stated exactly (superseded
    by the third review's general rule, below: it was still too narrow, and a trash of the folder itself does not
    differ): any queued
    placement change (move, rename, trash) of a node with a remote place that §10.5's `keep_pending(send_home=true)`
    undoes or detaches when the event pass finds the created folder gone: into, within or out of the folder, or of the
    folder itself.
  - The user chose to leave both order-dependent cases as documented, with no change to §10.5: this exception, and a
    folder of the share itself (not created by this device) that an event pass brings back as a folder to create,
    which only the event order lists (Consequences).
  - Tests pin both orders' manifests for these cases, so a change that makes them agree, or differ otherwise, shows.
- **Amended (claude, 2026-12-16, the third independent review; the user's choices the same day):**
  - Correction: the exception "stated exactly" above was too narrow, and wrong in two details. Observed in probes
    (`d` created, `d/f.txt` uploaded, then the changes queued): `d` renamed to `e` after a new `d/n.txt` gave
    `[/e move, /e/n.txt upload]` by the listing's order and `[/e create-folder, /e/n.txt upload]` by the event pass's,
    and likewise with a mode change of `f`, a queued subfolder, or a nested created folder moved out with a new file;
    an edit or mode change of `f` combined with its move out gave `move` by the listing's order and `upload` or
    `metadata` by the event pass's, and the same for a rename within. The event order does list the folder as
    `create-folder` when other kept changes hold it (also a move into `d` together with a new file in `d`), and a
    renamed created folder was listed only as `move` by the listing's order. A queued trash of `d` itself (with
    `d/f.txt`) lists `[/d trash, /d/f.txt trash]` in both orders.
  - A created folder (recorded in `Engine::created_folders`, not local-only or below a local-only folder) whose own
    queued change is a move or rename is listed as `create-folder` at its current place, with its folder under
    `files/`, not as `move`: its copy on the drive is in the gone share, and the folder is the device's own, which is
    what a `create-folder` entry says. Before, the listing's order listed it only as `move` (`list_created_folders`
    skips folders already listed), against this entry's purpose. (The claim first written here, that a renamed or
    moved created folder holding another kept change then gives the same manifest in both orders, was false: the
    fourth review found a trash in it, or a move of it into a local-only folder, still differ. Superseded below.)
  - The rule, stated generally instead of as a list (superseded by the fourth review's, below): any queued move or rename into, within or out of a created
    folder, or of the folder itself, alone or combined with other changes, and a trash of a node in such a folder,
    may be listed differently or be missing depending on what notices the revocation first; file contents are in
    `files/` either way. By the listing's order every such change is listed as queued, at the node's current path,
    and its created folders with it. By the event pass's, §10.5's `keep_pending(send_home=true)` sends a moved node
    home or keeps it in place: its move is gone, and the node is listed as `upload` or `metadata` when it has another
    kept change, or disappears; a trashed node is detached and listed at `(inode <n>)`; the folder is listed as
    `create-folder` when other kept changes hold it. A trash of the folder itself is not among them.
  - The user confirmed on 2026-12-16 that the choice to leave the order-dependent cases as they are covers this
    wider set, with no change to §10.5.
  - Tests pin both orders' manifests for the combined cases (`a_created_folder_moved_or_trashed_by_order`,
    `a_file_moved_out_of_or_within_a_created_folder_by_order`,
    `subfolders_moves_into_and_trashes_in_a_created_folder_by_order`), not as the rule but so that a change shows;
    `a_moved_created_folder_is_listed_as_created`; the pruning floor of 64 from the first record
    (`recording_a_created_folder_prunes_at_the_mark`).
- **Amended (claude, 2026-12-16, the fourth independent review; the user's choice the same day):**
  - The third review's general rule was still too narrow: moves in the share's own folders differ by order too (an
    event pass finds the share's folder `docs` gone just as it finds `d`). Observed: a file moved into `docs`, a
    rename within it, and `docs` renamed gave `[…/move]` by the listing's order and `[]` by the event pass's; an edit
    in `docs` then its rename gave `[/docs2 move, /docs2/a.txt upload]` against
    `[/docs2 create-folder, /docs2/a.txt upload]`. Each list of the differing cases (first, second, third review)
    proved incomplete, because the event pass applies §10.5's `keep_pending(send_home=true)` to every folder it finds
    gone.
  - The user chose to promise only what holds in either order, and not to list cases: every exported file's content is
    under `files/` at its path in the share, so copying `files/` restores it with its folders. The manifest describes
    the queued changes as the mechanism that noticed the going saw them: a queued move, rename or trash, alone or
    combined with other changes, may be listed differently or be missing, and by the event pass's order a
    `create-folder` entry can be a folder of the share that it brought back. The rest of this entry (created folders
    pulled in, a created folder's own move listed as `create-folder`, the 1b reclassification) makes the orders agree
    where it can; the differences left stay by the user's earlier choice, with no change to §10.5.
- **Refs:** docs/design/14-cli-socket-operations.md §14.5.1 ("Per mount"), §14.5.3 ("Revocation with changes queued");
  docs/design/15-testing-strategy.md §15.3.9 (X16); docs/user-guide.md; amends D114 and D110; D118;
  `crates/pdmount-core/src/engine/orphan.rs` (`Engine::list_created_folders`), `crates/pdmount-core/src/engine/journal.rs`
  (`create_folder`), `crates/pdmount/src/roots.rs` (`Opening`, `RootMount::reply`), `crates/pdmount/src/roots/shared.rs`
  (`SharedRoot::start`, `refresh`), `tests/scenarios/x16.sh`; tests in `engine/tests/orphan.rs`
  (`folders_this_device_created_are_listed_when_the_listing_notices_first`,
  `the_export_is_the_same_whichever_way_the_going_is_noticed`,
  `a_metadata_change_in_a_created_folder_gives_the_same_export_either_way`,
  `a_queued_move_into_a_created_folder_lists_the_folder`,
  `a_created_folder_moved_or_trashed_by_order`, `a_file_moved_out_of_or_within_a_created_folder_by_order`,
  `subfolders_moves_into_and_trashes_in_a_created_folder_by_order`, `a_moved_created_folder_is_listed_as_created`,
  `a_created_folder_moved_into_a_local_only_folder_is_not_listed`,
  `created_folders_are_recorded_only_in_shares_and_pruned`, `recording_a_created_folder_prunes_at_the_mark`) and `roots.rs`
  (`status_lists_the_trees_opened_while_mounting`).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.5.1, §14.5.3.
