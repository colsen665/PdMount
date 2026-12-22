//! Listings, lookup and reads through the cache, revalidation, the kernel's directory pages, the
//! docs/design/05-low-latency.md §5.7 round trips.

use super::support::*;

#[tokio::test]
async fn listing_lookup_and_read_through_the_cache() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    assert!(matches!(
        hot(|| engine.lookup(ROOT_INO, b"docs")),
        Err(CoreError::NeedsListing(ROOT_INO))
    ));
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(hot(|| engine.lookup(ROOT_INO, b"docs")).expect("lookup"));
    assert_eq!(docs.kind, NodeKind::Folder);
    engine.ensure_listed(docs.ino).await.expect("list docs");
    let file = found(hot(|| engine.lookup(docs.ino, b"a.txt")).expect("lookup"));
    assert_eq!((file.size, file.perm), (11, 0o600));
    assert_eq!(
        hot(|| engine.lookup(docs.ino, b"nope")).expect("lookup"),
        Lookup::Negative
    );

    let (handle, keep) = engine.open_file(file.ino, READ).expect("open");
    assert!(!keep);
    assert!(
        hot(|| engine.read_local(handle, 0, 100))
            .expect("local")
            .is_none()
    );
    assert_eq!(engine.read(handle, 3, 6).await.expect("read"), b"lo wor");
    assert_eq!(
        hot(|| engine.read_local(handle, 0, 100))
            .expect("local")
            .map(|(data, from)| (data.to_vec(), from)),
        Some((b"hello world".to_vec(), ReadFrom::Ram))
    );
    assert_eq!(
        hot(|| engine.read_local(handle, 11, 5))
            .expect("eof")
            .map(|(data, _)| data)
            .as_deref(),
        Some(&b""[..])
    );
    engine.release_file(handle);
    let (_, keep) = engine.open_file(file.ino, READ).expect("reopen");
    assert!(keep, "same content keeps the page cache");
    assert_eq!(
        engine
            .metrics()
            .hot_path_network_calls
            .load(Ordering::Relaxed),
        0
    );
}

#[tokio::test]
async fn revalidation_applies_remote_changes_and_invalidates() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, mut inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let root = backend.root().await.expect("root").link_id;
    backend
        .upload_new(
            &root,
            "new.txt",
            UploadSource::Bytes(Bytes::from_static(b"n")),
            meta(),
        )
        .await
        .expect("upload");
    engine.revalidate().await.expect("revalidate");
    found(hot(|| engine.lookup(ROOT_INO, b"new.txt")).expect("lookup"));
    assert_eq!(
        inval.try_recv().expect("invalidation"),
        Invalidation::Entry {
            parent: ROOT_INO,
            name: "new.txt".into()
        }
    );
}

#[tokio::test]
async fn the_kernel_keeps_directory_pages_only_while_the_entries_are_unchanged() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let opendir = || {
        let (handle, keep) = engine.opendir(ROOT_INO).expect("opendir");
        engine.releasedir(handle);
        keep
    };
    assert!(!opendir(), "nothing served yet");
    assert!(opendir(), "the same entries");

    // A local change, and a remote one applied without the kernel.
    write_file(&engine, ROOT_INO, "local.txt", b"l");
    assert!(!opendir(), "a local change");
    assert!(opendir());
    let root = backend.root().await.expect("root").link_id;
    backend
        .upload_new(
            &root,
            "remote.txt",
            UploadSource::Bytes(Bytes::from_static(b"r")),
            meta(),
        )
        .await
        .expect("upload");
    engine.revalidate().await.expect("revalidate");
    assert!(!opendir(), "a remote change");

    // Another open handle could fill the cache from its own snapshot.
    let (held, _) = engine.opendir(ROOT_INO).expect("opendir");
    assert!(!opendir(), "another handle is open");
    engine.releasedir(held);
    assert!(!opendir(), "the pages may come from either snapshot");
    assert!(opendir());
}

/// The docs/design/05-low-latency.md §5.7 rows that are network counts, not times: the first listing
/// costs one listing call, once; a prefetched small file's first byte no
/// call; a small file that was not prefetched one block map and one block.
#[tokio::test]
async fn first_bytes_and_listings_cost_the_slo_round_trips() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    for name in ["small-a", "small-b"] {
        backend
            .upload_new(
                &root,
                name,
                UploadSource::Bytes(Bytes::from_static(b"small file")),
                meta(),
            )
            .await
            .expect("upload");
    }
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.metrics().reset_latency();

    engine.ensure_listed(ROOT_INO).await.expect("list");
    engine.ensure_listed(ROOT_INO).await.expect("listed");
    assert_eq!(backend_calls(&engine), [("backend_list_children", 1)]);

    // Not prefetched: no opendir, so no prefetch.
    engine.metrics().reset_latency();
    let a = found(hot(|| engine.lookup(ROOT_INO, b"small-a")).expect("lookup"));
    assert_eq!(read_file(&engine, a.ino).await, b"small file");
    let mut calls = backend_calls(&engine);
    calls.retain(|(name, _)| name.starts_with("backend_fetch_block"));
    assert_eq!(calls.iter().map(|(_, n)| n).sum::<u64>(), 1, "{calls:?}");
    assert_eq!(
        backend_calls(&engine)
            .into_iter()
            .filter(|(name, _)| !name.starts_with("backend_fetch_block"))
            .collect::<Vec<_>>(),
        [("backend_blocks", 1)]
    );

    // Prefetched by opendir (`small-a` is cached already): the read makes
    // no call.
    let b = found(hot(|| engine.lookup(ROOT_INO, b"small-b")).expect("lookup"));
    let (handle, _) = engine.open_file(b.ino, READ).expect("open");
    engine.opendir(ROOT_INO).expect("opendir");
    eventually("prefetch", || {
        matches!(engine.read_local(handle, 0, 100), Ok(Some(_)))
    })
    .await;
    engine.metrics().reset_latency();
    let (data, _) = hot(|| engine.read_local(handle, 0, 100))
        .expect("read")
        .expect("local");
    engine.release_file(handle);
    assert_eq!(&data[..], b"small file");
    assert_eq!(backend_calls(&engine), []);
}

/// D054: a listing requested after a remote change shows it, even when a
/// listing fetched before the change is still in flight (B2: the event
/// stream would store its cursor past a change it never applied).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
// Holding the tree while the remote changes is what makes the listing old.
#[allow(clippy::await_holding_lock)]
async fn a_listing_request_is_not_answered_by_an_older_listing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let docs_link = remote_of(&engine, docs).expect("remote").link;

    // An older listing takes its snapshot after the fake's latency, then
    // waits for the tree to apply it. While the tree is held, this thread
    // waits with std sleeps: the blocked listing may hold up the worker
    // that drives tokio's timers.
    backend.set_latency(Duration::from_millis(300));
    let older = {
        let engine = Arc::clone(&engine);
        tokio::spawn(async move { engine.list(docs).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    let tree = engine.tree.write();
    std::thread::sleep(Duration::from_millis(400));
    remote_file(&backend, &docs_link, "new.txt", b"after").await;
    // Asked after the change: it joins the older listing first.
    let fresh = {
        let engine = Arc::clone(&engine);
        tokio::spawn(async move { engine.list(docs).await })
    };
    std::thread::sleep(Duration::from_millis(200));
    drop(tree);
    older.await.expect("task").expect("older listing");
    fresh.await.expect("task").expect("fresh listing");
    backend.set_latency(Duration::ZERO);
    assert!(
        matches!(
            hot(|| engine.lookup(docs, b"new.txt")).expect("lookup"),
            Lookup::Found(_)
        ),
        "the change made before the request is shown"
    );
}
