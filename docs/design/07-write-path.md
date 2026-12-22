# 7. Write path

## 7.1 Staging

- One sparse file per inode: `~/.local/share/pdmount/<profile>/staging/<ino>`, directory mode 0700. Its length is always
  the file's size.
- A remote file above `MAX_STAGED_SIZE` (2^20 blocks of 4 MiB, 4 TiB) is never staged: a write or truncation of it fails
  with EFBIG, and nothing is created. Its size is only the uploader's claim (06-read-path.md §6.1), which must not size a sparse file or
  the materialization. Before a snapshot, the missing base blocks are materialized in batches of 64, so no list of all
  of them is ever built.
- A sidecar `staging/<ino>.state` beside it (JSON, replaced atomically) holds:

  | Field | Meaning |
  |---|---|
  | `base_rev` | Remote revision the edits derive from (the upload precondition); NULL for new files |
  | `base` | The revision whose content is still partly used, and how many of its bytes (truncation cuts it) |
  | `materialized` | The 4 MiB blocks of the base already copied into staging |
  | `complete` | Only for a file kept with the drive's content (10-multi-device-conflicts.md §10.5, D151): the revision the staging holds all of, and the file's `content_gen` then; absent otherwise and in sidecars written before it (read as not complete) |

  The sidecar is replaced before a write that depends on it is acknowledged, so data and bookkeeping agree after a
  crash of the daemon. The data goes first (a write, a truncate's cut), then the sidecar: a crash between the two leaves
  a block on its base instead of zeros, and a reopen whose file is shorter than the base finishes the cut. A base block
  read short is never marked materialized. Both reach the disk with `fsync` (05-low-latency.md §5.6), the sidecar first when it changed
  since its last flush, so durable data never comes with a lost sidecar that held its base. The `staging` table of
  13-storage.md §13.2 is not used.
- `complete` is written only once the data file is synced: the sidecar saying so goes to a temporary file that is
  synced, renamed over the sidecar, and the directory is synced (the staging file's entry with it); a failed step
  leaves it unrecorded, and the next attempt writes it again. Once it is written the file is marked staged and its row
  stored so (D151, review round 4). It is never cleared: a later write only adds to that revision's content, and the
  file's row says staged from then on, or carries a later `content_gen`. The start keeps the staging of a row that
  still names the revision (a stop before that row was committed) only with it, at the staging's own size (what came
  after the record is the user's later change, answered or not), and stores the row as staged before it serves
  anything (D151, review rounds 3 and 4).
- **A file without a base has no sidecar** (D067): a new file gets none until it has a `base_rev` (after its upload).
  A file with a base gets its sidecar before its data file, so a data file without a sidecar never had a base; staging
  without a base removes a sidecar left from earlier staging of the inode. Once written, a sidecar stays until the
  staging is removed, even when it is back to the default. Startup lists the data files; a missing sidecar reads as no
  base, and a sidecar without a data file (a crash in `create` or removal, which deletes the data file first) is
  removed.
- The generations live in the inode row (13-storage.md §13.2):

  | Field | Meaning |
  |---|---|
  | `content_gen`, `meta_gen` | Generation counters (u64) |
  | `uploaded_content_gen`, `uploaded_meta_gen` | Generations last confirmed uploaded |

- Staging files are opened on demand (D063): a descriptor LRU per profile keeps at most 1024 of them open, or a quarter of
  the soft open-file limit when that is lower and at least 16 (the daemon first raises the soft limit to the hard one, at most 65 536, 14-cli-socket-operations.md §14). Each staging
  operation takes the inode's descriptor from it, opening the file on a miss; an evicted descriptor is closed when the
  last operation using it ends, never under the LRU's lock (a close can make btrfs flush the file). `fsync` works on
  whichever descriptor is current, since it flushes the inode. Removing a staging file closes its descriptor first. So
  the number of pending files is not bounded by the open-file limit. A backend's local EMFILE/ENFILE is a transient
  error (retried), not a permanent one that parks the entry.
- A staging file is deleted (clean after upload, unlinked and closed, trashed, removed remotely) only after the store rows
  that stop naming it are committed durably, and not if a write has started a new staging of the inode by then. Otherwise
  a daemon crash in between leaves a stored row whose content is gone, and the file comes back empty. Removals are
  collected for 1 s and share one store fsync, because each fsync stalls the commits that replies wait for (04-concurrency.md §4.3).
- Staging is plaintext (it is the working copy). The recommended mitigation is full-disk encryption (17-risks.md §17).

## 7.2 Open, write, truncate

- `open(O_TRUNC)`: with `FUSE_ATOMIC_O_TRUNC`, staging starts empty, nothing is materialized from the base, and the size is 0.
- `write` covering whole blocks, or beyond the base size, goes straight to staging.
- `write` partially covering an unmaterialized base block first materializes that block (slow path: cache or network).
  This is what makes `rsync --inplace` and in-place edits of large files correct.
- `setattr(size)` materializes the block containing the cut point and drops the blocks after it.
- Each change bumps `content_gen` and replies immediately.

## 7.3 Upload trigger and debounce

- An upload job becomes eligible when there is no writable handle and no shared writable mmap on the inode, and the inode has been
  quiet for `upload.debounce` (2 s).
- Inodes that stay dirty and open continuously are flushed at least every `upload.max_dirty_age` (10 min), from a snapshot.
- `fsync` in `remote` mode and `pdmount sync` make the job eligible immediately.
- **The debounce matters for correctness.** git lock files (`*.lock`), git temp objects, and rsync temps (`.name.XXXXXX`) are
  renamed or unlinked within milliseconds and never reach the server under their temporary names (verified in scenario R7).

## 7.4 Upload job

The job executes against the current local state, not a payload stored at enqueue time.

1. Materialize the remaining unmaterialized blocks from `base_rev`.
2. Snapshot with `ioctl(FICLONE)` into `staging/<ino>.snap`. Fallback: copy, then re-check `content_gen`. Record `snap_gen`.
3. Compute SHA-1 (`set_expected_sha1`, `sdk/node/file/upload.rs:117`) and the exact size. The SDK requires the size up front and
   rejects a mismatch at commit with `ContentSizeMismatchIntegrityException` (`sdk/node/revision.rs:740`).
4. If the SHA-1 equals the remote active revision's SHA-1, adopt the remote revision and skip the upload (10-multi-device-conflicts.md §10.3).
5. Conflict pre-check (10-multi-device-conflicts.md §10.4, layer 2), for an existing node and **before** steps 1–3, so that the common case costs one
   `get_nodes([link])` and no materialization: `base_rev` is the staging's `base_rev`, else the node's remote revision.
   - The remote file is gone or trashed → `resolve_vanished` (10-multi-device-conflicts.md §10.5), then plan again.
   - `active_rev == base_rev` → go on (the node's name hash is refreshed for renames).
   - Otherwise the remote file has a revision the upload is not based on. If the node has only metadata changes, the other
     client's content is adopted (`readopt_remote_content`) and the metadata revision is planned again on top of it: not a
     conflict (M7). If the sizes differ, edit/edit (10-multi-device-conflicts.md §10.5). Otherwise steps 1–3 run and the content decides (10-multi-device-conflicts.md §10.3):
     identical content only moves the base (`adopt_base`), different content is edit/edit.
   Every such outcome ends the job with "plan again" (`UploadError::Replan`), not with an error.
6. Upload:
   - Existing node: `upload_revision(link, base_rev, snap, meta)` (`get_file_revision_uploader`, `sdk/client.rs:824`).
     A `RevisionConflict` (layer 3, 10-multi-device-conflicts.md §10.4) fetches the node again: still at `base_rev` means another client's draft is open
     (retry later); otherwise the decision of step 5 is made with the snapshot at hand. `NotFound` → `resolve_vanished`.
   - New node: `upload_new(parent_link, name, snap, meta)` (`get_file_uploader`, `sdk/client.rs:793`).
   - In both cases, `meta` = `{mtime, additional_metadata: [("pdmount.mode", "0644")]}` (F10).
   - The SDK decrypts each encrypted block with the verification session key and compares it with the plaintext before
     the block goes up, and encrypts a failing block once more (P20). A block that fails twice ends the upload with
     `Integrity`, which the journal retries with backoff and parks after five attempts (appendix-a-error-mapping.md).
   - The SDK can upload a file or revision under 128 KiB in one request instead of draft, blocks and commit (P21), when
     the client's feature flag provider turns `DriveSmallFileUpload` on. PdMount leaves the provider at its default, so
     the flag is off: the official SDKs take the flag from the application, and its server source and the endpoints'
     conflict codes are still to be checked on the real account. On a clean conflict the SDK falls back to the draft
     path, so the errors above stay the same.
7. In one store transaction:
   - Set `base_rev = remote_rev = new_rev`.
   - Insert the new revision into `own_revisions`.
   - Set `uploaded_*_gen = snap_*gen`.
   - **Mark clean only if `content_gen == snap_gen` and `meta_gen == snap_meta_gen`.** Otherwise the inode stays dirty and the job is
     re-queued on the new base.
   - Clear `remote_newer`.
   - **Commit guard:** if the node is no longer bound to the uploaded link (a resurrection unbound it while the revision
     went up), nothing is recorded, the snapshot goes and the job plans again; the node's content is uploaded as a new file.
8. Seed the block cache from the snapshot (06-read-path.md §6.4) and delete the snapshot. A clean inode's staging leaves the map of
   staged inodes in step 7, under its staging lock (04-concurrency.md §4.3); its files go after the durable commit of step 7 (§7.1).

## 7.5 Echo suppression

- The executor records every remote change it makes in the tree's remote state: the revision an upload returns (P6, also
  kept in `own_revisions`), the new parent and name of a rename, the trash. An event whose node, fetched with `get_nodes`,
  equals that state (parent, name, active revision) is an echo and changes nothing (09-sync-engine.md §9.3); no listing is made.
- An event for an inode whose upload is in flight may arrive before the client knows the new revision. It then lists the
  directory again, and the listing leaves the inode alone: remote state recorded after the listing was fetched wins
  (`remote_stamp`), and pending content is never replaced (08-namespace-operations.md §8.2).

## 7.6 Atomic-save rename (temp → existing target)

This is the central pattern used by rsync, git, and editors.

| Source state | Remote action | Remote result |
|---|---|---|
| Source not uploaded (temps always qualify, because of the debounce) | Upload the source content as a **new revision of the target node**. Drop the source's pending create | Atomic: the target's link id, history, and shares are preserved |
| Source already remote | Trash the target, then rename/move the source (`OriginalHash` precondition) | Short window with no file at the name. Logged; documented in 17-risks.md §17 |

Locally, the rename is always atomic: one in-RAM swap plus one store transaction.

## 7.7 `.pdignore`: local-only files

- File: `<mountroot>/.pdignore` (synced like any file) plus `~/.config/pdmount/<profile>.pdignore` (local). Gitignore syntax:
  a `/` at the start or in the middle anchors a pattern at the mount root, `*` and `?` match within one name, `**`
  crosses directories. Matcher adapted from `pdcli/pdignore.rs`. **The default list is empty.**
- "Ignored" means **local-only**: content lives in the staging file of the inode (§7.1) with the `local_only` flag set,
  survives remounts, and is never uploaded. Entries created inside a local-only folder are local-only too.
- An ignore rule only prevents creating new remote nodes. A remote file renamed to an ignored name keeps syncing.
  Rules are applied when an entry is created or renamed; a `.pdignore` change reclassifies no existing entry.
- An uploaded file moved into a local-only folder is not local-only (it has a remote), but nothing inside a local-only
  folder, at any depth, is ever planned (D121; D151 second amendment: also what an uploaded folder moved there holds):
  it stays at its old remote place, and its later edits are staged and never uploaded. Its name stays taken on the
  drive too, so a new file that wants that name there is blocked for as long (D116, a known gap).
  `user.pdmount.state` shows `clean` until it is edited and `pending` after, for as long; it is not in the queue, so
  `pdmount status` does not count it. When a share goes, its staged content is exported as `not-uploaded` (below).
  A rename that takes a node out of every local-only folder (it moves out, or the folder it was in stops being
  local-only) queues every node below it with work for the journal, in one walk that skips what is still inside a
  local-only folder: their edits and placements upload as for any change (D151, review round 2). So does a rename that
  makes a folder below the renamed node stop being local-only (an anchored rule such as `p/build/` no longer matches
  once `p` is renamed), from that folder (review round 3).
- **Content still on the drive (D151 amended):** a file with no remote node that never uploads (local-only, or inside a
  local-only folder at any depth) whose content is still a drive revision, wholly or in base blocks not materialized, is
  one the conflict rule kept (10-multi-device-conflicts.md §10.5): only the drive's trash holds that revision. A
  background task (`Engine::keep_local_content`) fetches it into a staging not yet marked as the file's content, syncs
  it and records it complete in its sidecar (§7.1), and only then marks the file staged and stores its row: until then
  every row keeps the revision, so a power loss never leaves a row saying staged without its staging, and the start
  drops a staging whose row still names the revision unless it is recorded complete (10-multi-device-conflicts.md
  §10.5), which also keeps a fetched staging whose row was not committed yet. It is handed the files a rename
  reclassifies, every file below a node renamed into a local-only folder from outside every local-only folder (a rename
  within them walks nothing), every file below a folder a rename makes local-only (review round 3), the rows of each
  applied tree change, and at every start all such files. A rename walks each subtree once, from the topmost of the
  folders it reclassified (review round 4).
  One file at a time: every metadata request in background turns, one page of the block listing per turn, and the
  blocks at prefetch priority without one, each block located again in a turn first when its storage URL is too old
  (D027, D155; 05-low-latency.md §5.3, as pins). The blocks go into the block cache first, and each staging block is
  then materialized from there, into that staging only: one that replaced it meanwhile is fetched by the next fetch.
  Until it ends the
  file reads the revision; a failed fetch is tried again after the journal's backoff once the drive is reachable; a
  revision refused with `NotFound` (trash emptied) is lost: a warning, the file keeps its size and its reads fail, never
  empty. A file too large to stage (§7.1) is not fetched: a warning, once per start, and it goes on reading the
  revision. The rename never waits for the fetch.
- A local-only file renamed to a non-ignored name becomes a normal pending upload. If it is renamed over an existing remote target, it becomes a
  revision of the target (§7.6). A file the conflict rule kept whose content is not in its staging yet uploads as a new
  file instead (D151). pdcli instead trashed the original (`docs/pdcli-evaluation.md` §2 #4).
- Matchers are compiled once per `.pdignore` content generation.
- **Whose rules (D124):** in My Files, and in a further tree on the user's own volume, the rules are the profile's file
  followed by the tree root's `/.pdignore`. In a tree on another user's volume (every share, 14-cli-socket-operations.md §14.5) only the profile's
  file applies: the share's `/.pdignore` is an ordinary file that syncs like any other, so its writers (the owner, any
  editor) decide nothing about what of the user's stays local-only, and a `!` line there cannot undo the user's rules
  (`EngineOptions::remote_ignore`).
- **When a share goes (D114):** its local-only files, and the staged edits of uploaded files in its local-only folders,
  are exported to `orphaned/` with its queued changes (14-cli-socket-operations.md §14.5, "Revocation with changes queued"), as `local-only` and
  `not-uploaded`; their content is only in the staging, so nothing deletes it first. A kept file whose content was not
  fetched yet is exported the same way, its content read from the drive's revision (D151).

## 7.8 Quota and errors

- Local disk full: `write` returns ENOSPC directly.
- Pre-check in `write`: if pending upload bytes plus quota used (from `storage_info`, cached 60 s) exceed the maximum, return ENOSPC.
- Remote quota failure during upload (200001, 200002, 200100) parks the job and sets `deferred_error = ENOSPC` on the inode. The next
  `flush`, `fsync`, or `close` on that inode returns it, then clears it. 200003 (file size limit) gives EFBIG.
  The drafts carry the upload's size (`IntendedUploadSize`, P23: a new file's rounded down to 100 000 bytes), so the
  server can refuse at the draft, before any block goes up; the refusal is handled the same way.
- Parked jobs show in `pdmount status` (count), with paths and reasons in `pdmount queue list` and the `unmount` output;
  `pdmount queue retry` retries them (08-namespace-operations.md §8.2). Parked state is kept in RAM: a new local change of the inode, or the next mount,
  retries it. A job parked with `queue park` waits for `queue retry` or the next mount alone (D061). A job parked because
  a node's signatures refused its write is also retried by an accept of that node (06-read-path.md §6.3, D146 amended).
