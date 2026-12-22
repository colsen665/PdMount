# D150 — The orphan export lists the folders the device created on its entries' paths and promises only `files/`; `status` lists the trees opened while a root is mounting
- **Status:** accepted (user, 2026-12-22)
- **Decided by:** claude (the daemon lists the folders, `status` lists opened trees, and what the manifest promises:
  chosen by the user, 2026-12-16)
- **Date:** 2026-12-16; consolidated 2026-12-22
- **Context:** a gone share's export (D114) listed only folders queued for creation. A new folder is created on the
  drive at once, so a folder `d` holding a queued file is no queued change. When an event pass found `d` gone first,
  it brought it back as a folder to create and the manifest listed it; when the shared-with-me listing, or a refresh
  that found the root gone, came first, `d` was left out. The manifest depended on a race. Separately, while a further
  root was `mounting`, `status` showed no tree lines, although a Shared root's shares take writes as soon as each is
  open.
- **Decision:**
  - **Created folders are listed (user).** The export lists as `create-folder` every folder on the path of an attached
    entry, whatever that entry's change, that this device created on the drive since the tree was opened. A merge into
    a folder already there does not count. Such a folder whose own queued change is a move or rename is listed as
    `create-folder` at its current place, not as `move`: its copy on the drive is in the gone share.
  - Not listed so: the share's own folders, and folders local-only or below a local-only folder, which are not at that
    place on the drive.
  - **A kept file with the drive's content** (D151) is listed as `metadata` without content, unless its staging holds
    all of the revision: its own change was to its attributes.
  - The record of created folders is in memory, kept only in a tree on another user's volume (the only kind that is
    orphaned), and pruned of folders that left the tree.
  - **What is promised (user):** every exported file's content is under `files/` at its path in the share, so copying
    `files/` restores it with its folders. The manifest describes the queued changes as the mechanism that noticed the
    going saw them. A queued move, rename or trash, alone or combined with other changes, may be listed differently or
    be missing, and in the event pass's order a `create-folder` entry can be a folder of the share that the pass
    brought back.
  - **`status` lists the trees opened so far (user)** under a root that is still `mounting`, in the format of a
    mounted root's.
- **Alternatives:**
  - Making both orders agree: the event pass applies the conflict rule (docs/design/10-multi-device-conflicts.md
    §10.5) to every folder it finds gone, which sends moved nodes home and detaches trashed ones; agreement needs
    another rule for a folder gone by a revocation. The user left §10.5 as it is.
  - Listing in this entry the cases that differ: four reviews each found the list incomplete.
  - A persistent "created by this device" flag: a store migration, to cover folders of an earlier mount, which are no
    change of this one; their files bring them under `files/` anyway.
  - Recording folders at `mkdir`: a folder merged into one on the drive would count as created.
  - Leaving a brought-back folder out in both orders: a queued change missing from the export, contrary to D114.
  - Listing every folder on the path of an exported file: the share's own folders would be named as changes.
  - Exporting the drive's revision of a kept file as an `upload`: the manifest would again depend on the order, with
    an error when the gone share's blocks were not cached.
  - Pruning the record at every removal path: several call sites for the same bound.
  - Showing trees only once the root is `mounted`: the pending counts of shares that take writes stay hidden.
- **Consequences:**
  - After a remount only the folders created since are listed; older ones show as the parents of their files.
  - Tests pin both orders' manifests for the differing cases, not as the rule but so that a change shows.
  - `status` may list a share during `mounting` that the end of the first listing drops again; a failed open is named
    only at the end.
- **Refs:** D110, D114 (both amended), D118, D121, D151; X16; `docs/user-guide.md`;
  `crates/pdmount-core/src/engine/orphan.rs` (`CreatedFolders`, `list_created_folders`),
  `crates/pdmount/src/roots.rs`.
- **Specified in:** docs/design/14-cli-socket-operations.md §14.5.1 ("Per mount"), §14.5.3 ("Revocation with changes
  queued").
