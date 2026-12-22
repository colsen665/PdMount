# D080 — Computers and writable shares are read-write through the My Files engine, one engine per tree; Photos stays read-only
- **Status:** accepted (polling interval amended by D107; Computers out of M5's scope, D122)
- **Decided by:** user (scope); the engine-per-tree shape is claude's, from the code
- **Date:** 2026-10-30
- **Context:** The user asked for read-write on read+write shares before the M5 exit, with the same logic as My Files and without
  rewriting the read-only work of M5.11–M5.13, applicable to Computers too. Photos stays read-only unless it turns out to be the exact
  same logic; the user asked for that impression to be verified. Checked in the SDK sources:
  - **Shares and Computers use the My Files operations.** In the official JS client, a share or a device is reached with the same
    `getFileUploader`, `getFileRevisionUploader`, `createFolder`, `renameNode`, `moveNodes` and `trashNodes`, with only the node's id
    differing. The fork finds the signing address from each node's share (`sdk/node/operations.rs` `get_membership_address`).
  - **Photos is different; the impression holds.** `ProtonDrivePhotosClient` has no `iterateFolderChildren`, `createFolder`, `moveNodes`,
    `getFileRevisionUploader` or `iterateRevisions`. Its `getFileUploader` takes no parent and always uses the volume root; the commit
    goes through a Photos-specific call with a content hash and a capture time (`internal/photos/upload.ts`), and listing is a flat
    timeline. A file edit, a folder and a rename into a folder have no counterpart. Rename and trash exist, and the read path is shared.
    The fork's Photos client does expose folder calls, inherited from its drive client, but the official one does not use them, so
    relying on them would be outside what `cs/README.md` asks of a client.
- **Decision:**
  - The unit is a **tree** (volume, root link, write gate), and each tree has its own engine, store, journal and staging. This refines
    D079, which said one engine per root: a Shared or Computers mount holds several trees under a virtual read-only top level.
  - M5.10–M5.12 build the full engine for every tree with the gate closed; M5.14 opens it. No second write path, and no rewrite of those
    tasks.
  - Open: Computers, and shares where the node's role is `Editor` or `Admin`. Closed: `Viewer` (EROFS, D019), Photos, shared single files.
  - Losing the right with changes pending parks them and closes the gate; staged data is kept and moved to `orphaned/<tree>/` when the
    share is gone (RQ3).
  - Rename between trees returns EXDEV.
- **Alternatives:** One engine over several volumes (the inode tree, journal and event code would all need a volume in every key);
  a separate write path for shares (the rewrite the user ruled out).
- **Consequences:**
  - `ProtonBackend` holds one volume and root already, so the engine stays as it is, but the FUSE layer gets a router and events get one
    poller per volume, because Computers shares My Files' volume.
  - An upload to a share counts against its owner's storage, which `df` does not show; conflict copies are visible to other members.
  - Real-account writes need the user's exception to D028, so they are asked for at M5.14; D028 itself is unchanged.
- **Refs:** docs/design/14-cli-socket-operations.md §14.5, docs/design/15-testing-strategy.md §15.3 (X8, X9), docs/design/16-milestones.md §16; docs/plans/m5.md M5.10–M5.14; `cs/client/js/src/protonDrivePhotosClient.ts`; D019, D028, D079.
