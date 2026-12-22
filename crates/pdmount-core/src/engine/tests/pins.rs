//! Pins (docs/design/05-low-latency.md §5.3, D060).

use super::support::*;

// ---- pins (docs/design/05-low-latency.md §5.3, D060) ----

#[tokio::test]
async fn a_pinned_folder_is_listed_fetched_and_survives_gc_and_wipe() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    let docs = backend
        .list_children(&root)
        .await
        .expect("list")
        .into_iter()
        .find(|node| node.name == "docs")
        .expect("docs")
        .link_id;
    let sub = backend
        .create_folder(&docs, "sub", UNIX_EPOCH)
        .await
        .expect("mkdir");
    backend
        .upload_new(
            &sub,
            "deep.txt",
            UploadSource::Bytes(Bytes::from_static(b"deep content")),
            meta(),
        )
        .await
        .expect("upload");
    let engine = pinning(&backend, dir.path()).await;
    engine.pin_set("/docs").await.expect("pin");
    pin_complete(&engine, "/docs").await;
    let pins = engine.pin_list().await.expect("list");
    assert_eq!(pins[0].files, 2);
    assert_eq!(pins[0].total_bytes, 11 + 12);
    let summary = engine.pin_summary().await.expect("summary").expect("pins");
    assert_eq!((summary.paths, summary.fetched_bytes), (1, 23));
    let pinned = pinned_bytes(&engine);
    assert!(pinned > 23);
    assert_eq!(engine.cache_stats().bytes, 0, "not counted against the cap");
    engine.cache_gc(Some(0)).await.expect("gc");
    engine.cache_wipe(None).await.expect("wipe");
    engine.cache_wipe(Some("/docs")).await.expect("wipe");
    assert_eq!(pinned_bytes(&engine), pinned);
    // A file outside the pin is not fetched.
    assert_eq!(engine.cache_stats().blocks, 3 + 3);
}

#[tokio::test]
async fn unpin_makes_blocks_evictable() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = pinning(&backend, dir.path()).await;
    engine.pin_set("/top.bin").await.expect("pin");
    pin_complete(&engine, "/top.bin").await;
    assert!(pinned_bytes(&engine) > 0);
    engine.cache_gc(Some(0)).await.expect("gc");
    assert!(pinned_bytes(&engine) > 0);
    engine.pin_unset("/top.bin").await.expect("unpin");
    eventually("the unpin", || pinned_bytes(&engine) == 0).await;
    assert!(engine.pin_list().await.expect("list").is_empty());
    assert!(engine.pin_summary().await.expect("summary").is_none());
    assert!(engine.cache_gc(Some(0)).await.expect("gc").blocks > 0);
    let not_pinned = engine.pin_unset("/top.bin").await.expect_err("not pinned");
    assert!(
        not_pinned.to_string().contains("not pinned"),
        "{not_pinned}"
    );
}

#[tokio::test]
async fn unpin_inside_a_pinned_folder_names_the_pin() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = pinning(&backend, dir.path()).await;
    engine.pin_set("/docs").await.expect("pin");
    let error = engine.pin_unset("/docs/a.txt").await.expect_err("inside");
    assert!(
        error.to_string().contains("pinned through /docs"),
        "{error}"
    );
}

#[tokio::test]
async fn a_new_remote_revision_of_a_pinned_file_is_fetched_and_the_old_one_let_go() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = pinning(&backend, dir.path()).await;
    engine.sync_events().await.expect("cursor");
    engine.pin_set("/top.bin").await.expect("pin");
    pin_complete(&engine, "/top.bin").await;
    let file = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup"));
    let (link, old) = {
        let tree = engine.tree.read();
        let remote = tree
            .get(file.ino)
            .and_then(|n| n.remote.clone())
            .expect("remote");
        (remote.link, remote.rev.expect("rev"))
    };
    let new = backend
        .upload_revision(
            &link,
            &old,
            UploadSource::Bytes(Bytes::from_static(b"a newer revision")),
            meta(),
        )
        .await
        .expect("revision");
    engine.sync_events().await.expect("events");
    pin_complete(&engine, "/top.bin").await;
    assert!(engine.cache.on_disk(&BlockKey::new(&link, &new, 1)));
    // Only the old revision's blocks can go.
    let wiped = engine.cache_gc(Some(0)).await.expect("gc");
    assert_eq!(wiped.blocks, 3);
    assert!(!engine.cache.on_disk(&BlockKey::new(&link, &old, 1)));
    assert!(engine.cache.on_disk(&BlockKey::new(&link, &new, 1)));
}

#[tokio::test]
async fn our_own_upload_stays_pinned_without_a_download() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = {
        let engine = running(&backend, dir.path()).await;
        engine.gate.set_interval(Duration::ZERO);
        engine
    };
    engine.pin_set("/docs").await.expect("pin");
    pin_complete(&engine, "/docs").await;
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup"));
    write_file(&engine, docs.ino, "new.txt", b"local content");
    settle(&engine).await;
    let before_upload = pinned_bytes(&engine);
    eventually("the upload's blocks pinned", || {
        pinned_bytes(&engine) > before_upload
    })
    .await;
    let calls = |engine: &Engine| {
        backend_calls(engine)
            .into_iter()
            .find(|(name, _)| *name == "fetch_block")
            .map_or(0, |(_, count)| count)
    };
    let before = calls(&engine);
    engine.cache_gc(Some(0)).await.expect("gc");
    let pins = engine.pin_list().await.expect("list");
    assert_eq!(pins[0].files, 2);
    assert_eq!(pins[0].fetched_bytes, 11 + 13);
    assert_eq!(calls(&engine), before);
}

#[tokio::test]
async fn a_pin_survives_a_restart_and_resumes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let pinned;
    {
        let (engine, _inval) = open(&backend, dir.path()).await;
        // No task yet: nothing is fetched before the restart.
        engine.pin_set("/top.bin").await.expect("pin");
        assert_eq!(pinned_bytes(&engine), 0);
        engine.shutdown().await.expect("shutdown");
    }
    {
        let engine = pinning(&backend, dir.path()).await;
        pin_complete(&engine, "/top.bin").await;
        pinned = pinned_bytes(&engine);
        assert!(pinned > 0);
        engine.store.flush().await.expect("flush");
        engine.shutdown().await.expect("shutdown");
    }
    let (engine, _inval) = open(&backend, dir.path()).await;
    assert_eq!(pinned_bytes(&engine), pinned, "pin = 1 read back");
}

#[tokio::test]
async fn a_rename_out_of_a_pinned_folder_unpins_and_one_in_pins() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = pinning(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup"));
    engine.ensure_listed(docs.ino).await.expect("list");
    engine.pin_set("/docs").await.expect("pin");
    pin_complete(&engine, "/docs").await;
    assert!(pinned_bytes(&engine) > 0);
    engine
        .rename(
            docs.ino,
            b"a.txt",
            ROOT_INO,
            b"out.txt",
            RenameMode::Replace,
        )
        .expect("out");
    eventually("the move out", || pinned_bytes(&engine) == 0).await;
    engine
        .rename(
            ROOT_INO,
            b"top.bin",
            docs.ino,
            b"in.bin",
            RenameMode::Replace,
        )
        .expect("in");
    pin_complete(&engine, "/docs").await;
    eventually("the move in", || pinned_bytes(&engine) > 0).await;
}

#[tokio::test]
async fn deleting_a_pinned_node_deletes_its_pin() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = pinning(&backend, dir.path()).await;
    engine.pin_set("/top.bin").await.expect("pin");
    pin_complete(&engine, "/top.bin").await;
    engine.unlink(ROOT_INO, b"top.bin").expect("unlink");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !engine.pin_list().await.expect("list").is_empty() {
        assert!(Instant::now() < deadline, "the pin stayed");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(pinned_bytes(&engine), 0);
    engine.store.flush().await.expect("flush");
    let rows: i64 = engine
        .store
        .read(|conn| conn.query_row("SELECT count(*) FROM pins", [], |row| row.get(0)))
        .expect("read");
    assert_eq!(rows, 0);
}

#[tokio::test]
async fn an_atomic_save_keeps_the_pin() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = pinning(&backend, dir.path()).await;
    engine.pin_set("/top.bin").await.expect("pin");
    pin_complete(&engine, "/top.bin").await;
    write_file(&engine, ROOT_INO, "top.bin.tmp", b"saved");
    engine
        .rename(
            ROOT_INO,
            b"top.bin.tmp",
            ROOT_INO,
            b"top.bin",
            RenameMode::Replace,
        )
        .expect("save");
    let pins = engine.pin_list().await.expect("list");
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0].path.as_deref(), Some("/top.bin"));
}

#[tokio::test]
async fn pin_is_refused_when_the_disk_cannot_hold_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = pinning(&backend, dir.path()).await;
    *engine.pins.test_free_bytes.lock() = Some((1 << 30) + 5);
    let error = engine.pin_set("/top.bin").await.expect_err("too large");
    assert!(error.to_string().contains("no space"), "{error}");
    assert!(engine.pin_list().await.expect("list").is_empty());
    // It fits: pinned, and the fetcher waits below the reserve.
    *engine.pins.test_free_bytes.lock() = Some((1 << 30) + 100);
    engine.pin_set("/top.bin").await.expect("fits");
    pin_complete(&engine, "/top.bin").await;
}

#[tokio::test]
async fn the_fetcher_stops_when_free_space_runs_out() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = pinning(&backend, dir.path()).await;
    // Folder contents are not known yet, so the pin is accepted on a full
    // disk; the fetcher finds out.
    *engine.pins.test_free_bytes.lock() = Some(1 << 20);
    engine.pin_set("/docs").await.expect("pin");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let pins = engine.pin_list().await.expect("list");
        if pins[0].state == pins::PinState::WaitingSpace {
            break;
        }
        assert!(Instant::now() < deadline, "{pins:?}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(engine.cache_stats().blocks, 0);
    *engine.pins.test_free_bytes.lock() = Some(1 << 40);
    engine.pins.nudge_for_tests();
    pin_complete(&engine, "/docs").await;
}

#[tokio::test]
async fn pin_fetches_are_paced() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    let folder = backend
        .create_folder(&root, "many", UNIX_EPOCH)
        .await
        .expect("mkdir");
    for i in 0..20 {
        backend
            .upload_new(
                &folder,
                &format!("f{i}"),
                UploadSource::Bytes(Bytes::from_static(b"x")),
                meta(),
            )
            .await
            .expect("upload");
    }
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let many = found(engine.lookup(ROOT_INO, b"many").expect("lookup"));
    engine.ensure_listed(many.ino).await.expect("list");
    engine.pin_set("/many").await.expect("pin");
    let before = engine.metrics().backend_calls.load(Ordering::Relaxed);
    tokio::time::pause();
    engine.runtime().spawn(Arc::clone(&engine).run_pins());
    tokio::time::sleep(Duration::from_millis(1200)).await;
    // Turns at most every 0.5 s, each one file with three calls: the block
    // sizes and the block's page in the turn, the block after it (D155; the
    // page was listed by the download before). Unpaced, all 20 files would
    // be done.
    let calls = engine.metrics().backend_calls.load(Ordering::Relaxed) - before;
    assert!(calls == 9, "backend calls in 1.2 s: {calls}");
    assert_eq!(backend.block_pages_listed(), 3);
}

/// A tree with `/big`, a file of [`LONG_BLOCKS`] blocks, three pages of
/// the block listing; downloads at `rate` bytes a second. Pinned, the pin
/// task not started, the clock paused.
async fn long_pinned(dir: &std::path::Path, rate: Option<u64>) -> (FakeBackend, Arc<Engine>) {
    let backend = FakeBackend::new();
    backend.set_block_size(LONG_BLOCK);
    let root = backend.root().await.expect("root").link_id;
    backend
        .upload_new(&root, "big", UploadSource::Bytes(long_content()), meta())
        .await
        .expect("upload");
    let (engine, _inval) = open(&backend, dir).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    engine.pin_set("/big").await.expect("pin");
    download_rate(&backend, rate);
    tokio::time::pause();
    (backend, engine)
}

/// A pinned file of several pages has each page listed, the manifest's walk
/// over them included, in a background turn of its own, never while
/// another holds the gate; the layout comes with the last. Its downloads
/// then list nothing (D155).
#[tokio::test]
async fn a_long_pinned_file_lists_one_page_per_turn() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (backend, engine) = long_pinned(dir.path(), None).await;
    let held = hold_turn(&engine).await;
    engine.runtime().spawn(Arc::clone(&engine).run_pins());
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(backend.block_pages_listed(), 0, "the gate is held");
    drop(held);
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(backend.block_pages_listed(), 1, "the block's own page");
    // The manifest's next page waits for the gate as well.
    let held = hold_turn(&engine).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(backend.block_pages_listed(), 1, "the gate is held");
    assert_eq!(engine.cache_stats().blocks, 0);
    drop(held);
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(backend.block_pages_listed(), 2, "one page a turn");
    assert_eq!(
        engine.cache_stats().blocks,
        0,
        "the manifest is not verified"
    );
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(backend.block_pages_listed(), 3);
    blocks_cached(&engine, LONG_BLOCKS as u64, Duration::from_secs(10)).await;
    assert_eq!(
        backend.block_pages_listed(),
        3,
        "the downloads list nothing"
    );
}

/// The downloads of blocks whose targets are fresh and whose manifest is
/// verified take no turn: they go on while the test holds the gate (D155).
#[tokio::test]
async fn a_pinned_block_with_a_fresh_target_takes_no_turn() {
    let dir = tempfile::tempdir().expect("tempdir");
    // A second a block.
    let (backend, engine) = long_pinned(dir.path(), Some(LONG_BLOCK as u64)).await;
    engine.runtime().spawn(Arc::clone(&engine).run_pins());
    tokio::time::sleep(Duration::from_millis(1250)).await;
    assert_eq!(backend.block_pages_listed(), 3);
    let held = hold_turn(&engine).await;
    blocks_cached(&engine, LONG_BLOCKS as u64, Duration::from_secs(120)).await;
    assert_eq!(backend.block_pages_listed(), 3);
    drop(held);
}

/// A target that expired before its block's download, behind 20 slow
/// downloads, is listed again in a turn, not by the download: the downloads
/// stop while the test holds the gate (D155). Its hashes need no new
/// verification.
#[tokio::test]
async fn a_pinned_blocks_expired_target_is_located_again_in_a_turn() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (backend, engine) = long_pinned(dir.path(), Some(SLOW_RATE)).await;
    engine.runtime().spawn(Arc::clone(&engine).run_pins());
    blocks_cached(&engine, 19, Duration::from_secs(19 * 25)).await;
    assert_eq!(engine.cache_stats().blocks, 19, "block 20 downloads");
    let held = hold_turn(&engine).await;
    tokio::time::sleep(Duration::from_secs(200)).await;
    assert_eq!(engine.cache_stats().blocks, 20, "block 21 waits for a turn");
    assert_eq!(backend.block_pages_listed(), 3);
    drop(held);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(backend.block_pages_listed(), 4, "page 2 again");
    // Page 2's blocks within 480 s of its new listing; page 3 again at
    // block 41.
    blocks_cached(&engine, LONG_BLOCKS as u64, Duration::from_secs(30 * 25)).await;
    assert_eq!(backend.block_pages_listed(), 5);
}

/// Before a pinned file's first download, its pages wait for a gap in user
/// requests: a user's request held in flight stops the manifest's walk, at
/// its first page and between two (D110, D155).
#[tokio::test]
async fn a_pins_walk_before_its_first_download_waits_for_users() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (backend, engine) = long_pinned(dir.path(), None).await;
    let user = engine.gate.foreground();
    engine.runtime().spawn(Arc::clone(&engine).run_pins());
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(backend.block_pages_listed(), 0, "a user's request");
    drop(user);
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(backend.block_pages_listed(), 1, "the block's own page");
    let user = engine.gate.foreground();
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(backend.block_pages_listed(), 1, "a user's request");
    assert_eq!(engine.cache_stats().blocks, 0);
    drop(user);
    blocks_cached(&engine, LONG_BLOCKS as u64, Duration::from_secs(10)).await;
    assert_eq!(backend.block_pages_listed(), 3);
}

/// Once a pinned file's downloads have started, a page it lists again
/// waits for a user's request at most `STARTED_PATIENCE` (2 s), then takes
/// its turn: the pin finishes while the request stays in flight (D110's
/// Q12, D155).
#[tokio::test]
async fn a_started_pins_pages_wait_for_users_at_most_their_patience() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (backend, engine) = long_pinned(dir.path(), Some(SLOW_RATE)).await;
    engine.runtime().spawn(Arc::clone(&engine).run_pins());
    blocks_cached(&engine, 19, Duration::from_secs(19 * 25)).await;
    let user = engine.gate.foreground();
    blocks_cached(&engine, 20, Duration::from_secs(30)).await;
    assert_eq!(backend.block_pages_listed(), 3);
    let waited = tokio::time::Instant::now();
    let again = tokio::time::timeout(Duration::from_secs(5), async {
        while backend.block_pages_listed() == 3 {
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
    blocks_cached(&engine, LONG_BLOCKS as u64, Duration::from_secs(30 * 25)).await;
    assert_eq!(backend.block_pages_listed(), 5, "page 3 again");
    drop(user);
}

#[tokio::test]
async fn offline_a_pinned_file_reads_without_the_backend_and_fetching_waits() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (backend, config) = faulty(dir.path()).await;
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.gate.set_interval(Duration::ZERO);
    engine.runtime().spawn(Arc::clone(&engine).run_pins());
    engine.pin_set("/top.bin").await.expect("pin");
    pin_complete(&engine, "/top.bin").await;
    pdmount_backend::fake::add_fault(&dir.path().join("fake"), offline_rule()).expect("fault");
    engine.health().set(Connectivity::Offline);
    let before = engine.metrics().backend_calls.load(Ordering::Relaxed);
    let file = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup"));
    assert_eq!(read_file(&engine, file.ino).await, b"0123456789");
    assert_eq!(
        engine.metrics().backend_calls.load(Ordering::Relaxed),
        before,
        "a pinned read needs no backend"
    );
    // A pin set offline, on a known path, waits for the connection.
    engine.pin_set("/docs").await.expect("pin");
    let pins = engine.pin_list().await.expect("list");
    let waiting = pins
        .iter()
        .find(|pin| pin.path_at_set == "/docs")
        .expect("pin");
    assert_eq!(waiting.state, pins::PinState::WaitingOffline);
    pdmount_backend::fake::clear_faults(&dir.path().join("fake"), None).expect("clear");
    engine.health().set(Connectivity::Online);
    pin_complete(&engine, "/docs").await;
}
