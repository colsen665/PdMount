# D040 — Conflict engine rules: layers, lazy name clashes, minimal-chain resurrection, listing-time rename/rename
- **Status:** accepted
  Accepted by user 2026-10-26.
- **Decided by:** claude
- **Date:** 2026-10-22
- **Context:** M3 replaces the M2 stopgaps (a remote delete resurrected the whole subtree, rename conflicts retried until
  local intent won, a remote node on a locally used name was hidden for good) with the policy of docs/design/10-multi-device-conflicts.md §10.5. The
  plan (docs/plans/m3.md) fixes the rules; M3.8 implements the listing side, M3.9–M3.11 the upload and namespace side
  (this entry is extended by them).
- **Decision (listing side, M3.8):**
  - **Detection compares revisions and placements, never event kinds.** The listing is the one place remote changes
    meet local state (`Tree::apply_listing_at`), so events, refreshes and plain listings behave alike.
  - **Layer 1:** a listing that shows another revision for a file with unuploaded content sets `remote_newer`
    (persisted) and sends a notice with id 0 (not registered yet; the upload registers the conflict).
  - **Remote delete, local change:** the listing only reports the node as `vanished`. The engine asks the server
    (`get_nodes` for the node and its remote parents up to the root: a child of a trashed folder is not reported trashed
    itself) and resurrects the *minimal chain* (pending items plus the folders that lead to them) below the highest removed
    ancestor that holds the node locally. A node that only moved follows at the listing of its new folder. A clean local
    rename loses against the remote delete (`RemoteDeleteLocalRename`).
  - **Local delete, remote edit:** a tombstone whose remote file shows another revision is unbound; the link returns as a
    new inode (`LocalDeleteRemoteEdit`, state open). The tombstone is not trashed.
  - **Rename/rename:** the first committer wins. A node with a pending local rename whose remote placement changed too
    follows the remote (`RenameRename`); the executor never gets to retry the local name.
  - **Name clashes are lazy.** A remote node whose name a local node holds is not shown, and the local node is reported as
    a clash, so identical content never yields (D016). The exception is a `.pdignore`d (`local_only`) occupant, which
    gives way at once (`NameTaken`). A remote rename onto a used name detaches a clean node (it returns when the name is
    free) and turns a node with local changes into a new local node.
  - Conflict kinds and their initial states are those of `conflicts.rs` (`ConflictKind::initial_state`).
- **Decision (upload side, M3.9):**
  - **The pre-check runs before the snapshot** (one `get_nodes`, no materialization in the common case). The base is the
    staging's `base_rev`, else the node's remote revision, because a listing may have advanced the node's remote state
    while the staging still builds on the old revision.
  - **A metadata-only race is not a conflict:** a node whose only pending changes are mode or mtime adopts another
    client's new content (`readopt_remote_content`) and uploads its metadata revision on top. This is what makes official-app
    edits (M7) safe: they carry no mode and often no SHA-1.
  - **Identical content never conflicts** (D016), also when the remote revision claims no SHA-1: files of at most 16 MiB
    (`IDENTICAL_PROBE_MAX`) with the same size are compared by reading the remote revision. Above that limit without a
    claimed SHA-1 a conflict copy is made.
  - **Edit/edit** (`split_edit_conflict`): the dirty inode keeps its inode number, open descriptors and content under the
    conflict name and uploads as a new file; the server's version becomes a new inode at the original name. The staging's
    `base_rev` is cleared.
  - **A known conflict is settled promptly:** `remote_newer` bypasses the upload debounce (not an open writer).
  - **Layer 3:** `RevisionConflict` with the node still at the base revision is another client's open draft (retry); any
    other fresh revision takes the same decision as the pre-check. `NotFound` means the file is gone.
  - **Commit guard:** an upload whose node is unbound meanwhile is not recorded and plans again (`UploadError::Replan`),
    so the content survives as a new file.
  - **Emptied trash:** content that exists only in a trashed revision that is gone parks with "content only in the emptied
    trash" instead of retrying.
- **Decision (create/create, M3.10):**
  - **One resolver for files and folders** (`name_clash` in `journal.rs`), called when `upload_new` or `create_folder`
    answers `AlreadyExists`. It replaces the crash-adoption check (same SHA-1 only), which is the "identical file" row
    now and therefore also covers a holder that claims no SHA-1.
  - **Identical files bind, they do not yield** (D016): the node takes the remote file's link and the staging builds on its
    revision; the next plan finds nothing to upload except a differing mode or mtime. Folders always merge.
  - **Everything else yields at the executor:** the local node takes its conflict name before the remote node is shown, so
    the first committer keeps the name (§10.5). The parent is listed in the same step; a failing listing is retried, the
    conflict is recorded either way.
  - **A parent that vanished** during the create (`NotFound`) goes through `resolve_vanished`, like a vanished file.
- **Decision (namespace executor, M3.11):**
  - **Every rename or move looks at the node first** (`get_nodes`, fresh) and carries the hash just read as its
    precondition; a stale hash plan (`expected` of the plan) is only a fallback when the backend reports no hash. Local
    intent no longer wins: a node the remote moved or renamed meanwhile follows the remote placement (`RenameRename`);
    when it cannot follow, the local placement is kept and pushed. Only the placement and hash of the remote state are
    refreshed, never its content fields, so a newer revision is still found by the upload pre-check (same reason as
    `with_content_of`, M3.9).
  - **`InvalidMove`** keeps the server's placement (`MoveCycle`) and parks when the inode cannot follow. **`AlreadyExists`**
    on a rename makes our node yield (`NameTaken`), the same helper as create/create (`yield_to_remote`).
  - **Trash looks first, per batch** (one `get_nodes`): a file with another active revision, or marked `remote_newer`,
    is kept (`LocalDeleteRemoteEdit`); a folder is listed uncached and kept when it holds a child unknown to the tree or
    a child file that changed (`LocalDeleteRemoteChildren`, detail = the count); a child that is attached elsewhere
    (moved out locally, not yet remotely) makes the folder wait with a transient error. Child folders that are
    tombstones count as unchanged (their own entries look at them): a remote child added below a deleted grandchild folder
    can still go to the trash with it, recoverably.
  - **Kept nodes come back through a listing** the executor awaits (not spawned) so the conflict record can name the new
    inode (`other_ino`).
- **Alternatives:** Resurrect whole subtrees (M2): uploads clean files again and may recreate folders the user deleted
  elsewhere. Resolve at upload time only: leaves the tree showing a state the server no longer has until the upload.
- **Consequences:** A listing may now start a `get_nodes` round (`resolve_vanished`) after applying. Nodes flagged
  `vanished` keep their old remote state until it is resolved, so a failed resolution is retried by the next listing.
- **Refs:** docs/design/09-sync-engine.md §9.3, docs/design/10-multi-device-conflicts.md §10.5; docs/plans/m3.md M3.8; `vfs.rs` `apply_listing_at`, `engine.rs` `resolve_vanished`.
