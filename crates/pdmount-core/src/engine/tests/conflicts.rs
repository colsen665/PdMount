//! The conflict engine at listing and upload time, create/create, the conflict registry and copy
//! names (docs/design/10-multi-device-conflicts.md §10).

use super::support::*;

#[test]
fn the_test_clock_is_the_documented_time() {
    let at = chrono::DateTime::<chrono::Utc>::from(UNIX_EPOCH + Duration::from_secs(CLOCK_SECS));
    assert_eq!(at.to_rfc3339(), "2026-10-22T10:00:00+00:00");
}

#[tokio::test]
async fn the_tree_names_conflict_copies_after_the_engine_device() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval) = open_device(&backend, dir.path(), config(), "laptop").await;
    assert_eq!(engine.device().name, "laptop");
    let tree = engine.tree.read();
    let first = tree.pick_conflict_name(ROOT_INO, "top.bin", &|_| false);
    assert_eq!(first, "top (conflict laptop 2026-10-22 10-00-00 UTC).bin");
    // A taken name moves on to the next attempt.
    let second = tree.pick_conflict_name(ROOT_INO, "top.bin", &|name| name == first);
    assert_eq!(
        second,
        "top (conflict laptop 2026-10-22 10-00-00 UTC 2).bin"
    );
}

#[tokio::test]
async fn conflicts_round_trip_and_ids_never_repeat() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval) = open_device(&backend, dir.path(), config(), "laptop").await;
    let mut notices = engine.subscribe_conflicts();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let ino = write_file(&engine, ROOT_INO, "a.txt", b"x");
    let first = engine.record_conflict(note(ConflictKind::EditEdit, ino, "a.txt"));
    let second = engine.record_conflict(ConflictNote {
        other_ino: Some(ino + 1),
        ..note(ConflictKind::RenameRename, ino, "a.txt")
    });
    assert_eq!((first, second), (1, 2));
    assert!(engine.set_conflict_state(first, ConflictState::Resolved));
    assert!(!engine.set_conflict_state(99, ConflictState::Resolved));
    let notice = notices.try_recv().expect("notice");
    assert_eq!(
        (notice.id, notice.kind, notice.path.as_deref()),
        (1, ConflictKind::EditEdit, Some("/a.txt"))
    );
    assert_eq!(notices.try_recv().expect("second").id, 2);
    assert_eq!(engine.conflict_count(), 1);
    assert_eq!(engine.conflicts_for(ino + 1).len(), 1);
    engine.shutdown().await.expect("shutdown");
    drop(engine);

    let (engine, _inval) = open_device(&backend, dir.path(), config(), "laptop").await;
    let all = engine.conflicts();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].state, ConflictState::Resolved);
    assert_eq!(all[1].kind, ConflictKind::RenameRename);
    assert_eq!(all[1].state, ConflictState::Notice);
    assert_eq!(all[1].other_ino, Some(ino + 1));
    assert_eq!(all[1].local_device, "laptop");
    assert_eq!(all[1].created_at, CLOCK_SECS as i64);
    assert_eq!(all[1].link, Some(LinkId::new("l1")));
    assert_eq!(all[1].detail.as_deref(), Some("why"));
    let third = engine.record_conflict(note(ConflictKind::NameTaken, ino, "a.txt"));
    assert_eq!(third, 3);
}

/// M6.3: a shown conflict stays marked across a restart and a later write
/// of its row (the other copy turning up) does not unmark it; a resolved
/// one is not listed.
#[tokio::test]
async fn conflicts_remember_that_they_were_shown() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval) = open_device(&backend, dir.path(), config(), "laptop").await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let ino = write_file(&engine, ROOT_INO, "a.txt", b"x");
    let first = engine.record_conflict(note(ConflictKind::EditEdit, ino, "a.txt"));
    let second = engine.record_conflict(note(ConflictKind::CreateCreate, ino, "a.txt"));
    let third = engine.record_conflict(note(ConflictKind::EditEdit, ino, "a.txt"));
    // A notice never waits to be shown.
    let notice = engine.record_conflict(note(ConflictKind::RenameRename, ino, "a.txt"));
    assert_eq!(engine.unnotified_conflicts(), [first, second, third]);
    engine.mark_conflicts_notified(&[first]);
    engine.set_conflict_other(first, ino + 1);
    assert!(engine.set_conflict_state(second, ConflictState::Resolved));
    assert_eq!(engine.unnotified_conflicts(), [third]);
    engine.shutdown().await.expect("shutdown");
    drop(engine);

    let (engine, _inval) = open_device(&backend, dir.path(), config(), "laptop").await;
    assert_eq!(engine.unnotified_conflicts(), [third]);
    let all = engine.conflicts();
    assert_eq!(all[0].notified_at, Some(CLOCK_SECS as i64));
    assert_eq!(all[0].other_ino, Some(ino + 1));
    assert_eq!(all[notice as usize - 1].notified_at, None);
    // Marked again: the first time stays.
    engine.mark_conflicts_notified(&[first, third]);
    assert!(engine.unnotified_conflicts().is_empty());
}

/// docs/design/10-multi-device-conflicts.md §10.8: the xattrs mark both copies, also the other copy that the conflict
/// knows only by its link.
#[tokio::test]
async fn the_other_copy_known_by_its_link_is_marked() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let other = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup")).ino;
    let link = remote_of(&engine, other).expect("remote").link;
    let copy = write_file(&engine, ROOT_INO, "top (copy).bin", b"mine");
    engine.record_conflict(ConflictNote {
        link: Some(link),
        ..note(ConflictKind::CreateCreate, copy, "top.bin")
    });
    let xattr = |ino| engine.xattr(ino, "user.pdmount.state").expect("xattr");
    assert_eq!(xattr(copy).as_deref(), Some("conflict"));
    assert_eq!(xattr(other).as_deref(), Some("conflict"));
    let pointer = engine
        .xattr(other, "user.pdmount.conflict")
        .expect("xattr")
        .expect("set");
    assert!(pointer.contains("top (copy).bin"), "{pointer}");
    let shown = engine.conflict_show("/top.bin").await.expect("show");
    assert_eq!(
        (shown.path.as_deref(), shown.other_path.as_deref()),
        (Some("/top (copy).bin"), Some("/top.bin"))
    );
}

// ---- listing rules of the conflict engine (docs/design/10-multi-device-conflicts.md §10.5, D040) ----

#[tokio::test]
async fn m3_remote_delete_vs_local_edit_resurrects_the_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    overwrite(&engine, a_ino, b"local edit");

    backend
        .trash(std::slice::from_ref(&a.link_id))
        .await
        .expect("trash");
    engine.sync_events().await.expect("events");
    let kept = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup"));
    assert_eq!(kept.ino, a_ino);
    assert!(remote_of(&engine, a_ino).is_none(), "created again later");
    assert_eq!(kinds(&engine), [ConflictKind::RemoteDeleteLocalEdit]);
    assert_eq!(read_file(&engine, a_ino).await, b"local edit");

    engine.start_background();
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"local edit");
    let old = backend
        .get_nodes(&[a.link_id])
        .await
        .expect("get")
        .remove(0)
        .expect("node");
    assert!(old.trashed, "the old link stays in the trash");
    assert_eq!(read_file(&engine, a_ino).await, b"local edit");
}

/// `docs/a.txt` ("hello world", mode 0600) with only its mode changed here, trashed
/// on the drive and kept by an event pass (docs/design/10-multi-device-conflicts.md §10.5): its content is
/// still the trashed revision, not staged. The engine is stopped then; the
/// returned engine is the next one on the same state, with no executor.
async fn kept_with_the_drives_content(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, Ino) {
    let a_ino = {
        let (engine, docs, docs_link) = listed_lazy(backend, dir).await;
        let a = remote_child(backend, &docs_link, "a.txt").await;
        let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
        let chmod = SetAttr {
            mode: Some(0o640),
            ..SetAttr::default()
        };
        engine.setattr(a_ino, &chmod).expect("chmod");
        backend
            .trash(std::slice::from_ref(&a.link_id))
            .await
            .expect("trash");
        engine.sync_events().await.expect("events");
        assert!(remote_of(&engine, a_ino).is_none(), "created again later");
        assert!(engine.staged_entry(a_ino).is_none(), "the drive's content");
        assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
        engine.shutdown().await.expect("shutdown");
        a_ino
    };
    let (engine, _inval) = open(backend, dir).await;
    (engine, a_ino)
}

/// D151: a file kept by the conflict rule with the drive's content keeps
/// it across a restart, and its upload carries it, never an empty file.
#[tokio::test]
async fn a_kept_file_keeps_the_drives_content_across_a_restart() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, a_ino) = kept_with_the_drives_content(&backend, dir.path()).await;
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");

    engine.start_background();
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"hello world");
    assert_eq!(tree["/docs/a.txt"].mode, Some(0o640));
    engine.shutdown().await.expect("shutdown");
}

/// D151: when the kept file's revision cannot be read after the restart
/// (the trash was emptied), its upload parks; nothing empty reaches the
/// drive, and the file keeps its size.
#[tokio::test]
async fn a_kept_file_whose_revision_is_gone_parks_after_a_restart() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, a_ino) = kept_with_the_drives_content(&backend, dir.path()).await;
    for _ in 0..8 {
        backend.inject_failure(
            pdmount_backend::fake::FakeOp::Blocks,
            BackendError::NotFound,
        );
        backend.inject_failure(
            pdmount_backend::fake::FakeOp::FetchBlock,
            BackendError::NotFound,
        );
    }
    engine.start_background();
    eventually("the upload parked", || !engine.parked().is_empty()).await;
    assert_eq!(
        engine.parked(),
        [(
            "/docs/a.txt".to_owned(),
            "content only in the emptied trash".to_owned()
        )]
    );
    assert!(!fake_tree(&backend).await.contains_key("/docs/a.txt"));
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    engine.shutdown().await.expect("shutdown");
}

/// `docs/a.txt` ("hello world") kept by the conflict rule as in
/// [`kept_with_the_drives_content`], with the engine running (uploads held
/// back by the debounce) and the `.pdignore` rules `rules` loaded.
async fn kept_and_running(
    backend: &FakeBackend,
    dir: &std::path::Path,
    rules: &[u8],
) -> (Arc<Engine>, Ino, Ino) {
    kept_and_running_with(backend, dir, rules, true).await
}

/// [`kept_and_running`]; `own_events` false: without the event task, so no
/// event sync takes a turn of the gate.
async fn kept_and_running_with(
    backend: &FakeBackend,
    dir: &std::path::Path,
    rules: &[u8],
    own_events: bool,
) -> (Arc<Engine>, Ino, Ino) {
    let (engine, docs, docs_link) = listed_lazy(backend, dir).await;
    let a = remote_child(backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    let chmod = SetAttr {
        mode: Some(0o640),
        ..SetAttr::default()
    };
    engine.setattr(a_ino, &chmod).expect("chmod");
    backend
        .trash(std::slice::from_ref(&a.link_id))
        .await
        .expect("trash");
    engine.sync_events().await.expect("events");
    assert!(remote_of(&engine, a_ino).is_none(), "created again later");
    assert!(engine.staged_entry(a_ino).is_none(), "the drive's content");
    if own_events {
        engine.start_background();
    } else {
        engine.start_background_polled();
    }
    write_file(&engine, ROOT_INO, ".pdignore", rules);
    eventually("the ignore rules", || {
        engine.is_ignored(ROOT_INO, "x.log", false)
    })
    .await;
    (engine, docs, a_ino)
}

/// Whether all of `ino`'s content is in its staging, none of it a drive
/// revision still.
fn holds_its_content(engine: &Engine, ino: Ino) -> bool {
    engine
        .staged_entry(ino)
        .is_some_and(|staged| staged.lock().base().is_none())
}

/// The drive's trash no longer has anything: block lists and blocks are
/// refused with `NotFound`.
fn trash_emptied(backend: &FakeBackend) {
    for _ in 0..8 {
        backend.inject_failure(
            pdmount_backend::fake::FakeOp::Blocks,
            BackendError::NotFound,
        );
        backend.inject_failure(
            pdmount_backend::fake::FakeOp::FetchBlock,
            BackendError::NotFound,
        );
    }
}

fn is_local_only(engine: &Engine, ino: Ino) -> bool {
    engine
        .tree
        .read()
        .get(ino)
        .is_some_and(|node| node.local_only)
}

/// The drive revision `ino`'s committed row names as its content (D151).
fn stored_content_link(engine: &Engine, ino: Ino) -> Option<String> {
    engine
        .store
        .read(|conn| {
            conn.query_row(
                "SELECT content_link FROM inodes WHERE ino = ?1",
                [ino as i64],
                |row| row.get(0),
            )
        })
        .expect("row")
}

/// D151 amended: a kept file whose content is the drive's, renamed to an
/// ignored name, becomes local-only and fetches its content into its
/// staging; it survives a restart and an emptied trash, and never uploads.
#[tokio::test]
async fn a_kept_file_renamed_to_an_ignored_name_holds_its_content() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, a_ino) = kept_and_running(&backend, dir.path(), b"*.log\n").await;
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    assert!(is_local_only(&engine, a_ino));
    eventually("the content in the staging", || {
        holds_its_content(&engine, a_ino)
            && engine
                .tree
                .read()
                .get(a_ino)
                .is_some_and(|node| node.content == Content::Staged)
    })
    .await;
    settle(&engine).await;
    engine.store.flush().await.expect("commit");
    assert_eq!(
        stored_content_link(&engine, a_ino),
        None,
        "stored as staged"
    );
    engine.shutdown().await.expect("shutdown");

    let (engine, _inval) = open(&backend, dir.path()).await;
    trash_emptied(&backend);
    assert!(is_local_only(&engine, a_ino));
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    let tree = fake_tree(&backend).await;
    assert!(!tree.contains_key("/docs/a.log"));
    assert!(!tree.contains_key("/docs/a.txt"));
    engine.shutdown().await.expect("shutdown");
}

/// [`kept_and_running`] with `docs/a.txt` of [`LONG_BLOCKS`] blocks, three
/// pages of the block listing, downloaded at `rate` bytes a second, and the
/// rule `*.log`; the clock paused. `own_events` as in
/// [`kept_and_running_with`].
async fn kept_long_and_running(
    backend: &FakeBackend,
    dir: &std::path::Path,
    rate: Option<u64>,
    own_events: bool,
) -> (Arc<Engine>, Ino, Ino) {
    backend.set_block_size(LONG_BLOCK);
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(backend, &root, "docs").await.link_id;
    let a = remote_child(backend, &docs_link, "a.txt").await;
    let rev = a.active_revision.expect("rev");
    backend
        .upload_revision(
            &a.link_id,
            &rev,
            UploadSource::Bytes(long_content()),
            meta(),
        )
        .await
        .expect("revision");
    let kept = kept_and_running_with(backend, dir, b"*.log\n", own_events).await;
    download_rate(backend, rate);
    tokio::time::pause();
    kept
}

/// Waits, at most `within` on the paused clock, until `ino`'s content is in
/// its staging.
async fn content_held(engine: &Engine, ino: Ino, within: Duration) {
    let held = tokio::time::timeout(within, async {
        while !holds_its_content(engine, ino) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });
    held.await.expect("the content in the staging");
}

/// Waits as [`content_held`], then reads `ino` back from its staging: the
/// long file's content byte for byte, its partial last block included, the
/// one staging block built from all [`LONG_BLOCKS`] revision blocks.
async fn holds_long_content(engine: &Arc<Engine>, ino: Ino, within: Duration) {
    content_held(engine, ino, within).await;
    let read = read_file(engine, ino).await;
    assert_eq!(read.len(), LONG_SIZE);
    assert!(read == long_content(), "the staged content differs");
}

/// D155: the content of a local-only file of several pages has each page
/// listed, the manifest's walk over them included, in a background turn of
/// its own, never while another holds the gate; its downloads list nothing.
#[tokio::test]
async fn a_long_local_only_files_content_lists_one_page_per_turn() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, a_ino) = kept_long_and_running(&backend, dir.path(), None, true).await;
    let before = backend.block_pages_listed();
    let held = hold_turn(&engine).await;
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(backend.block_pages_listed(), before, "the gate is held");
    drop(held);
    let first = tokio::time::timeout(Duration::from_secs(5), async {
        while backend.block_pages_listed() == before {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    first.await.expect("a page");
    assert_eq!(
        backend.block_pages_listed(),
        before + 1,
        "the block's own page"
    );
    // The manifest's next page waits for the gate as well.
    let held = hold_turn(&engine).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(backend.block_pages_listed(), before + 1, "the gate is held");
    drop(held);
    holds_long_content(&engine, a_ino, Duration::from_secs(10)).await;
    assert_eq!(
        backend.block_pages_listed(),
        before + 3,
        "a turn a page; the downloads list nothing"
    );
}

/// D155: the downloads of a local-only file's blocks whose targets are
/// fresh take no turn: they go on while the test holds the gate.
#[tokio::test]
async fn a_local_only_block_with_a_fresh_target_takes_no_turn() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    // A second a block.
    let rate = Some(LONG_BLOCK as u64);
    let (engine, docs, a_ino) = kept_long_and_running(&backend, dir.path(), rate, true).await;
    let (pages, blocks) = (backend.block_pages_listed(), engine.cache_stats().blocks);
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    blocks_cached(&engine, blocks + 1, Duration::from_secs(10)).await;
    assert_eq!(backend.block_pages_listed(), pages + 3);
    let held = hold_turn(&engine).await;
    holds_long_content(&engine, a_ino, Duration::from_secs(120)).await;
    assert_eq!(backend.block_pages_listed(), pages + 3);
    drop(held);
}

/// D155: a target of a local-only file's block that expired before its
/// download, behind 20 slow downloads, is listed again in a turn, not by
/// the download: the downloads stop while the test holds the gate.
#[tokio::test]
async fn a_local_only_blocks_expired_target_is_located_again_in_a_turn() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let rate = Some(SLOW_RATE);
    let (engine, docs, a_ino) = kept_long_and_running(&backend, dir.path(), rate, true).await;
    let (pages, blocks) = (backend.block_pages_listed(), engine.cache_stats().blocks);
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    blocks_cached(&engine, blocks + 19, Duration::from_secs(19 * 25)).await;
    assert_eq!(
        engine.cache_stats().blocks,
        blocks + 19,
        "block 20 downloads"
    );
    let held = hold_turn(&engine).await;
    tokio::time::sleep(Duration::from_secs(200)).await;
    assert_eq!(
        engine.cache_stats().blocks,
        blocks + 20,
        "block 21 waits for a turn"
    );
    assert_eq!(backend.block_pages_listed(), pages + 3);
    drop(held);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(backend.block_pages_listed(), pages + 4, "page 2 again");
    holds_long_content(&engine, a_ino, Duration::from_secs(30 * 25)).await;
    assert_eq!(backend.block_pages_listed(), pages + 5, "page 3 again");
}

/// D155: a local-only file deleted, or replaced by a rename over it, while
/// its content is fetched has nothing more fetched once the kernel forgets
/// it (its staging is dropped; until then it is still the file's): the
/// fetch waiting for a turn to list page 2 again (block 21's target
/// expired), with the gate held, lists no page and downloads no block once
/// it gets the gate. The rest of its staging block's revision blocks were
/// fetched before.
#[tokio::test]
async fn a_local_only_file_gone_mid_fetch_fetches_nothing_more() {
    for replaced in [false, true] {
        let dir = tempfile::tempdir().expect("tempdir");
        let backend = seeded().await;
        let rate = Some(SLOW_RATE);
        let (engine, docs, a_ino) = kept_long_and_running(&backend, dir.path(), rate, true).await;
        let pages = backend.block_pages_listed();
        let downloads = || engine.metrics().cache_misses.load(Ordering::Relaxed);
        let before = downloads();
        engine
            .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
            .expect("rename");
        let blocks = engine.cache_stats().blocks;
        blocks_cached(&engine, blocks + 19, Duration::from_secs(19 * 25)).await;
        let held = hold_turn(&engine).await;
        tokio::time::sleep(Duration::from_secs(200)).await;
        assert_eq!(downloads(), before + 20, "block 21 waits for a turn");
        assert_eq!(backend.block_pages_listed(), pages + 3);
        if replaced {
            write_file(&engine, docs, "b.log", b"new");
            engine
                .rename(docs, b"b.log", docs, b"a.log", RenameMode::Replace)
                .expect("replace");
        } else {
            engine.unlink(docs, b"a.log").expect("unlink");
        }
        // The lookup of `kept_and_running`.
        engine.forget(a_ino, 1);
        assert!(engine.staged_entry(a_ino).is_none(), "the staging dropped");
        drop(held);
        tokio::time::sleep(Duration::from_secs(30 * 25)).await;
        assert_eq!(
            backend.block_pages_listed(),
            pages + 3,
            "replaced {replaced}: no page listed again"
        );
        assert_eq!(
            downloads(),
            before + 20,
            "replaced {replaced}: no block downloaded"
        );
        engine.shutdown().await.expect("shutdown");
        // The next case sets up on the real clock and pauses it again.
        tokio::time::resume();
    }
}

/// D155: a local-only file whose staging is replaced mid-fetch by one with
/// another base has nothing of the new base listed or downloaded by that
/// fetch, outside a turn: the staging block it was fetching is
/// materialized into its own staging only. The new staging's fetch, the
/// next one, takes its turns: a user's request held in flight stops its
/// first page, a guess before its first download. No product path is known
/// to restage an inode with a new base mid-fetch; the test drops the
/// staging and gives the node another drive revision (`c.txt`'s, the same
/// bytes) before staging it again, as a new fetch would.
#[tokio::test]
async fn a_local_only_file_restaged_mid_fetch_fetches_nothing_of_the_new_base() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let rate = Some(SLOW_RATE);
    let (engine, docs, a_ino) = kept_long_and_running(&backend, dir.path(), rate, false).await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    backend
        .upload_new(
            &docs_link,
            "c.txt",
            UploadSource::Bytes(long_content()),
            meta(),
        )
        .await
        .expect("upload");
    let c = remote_child(&backend, &docs_link, "c.txt").await;
    let pages = backend.block_pages_listed();
    let downloads = || engine.metrics().cache_misses.load(Ordering::Relaxed);
    let before = downloads();
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    let blocks = engine.cache_stats().blocks;
    blocks_cached(&engine, blocks + 19, Duration::from_secs(19 * 25)).await;
    let held = hold_turn(&engine).await;
    tokio::time::sleep(Duration::from_secs(200)).await;
    assert_eq!(downloads(), before + 20, "block 21 waits for a turn");
    assert_eq!(backend.block_pages_listed(), pages + 3);
    // Restaged with `c.txt`'s revision as its base.
    let old = engine.staged_entry(a_ino).expect("the staging");
    engine.unstage(a_ino);
    {
        let mut tree = engine.tree.write();
        let node = tree.get_mut(a_ino).expect("node");
        node.content = Content::Remote {
            link: c.link_id.clone(),
            rev: c.active_revision.clone(),
        };
    }
    let new = engine.stage_unmarked(a_ino).expect("staged again");
    assert!(!Arc::ptr_eq(&old, &new));
    let new_base = new.lock().base().map(|base| base.link.clone());
    assert_eq!(new_base, Some(c.link_id.clone()), "the new base");
    drop((old, new));
    let user = engine.gate.foreground();
    drop(held);
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(
        backend.block_pages_listed(),
        pages + 3,
        "no page of the new base listed outside a turn"
    );
    assert_eq!(
        downloads(),
        before + 20,
        "no block of the new base downloaded"
    );
    // The next fetch fetches the new base, a page a turn.
    drop(user);
    holds_long_content(&engine, a_ino, Duration::from_secs(60 * 25)).await;
    assert_eq!(
        backend.block_pages_listed(),
        pages + 3 + 5,
        "the new base's pages in turns, 2 and 3 again by their age"
    );
    engine.shutdown().await.expect("shutdown");
}

/// D110, D155: before a local-only file's first download, its pages wait
/// for a gap in user requests: a user's request held in flight stops the
/// manifest's walk, at its first page and between two. The first page comes
/// in the first turn after the request (`Engine::located_layout`): no turn
/// for the layout alone before it.
#[tokio::test]
async fn a_local_only_walk_before_its_first_download_waits_for_users() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, a_ino) = kept_long_and_running(&backend, dir.path(), None, true).await;
    let (pages, blocks) = (backend.block_pages_listed(), engine.cache_stats().blocks);
    let user = engine.gate.foreground();
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(backend.block_pages_listed(), pages, "a user's request");
    drop(user);
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(
        backend.block_pages_listed(),
        pages + 1,
        "the block's own page"
    );
    let user = engine.gate.foreground();
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(backend.block_pages_listed(), pages + 1, "a user's request");
    assert_eq!(engine.cache_stats().blocks, blocks);
    drop(user);
    holds_long_content(&engine, a_ino, Duration::from_secs(10)).await;
    assert_eq!(backend.block_pages_listed(), pages + 3);
}

/// D110's Q12, D155: once a local-only file's downloads have started, a
/// page it lists again waits for a user's request at most 2 s, then takes
/// its turn: the content is fetched while the request stays in flight.
#[tokio::test]
async fn a_started_local_only_files_pages_wait_for_users_at_most_their_patience() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let rate = Some(SLOW_RATE);
    // Without the event task: an event sync's patient turn that started
    // just before the file's would add its spacing to the patience.
    let (engine, docs, a_ino) = kept_long_and_running(&backend, dir.path(), rate, false).await;
    let (pages, blocks) = (backend.block_pages_listed(), engine.cache_stats().blocks);
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    blocks_cached(&engine, blocks + 19, Duration::from_secs(19 * 25)).await;
    let user = engine.gate.foreground();
    blocks_cached(&engine, blocks + 20, Duration::from_secs(30)).await;
    assert_eq!(backend.block_pages_listed(), pages + 3);
    let waited = tokio::time::Instant::now();
    let again = tokio::time::timeout(Duration::from_secs(5), async {
        while backend.block_pages_listed() == pages + 3 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    again.await.expect("page 2 again during the user's request");
    let waited = waited.elapsed();
    // Block 20 ended up to 100 ms before `blocks_cached` saw it; the spacing
    // of turns is long past.
    assert!(
        waited >= Duration::from_millis(1900) && waited <= Duration::from_millis(2100),
        "the patience: {waited:?}"
    );
    holds_long_content(&engine, a_ino, Duration::from_secs(30 * 25)).await;
    assert_eq!(backend.block_pages_listed(), pages + 5, "page 3 again");
    drop(user);
}

/// D151 amended: a `.pdignore` change alone makes no existing file
/// local-only (docs/design/07-write-path.md §7.7); moved into a folder the
/// new rules ignore, the kept file is, and holds its content as above.
#[tokio::test]
async fn a_kept_file_moved_into_a_newly_ignored_folder_holds_its_content() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, a_ino) =
        kept_and_running(&backend, dir.path(), b"*.log\nbuild/\na.txt\n").await;
    assert!(!is_local_only(&engine, a_ino), "rules apply at a rename");
    let build = engine.mkdir(docs, b"build", 0o755).expect("mkdir").ino;
    engine
        .rename(docs, b"a.txt", build, b"a.txt", RenameMode::Replace)
        .expect("rename");
    assert!(is_local_only(&engine, a_ino));
    eventually("the content in the staging", || {
        holds_its_content(&engine, a_ino)
    })
    .await;
    engine.shutdown().await.expect("shutdown");

    let (engine, _inval) = open(&backend, dir.path()).await;
    trash_emptied(&backend);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    assert!(!fake_tree(&backend).await.contains_key("/docs/build"));
    engine.shutdown().await.expect("shutdown");
}

/// D151 amended: an uploaded file moved into a local-only folder stays at
/// its remote place (D121); trashed there by another device with its mode
/// changed here, it is kept in the folder with no remote node, and holds
/// its content.
#[tokio::test]
async fn a_kept_file_in_a_local_only_folder_holds_its_content() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine.start_background();
    write_file(&engine, ROOT_INO, ".pdignore", b"build/\n");
    eventually("the ignore rules", || {
        engine.is_ignored(ROOT_INO, "build", true)
    })
    .await;
    let build = engine.mkdir(docs, b"build", 0o755).expect("mkdir").ino;
    engine
        .rename(docs, b"a.txt", build, b"a.txt", RenameMode::Replace)
        .expect("rename");
    let chmod = SetAttr {
        mode: Some(0o640),
        ..SetAttr::default()
    };
    engine.setattr(a_ino, &chmod).expect("chmod");
    backend
        .trash(std::slice::from_ref(&a.link_id))
        .await
        .expect("trash");
    engine.sync_events().await.expect("events");
    assert!(remote_of(&engine, a_ino).is_none(), "kept");
    eventually("the content in the staging", || {
        holds_its_content(&engine, a_ino)
    })
    .await;
    engine.shutdown().await.expect("shutdown");

    let (engine, _inval) = open(&backend, dir.path()).await;
    trash_emptied(&backend);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    engine.shutdown().await.expect("shutdown");
}

/// D151 amended: while the download fails the file is fetched again after
/// a backoff, and reads it from the drive's revision meanwhile, never as
/// an empty file.
#[tokio::test]
async fn a_kept_local_only_file_whose_download_fails_is_fetched_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, a_ino) = kept_and_running(&backend, dir.path(), b"*.log\n").await;
    let before = engine.local_content.looked_at();
    backend.inject_failure(
        pdmount_backend::fake::FakeOp::Blocks,
        BackendError::Transient("unreachable".into()),
    );
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    eventually("a first try", || engine.local_content.looked_at() > before).await;
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    eventually("the content in the staging", || {
        holds_its_content(&engine, a_ino)
    })
    .await;
    trash_emptied(&backend);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    engine.shutdown().await.expect("shutdown");
}

/// D151 amended: when the revision is gone before the content was
/// fetched, the file keeps its size and its reads fail, before and after
/// a restart; it never reads as an empty file.
#[tokio::test]
async fn a_kept_local_only_file_whose_revision_is_gone_never_reads_empty() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, a_ino) = kept_and_running(&backend, dir.path(), b"*.log\n").await;
    let before = engine.local_content.looked_at();
    trash_emptied(&backend);
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    eventually("a try", || engine.local_content.looked_at() > before).await;
    let read = |engine: Arc<Engine>| async move {
        let (handle, _) = engine.open_file(a_ino, READ).expect("open");
        let data = engine.read(handle, 0, 100).await;
        engine.release_file(handle);
        data.map(|data| data.into_vec())
    };
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    assert!(read(Arc::clone(&engine)).await.is_err());
    engine.shutdown().await.expect("shutdown");

    let (engine, _inval) = open(&backend, dir.path()).await;
    trash_emptied(&backend);
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    assert!(read(Arc::clone(&engine)).await.is_err());
    engine.shutdown().await.expect("shutdown");
}

/// D151 amended: renamed back to a name the rules do not match, the
/// local-only file uploads the content its staging holds, also when the
/// trash no longer has it.
#[tokio::test]
async fn a_kept_local_only_file_renamed_back_uploads_its_content() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, a_ino) = kept_and_running(&backend, dir.path(), b"*.log\n").await;
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    eventually("the content in the staging", || {
        holds_its_content(&engine, a_ino)
    })
    .await;
    trash_emptied(&backend);
    engine
        .rename(docs, b"a.log", docs, b"b.txt", RenameMode::Replace)
        .expect("rename back");
    assert!(!is_local_only(&engine, a_ino));
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/b.txt"].content, b"hello world");
    assert_eq!(tree["/docs/b.txt"].mode, Some(0o640));
    engine.shutdown().await.expect("shutdown");
}

/// D151 review: an uploaded folder moved into a local-only folder stays at
/// its remote place (D121); a file in it with its mode changed here, the
/// folder trashed by another device: both are kept with no remote node.
/// The file is inside the local-only folder one level down: it is never
/// planned (before, it waited for ever for its folder's remote node), and
/// its content is fetched into its staging, so it survives a restart and an
/// emptied trash.
#[tokio::test]
async fn a_kept_file_below_a_kept_folder_in_a_local_only_folder_holds_its_content() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine.start_background();
    write_file(&engine, ROOT_INO, ".pdignore", b"build/\n");
    eventually("the ignore rules", || {
        engine.is_ignored(ROOT_INO, "build", true)
    })
    .await;
    let build = engine.mkdir(ROOT_INO, b"build", 0o755).expect("mkdir").ino;
    engine
        .rename(ROOT_INO, b"docs", build, b"docs", RenameMode::Replace)
        .expect("rename");
    let chmod = SetAttr {
        mode: Some(0o640),
        ..SetAttr::default()
    };
    engine.setattr(a_ino, &chmod).expect("chmod");
    backend
        .trash(std::slice::from_ref(&docs_link))
        .await
        .expect("trash");
    engine.sync_events().await.expect("events");
    assert!(remote_of(&engine, docs).is_none(), "docs kept");
    assert!(remote_of(&engine, a_ino).is_none(), "a.txt kept");
    eventually("the content in the staging", || {
        holds_its_content(&engine, a_ino)
    })
    .await;
    let counts = engine.drain(Duration::from_secs(3)).await;
    assert_eq!(
        counts.pending + counts.parked,
        0,
        "never planned: {counts:?}"
    );
    let tree = fake_tree(&backend).await;
    assert!(!tree.contains_key("/build"));
    assert!(!tree.contains_key("/docs"));
    engine.shutdown().await.expect("shutdown");

    let (engine, _inval) = open(&backend, dir.path()).await;
    trash_emptied(&backend);
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    engine.shutdown().await.expect("shutdown");
}

/// D151 review: nothing inside a local-only folder is planned, at any
/// depth (docs/design/07-write-path.md §7.7, D121): an edit of a file in an
/// uploaded folder moved into a local-only folder stays local, and the
/// drive keeps the folder and the file at their old place.
#[tokio::test]
async fn an_edit_below_an_uploaded_folder_in_a_local_only_folder_stays_local() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, _docs_link) = listed_lazy(&backend, dir.path()).await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine.start_background();
    write_file(&engine, ROOT_INO, ".pdignore", b"build/\n");
    eventually("the ignore rules", || {
        engine.is_ignored(ROOT_INO, "build", true)
    })
    .await;
    settle(&engine).await;
    let build = engine.mkdir(ROOT_INO, b"build", 0o755).expect("mkdir").ino;
    engine
        .rename(ROOT_INO, b"docs", build, b"docs", RenameMode::Replace)
        .expect("rename");
    overwrite(&engine, a_ino, b"edited locally");
    settle(&engine).await;
    let state = engine.xattr(a_ino, "user.pdmount.state").expect("state");
    assert_eq!(state.as_deref(), Some("pending"));
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"hello world");
    assert!(!tree.contains_key("/build"));
    assert_eq!(read_file(&engine, a_ino).await, b"edited locally");
    engine.shutdown().await.expect("shutdown");
}

/// D151 review: the staging a fetch makes is marked as the file's content
/// only once it is on disk. A power loss before (rows committed, the
/// staging files lost) finds the file reading the drive's revision, with
/// its size, not an empty file; the next start fetches it.
#[tokio::test]
async fn a_kept_local_only_file_reads_its_revision_after_a_power_loss_during_the_fetch() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, a_ino) = kept_and_running(&backend, dir.path(), b"*.log\n").await;
    backend.set_latency(Duration::from_millis(300));
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    eventually("the staging made", || engine.staged_entry(a_ino).is_some()).await;
    // Any change writes the row meanwhile; it is committed.
    let chmod = SetAttr {
        mode: Some(0o600),
        ..SetAttr::default()
    };
    engine.setattr(a_ino, &chmod).expect("chmod");
    engine.store.flush().await.expect("commit");
    engine.store.crash();
    let _ = engine.shutdown().await;
    backend.set_latency(Duration::ZERO);
    // The staging files never reached the disk.
    let staging = dir.path().join("staging");
    for name in [a_ino.to_string(), format!("{a_ino}.state")] {
        let _ = std::fs::remove_file(staging.join(name));
    }

    let (engine, _inval) = open(&backend, dir.path()).await;
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    engine.start_background();
    eventually("the content in the staging", || {
        holds_its_content(&engine, a_ino)
    })
    .await;
    trash_emptied(&backend);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    engine.shutdown().await.expect("shutdown");
}

/// `build/` local-only and `docs` (uploaded) moved into it, the rules
/// loaded and the executor running. Returns the engine, `docs`, its link,
/// `build` and `docs/a.txt`.
async fn docs_in_a_local_only_folder(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, Ino, LinkId, Ino, Ino) {
    let (engine, docs, docs_link) = listed_lazy(backend, dir).await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine.start_background();
    write_file(&engine, ROOT_INO, ".pdignore", b"build/\n");
    eventually("the ignore rules", || {
        engine.is_ignored(ROOT_INO, "build", true)
    })
    .await;
    settle(&engine).await;
    let build = engine.mkdir(ROOT_INO, b"build", 0o755).expect("mkdir").ino;
    engine
        .rename(ROOT_INO, b"docs", build, b"docs", RenameMode::Replace)
        .expect("rename");
    (engine, docs, docs_link, build, a_ino)
}

/// D151 review round 2: a file edited while its uploaded folder was inside
/// a local-only folder is not planned then (its entry goes); moved back
/// out, the folder's subtree is queued again and the edit uploads, without
/// a restart.
#[tokio::test]
async fn an_edit_below_a_folder_moved_out_of_a_local_only_folder_uploads() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _docs, _link, build, a_ino) =
        docs_in_a_local_only_folder(&backend, dir.path()).await;
    overwrite(&engine, a_ino, b"edited locally");
    settle(&engine).await;
    assert_eq!(
        fake_tree(&backend).await["/docs/a.txt"].content,
        b"hello world"
    );
    engine
        .rename(build, b"docs", ROOT_INO, b"docs", RenameMode::Replace)
        .expect("rename back");
    settle(&engine).await;
    assert_eq!(
        fake_tree(&backend).await["/docs/a.txt"].content,
        b"edited locally"
    );
    let state = engine.xattr(a_ino, "user.pdmount.state").expect("state");
    assert_eq!(state.as_deref(), Some("clean"));
    engine.shutdown().await.expect("shutdown");
}

/// D151 review round 2: a kept file below a kept folder in a local-only
/// folder holds its content in its staging; the folder moved back out,
/// both are created again on the drive, the file with that content, also
/// once the trash no longer has it.
#[tokio::test]
async fn a_kept_file_below_a_kept_folder_moved_out_of_a_local_only_folder_uploads() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link, build, a_ino) =
        docs_in_a_local_only_folder(&backend, dir.path()).await;
    let chmod = SetAttr {
        mode: Some(0o640),
        ..SetAttr::default()
    };
    engine.setattr(a_ino, &chmod).expect("chmod");
    backend
        .trash(std::slice::from_ref(&docs_link))
        .await
        .expect("trash");
    engine.sync_events().await.expect("events");
    assert!(remote_of(&engine, docs).is_none(), "docs kept");
    assert!(remote_of(&engine, a_ino).is_none(), "a.txt kept");
    eventually("the content in the staging", || {
        holds_its_content(&engine, a_ino)
    })
    .await;
    settle(&engine).await;
    trash_emptied(&backend);
    engine
        .rename(build, b"docs", ROOT_INO, b"docs", RenameMode::Replace)
        .expect("rename back");
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"hello world");
    assert_eq!(tree["/docs/a.txt"].mode, Some(0o640));
    engine.shutdown().await.expect("shutdown");
}

/// D151 review round 2: a staging found at the start for a file whose row
/// still names the drive's revision never became its content (a power
/// loss before the fetch synced it and stored the row can leave its data
/// as zeros under a sidecar that says complete). It is dropped: the file
/// reads the revision.
#[tokio::test]
async fn a_staging_whose_row_still_names_the_revision_is_dropped_at_the_start() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, a_ino) = kept_with_the_drives_content(&backend, dir.path()).await;
    engine.shutdown().await.expect("shutdown");
    // A complete staging (no sidecar: no base) whose data never reached
    // the disk.
    std::fs::write(dir.path().join("staging").join(a_ino.to_string()), [0; 11]).expect("staging");

    let (engine, _inval) = open(&backend, dir.path()).await;
    assert!(engine.staged_entry(a_ino).is_none(), "dropped");
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    engine.shutdown().await.expect("shutdown");
}

/// D151 review round 2: a kept local-only file whose revision is gone
/// keeps the staging the fetch made unmarked; the next start drops it, as
/// D151 says, and the file reads (and fails on) its revision.
#[tokio::test]
async fn a_gone_revisions_staging_is_dropped_at_the_next_start() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, a_ino) = kept_and_running(&backend, dir.path(), b"*.log\n").await;
    let before = engine.local_content.looked_at();
    trash_emptied(&backend);
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    eventually("a try", || engine.local_content.looked_at() > before).await;
    assert!(engine.staged_entry(a_ino).is_some(), "made, not marked");
    engine.shutdown().await.expect("shutdown");

    let (engine, _inval) = open(&backend, dir.path()).await;
    assert!(engine.staged_entry(a_ino).is_none(), "dropped");
    assert!(matches!(
        engine
            .tree
            .read()
            .get(a_ino)
            .map(|node| node.content.clone()),
        Some(Content::Remote { .. })
    ));
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    engine.shutdown().await.expect("shutdown");
}

/// D151 review round 2: a write to a kept file stores its row (no longer
/// naming the revision) before the write is answered, so a crash of the
/// daemon after the answer keeps it, and after an fsync a crash keeps it
/// too: the staging is not dropped as one that never became the content.
#[tokio::test]
async fn a_write_to_a_kept_file_survives_a_crash() {
    for fsync in [false, true] {
        let dir = tempfile::tempdir().expect("tempdir");
        let backend = seeded().await;
        let (engine, a_ino) = kept_with_the_drives_content(&backend, dir.path()).await;
        let (handle, _) = engine.open_file(a_ino, WRITE).expect("open");
        engine
            .write(handle, 0, b"HELLO".to_vec())
            .await
            .expect("write");
        if fsync {
            engine.fsync(a_ino).await.expect("fsync");
        } else {
            // What the FUSE layer waits for before it answers.
            engine.store.flush().await.expect("commit");
        }
        engine.store.crash();
        let _ = engine.shutdown().await;

        let (engine, _inval) = open(&backend, dir.path()).await;
        assert_eq!(
            read_file(&engine, a_ino).await,
            b"HELLO world",
            "fsync {fsync}"
        );
        engine.shutdown().await.expect("shutdown");
    }
}

/// D151 review round 2: an upload of a kept file stages it from the
/// revision without making the staging its content until all of it is in
/// the staging, on disk: while the upload waits for the revision's blocks
/// the row keeps naming the revision, so losing the staging files (a power
/// loss) leaves the file reading the revision, not empty. Review round 4:
/// once the staging is recorded complete, the file is staged and its row
/// says so.
#[tokio::test]
async fn a_kept_files_upload_leaves_its_row_naming_the_revision_until_complete() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, a_ino) = kept_with_the_drives_content(&backend, dir.path()).await;
    backend.inject_failure(
        pdmount_backend::fake::FakeOp::FetchBlock,
        BackendError::Transient("blocks unavailable".into()),
    );
    assert!(engine.snapshot_content(a_ino).await.is_err(), "no blocks");
    assert!(engine.staged_entry(a_ino).is_some(), "staged by the upload");
    assert!(!holds_its_content(&engine, a_ino));
    // Any change may write the row meanwhile; it is committed.
    engine.persist(&[a_ino]);
    engine.store.flush().await.expect("commit");
    engine.store.crash();
    let _ = engine.shutdown().await;
    let staging = dir.path().join("staging");
    for name in [a_ino.to_string(), format!("{a_ino}.state")] {
        let _ = std::fs::remove_file(staging.join(name));
    }

    let (engine, _inval) = open(&backend, dir.path()).await;
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    // All of it in the staging: recorded, staged, and so is the row.
    let (path, _, _) = engine.snapshot_content(a_ino).await.expect("snapshot");
    let _ = std::fs::remove_file(path);
    assert!(recorded_complete(&engine, a_ino));
    let content = engine
        .tree
        .read()
        .get(a_ino)
        .map(|node| node.content.clone());
    assert_eq!(content, Some(Content::Staged));
    let row = engine.tree.read().row(a_ino).expect("row");
    assert!(row.kept_content.is_none(), "the row no longer names it");
    engine.shutdown().await.expect("shutdown");
}

/// A kept file (as in [`kept_with_the_drives_content`]) whose upload
/// staged all of its revision and then parked (quota exceeded); the
/// engine running.
async fn kept_and_parked_after_staging(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, Ino) {
    let (engine, a_ino) = kept_with_the_drives_content(backend, dir).await;
    backend.inject_failure(
        pdmount_backend::fake::FakeOp::UploadNew,
        BackendError::QuotaExceeded,
    );
    engine.start_background();
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!(counts.parked, 1);
    assert!(holds_its_content(&engine, a_ino), "staged by the upload");
    (engine, a_ino)
}

/// Whether the staging of `ino` records that it holds all of a revision.
fn recorded_complete(engine: &Engine, ino: Ino) -> bool {
    engine
        .staged_entry(ino)
        .is_some_and(|staged| staged.lock().complete().is_some())
}

/// D151 review round 3: the staging a kept file's upload made holds all
/// of its revision; the upload parks. A restart (clean) keeps it: after
/// the trash is emptied and the block cache is gone, the file still reads
/// its content, and its upload carries it.
#[tokio::test]
async fn a_kept_files_upload_staging_survives_a_restart_after_the_trash_is_emptied() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, a_ino) = kept_and_parked_after_staging(&backend, dir.path()).await;
    assert!(recorded_complete(&engine, a_ino));
    engine.shutdown().await.expect("shutdown");
    let _ = std::fs::remove_dir_all(dir.path().join("blocks"));
    trash_emptied(&backend);

    let (engine, _inval) = open(&backend, dir.path()).await;
    assert!(engine.staged_entry(a_ino).is_some(), "kept");
    assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    engine.start_background();
    engine.journal.retry(&[a_ino]);
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"hello world");
    assert_eq!(tree["/docs/a.txt"].mode, Some(0o640));
    engine.shutdown().await.expect("shutdown");
}

/// D151 review round 3: the record survives a crash of the daemon (the
/// row still naming the revision: review round 4, a crash before the row
/// marking the file staged was committed); a sidecar without it (a power
/// loss before the record reached the disk), or with a record of another
/// generation or revision than the row's, is dropped as before: the file
/// reads the revision. Review round 4: a staging kept so has its row
/// stored as staged before the start serves anything.
#[tokio::test]
async fn a_staging_is_kept_at_the_start_only_when_recorded_complete() {
    for case in ["recorded", "missing", "generation", "revision"] {
        let recorded = case == "recorded";
        let dir = tempfile::tempdir().expect("tempdir");
        let backend = seeded().await;
        let (engine, a_ino) = kept_and_parked_unstored(&backend, dir.path()).await;
        let _ = engine.shutdown().await;
        let sidecar = dir.path().join("staging").join(format!("{a_ino}.state"));
        let mut json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&sidecar).expect("sidecar")).expect("json");
        let complete = json.get_mut("complete").expect("recorded");
        match case {
            "missing" => {
                json.as_object_mut().expect("object").remove("complete");
            }
            "generation" => {
                let content_gen = complete["content_gen"].as_u64().expect("generation");
                complete["content_gen"] = (content_gen + 1).into();
            }
            "revision" => complete["rev"] = "another-revision".into(),
            _ => {}
        }
        std::fs::write(&sidecar, serde_json::to_vec(&json).expect("json")).expect("write");

        let (engine, _inval) = open(&backend, dir.path()).await;
        assert_eq!(engine.staged_entry(a_ino).is_some(), recorded, "{case}");
        let content = engine
            .tree
            .read()
            .get(a_ino)
            .map(|node| node.content.clone());
        assert_eq!(
            matches!(content, Some(Content::Remote { .. })),
            !recorded,
            "{case}"
        );
        let stored_link = stored_content_link(&engine, a_ino);
        assert_eq!(stored_link.is_none(), recorded, "{case}: the stored row");
        assert_eq!(engine.getattr(a_ino).expect("getattr").size, 11);
        assert_eq!(read_file(&engine, a_ino).await, b"hello world");
        engine.shutdown().await.expect("shutdown");
    }
}

/// D151 review round 3: a write or a truncate to a kept file whose upload
/// staged it, before or after a restart that kept that staging, survives
/// a crash of the daemon after its answer; the trash emptied meanwhile.
#[tokio::test]
async fn a_change_after_a_kept_files_upload_staging_survives_a_crash() {
    for (truncate, restart) in [(false, false), (true, false), (false, true), (true, true)] {
        let dir = tempfile::tempdir().expect("tempdir");
        let backend = seeded().await;
        let (mut engine, a_ino) = kept_and_parked_after_staging(&backend, dir.path()).await;
        if restart {
            engine.shutdown().await.expect("shutdown");
            engine = open(&backend, dir.path()).await.0;
        } else {
            // The change would upload otherwise.
            engine.journal.hold_all("held by the test");
        }
        trash_emptied(&backend);
        if truncate {
            let change = SetAttr {
                size: Some(5),
                ..SetAttr::default()
            };
            engine.setattr(a_ino, &change).expect("truncate");
        } else {
            let (handle, _) = engine.open_file(a_ino, WRITE).expect("open");
            engine
                .write(handle, 0, b"HELLO".to_vec())
                .await
                .expect("write");
        }
        // What the FUSE layer waits for before it answers.
        engine.store.flush().await.expect("commit");
        engine.store.crash();
        let _ = engine.shutdown().await;
        let _ = std::fs::remove_dir_all(dir.path().join("blocks"));

        let (engine, _inval) = open(&backend, dir.path()).await;
        let want: &[u8] = if truncate { b"hello" } else { b"HELLO world" };
        assert_eq!(
            read_file(&engine, a_ino).await,
            want,
            "truncate {truncate}, restart {restart}"
        );
        engine.shutdown().await.expect("shutdown");
    }
}

/// As [`kept_and_parked_after_staging`], but no row is committed from the
/// start of the engine on (a stop before the row marking the file staged
/// was committed): the stored row still names the revision, the staging's
/// sidecar records it complete.
async fn kept_and_parked_unstored(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, Ino) {
    let (engine, a_ino) = kept_with_the_drives_content(backend, dir).await;
    engine.store.crash();
    backend.inject_failure(
        pdmount_backend::fake::FakeOp::UploadNew,
        BackendError::QuotaExceeded,
    );
    engine.start_background();
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!(counts.parked, 1);
    assert!(recorded_complete(&engine, a_ino), "recorded by the upload");
    (engine, a_ino)
}

/// D151 review round 4: once the upload recorded the staging complete, the
/// file is staged and reads its staging before any restart: the trash
/// emptied, the content is still there. Its row says staged.
#[tokio::test]
async fn a_kept_file_reads_its_complete_staging_before_a_restart() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, a_ino) = kept_and_parked_after_staging(&backend, dir.path()).await;
    trash_emptied(&backend);
    let content = engine
        .tree
        .read()
        .get(a_ino)
        .map(|node| node.content.clone());
    assert_eq!(content, Some(Content::Staged));
    assert_eq!(read_file(&engine, a_ino).await, b"hello world");
    engine.store.flush().await.expect("commit");
    let stored_link = stored_content_link(&engine, a_ino);
    assert_eq!(stored_link, None, "the stored row no longer names it");
    engine.shutdown().await.expect("shutdown");
}

/// D151 review round 4 (the reviewer's probe A): after a restart, an
/// appending write to a kept file whose upload staged it is answered, then
/// the daemon crashes; the trash emptied, the next start reads all of it.
#[tokio::test]
async fn an_append_after_a_restart_survives_a_crash() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, a_ino) = kept_and_parked_after_staging(&backend, dir.path()).await;
    engine.shutdown().await.expect("shutdown");
    let engine = open(&backend, dir.path()).await.0;
    trash_emptied(&backend);
    let (handle, _) = engine.open_file(a_ino, WRITE).expect("open");
    engine
        .write(handle, 11, b"!!".to_vec())
        .await
        .expect("write");
    // What the FUSE layer waits for before it answers.
    engine.store.flush().await.expect("commit");
    engine.store.crash();
    let _ = engine.shutdown().await;
    let _ = std::fs::remove_dir_all(dir.path().join("blocks"));

    let (engine, _inval) = open(&backend, dir.path()).await;
    assert_eq!(read_file(&engine, a_ino).await, b"hello world!!");
    engine.shutdown().await.expect("shutdown");
}

/// D151 review round 4 (the reviewer's probe B): no restart; an appending
/// write not answered yet, then a crash. The next start reads the content
/// with the write in it (the staging holds it).
#[tokio::test]
async fn an_unanswered_append_after_the_record_survives_a_crash() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, a_ino) = kept_and_parked_after_staging(&backend, dir.path()).await;
    engine.journal.hold_all("held by the test");
    trash_emptied(&backend);
    engine.store.crash();
    let (handle, _) = engine.open_file(a_ino, WRITE).expect("open");
    engine
        .write(handle, 11, b"!!".to_vec())
        .await
        .expect("write");
    let _ = engine.shutdown().await;
    let _ = std::fs::remove_dir_all(dir.path().join("blocks"));

    let (engine, _inval) = open(&backend, dir.path()).await;
    assert_eq!(read_file(&engine, a_ino).await, b"hello world!!");
    engine.shutdown().await.expect("shutdown");
}

/// D151 review round 4: the stop came after the record but before the row
/// marking the file staged was committed, so the stored row still names
/// the revision. An append or a truncate (both change the size), before or
/// after a restart, not answered, then a crash: the next start keeps the
/// staging (its record matches the row's revision and generation; its
/// size is the change's) and reads the change. A restart that keeps it
/// stores the row as staged before anything is served.
#[tokio::test]
async fn a_size_change_after_the_record_survives_a_crash_before_the_row() {
    for (truncate, restart) in [(false, false), (true, false), (false, true), (true, true)] {
        let dir = tempfile::tempdir().expect("tempdir");
        let backend = seeded().await;
        let (mut engine, a_ino) = kept_and_parked_unstored(&backend, dir.path()).await;
        if restart {
            let _ = engine.shutdown().await;
            engine = open(&backend, dir.path()).await.0;
            assert!(engine.staged_entry(a_ino).is_some(), "kept");
        } else {
            engine.journal.hold_all("held by the test");
        }
        trash_emptied(&backend);
        engine.store.crash();
        if truncate {
            let change = SetAttr {
                size: Some(5),
                ..SetAttr::default()
            };
            engine.setattr(a_ino, &change).expect("truncate");
        } else {
            let (handle, _) = engine.open_file(a_ino, WRITE).expect("open");
            engine
                .write(handle, 11, b"!!".to_vec())
                .await
                .expect("write");
        }
        let _ = engine.shutdown().await;
        let _ = std::fs::remove_dir_all(dir.path().join("blocks"));

        let (engine, _inval) = open(&backend, dir.path()).await;
        let want: &[u8] = if truncate { b"hello" } else { b"hello world!!" };
        assert_eq!(
            read_file(&engine, a_ino).await,
            want,
            "truncate {truncate}, restart {restart}"
        );
        engine.shutdown().await.expect("shutdown");
    }
}

/// D151 review round 3: `p/build/` local-only by an anchored rule, the
/// uploaded `docs` moved into it and edited there (not planned); `p`
/// renamed to `q`, so `q/build` is no longer local-only: what is below it
/// is queued again, and the edit and the move upload without a restart.
#[tokio::test]
async fn an_ancestor_rename_that_ends_a_local_only_folder_queues_what_is_below() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, _docs_link) = listed_lazy(&backend, dir.path()).await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine.start_background();
    write_file(&engine, ROOT_INO, ".pdignore", b"p/build/\n");
    let p = engine.mkdir(ROOT_INO, b"p", 0o755).expect("mkdir p").ino;
    eventually("the ignore rules", || engine.is_ignored(p, "build", true)).await;
    settle(&engine).await;
    let build = engine.mkdir(p, b"build", 0o755).expect("mkdir build").ino;
    assert!(is_local_only(&engine, build));
    engine
        .rename(ROOT_INO, b"docs", build, b"docs", RenameMode::Replace)
        .expect("rename in");
    overwrite(&engine, a_ino, b"edited locally");
    settle(&engine).await;
    assert_eq!(
        fake_tree(&backend).await["/docs/a.txt"].content,
        b"hello world"
    );
    engine
        .rename(ROOT_INO, b"p", ROOT_INO, b"q", RenameMode::Replace)
        .expect("rename p");
    assert!(!is_local_only(&engine, build), "q/build is not matched");
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/q/build/docs/a.txt"].content, b"edited locally");
    assert!(!tree.contains_key("/docs/a.txt"));
    let state = engine.xattr(a_ino, "user.pdmount.state").expect("state");
    assert_eq!(state.as_deref(), Some("clean"));
    engine.shutdown().await.expect("shutdown");
}

/// D151 review round 3: the mirror case. `q/build/` matches only once `p`
/// is renamed to `q`; `p/build` is not on the drive yet (the queue held)
/// and holds the uploaded `docs`, whose `a.txt` the conflict rule kept
/// with the drive's content. The rename makes `build` local-only, and
/// `a.txt`, now inside it, has its revision fetched at once, not at the
/// next start. A `!` rule keeps `a.txt` itself from matching, so the
/// rename does not reclassify it (otherwise a rule matches what is below
/// the folders it matches).
#[tokio::test]
async fn an_ancestor_rename_that_makes_a_local_only_folder_fetches_a_kept_file_below() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine.start_background();
    write_file(
        &engine,
        ROOT_INO,
        ".pdignore",
        b"q/build/\n!q/build/docs/a.txt\n*.log\n",
    );
    eventually("the ignore rules", || {
        engine.is_ignored(ROOT_INO, "x.log", false)
    })
    .await;
    settle(&engine).await;
    engine
        .journal
        .hold_all(crate::engine::rights::NO_WRITE_ACCESS);
    let p = engine.mkdir(ROOT_INO, b"p", 0o755).expect("mkdir p").ino;
    let build = engine.mkdir(p, b"build", 0o755).expect("mkdir build").ino;
    assert!(!is_local_only(&engine, build));
    engine
        .rename(ROOT_INO, b"docs", build, b"docs", RenameMode::Replace)
        .expect("rename in");
    let chmod = SetAttr {
        mode: Some(0o640),
        ..SetAttr::default()
    };
    engine.setattr(a_ino, &chmod).expect("chmod");
    backend
        .trash(std::slice::from_ref(&a.link_id))
        .await
        .expect("trash");
    engine.sync_events().await.expect("events");
    assert!(remote_of(&engine, a_ino).is_none(), "a.txt kept");
    assert!(remote_of(&engine, docs).is_some(), "docs uploaded");
    assert!(
        remote_of(&engine, build).is_none(),
        "build not on the drive"
    );
    assert!(engine.staged_entry(a_ino).is_none(), "the drive's content");
    engine
        .rename(ROOT_INO, b"p", ROOT_INO, b"q", RenameMode::Replace)
        .expect("rename p");
    assert!(is_local_only(&engine, build), "q/build is matched");
    eventually("the content in the staging", || {
        holds_its_content(&engine, a_ino)
    })
    .await;
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn m6_remote_folder_delete_resurrects_a_minimal_chain() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let sub = backend
        .create_folder(&docs_link, "sub", UNIX_EPOCH)
        .await
        .expect("sub");
    let deep = backend
        .create_folder(&sub, "deep", UNIX_EPOCH)
        .await
        .expect("deep");
    backend
        .upload_new(
            &sub,
            "clean.txt",
            UploadSource::Bytes(Bytes::from_static(b"clean")),
            meta(),
        )
        .await
        .expect("upload");
    let _ = deep;

    let (engine, mut inval) = open_with(&backend, dir.path(), lazy_config()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list root");
    let docs = found(hot(|| engine.lookup(ROOT_INO, b"docs")).expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let sub_ino = found(hot(|| engine.lookup(docs, b"sub")).expect("lookup")).ino;
    engine.ensure_listed(sub_ino).await.expect("list sub");
    let deep_ino = found(hot(|| engine.lookup(sub_ino, b"deep")).expect("lookup")).ino;
    engine.ensure_listed(deep_ino).await.expect("list deep");
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    let clean_ino = found(hot(|| engine.lookup(sub_ino, b"clean.txt")).expect("lookup")).ino;
    write_file(&engine, docs, "new.txt", b"new");
    let x = write_file(&engine, deep_ino, "x", b"deep content");
    while inval.try_recv().is_ok() {}

    backend.trash(&[docs_link]).await.expect("trash");
    engine.sync_events().await.expect("events");

    let sent: Vec<Invalidation> = std::iter::from_fn(|| inval.try_recv().ok()).collect();
    for (parent, child, name) in [(docs, a_ino, "a.txt"), (sub_ino, clean_ino, "clean.txt")] {
        assert!(
            sent.contains(&Invalidation::Delete {
                parent,
                child,
                name: name.into()
            }),
            "{name} should be removed: {sent:?}"
        );
    }
    {
        let tree = engine.tree.read();
        assert!(tree.get(a_ino).is_none_or(|n| !n.attached));
        assert!(tree.get(clean_ino).is_none_or(|n| !n.attached));
        for ino in [docs, sub_ino, deep_ino, x] {
            let node = tree.get(ino).expect("kept");
            assert!(
                node.attached && node.remote.is_none(),
                "{ino} is created again"
            );
        }
        tree.check_invariants().expect("consistent");
    }
    assert_eq!(kinds(&engine), [ConflictKind::RemoteDeleteLocalEdit]);

    engine.start_background();
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    let paths: Vec<&str> = tree.keys().map(String::as_str).collect();
    assert_eq!(
        paths,
        [
            "/docs",
            "/docs/new.txt",
            "/docs/sub",
            "/docs/sub/deep",
            "/docs/sub/deep/x",
            "/top.bin"
        ]
    );
    assert_eq!(tree["/docs/sub/deep/x"].content, b"deep content");
}

#[tokio::test]
async fn remote_delete_wins_over_a_local_clean_rename() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine
        .rename(docs, b"a.txt", docs, b"renamed.txt", RenameMode::Replace)
        .expect("rename");

    backend.trash(&[a.link_id]).await.expect("trash");
    engine.sync_events().await.expect("events");
    for name in [&b"a.txt"[..], b"renamed.txt"] {
        assert_eq!(
            hot(|| engine.lookup(docs, name)).expect("lookup"),
            Lookup::Negative
        );
    }
    let all = engine.conflicts();
    assert_eq!(kinds(&engine), [ConflictKind::RemoteDeleteLocalRename]);
    assert_eq!(all[0].ino, a_ino);
    assert_eq!(all[0].orig_name, "renamed.txt");
    engine.start_background();
    settle(&engine).await;
    assert!(!fake_tree(&backend).await.contains_key("/docs/renamed.txt"));
}

#[tokio::test]
async fn rename_rename_first_committer_wins_at_listing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    // The executor is not started: the local rename stays pending.
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine
        .rename(docs, b"a.txt", docs, b"mine.txt", RenameMode::Replace)
        .expect("rename");

    backend
        .rename(&a.link_id, None, "theirs.txt", None)
        .await
        .expect("remote rename");
    engine.sync_events().await.expect("events");
    let theirs = found(hot(|| engine.lookup(docs, b"theirs.txt")).expect("lookup"));
    assert_eq!(theirs.ino, a_ino, "the inode follows the remote name");
    assert_eq!(
        hot(|| engine.lookup(docs, b"mine.txt")).expect("lookup"),
        Lookup::Negative
    );
    let all = engine.conflicts();
    assert_eq!(kinds(&engine), [ConflictKind::RenameRename]);
    assert_eq!(all[0].orig_name, "mine.txt");
    assert!(!engine.tree.read().placement_pending(a_ino));
}

#[tokio::test]
async fn layer_one_flags_remote_newer_on_dirty_files() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let mut notices = engine.subscribe_conflicts();
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    overwrite(&engine, a_ino, b"local edit");
    assert!(!engine.tree.read().get(a_ino).expect("a").remote_newer);

    remote_revision(&backend, &a.link_id, b"remote edit").await;
    engine.sync_events().await.expect("events");
    assert!(engine.tree.read().get(a_ino).expect("a").remote_newer);
    let notice = notices.try_recv().expect("notice");
    assert_eq!((notice.id, notice.kind), (0, ConflictKind::EditEdit));
    assert_eq!(notice.path.as_deref(), Some("/docs/a.txt"));
    assert_eq!(read_file(&engine, a_ino).await, b"local edit");
    assert!(engine.conflicts().is_empty(), "the upload registers it");

    engine.shutdown().await.expect("shutdown");
    drop(engine);
    let (engine, _inval) = open_with(&backend, dir.path(), lazy_config()).await;
    assert!(engine.tree.read().get(a_ino).expect("a").remote_newer);
}

#[tokio::test]
async fn m4_local_delete_vs_remote_edit_revives_at_listing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine.unlink(docs, b"a.txt").expect("unlink");
    assert!(engine.tree.read().get(a_ino).expect("a").deleted);

    remote_revision(&backend, &a.link_id, b"edited elsewhere").await;
    engine.sync_events().await.expect("events");
    let back = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup"));
    assert_ne!(back.ino, a_ino, "the link comes back as a new inode");
    assert_eq!(read_file(&engine, back.ino).await, b"edited elsewhere");
    let all = engine.conflicts();
    assert_eq!(kinds(&engine), [ConflictKind::LocalDeleteRemoteEdit]);
    assert_eq!((all[0].ino, all[0].other_ino), (a_ino, Some(back.ino)));
    assert_eq!(all[0].state, ConflictState::Open);
    assert!(engine.tree.read().get(a_ino).is_none_or(|n| !n.deleted));

    // Nothing trashes it now.
    engine.start_background();
    settle(&engine).await;
    assert_eq!(
        fake_tree(&backend).await["/docs/a.txt"].content,
        b"edited elsewhere"
    );
}

#[tokio::test]
async fn a_remote_rename_onto_a_locally_used_name_shows_after_the_clash() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    let local = write_file(&engine, docs, "b.txt", b"local b");

    backend
        .rename(&a.link_id, None, "b.txt", None)
        .await
        .expect("remote rename");
    engine.sync_events().await.expect("events");
    assert_eq!(
        hot(|| engine.lookup(docs, b"a.txt")).expect("lookup"),
        Lookup::Negative
    );
    let held = found(hot(|| engine.lookup(docs, b"b.txt")).expect("lookup"));
    assert_eq!(held.ino, local, "the local file keeps the name");
    assert_eq!(read_file(&engine, local).await, b"local b");
    assert!(engine.tree.read().get(a_ino).is_none_or(|n| !n.attached));

    // The local file gives way; the remote one appears at the next listing.
    engine
        .rename(docs, b"b.txt", docs, b"c.txt", RenameMode::Replace)
        .expect("rename");
    engine.list(docs).await.expect("list");
    let shown = found(hot(|| engine.lookup(docs, b"b.txt")).expect("lookup"));
    assert_ne!(shown.ino, local);
    assert_eq!(read_file(&engine, shown.ino).await, b"hello world");
    assert_eq!(
        found(hot(|| engine.lookup(docs, b"c.txt")).expect("lookup")).ino,
        local
    );
    engine.tree.read().check_invariants().expect("consistent");
}

// ---- the upload path of the conflict engine (docs/design/10-multi-device-conflicts.md §10.3, §10.4, D040) ----

#[tokio::test]
async fn m1_edit_edit_caught_by_the_pre_check() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, mut inval) = open_with(&backend, dir.path(), lazy_config()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list root");
    let docs = found(hot(|| engine.lookup(ROOT_INO, b"docs")).expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;

    // A handle opened before the split keeps writing into the copy.
    let (handle, _) = engine
        .open_file(
            a_ino,
            OpenMode {
                read: true,
                write: true,
                truncate: true,
            },
        )
        .expect("open");
    engine
        .write_local(handle, 0, b"local edit A")
        .expect("write");
    remote_revision(&backend, &a.link_id, b"remote edit B, longer").await;
    while inval.try_recv().is_ok() {}

    engine.start_background();
    engine.journal.force(a_ino);
    eventually("the conflict", || !engine.conflicts().is_empty()).await;
    let mut seen = Vec::new();
    while let Ok(invalidation) = inval.try_recv() {
        seen.push(invalidation);
    }
    for expected in [
        Invalidation::Entry {
            parent: docs,
            name: "a.txt".into(),
        },
        Invalidation::Entry {
            parent: docs,
            name: CONFLICT_COPY.into(),
        },
        Invalidation::Inode { ino: docs },
    ] {
        assert!(seen.contains(&expected), "{expected:?} not in {seen:?}");
    }
    let all = engine.conflicts();
    assert_eq!(kinds(&engine), [ConflictKind::EditEdit]);
    assert_eq!(all[0].state, ConflictState::Open);
    assert_eq!(all[0].ino, a_ino);
    assert_eq!(all[0].orig_name, "a.txt");
    assert_eq!(all[0].conflict_name.as_deref(), Some(CONFLICT_COPY));
    assert_eq!(all[0].link.as_ref(), Some(&a.link_id));

    let server = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup"));
    assert_ne!(server.ino, a_ino, "the server's version is a new inode");
    assert_eq!(all[0].other_ino, Some(server.ino));
    let copy = found(hot(|| engine.lookup(docs, CONFLICT_COPY.as_bytes())).expect("lookup"));
    assert_eq!(copy.ino, a_ino, "the edited file keeps its inode");
    assert_eq!(
        read_file(&engine, server.ino).await,
        b"remote edit B, longer"
    );

    engine.write_local(handle, 12, b"!").expect("write on");
    engine.release_file(handle);
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"remote edit B, longer");
    assert_eq!(
        tree[&format!("/docs/{CONFLICT_COPY}")].content,
        b"local edit A!"
    );
    assert_eq!(read_file(&engine, a_ino).await, b"local edit A!");
    assert_eq!(engine.conflicts().len(), 1, "one conflict, once");
    engine.tree.read().check_invariants().expect("consistent");
}

#[tokio::test]
async fn m1_identical_content_is_never_a_conflict() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    overwrite(&engine, a_ino, b"the same edit");
    remote_revision(&backend, &a.link_id, b"the same edit").await;

    engine.start_background();
    settle(&engine).await;
    assert!(engine.conflicts().is_empty(), "{:?}", engine.conflicts());
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"the same edit");
    assert!(
        tree.keys().all(|path| !path.contains("conflict")),
        "{tree:?}"
    );
    assert_eq!(
        found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino,
        a_ino
    );
    assert!(!engine.tree.read().get(a_ino).expect("a").remote_newer);
}

#[tokio::test]
async fn m1_two_engines() {
    let dir_a = tempfile::tempdir().expect("tempdir");
    let dir_b = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (a, docs_a, _) = listed_lazy(&backend.with_client(client("pdmount-a")), dir_a.path()).await;
    let b_backend = backend.with_client(client("pdmount-b"));
    let (b, _inval) = open_device(&b_backend, dir_b.path(), config(), "dev-b").await;
    b.ensure_listed(ROOT_INO).await.expect("list root");
    let docs_b = found(hot(|| b.lookup(ROOT_INO, b"docs")).expect("lookup")).ino;
    b.ensure_listed(docs_b).await.expect("list docs");
    b.start_background();

    let a_file = found(hot(|| a.lookup(docs_a, b"a.txt")).expect("lookup")).ino;
    let b_file = found(hot(|| b.lookup(docs_b, b"a.txt")).expect("lookup")).ino;
    overwrite(&a, a_file, b"written on A");
    overwrite(&b, b_file, b"written on B!");
    settle(&b).await;

    a.start_background();
    settle(&a).await;
    assert_eq!(kinds(&a), [ConflictKind::EditEdit]);
    assert!(b.conflicts().is_empty(), "the first committer sees nothing");
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"written on B!");
    assert_eq!(
        tree[&format!("/docs/{CONFLICT_COPY}")].content,
        b"written on A"
    );

    // Both converge on the same two files.
    b.sync_events().await.expect("events b");
    a.sync_events().await.expect("events a");
    for (engine, docs) in [(&a, docs_a), (&b, docs_b)] {
        let main = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup"));
        assert_eq!(read_file(engine, main.ino).await, b"written on B!");
        let copy = found(hot(|| engine.lookup(docs, CONFLICT_COPY.as_bytes())).expect("lookup"));
        assert_eq!(read_file(engine, copy.ino).await, b"written on A");
    }
}

#[tokio::test]
async fn m2_edit_edit_interleaved_at_commit() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let a_backend = backend.with_client(client("pdmount-a"));
    let (engine, docs, docs_link) = listed_lazy(&a_backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    overwrite(&engine, a_ino, b"local edit A");

    let pause = a_backend.pause_at(FakePoint::RevisionBeforeCommit);
    engine.start_background();
    let draining = {
        let engine = Arc::clone(&engine);
        tokio::spawn(async move { engine.drain(Duration::from_secs(10)).await })
    };
    // The pre-check passed; B commits while A's revision is in flight.
    pause.reached().await;
    remote_revision(&backend, &a.link_id, b"other edit B").await;
    pause.release();
    let counts = draining.await.expect("drain");
    assert_eq!((counts.pending, counts.parked), (0, 0), "{counts:?}");

    assert_eq!(kinds(&engine), [ConflictKind::EditEdit]);
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"other edit B");
    assert_eq!(
        tree[&format!("/docs/{CONFLICT_COPY}")].content,
        b"local edit A"
    );
    let server = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup"));
    assert_ne!(server.ino, a_ino);
    assert_eq!(read_file(&engine, server.ino).await, b"other edit B");
}

#[tokio::test]
async fn remote_newer_triggers_the_upload_promptly() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    overwrite(&engine, a_ino, b"local edit");
    remote_revision(&backend, &a.link_id, b"remote edit").await;
    engine.sync_events().await.expect("events");
    assert!(engine.tree.read().get(a_ino).expect("a").remote_newer);

    // The debounce is a minute; nothing forces the upload.
    engine.start_background();
    eventually("the conflict", || !engine.conflicts().is_empty()).await;
    assert_eq!(kinds(&engine), [ConflictKind::EditEdit]);
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"remote edit");
    assert_eq!(
        tree[&format!("/docs/{CONFLICT_COPY}")].content,
        b"local edit"
    );
}

#[tokio::test]
async fn a_file_trashed_before_its_upload_is_created_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    overwrite(&engine, a_ino, b"local edit");
    // No event reaches the engine: the pre-check finds out.
    backend
        .trash(std::slice::from_ref(&a.link_id))
        .await
        .expect("trash");

    engine.start_background();
    settle(&engine).await;
    assert_eq!(kinds(&engine), [ConflictKind::RemoteDeleteLocalEdit]);
    assert_eq!(
        fake_tree(&backend).await["/docs/a.txt"].content,
        b"local edit"
    );
    assert_eq!(read_file(&engine, a_ino).await, b"local edit");
}

#[tokio::test]
async fn m7_official_app_edit_of_a_clean_file_is_adopted() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    let app = backend.with_client(official_app());
    app.upload_revision(
        &a.link_id,
        a.active_revision.as_ref().expect("rev"),
        UploadSource::Bytes(Bytes::from_static(b"edited by the app")),
        meta(),
    )
    .await
    .expect("revision");

    engine.sync_events().await.expect("events");
    assert_eq!(read_file(&engine, a_ino).await, b"edited by the app");
    assert!(engine.conflicts().is_empty());
}

#[tokio::test]
async fn m7_official_app_edit_races_a_metadata_revision_without_a_conflict() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine
        .setattr(
            a_ino,
            &SetAttr {
                mode: Some(0o640),
                ..SetAttr::default()
            },
        )
        .expect("chmod");
    // The app's edit is not known here when the metadata revision goes up.
    let app = backend.with_client(official_app());
    app.upload_revision(
        &a.link_id,
        a.active_revision.as_ref().expect("rev"),
        UploadSource::Bytes(Bytes::from_static(b"edited by the app")),
        meta(),
    )
    .await
    .expect("revision");

    engine.start_background();
    settle(&engine).await;
    assert!(engine.conflicts().is_empty(), "{:?}", engine.conflicts());
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"edited by the app");
    assert_eq!(tree["/docs/a.txt"].mode, Some(0o640), "the chmod went up");
    assert_eq!(read_file(&engine, a_ino).await, b"edited by the app");
    assert_eq!(engine.getattr(a_ino).expect("attr").perm, 0o640);
}

#[tokio::test]
async fn identical_content_without_a_claimed_sha1_is_probed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let top = remote_child(
        &backend,
        &backend.root().await.expect("root").link_id,
        "top.bin",
    )
    .await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    let top_ino = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;
    let app = backend.with_client(official_app());
    for (node, content) in [(&a, &b"same bytes"[..]), (&top, &b"abcdefghij"[..])] {
        app.upload_revision(
            &node.link_id,
            node.active_revision.as_ref().expect("rev"),
            UploadSource::Bytes(Bytes::copy_from_slice(content)),
            meta(),
        )
        .await
        .expect("revision");
    }
    assert_eq!(
        backend
            .get_nodes(std::slice::from_ref(&a.link_id))
            .await
            .expect("get")[0]
            .as_ref()
            .expect("a")
            .sha1,
        None
    );

    // Same bytes as the app's: no conflict. Same size, other bytes: one.
    overwrite(&engine, a_ino, b"same bytes");
    overwrite(&engine, top_ino, b"ABCDEFGHIJ");
    engine.start_background();
    settle(&engine).await;
    assert_eq!(kinds(&engine), [ConflictKind::EditEdit]);
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"same bytes");
    assert_eq!(tree["/top.bin"].content, b"abcdefghij");
    assert_eq!(
        tree["/top (conflict dev-a 2026-10-22 10-00-00 UTC).bin"].content,
        b"ABCDEFGHIJ"
    );
}

// ---- create/create (docs/design/10-multi-device-conflicts.md §10.6, M7) ----

#[tokio::test]
async fn m7_same_name_files_on_two_devices_keep_both() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let own = write_file(&engine, docs, "new.txt", b"written on A");
    remote_file(&backend, &docs_link, "new.txt", b"written on B").await;

    engine.start_background();
    settle(&engine).await;
    assert_eq!(kinds(&engine), [ConflictKind::CreateCreate]);
    let copy = conflict_name("new", ".txt");
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/new.txt"].content, b"written on B");
    assert_eq!(tree[&format!("/docs/{copy}")].content, b"written on A");

    let all = engine.conflicts();
    assert_eq!(all[0].state, ConflictState::Open);
    assert_eq!(all[0].ino, own);
    assert_eq!(all[0].orig_name, "new.txt");
    assert_eq!(all[0].conflict_name.as_deref(), Some(copy.as_str()));
    let server = found(hot(|| engine.lookup(docs, b"new.txt")).expect("lookup"));
    assert_ne!(server.ino, own, "the server's file is a new inode");
    assert_eq!(all[0].other_ino, Some(server.ino));
    assert_eq!(read_file(&engine, server.ino).await, b"written on B");
    let mine = found(hot(|| engine.lookup(docs, copy.as_bytes())).expect("lookup"));
    assert_eq!(mine.ino, own, "the local file keeps its inode");
    assert_eq!(read_file(&engine, own).await, b"written on A");
    engine.tree.read().check_invariants().expect("consistent");
}

#[tokio::test]
async fn m7_same_name_identical_files_merge_silently() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let own = write_file(&engine, docs, "new.txt", b"the same bytes");
    remote_file(&backend, &docs_link, "new.txt", b"the same bytes").await;
    let remote = remote_child(&backend, &docs_link, "new.txt").await;

    engine.start_background();
    settle(&engine).await;
    assert!(engine.conflicts().is_empty(), "{:?}", engine.conflicts());
    let tree = fake_tree(&backend).await;
    assert!(
        tree.keys().all(|path| !path.contains("conflict")),
        "{tree:?}"
    );
    assert_eq!(tree["/docs/new.txt"].content, b"the same bytes");
    let created = backend
        .changes()
        .iter()
        .filter(|c| matches!(c, FakeChange::CreatedFile { name, .. } if name == "new.txt"))
        .count();
    assert_eq!(created, 1, "nothing was created a second time");
    let attr = found(hot(|| engine.lookup(docs, b"new.txt")).expect("lookup"));
    assert_eq!(attr.ino, own);
    assert_eq!(
        engine.tree.read().get(own).and_then(|n| n.link().cloned()),
        Some(remote.link_id)
    );
    assert_eq!(read_file(&engine, own).await, b"the same bytes");
}

#[tokio::test]
async fn m7_same_name_folders_merge_recursively() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    // Both devices made proj/ and proj/sub/, with different files in them.
    let proj = engine.mkdir(docs, b"proj", 0o755).expect("mkdir");
    write_file(&engine, proj.ino, "a.txt", b"from A");
    let sub = engine.mkdir(proj.ino, b"sub", 0o755).expect("mkdir sub");
    write_file(&engine, sub.ino, "y.txt", b"y from A");
    let remote_proj = remote_folder(&backend, &docs_link, "proj").await;
    remote_file(&backend, &remote_proj, "b.txt", b"from B").await;
    let remote_sub = remote_folder(&backend, &remote_proj, "sub").await;
    remote_file(&backend, &remote_sub, "x.txt", b"x from B").await;

    engine.start_background();
    settle(&engine).await;
    assert!(engine.conflicts().is_empty(), "{:?}", engine.conflicts());
    let tree = fake_tree(&backend).await;
    for (path, content) in [
        ("/docs/proj/a.txt", &b"from A"[..]),
        ("/docs/proj/b.txt", b"from B"),
        ("/docs/proj/sub/x.txt", b"x from B"),
        ("/docs/proj/sub/y.txt", b"y from A"),
    ] {
        assert_eq!(tree[path].content, content, "{path}");
    }
    assert!(
        tree.keys().all(|path| !path.contains("conflict")),
        "{tree:?}"
    );
    let folders = backend
        .changes()
        .iter()
        .filter(|c| matches!(c, FakeChange::CreatedFolder { name, .. } if name == "proj"))
        .count();
    assert_eq!(folders, 1, "no second proj/");

    // The merged folder shows the other device's files.
    eventually("the merged listing", || {
        matches!(
            hot(|| engine.lookup(proj.ino, b"b.txt")),
            Ok(Lookup::Found(_))
        )
    })
    .await;
    engine.tree.read().check_invariants().expect("consistent");
}

#[tokio::test]
async fn a_folder_and_a_file_with_one_name_keep_both() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    // A: a folder where B has a file, and a file where B has a folder.
    let folder = engine.mkdir(docs, b"one", 0o755).expect("mkdir");
    write_file(&engine, folder.ino, "inside.txt", b"inside");
    let file = write_file(&engine, docs, "two", b"a file");
    remote_file(&backend, &docs_link, "one", b"B's file").await;
    let remote_two = remote_folder(&backend, &docs_link, "two").await;
    remote_file(&backend, &remote_two, "theirs.txt", b"theirs").await;

    engine.start_background();
    settle(&engine).await;
    let mut seen = kinds(&engine);
    seen.dedup();
    assert_eq!(seen, [ConflictKind::CreateCreate]);
    assert_eq!(engine.conflicts().len(), 2);
    let tree = fake_tree(&backend).await;
    let one = conflict_name("one", "");
    let two = conflict_name("two", "");
    assert_eq!(tree["/docs/one"].content, b"B's file");
    assert_eq!(tree[&format!("/docs/{one}/inside.txt")].content, b"inside");
    assert_eq!(tree[&format!("/docs/{two}")].content, b"a file");
    assert_eq!(tree["/docs/two/theirs.txt"].content, b"theirs");
    let moved = found(hot(|| engine.lookup(docs, one.as_bytes())).expect("lookup"));
    assert_eq!(moved.ino, folder.ino);
    let own = found(hot(|| engine.lookup(docs, two.as_bytes())).expect("lookup"));
    assert_eq!(own.ino, file);
    engine.tree.read().check_invariants().expect("consistent");
}

#[tokio::test]
async fn a_local_only_file_yields_its_name_at_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    write_file(&engine, ROOT_INO, ".pdignore", b"*.log\n");
    eventually("the ignore rules", || {
        engine.is_ignored(ROOT_INO, "x.log", false)
    })
    .await;
    let own = write_file(&engine, ROOT_INO, "debug.log", b"local noise");
    settle(&engine).await;
    let root = backend.root().await.expect("root").link_id;
    remote_file(&backend, &root, "debug.log", b"remote log").await;

    // The next listing shows the remote file; the local one moves aside.
    engine.list(ROOT_INO).await.expect("list");
    let remote = found(hot(|| engine.lookup(ROOT_INO, b"debug.log")).expect("lookup"));
    assert_ne!(remote.ino, own);
    assert_eq!(read_file(&engine, remote.ino).await, b"remote log");
    let name = conflict_name("debug", ".log");
    let local = found(hot(|| engine.lookup(ROOT_INO, name.as_bytes())).expect("lookup"));
    assert_eq!(local.ino, own);
    assert_eq!(read_file(&engine, own).await, b"local noise");
    assert_eq!(kinds(&engine), [ConflictKind::NameTaken]);
    settle(&engine).await;
    assert!(!fake_tree(&backend).await.contains_key(&format!("/{name}")));

    // keep-remote would wait for an upload that never comes, and the copy
    // would never reach the trash: refused at once.
    let error = tokio::time::timeout(
        Duration::from_secs(5),
        engine.conflict_resolve(&format!("/{name}"), Resolution::KeepRemote),
    )
    .await
    .expect("answers at once")
    .expect_err("refused");
    assert!(error.to_string().contains("local-only"), "{error}");
    assert_eq!(read_file(&engine, own).await, b"local noise");
}

#[tokio::test]
async fn a_new_file_in_a_folder_trashed_remotely_is_created_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    write_file(&engine, docs, "new.txt", b"written on A");
    // No event reaches the engine: the upload finds out.
    backend
        .trash(std::slice::from_ref(&docs_link))
        .await
        .expect("trash docs");

    engine.start_background();
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/new.txt"].content, b"written on A");
}
