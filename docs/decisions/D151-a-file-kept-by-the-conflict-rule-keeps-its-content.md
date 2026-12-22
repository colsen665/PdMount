# D151 — A file kept by the conflict rule keeps its content: its row names the drive revision until its staging holds all of it on disk, and one that never uploads is fetched in the background
- **Status:** accepted (user, 2026-12-22)
- **Decided by:** claude (the sidecar's record, the file staged once its staging is complete, and any depth for
  local-only folders chosen by the user, 2026-12-17)
- **Date:** 2026-12-16; consolidated 2026-12-22
- **Context:** a file whose pending change is to its attributes or place, not its content, is kept for re-creation
  when the drive deletes it (`keep_pending`). It has no staging: its content is the old revision, which only the
  drive's trash holds. The store kept no link for it, so a restart loaded it as an empty new file and uploaded or
  exported it empty. Reviews reproduced related losses: a kept file that became local-only was never uploaded and
  never staged, so emptying the trash lost it; a staging whose data had not reached the disk was read as zeros after a
  power loss; a complete staging left by a parked upload was dropped at a restart; edits below a folder moved out of a
  local-only folder were not queued again.
- **Decision:**
  - **The row names the revision** (store schema 8) of a file without a remote state whose content is a drive
    revision. A restart restores it with its size. When the drive no longer has it, the upload parks with "content
    only in the emptied trash", reads fail, and the file is never empty.
  - **A staging becomes the content only once it holds all of the revision on disk (user).** Until then it is not
    marked, and every row keeps the revision. Once all is materialized and synced, the sidecar records it complete,
    durably; then the file is marked staged and its row stored, by the upload, the export and the fetch below alike. A
    write or a truncate marks it at once and stores the row before the reply.
  - **The start keeps** a staging whose row still names the revision only with that record, for the same revision and
    content generation, at the staging's own size: what came after the record is the user's later change. It stores
    the row before it serves anything, and drops any other such staging.
  - **A kept file that never uploads is fetched into its staging in the background:** one that is local-only or inside
    a local-only folder. A rename does not wait for it, a stop before its end resumes it at the next start, and a
    failure is tried again. Its requests are paced as a pin's (D152).
  - **Inside a local-only folder means at any depth (user),** also below an uploaded folder moved there: nothing there
    is planned (D121). A rename that ends this for a subtree queues its pending work again; one that begins it hands
    the kept files to the fetch.
  - A gone share's export does not wait for the fetch: it reads the content as an upload would, or lists the error.
- **Alternatives:**
  - Downloading when the file is kept: this happens inside a tree change, so a stop in between still loses the
    content; it downloads whole files for a change of attributes, and fails offline.
  - A sparse staging that names its base, without a schema change: created after the tree change, so a window remains.
  - Keeping a file from becoming local-only until it is staged, or downloading in the rename: the rename would wait
    for a download, or the file stay uploadable under an ignored name; no lock is held across a download.
  - Keeping every staging of a kept file at the start: brings back data that never reached the disk, read as zeros.
  - Comparing sizes at the start: dropped the only copy after an unanswered write or truncate (user: not chosen).
  - Leaving a complete staging unread until a restart: reads fail once the trash is emptied, though it is here.
- **Consequences:**
  - Until a fetch or an upload has staged all of it, emptying the trash loses the content. An upload that parks
    partway leaves nothing a restart keeps.
  - A kept file staged costs a data sync, a synced sidecar, a directory sync and a row write. A local-only one takes
    its whole size on the local disk.
  - Once staged it is as any staged file: counted against the quota, and adopted as the remote file's revision when
    renamed over one (inference, not tested). Before, such a rename uploads it as a new file.
  - An uploaded file below a local-only folder keeps its remote place and name, shows `pending` once edited, and does
    not upload while there.
  - A daemon from before schema 8 refuses the store.
- **Known gaps:**
  - A row with no remote, no revision, no staging and a size above 0 (kept before schema 8, or its staging lost in a
    system crash) loads and uploads empty; its content cannot be restored (user: recorded, a task later).
  - A name held on the drive by a node inside a local-only folder is never freed, so a new file that wants it is
    blocked (user, 2026-12-17; D116).
  - A `.pdignore` change reclassifies no existing file, so it starts no fetch (user: keep).
  - A rename over a remote file while the source's first upload runs lands as a conflict copy; nothing is lost (older
    than this entry; user: recorded).
- **Refs:** D040, D116, D121 (amended: any depth), D124, D128, D150, D152; `crates/pdmount-core/src/engine/staging.rs`
  (`record_complete_staging`), `engine/ignore.rs` (`keep_local_content`), `engine/open.rs` (`load`), `store/0008.sql`.
- **Specified in:** docs/design/10-multi-device-conflicts.md §10.5 ("A kept file whose content is the drive's"),
  docs/design/07-write-path.md §7.1 (`complete`), §7.7, docs/design/13-storage.md §13.2,
  docs/design/14-cli-socket-operations.md §14.5.3.
