//! Prefetch pacing (D027, D152), its downloads after the turn (D153) and
//! readahead (D135).

use super::support::*;

#[tokio::test]
async fn prefetch_is_paced_instead_of_bursting() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    for i in 0..20 {
        backend
            .upload_new(
                &root,
                &format!("f{i}"),
                UploadSource::Bytes(Bytes::from_static(b"x")),
                meta(),
            )
            .await
            .expect("upload");
    }
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let before = engine.metrics().backend_calls.load(Ordering::Relaxed);
    // The gate runs on tokio time: paused, the count does not depend on the
    // machine's load.
    tokio::time::pause();
    engine.opendir(ROOT_INO).expect("opendir");
    tokio::time::sleep(Duration::from_millis(1200)).await;
    // Turns start at 0, 0.5 and 1.0 s; each prefetches one file with three
    // calls (block sizes, the block's page, block). Unpaced, all 20 files
    // would be done.
    let calls = engine.metrics().backend_calls.load(Ordering::Relaxed) - before;
    assert_eq!(calls, 9, "backend calls in 1.2 s");
    assert_eq!(backend.block_pages_listed(), 3);
}

/// Readahead waits until the handle's reads in order cross into the next
/// block (D135): reads in order within the first block, and a jump to the
/// end, fetch nothing ahead; the crossing read fetches the next two.
#[tokio::test]
async fn readahead_starts_when_reads_in_order_cross_a_block() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    backend.set_block_size(1000);
    let root = backend.root().await.expect("root").link_id;
    let content = Bytes::from(vec![7u8; 6000]);
    backend
        .upload_new(&root, "six.bin", UploadSource::Bytes(content), meta())
        .await
        .expect("upload");
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = found(engine.lookup(ROOT_INO, b"six.bin").expect("lookup"));
    let (handle, _) = engine.open_file(file.ino, READ).expect("open");
    let prefetched = || engine.metrics().prefetched_blocks.load(Ordering::Relaxed);
    engine.read(handle, 0, 400).await.expect("read");
    engine.read(handle, 400, 400).await.expect("read");
    engine.read(handle, 5500, 500).await.expect("read the end");
    engine
        .read(handle, 6000, 100)
        .await
        .expect("read past the end");
    engine.read(handle, 800, 100).await.expect("read");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(prefetched(), 0, "nothing ahead before a block is crossed");
    engine.read(handle, 900, 200).await.expect("read across");
    eventually("readahead of blocks 3 and 4", || prefetched() == 2).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(prefetched(), 2);
}

/// Uploads `count` one-byte files `f0`, `f1`, … into `parent`.
async fn small_files(backend: &FakeBackend, parent: &LinkId, count: usize) {
    for i in 0..count {
        backend
            .upload_new(
                parent,
                &format!("f{i}"),
                UploadSource::Bytes(Bytes::from_static(b"x")),
                meta(),
            )
            .await
            .expect("upload");
    }
}

/// How long a background turn asked for now waits, on the paused clock.
async fn turn_wait(engine: &Engine) -> Duration {
    let asked = tokio::time::Instant::now();
    drop(engine.gate.background().await);
    asked.elapsed()
}

/// Opening a directory whose files are cached takes no turn, makes no
/// request and counts as no cache use (D152).
#[tokio::test]
async fn prefetch_of_cached_files_takes_no_turn() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    small_files(&backend, &root, 20).await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    for i in 0..20 {
        let name = format!("f{i}");
        let file = found(engine.lookup(ROOT_INO, name.as_bytes()).expect("lookup"));
        assert_eq!(read_file(&engine, file.ino).await, b"x");
    }
    let counts = || {
        let metrics = engine.metrics();
        [
            &metrics.backend_calls,
            &metrics.cache_ram_hits,
            &metrics.cache_disk_hits,
            &metrics.cache_misses,
        ]
        .map(|counter| counter.load(Ordering::Relaxed))
    };
    let before = counts();
    tokio::time::pause();
    engine.opendir(ROOT_INO).expect("opendir");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        turn_wait(&engine).await,
        Duration::ZERO,
        "no turn was taken"
    );
    tokio::time::sleep(Duration::from_secs(20)).await;
    assert_eq!(counts(), before);
}

/// A file whose block list is stored but whose block left the cache still
/// takes a turn, and its block is fetched.
#[tokio::test]
async fn prefetch_fetches_a_block_that_left_the_cache() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    small_files(&backend, &root, 1).await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = found(engine.lookup(ROOT_INO, b"f0").expect("lookup"));
    assert_eq!(read_file(&engine, file.ino).await, b"x");
    engine.cache_wipe(None).await.expect("wipe");
    assert_eq!(engine.cache_stats().blocks, 0);
    let before = engine.metrics().backend_calls.load(Ordering::Relaxed);
    let pages = backend.block_pages_listed();
    tokio::time::pause();
    engine.opendir(ROOT_INO).expect("opendir");
    tokio::time::sleep(Duration::from_millis(100)).await;
    let calls = engine.metrics().backend_calls.load(Ordering::Relaxed) - before;
    assert_eq!(calls, 2, "the block's location and the block, not its list");
    assert_eq!(
        backend.block_pages_listed(),
        pages,
        "its URL is still fresh"
    );
    assert_eq!(engine.cache_stats().blocks, 1);
    assert_eq!(turn_wait(&engine).await, Duration::from_millis(400));
}

/// Files deleted, or given local content, while their prefetch waits for a
/// turn take none (D152).
#[tokio::test]
async fn prefetch_of_files_gone_meanwhile_takes_no_turn() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    small_files(&backend, &root, 20).await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let before = engine.metrics().backend_calls.load(Ordering::Relaxed);
    tokio::time::pause();
    let turn = engine.gate.background().await;
    engine.opendir(ROOT_INO).expect("opendir");
    tokio::time::sleep(Duration::from_secs(1)).await;
    let open = OpenMode {
        truncate: true,
        ..WRITE
    };
    let kept = found(engine.lookup(ROOT_INO, b"f0").expect("lookup")).ino;
    let (handle, _) = engine.open_file(kept, open).expect("open");
    engine.write_local(handle, 0, b"local").expect("write");
    for i in 1..20 {
        engine
            .unlink(ROOT_INO, format!("f{i}").as_bytes())
            .expect("unlink");
    }
    drop(turn);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        turn_wait(&engine).await,
        Duration::ZERO,
        "no turn was taken"
    );
    tokio::time::sleep(Duration::from_secs(20)).await;
    let calls = engine.metrics().backend_calls.load(Ordering::Relaxed) - before;
    assert_eq!(calls, 0);
    engine.release_file(handle);
}

/// A drive whose root holds `count` folders `d<i>`, each with a folder
/// `sub`; an engine with the root listed, and the folders' inodes.
async fn nested(dir: &std::path::Path, count: usize) -> (Arc<Engine>, Vec<Ino>) {
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    for i in 0..count {
        let folder = backend
            .create_folder(&root, &format!("d{i}"), UNIX_EPOCH)
            .await
            .expect("mkdir");
        backend
            .create_folder(&folder, "sub", UNIX_EPOCH)
            .await
            .expect("mkdir");
    }
    let (engine, _inval) = open(&backend, dir).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let dirs = (0..count)
        .map(|i| {
            let name = format!("d{i}");
            found(engine.lookup(ROOT_INO, name.as_bytes()).expect("lookup")).ino
        })
        .collect();
    (engine, dirs)
}

/// Whether `dir`'s folder `sub` is listed.
fn sub_listed(engine: &Engine, dir: Ino) -> bool {
    let sub = found(engine.lookup(dir, b"sub").expect("lookup")).ino;
    engine.tree.read().is_listed(sub)
}

/// Folders listed while their prefetch waits take no turn; what is below
/// them is still listed (D152).
#[tokio::test]
async fn listing_prefetch_takes_no_turn_for_a_listed_folder() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (engine, dirs) = nested(dir.path(), 3).await;
    tokio::time::pause();
    let turn = engine.gate.background().await;
    engine.opendir(ROOT_INO).expect("opendir");
    tokio::time::sleep(Duration::from_secs(1)).await;
    for &dir in &dirs {
        engine.ensure_listed(dir).await.expect("list");
    }
    let before = listings(&engine);
    drop(turn);
    // Turns at 0, 0.5 and 1.0 s: one per `sub`.
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(listings(&engine) - before, 3);
    assert!(dirs.iter().all(|&dir| sub_listed(&engine, dir)));
}

/// The limit counts listings, not folders that were listed already (D152),
/// and still ends the walk.
#[tokio::test]
async fn listed_folders_do_not_count_towards_the_listing_limit() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (engine, dirs) = nested(dir.path(), 40).await;
    tokio::time::pause();
    let turn = engine.gate.background().await;
    engine.opendir(ROOT_INO).expect("opendir");
    tokio::time::sleep(Duration::from_secs(1)).await;
    for &dir in &dirs {
        engine.ensure_listed(dir).await.expect("list");
    }
    let before = listings(&engine);
    drop(turn);
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(listings(&engine) - before, LISTING_PREFETCH_LIMIT as u64);
    let listed = dirs.iter().filter(|&&dir| sub_listed(&engine, dir)).count();
    assert_eq!(listed, LISTING_PREFETCH_LIMIT);
}

/// A remote change arrives within a few turns while the prefetch of many
/// folders' uncached files waits for its own (D152).
#[tokio::test]
async fn events_do_not_wait_for_queued_prefetch() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    let mut links = Vec::new();
    for i in 0..30 {
        let folder = backend
            .create_folder(&root, &format!("d{i}"), UNIX_EPOCH)
            .await
            .expect("mkdir");
        small_files(&backend, &folder, 3).await;
        links.push(folder);
    }
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let mut dirs = Vec::new();
    for i in 0..30 {
        let name = format!("d{i}");
        let ino = found(engine.lookup(ROOT_INO, name.as_bytes()).expect("lookup")).ino;
        engine.ensure_listed(ino).await.expect("list");
        dirs.push(ino);
    }
    engine.sync_events().await.expect("events");
    remote_file(&backend, &links[7], "new.txt", b"new").await;
    let prefetched = || engine.metrics().prefetched_blocks.load(Ordering::Relaxed);
    tokio::time::pause();
    for &dir in &dirs {
        engine.opendir(dir).expect("opendir");
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    let before = prefetched();
    assert!((1..10).contains(&before), "the prefetch waits: {before}");
    let asked = tokio::time::Instant::now();
    engine.sync_events().await.expect("events");
    // A poll, the node and the folder's listing: three turns.
    let took = asked.elapsed();
    assert!(took <= Duration::from_secs(2), "the sync took {took:?}");
    found(engine.lookup(dirs[7], b"new.txt").expect("lookup"));
    // The prefetch goes on afterwards and ends.
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(prefetched(), 90);
}

/// Downloads take a second per byte; everything else is as fast as before.
fn slow_downloads(backend: &FakeBackend) {
    backend.set_profile(pdmount_backend::fake::NetProfile {
        down_bytes_per_sec: Some(1),
        ..Default::default()
    });
}

/// Whether a download of the first block of `file` runs or waits for its
/// permit.
fn downloading(engine: &Engine, file: Ino) -> bool {
    let tree = engine.tree.read();
    match &tree.get(file).expect("a file").content {
        Content::Remote {
            link,
            rev: Some(rev),
        } => engine.cache.in_flight(&BlockKey::new(link, rev, 1)),
        _ => false,
    }
}

/// A small-file prefetch download that takes hours, and others queued
/// behind it for the prefetch slot, hold up no event sync: they hold no
/// turn (D153).
#[tokio::test]
async fn events_do_not_wait_for_a_prefetch_download() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    for i in 0..3 {
        let folder = backend
            .create_folder(&root, &format!("d{i}"), UNIX_EPOCH)
            .await
            .expect("mkdir");
        let content = Bytes::from(vec![i; 10_000]);
        backend
            .upload_new(&folder, "big", UploadSource::Bytes(content), meta())
            .await
            .expect("upload");
    }
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let mut dirs = Vec::new();
    for i in 0..3 {
        let name = format!("d{i}");
        let ino = found(engine.lookup(ROOT_INO, name.as_bytes()).expect("lookup")).ino;
        engine.ensure_listed(ino).await.expect("list");
        dirs.push(ino);
    }
    engine.sync_events().await.expect("events");
    remote_file(&backend, &root, "new.txt", b"new").await;
    slow_downloads(&backend);
    backend.take_peak_block_fetches();
    tokio::time::pause();
    for &dir in &dirs {
        engine.opendir(dir).expect("opendir");
    }
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(backend.take_peak_block_fetches(), 1, "one prefetch slot");
    let queued = dirs.iter().filter(|&&dir| {
        let file = found(engine.lookup(dir, b"big").expect("lookup")).ino;
        downloading(&engine, file)
    });
    assert_eq!(queued.count(), 3, "two wait for it");
    // A poll, the node and the root's listing: three turns.
    tokio::time::timeout(Duration::from_secs(2), engine.sync_events())
        .await
        .expect("the sync waited for a download")
        .expect("events");
    found(engine.lookup(ROOT_INO, b"new.txt").expect("lookup"));
    assert_eq!(engine.cache_stats().blocks, 0, "still downloading");
}

/// An engine whose prefetch of the root's only file `f0` has its block list
/// and waits, on the paused clock, for the returned request of a user to
/// end; the file's inode.
async fn prefetch_waiting_for_a_user<'a>(
    backend: &FakeBackend,
    engine: &'a Arc<Engine>,
) -> (crate::scan::UserWait<'a>, Ino) {
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = found(engine.lookup(ROOT_INO, b"f0").expect("lookup")).ino;
    let before = engine.metrics().backend_calls.load(Ordering::Relaxed);
    tokio::time::pause();
    backend.set_latency(Duration::from_millis(100));
    engine.opendir(ROOT_INO).expect("opendir");
    tokio::time::sleep(Duration::from_millis(50)).await;
    // During the block list's request.
    let user = engine.user_wait();
    backend.set_latency(Duration::ZERO);
    tokio::time::sleep(Duration::from_secs(60)).await;
    let calls = engine.metrics().backend_calls.load(Ordering::Relaxed) - before;
    assert_eq!(calls, 2, "the block sizes and the block's page alone");
    assert_eq!(backend.block_pages_listed(), 1);
    (user, file)
}

/// The download of a small file starts only once no request of a user is in
/// flight, and waits for that holding neither a turn nor the prefetch slot
/// (D027, D153).
#[tokio::test]
async fn a_prefetch_download_waits_for_users_with_neither_turn_nor_slot() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    small_files(&backend, &root, 1).await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    let (user, _) = prefetch_waiting_for_a_user(&backend, &engine).await;
    let prefetched = || engine.metrics().prefetched_blocks.load(Ordering::Relaxed);
    assert_eq!(prefetched(), 0);
    let free = Duration::from_millis(10);
    let turn = engine.gate.background_patient(Duration::ZERO);
    let turn = tokio::time::timeout(free, turn).await.expect("a free turn");
    let slot = engine.cache.download_slot(Priority::Prefetch);
    let slot = tokio::time::timeout(free, slot).await.expect("a free slot");
    drop((turn, slot.expect("slot")));
    drop(user);
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(prefetched(), 1);
    assert_eq!(engine.cache_stats().blocks, 1);
    assert_eq!(
        backend.block_pages_listed(),
        1,
        "the download lists nothing"
    );
}

/// The block listing of a small file's prefetch is asked for in its turn,
/// and its download asks for nothing more (D153).
#[tokio::test]
async fn a_prefetchs_block_page_is_listed_in_its_turn() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    small_files(&backend, &root, 1).await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    tokio::time::pause();
    // A second each: the block sizes, the block's page, the block.
    backend.set_latency(Duration::from_secs(1));
    engine.opendir(ROOT_INO).expect("opendir");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(backend.block_pages_listed(), 0, "the listing is under way");
    let turn = engine.gate.background_patient(Duration::ZERO);
    let turn = tokio::time::timeout(Duration::from_secs(5), turn).await;
    drop(turn.expect("the prefetch holds its turn"));
    assert_eq!(backend.block_pages_listed(), 1, "listed outside the turn");
    assert_eq!(engine.cache_stats().blocks, 0);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(engine.cache_stats().blocks, 1, "only the download was left");
    assert_eq!(backend.block_pages_listed(), 1);
}

/// A storage URL that expired during the wait for users is asked for again,
/// and the file is still prefetched (D153).
#[tokio::test]
async fn a_prefetch_whose_url_expired_meanwhile_lists_it_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    small_files(&backend, &root, 1).await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    let (user, _) = prefetch_waiting_for_a_user(&backend, &engine).await;
    tokio::time::sleep(pdmount_backend::block_lists::BLOCK_TARGET_TTL).await;
    assert_eq!(engine.cache_stats().blocks, 0);
    drop(user);
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(backend.block_pages_listed(), 2);
    assert_eq!(engine.cache_stats().blocks, 1);
}

/// A file deleted, changed or read while its prefetch waits for a user's
/// request to end is not downloaded by it (D153).
#[tokio::test]
async fn a_file_gone_changed_or_read_meanwhile_is_not_prefetched() {
    for case in ["deleted", "changed", "read"] {
        let dir = tempfile::tempdir().expect("tempdir");
        let backend = FakeBackend::new();
        let root = backend.root().await.expect("root").link_id;
        small_files(&backend, &root, 1).await;
        let (engine, _inval) = open(&backend, dir.path()).await;
        let (user, file) = prefetch_waiting_for_a_user(&backend, &engine).await;
        let mut written = None;
        match case {
            "deleted" => engine.unlink(ROOT_INO, b"f0").expect("unlink"),
            "changed" => {
                let open = OpenMode {
                    truncate: true,
                    ..WRITE
                };
                let (handle, _) = engine.open_file(file, open).expect("open");
                engine.write_local(handle, 0, b"local").expect("write");
                written = Some(handle);
            }
            _ => assert_eq!(read_file(&engine, file).await, b"x"),
        }
        let before = engine.metrics().backend_calls.load(Ordering::Relaxed);
        drop(user);
        tokio::time::sleep(Duration::from_secs(60)).await;
        let calls = engine.metrics().backend_calls.load(Ordering::Relaxed) - before;
        assert_eq!(calls, 0, "{case}");
        let prefetched = engine.metrics().prefetched_blocks.load(Ordering::Relaxed);
        assert_eq!(prefetched, 0, "{case}");
        if let Some(handle) = written {
            engine.release_file(handle);
        }
        tokio::time::resume();
    }
}

/// A user's read of a small file whose prefetch is queued for the prefetch
/// slot does not wait for that slot (D153).
#[tokio::test]
async fn a_read_does_not_wait_behind_queued_prefetch() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    small_files(&backend, &root, 1).await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = found(engine.lookup(ROOT_INO, b"f0").expect("lookup")).ino;
    tokio::time::pause();
    let slot = engine.cache.download_slot(Priority::Prefetch).await;
    let slot = slot.expect("slot");
    engine.opendir(ROOT_INO).expect("opendir");
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(downloading(&engine, file), "it is queued");
    let read = tokio::time::timeout(Duration::from_secs(5), read_file(&engine, file))
        .await
        .expect("the read waited behind the prefetch slot");
    assert_eq!(read, b"x");
    drop(slot);
}
