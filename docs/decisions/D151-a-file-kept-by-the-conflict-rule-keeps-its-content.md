# D151 — A file kept by the conflict rule keeps its content across a restart: its store row keeps the drive revision it reads from
- **Status:** accepted (user, 2026-12-22); amended by D155 (the fetch's metadata requests in turns, one block page per turn)
- **Decided by:** claude
- **Date:** 2026-12-16
- **Context:** found by the second review of D150 with an engine probe. A remote delete of a file, or of a folder above
  it, while the file had a pending change keeps the file for re-creation (`keep_pending`,
  docs/design/10-multi-device-conflicts.md §10.5). When that change was to its attributes or its place only, the file is
  not staged: its content stays `Content::Remote` of the old revision, and the remote state is cleared. Store rows kept
  no link for a file without a remote state, so a restart loaded it as `Content::Staged`, found no staging file, and
  `engine/open.rs` made it a new empty file (size 0). In My Files its upload then created an empty file at the path
  (inference: the old revision is still in the drive's trash); in a share the orphan export listed `upload` with an
  empty file, where before the restart it listed `metadata` (D150). Reproduced: `d/f.txt` (16 bytes) chmod'ed, `d`
  trashed by another member, an event pass, a restart: size 0, staged, exported as an empty upload.
  Amended the same day, after the next review reproduced a related loss: such a kept file that then becomes local-only
  (renamed to an ignored name, or moved into a local-only folder) is never uploaded and was never staged, so its content
  stayed only in the drive's trash and was lost when the trash was emptied, before and after a restart (07-write-path.md
  §7.7 says a local-only file's content lives in its staging). The same held for an uploaded file moved into a
  local-only folder (D121) and kept there by the conflict rule.
  Amended again the same day after the review of that amendment: a file kept in an uploaded folder that had been moved
  into a local-only folder was still lost (reproduced: `docs` moved into the ignored `build`, `docs/a.txt` chmod'ed,
  `docs` trashed by another device: `a.txt` was planned, waited for ever for `docs`'s remote node, was never fetched,
  and read `NotFound` after a restart and an emptied trash), because both the planner and the fetch looked only at the
  file's own folder; the fetch marked the staging as the file's content before it was on disk; and a gone share's
  export left out a kept local-only file not fetched yet.
  Review round 2 (2026-12-17), each reproduced with an engine probe: with the planner looking at every depth, an edit or
  a kept file below an uploaded folder inside a local-only folder lost its journal entry there (`Plan::Done`), and when
  the folder was renamed back out nothing queued it again until a restart (the edit stayed `pending` and was never
  uploaded; the kept file was never created). And the start kept every staging of a kept file, since its generations
  always differ: a staging that never became its content (a power loss after the fetch wrote a sidecar saying complete
  but before its data reached the disk) was loaded as staged and read as zeros, and the fetch then marked those zeros as
  the content; the "next start drops that staging" below did not hold.
  Review round 3 (2026-12-17), reproduced with engine probes: an upload of a kept file filled its staging with the whole
  revision but left it unmarked, so when the upload parked or failed, any restart (a clean one too) dropped that
  staging: after the trash was emptied (an upload parked with "quota exceeded", the user empties the trash, a reboot)
  the content was gone. And an ancestor's rename that ends a local-only folder below it (the anchored rule `p/build/`
  after `p` became `q`) queued nothing below it: an uploaded folder moved there stayed at its old place on the drive
  and an edit below it stayed `pending` with nothing queued. The export listed a file whose upload had staged it as
  `upload` before a restart and `metadata` after.
  Review round 4 (2026-12-17), reproduced with engine probes: after a start kept a staging recorded complete, the file
  was staged in memory only and its stored row still named the revision, so an append to it was not its first change
  and stored no row; the next start found the staging larger than the row's size and dropped it, with the append and
  the revision's content (trash emptied). The same size check dropped the only copy after a write or a truncate that
  changed the size and was not answered before a crash, without a restart. And a failed `Staged::mark_complete` left
  the record set in memory, so it was never tried again while the export trusted it and a restart dropped the staging.
- **Decision:**
  - Store schema 8: `inodes.content_link` and `content_rev`, written only for a file with no remote state whose content
    is a drive revision (`Tree::row`), and read back as `Content::Remote` of that revision (`Tree::from_rows`). The
    restart restores the state from before it: size, reads from the revision, an upload that materializes it into a
    staging file first (unchanged), the export's `metadata` entry (D150's classification unchanged).
  - When the revision cannot be read any more (trash emptied, share gone, `NotFound` from the drive), the upload parks
    with "content only in the emptied trash", as before the restart; nothing is uploaded and the file keeps its size.
    The export lists the file as `metadata` without content, the same before and after a restart; a file whose upload
    had already staged it (base recorded in the staging sidecar) is listed with the error instead.
  - **Amendment: a kept file made local-only is staged first.** A file with no remote node that never uploads
    (local-only, or inside a local-only folder at any depth, second amendment) and whose content is still a drive revision, wholly (`Content::Remote`) or
    in part (a staging whose base blocks are not all materialized), has that revision fetched into its staging by a
    background task (`Engine::keep_local_content`), then the staging synced to disk and the row stored as staged. The
    file becomes local-only at once (the rules decide at the rename, as before); the fetch follows. The task is handed
    the files a rename reclassifies, the rows of every applied tree change (the conflict rule keeping a file in a
    local-only folder), and at each start every such file, so a stop before the fetch ends resumes it.
  - Until the fetch ends the file reads the revision, as before; it never reads as an empty file. A failed fetch
    (offline, a transient error, local disk full) is tried again after the journal's backoff, once the drive is
    reachable. A revision the drive refuses with `NotFound` (trash emptied, share gone) cannot be fetched: a warning is
    logged, the file keeps its size and its reads fail, and the next start tries once more.
  - The task works one file at a time: the block list in a background turn of the gate (D027), the blocks at prefetch
    priority within the session's download permits (D033), as pins do. [Since D155: every metadata request in turns,
    one page of the block listing per turn, as pins; each block of the revision is downloaded into the cache located
    right before its download, then the staging block is materialized from the cache.] A rename of a folder holding many such files
    queues them all; each is fetched in turn. A `.pdignore` change alone reclassifies no existing file (07-write-path.md
    §7.7), so it starts nothing.
  - Renamed back to a name the rules do not match, the file is a pending upload and uploads its staging; a rename back
    before the fetch ends leaves the rest to the upload's own materialization.
  - The upload's materialization parks with "content only in the emptied trash" for the drive's `NotFound`;
    `materialize` returns no other `NotFound` (a staging gone meanwhile ends it with `Ok`).
  - **Second amendment: inside a local-only folder is at any depth.** The planner (`in_local_only_folder`, D121) and
    the fetch (`never_uploaded_file`) walk all of a node's ancestors, as the export's `local_only_here` does: nothing
    below an uploaded folder moved into a local-only folder is planned either, and a file kept there with no remote node
    is fetched. A rename into a local-only folder hands the fetch every file below the moved node; the start walks the
    tree once, carrying the flag down.
  - **The staging is marked only once on disk.** The fetch makes the staging without marking it as the file's content
    (`Engine::stage_unmarked`): reads keep reading the revision, and every row written meanwhile, by whatever change,
    keeps it (`content_link`). Once all of it is materialized, the staging file, its sidecar and the staging directory
    are synced; only then is the file marked staged and its row stored. A write meanwhile marks it itself, as for any
    staging. A revision found gone leaves the staging unmarked: the file keeps reading (and failing on) the revision,
    and the next start drops that staging, as for a clean one (review round 2).
  - **Review round 2: a kept file's staging is its content only once its row says so.** The start drops the staging of
    a file whose row still names a revision with no remote node (`engine/open.rs` `load`): it reads the revision and
    is staged again. So nothing marks such a staging before its row is stored: `stage_as` never marks a kept file; the
    upload and the export only read the staging they make (an upload's commit gives the file its new revision); a
    write or a truncate marks it and stores the row in the same call, so the reply waits for that commit (05-low-latency.md
    §5.6); the local-only fetch marks it once it is on disk, as above (review round 4: the upload and the export
    too, once all of it is on disk and recorded complete). The first `Staged::sync` (an `fsync`) of a
    staging made from a revision for a file with no remote node also syncs the staging directory, once, so its files
    are found after a power loss. Review round 3: the start also keeps such a staging recorded complete (below); the
    directory is synced by whichever comes first, an `fsync` or that record.
  - **Review round 2: a node renamed out of every local-only folder queues what is below it.** When the renamed node
    held content inside a local-only folder before (it was in one, or was a local-only folder) every node below it with
    work for the journal (`Tree::has_pending_work`) that is no longer inside one is touched, in one walk that does not
    enter what still is (`ignore::pending_outside_local_only`). A rename into a local-only folder hands the fetch the
    moved subtree only when the node was outside every local-only folder before; a rename within them walks nothing.
  - **The export does not wait for the fetch.** `Engine::unqueued_staged`, and so `changes_to_keep`, also holds every
    file that never uploads and is not in the journal, staged or not. A gone share's export lists one not fetched yet
    (`local-only`, or `not-uploaded` inside a local-only folder) and writes its content read as an upload reads it
    (staging it from the revision), or lists it with the error when the revision is gone.
  - **Review round 3: a staging made from the revision records that it is complete (the user, 2026-12-17).** The
    sidecar gets an optional `complete`: the revision the staging holds all of and the file's content generation then
    (docs/design/07-write-path.md §7.1). It is written only after the data file is synced: to a temporary file that is
    synced, renamed over the sidecar, then the staging directory synced (`Staged::mark_complete`). Every path that
    materializes all of a kept file's staging records it (`Engine::record_complete_staging`): the upload's snapshot,
    so the export too, and the local-only fetch before it marks the file and stores its row. None of them marks the
    file staged for it (review round 4: all of them do, below). The start keeps the staging of a row that still
    names the revision when the sidecar records that revision at the row's content generation and the staging has the
    row's size (review round 4: whatever its size), and marks the file staged in memory (review round 4: and stores
    its row): from then on it reads the staging; it drops any other, as before. The record is never cleared: a write
    after it only adds to the revision's content, and it marks the file staged and stores the row in the same call (a
    later generation in a row no longer matches), so the start never keeps a staging older than its row. After a
    crash before that row's commit the start keeps the staging with the unanswered write or truncate in it, whatever
    the size it gave the file (true since review round 4; before, the size check dropped it). A sidecar written before has no
    record and reads as not complete: only unreleased builds (schema 8 is not in a release) wrote rows naming a
    revision, so no released daemon's staging is dropped by it; a staging a parked upload of such a build left is
    dropped once more, as that build did.
  - **Review round 3: the export.** A gone share's export lists a kept file whose content is still the drive's as
    `metadata` without content unless its staging is recorded complete, then as the upload with that content: the
    same before and after a restart, since the start keeps exactly those stagings.
  - **Review round 3: a rename re-plans and fetches below every folder whose flag it changes.** The walk of review
    round 2 (`pending_outside_local_only`) also starts at each folder the rename's reclassification made stop being
    local-only, not only at the renamed node (`ignore::moved_out_of_local_only`); and the fetch is handed every file
    below each folder it made local-only (a kept file below an uploaded folder there is not reclassified itself, when
    a `!` rule keeps it from matching). Whether the renamed node was inside a local-only folder is decided under the
    rename's own tree lock.
  - **Review round 4: a kept file is staged once its staging is complete (the user, 2026-12-17).** As soon as
    `Staged::mark_complete` has succeeded for a kept file, by the upload's snapshot (so the export's too) or by the
    local-only fetch, `Engine::record_complete_staging` marks the file `Content::Staged` and stores its row, which no
    longer names the revision (`Engine::mark_complete_staged`): under the staging lock, then the tree's, as a write
    marks one; nothing when a write marked it meanwhile or the staging changed. From then on the file reads its
    staging, before any restart too, and is uploaded as any staged file (an upload that parks leaves it staged); the
    export lists it as the upload with its content; a later remote delete that keeps it again finds a staged file,
    which keeps its staging. `record_complete_staging` says whether it recorded.
  - **Review round 4: the start keeps a recorded staging whatever its size.** A staging of a row that still names the
    revision (a stop after the record, before the row marking it staged was committed) is kept when its record
    matches the row's revision and content generation; the size comparison of round 3 is gone. Nothing it protected
    remains: the record is made only for a staging holding all of the revision, and everything written to it after
    the record is that revision plus the user's later changes, answered or not; the race in `record_complete_staging`
    (a write between reading the generation and recording it) can only record an older generation on a later state,
    which the row then no longer names. The start stores the row of a staging it keeps so as staged and commits it
    before it serves anything, so a write after the start is never the first change of a row that names the revision.
  - **Review round 4: a failed record is tried again.** `Staged::mark_complete` sets the record in memory only once
    the temporary sidecar, its rename and the directory sync have succeeded (it restores the old value on an error),
    so the next upload attempt or fetch writes it again; the export and the start see only a record on disk.
  - **Review round 4: a rename walks each subtree once.** The hand-over to the fetch (`ignore::moved_into_local_only`)
    and the re-planning walk (`ignore::moved_out_of_local_only`) start only from the topmost of the folders the rename
    reclassified (`ignore::topmost`: those with no ancestor among them), and the hand-over is deduplicated before
    `Engine::hold_local_content`.
- **Alternatives:**
  - Downloading the revision into a staging file when `keep_pending` keeps the file: rejected for a file that still
    uploads (a local-only one is fetched after the change, amendment). It runs inside a tree
    mutation (the event pass, a listing), so the download would follow it asynchronously and a stop in between would
    still lose the content; it downloads whole files (up to the staging limit) for a change of attributes; it fails
    offline or when the drive no longer serves the revision, which then needs its own error state; and the staged file
    would be exported as an `upload` of the drive's content, unlike the listing's order (D150).
  - Staging the file with the revision as its base without downloading (a sparse staging file whose sidecar keeps the
    base): no schema change, but the staging is created after the tree change under the staging-before-tree lock order
    (a window remains), and the export's classification would change as above.
  - Keeping a kept file from becoming local-only until it is staged (amendment): the rename would either wait for a
    download, which the hot path never does, or leave the file uploadable under an ignored name, against
    07-write-path.md §7.7. Not chosen.
  - Downloading inside the rename or the event pass (amendment): both run under the tree lock or on the hot path; the
    lock order puts a staging before the tree, and no lock is held across `.await`. Not chosen.
  - Marking rows from before the migration whose base is lost (a file with no remote, no staging and a size) so they
    are not uploaded empty: not done here; such rows cannot get their content back, and a persistent "content lost"
    state is a change of its own (open question).
  - Review round 3: marking the file staged (and storing its row) in the upload's snapshot once all of it is
    materialized. Not chosen then (the user): it changes the file's state from a path that only reads it, and the
    export's classification (D150) would follow the upload's progress instead of what a restart keeps. Chosen in
    review round 4 (the user), once the record had made what a restart keeps the same: a staging recorded complete.
  - Review round 4: keeping the size check and storing the row only at the start (the file staged in memory only
    until then). The upload's staging stays unread before a restart (its reads fail once the trash is emptied), and
    an unanswered size change after the record is still dropped with the only copy. Not chosen (the user).
  - Review round 3: reverting the start's rule of review round 2 (keeping every staging of a kept file): brings back
    a staging whose data never reached the disk, read as zeros and then uploaded or fetched as the content. Not chosen.
- **Consequences:**
  - Review round 2 (the user, 2026-12-17): D121's "nothing inside a local-only folder is ever planned" holds at any
    depth. A node moved below an uploaded folder inside a local-only folder keeps its old remote name, so a new file
    that wants that name there is blocked for good; recorded as a known gap, as the same case one level down already is
    (D116, "a node blocked for good on a remote occupant of its name inside a local-only folder").
  - Review round 2, amended by round 3: an upload of a kept file that parked after staging all of it, or an export,
    leaves a staging recorded complete, which a restart keeps; one that parked partway leaves a staging the restart
    drops, and the next upload downloads the revision again (lost if the trash was emptied meanwhile, as the content
    was never all local). A power loss after the fetch recorded the staging complete but before its row was committed
    keeps the staging.
  - Review round 3, amended by round 4: once its upload staged all of it, a kept file reads its staging, before a
    restart too (until round 4 it read the revision until a restart, and its reads failed once the trash was emptied
    though the staging held the content). Recording costs a data and a directory `fsync` and a synced sidecar per kept
    file staged (the fetch had the first two already; its second directory `fsync` is gone), and marking it one row
    write; a start that keeps a recorded staging whose row was not committed costs one durable commit.
  - Review round 4: a kept file whose staging is complete counts as content waiting for upload in the quota check
    (07-write-path.md §7.8), as any staged file, and a rename over a remote file adopts it as that file's revision
    (§7.6), as a staged file (inference from `content_pending` and `adopt_on_replace`, not tested).
  - Review round 2: a staging reopened after a daemon crash has its directory entries synced only by the fetch, not by
    `fsync` (inference: they were written before the crash and reach the disk with the file system's next commit).
  - Second amendment: an uploaded file inside an uploaded folder moved into a local-only folder no longer uploads its
    edits to the folder's old remote place; like a file moved into the local-only folder itself it stays at its remote
    place, shows `pending` and is exported as `not-uploaded` (07-write-path.md §7.7, which already said "nothing inside a
    local-only folder is ever planned"). A deleted folder whose child went there is kept (D116), where the child was moved
    remotely into that folder's old place before. A kept file there is no longer pending for ever. Once the folder is
    renamed back out, its edits upload and its kept files are created again (review round 2).
  - Before the fetch ends, a kept local-only file renamed back over a remote file is not adopted as that file's revision
    (07-write-path.md §7.6, §7.7), since its content is still the drive's revision (`adopt_on_replace` takes only a
    staged file); it uploads as a new file, as before the amendment (inference, not tested).
  - `Engine::unqueued_staged` and the export walk the whole tree; the start's hand-over too, once, under one read lock.
  - A file too large to stage logs its warning once per start.
  - A schema migration (no rewrite); a downgrade to a pdmount before schema 8 is refused, as for every migration.
  - A kept file stored before the migration has lost its revision already and still loads as an empty file.
  - Once a write or a truncate stages the file (review round 2: no longer the upload), the row's revision is cleared
    and the staging sidecar carries the base; that sidecar reaches the disk at the next `fsync` (07-write-path.md
    §7.1), so a crash of the system (not the daemon) before it can lose the base, as for any staged remote file.
  - Amendment: until the fetch ends, the content is still only in the trash; emptying the trash in that window (or
    while offline) loses it, as it does for a kept file waiting for its upload. A local-only kept file takes local disk
    space for its whole size once fetched. A gone share's export lists a fetched file with its content: `local-only`,
    or `not-uploaded` for one in a local-only folder, which listed as `metadata` before (inference from the export's
    classification, D150); one not fetched yet is listed so too (tested for `local-only`: before the second amendment
    it was left out, and not counted as a change to keep).
- **Refs:** docs/design/10-multi-device-conflicts.md §10.5 ("A kept file whose content is the drive's");
  docs/design/07-write-path.md §7.7 (amendment);
  docs/design/13-storage.md §13.2; D150 (the export's classification, unchanged); `crates/pdmount-core/src/vfs.rs`
  (`Tree::row`, `Tree::from_rows`, `keep_pending`), `crates/pdmount-core/src/engine/ignore.rs` (`keep_local_content`,
  amendment; `in_local_only_folder`, `never_uploaded_files`, `hold_moved_local_content`, second amendment;
  `holds_local_only_subtree`, `pending_outside_local_only`, review round 2), `crates/pdmount-core/src/engine/namespace.rs`
  (`rename`), `crates/pdmount-core/src/engine/open.rs` (`load`), `crates/pdmount-core/src/engine/io.rs` (`write_local`),
  `crates/pdmount-core/src/engine/staging.rs` (`stage_unmarked`, `stage_as`), `crates/pdmount-core/src/staging.rs`
  (`StagingDir::sync_dir`, `Staged::sync`), `crates/pdmount-core/src/engine/orphan.rs` (`unqueued_staged`, `export_queued`),
  `crates/pdmount-core/src/rows.rs`, review round 3: `crates/pdmount-core/src/staging.rs` (`Complete`,
  `Staged::mark_complete`), `crates/pdmount-core/src/engine/staging.rs` (`record_complete_staging`,
  `holds_complete_staging`), `crates/pdmount-core/src/engine/ignore.rs` (`moved_out_of_local_only`),
  `crates/pdmount-core/src/store/0008.sql`; review round 4: `crates/pdmount-core/src/engine/staging.rs`
  (`mark_complete_staged`), `crates/pdmount-core/src/engine/open.rs` (`load`, `Engine::open`),
  `crates/pdmount-core/src/engine/ignore.rs` (`moved_into_local_only`, `topmost`).
