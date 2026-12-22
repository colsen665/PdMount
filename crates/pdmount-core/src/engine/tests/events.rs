//! Event-based sync: remote changes, echoes, pages and the cursor, refresh (docs/design/09-sync-engine.md §9, D033, D034).

use super::support::*;

// ---- event-based sync (docs/design/09-sync-engine.md §9, D033, D034) ----

#[tokio::test]
async fn remote_changes_arrive_through_events() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, mut inval, docs) = listed(&backend, dir.path()).await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let top = remote_child(&backend, &root, "top.bin").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    let top_ino = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;

    // Another device: a new file, a rename with a new revision, a move.
    let source = |data: &'static [u8]| UploadSource::Bytes(Bytes::from_static(data));
    backend
        .upload_new(&root, "new.txt", source(b"n"), meta())
        .await
        .expect("upload");
    backend
        .rename(&a.link_id, None, "b.txt", None)
        .await
        .expect("rename");
    backend
        .upload_revision(
            &a.link_id,
            a.active_revision.as_ref().expect("rev"),
            source(b"changed"),
            meta(),
        )
        .await
        .expect("revision");
    backend
        .rename(&top.link_id, Some(&docs_link), "top.bin", None)
        .await
        .expect("move");
    while inval.try_recv().is_ok() {}

    engine.sync_events().await.expect("events");
    found(hot(|| engine.lookup(ROOT_INO, b"new.txt")).expect("lookup"));
    assert_eq!(
        hot(|| engine.lookup(docs, b"a.txt")).expect("lookup"),
        Lookup::Negative
    );
    let b = found(hot(|| engine.lookup(docs, b"b.txt")).expect("lookup"));
    assert_eq!((b.ino, b.size), (a_ino, 7));
    assert_eq!(read_file(&engine, b.ino).await, b"changed");
    assert_eq!(
        hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup"),
        Lookup::Negative
    );
    let moved = found(hot(|| engine.lookup(docs, b"top.bin")).expect("lookup"));
    assert_eq!(moved.ino, top_ino);
    let sent: Vec<Invalidation> = std::iter::from_fn(|| inval.try_recv().ok()).collect();
    assert!(sent.contains(&Invalidation::Entry {
        parent: ROOT_INO,
        name: "new.txt".into()
    }));
    assert!(sent.contains(&Invalidation::Inode { ino: a_ino }));

    // Nothing left: polling again lists nothing.
    let before = listings(&engine);
    engine.sync_events().await.expect("events");
    assert_eq!(listings(&engine), before);
}

#[tokio::test]
async fn a_remote_trash_removes_the_entry() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, mut inval, _docs) = listed(&backend, dir.path()).await;
    let root = backend.root().await.expect("root").link_id;
    let top = remote_child(&backend, &root, "top.bin").await;
    let top_ino = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;
    backend.trash(&[top.link_id]).await.expect("trash");
    while inval.try_recv().is_ok() {}
    engine.sync_events().await.expect("events");
    assert_eq!(
        hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup"),
        Lookup::Negative
    );
    let sent: Vec<Invalidation> = std::iter::from_fn(|| inval.try_recv().ok()).collect();
    assert!(sent.contains(&Invalidation::Delete {
        parent: ROOT_INO,
        child: top_ino,
        name: "top.bin".into()
    }));
}

#[tokio::test]
async fn own_changes_come_back_as_echoes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    engine.sync_events().await.expect("events");
    let file = write_file(&engine, ROOT_INO, "mine.txt", b"mine");
    let folder = engine.mkdir(ROOT_INO, b"sub", 0o755).expect("mkdir").ino;
    engine
        .rename(
            ROOT_INO,
            b"top.bin",
            folder,
            b"top.bin",
            RenameMode::Replace,
        )
        .expect("rename");
    engine.unlink(ROOT_INO, b"mine.txt").expect("unlink");
    let _ = file;
    settle(&engine).await;
    let before = listings(&engine);
    engine.sync_events().await.expect("events");
    assert_eq!(listings(&engine), before, "echoes must not list anything");
    found(hot(|| engine.lookup(folder, b"top.bin")).expect("lookup"));
}

#[tokio::test]
async fn events_keep_local_changes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, docs) = listed(&backend, dir.path()).await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    let (handle, _) = engine
        .open_file(
            a_ino,
            OpenMode {
                read: false,
                write: true,
                truncate: true,
            },
        )
        .expect("open");
    engine.write_local(handle, 0, b"local").expect("write");
    engine.release_file(handle);

    // Another device writes the same file, then trashes it.
    backend
        .upload_revision(
            &a.link_id,
            a.active_revision.as_ref().expect("rev"),
            UploadSource::Bytes(Bytes::from_static(b"remote")),
            meta(),
        )
        .await
        .expect("revision");
    engine.sync_events().await.expect("events");
    assert_eq!(read_file(&engine, a_ino).await, b"local");
    backend.trash(&[a.link_id]).await.expect("trash");
    engine.sync_events().await.expect("events");
    let kept = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup"));
    assert_eq!(kept.ino, a_ino);
    assert_eq!(read_file(&engine, a_ino).await, b"local");
}

#[tokio::test]
async fn a_directory_moved_between_listed_directories_keeps_its_listing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, docs) = listed(&backend, dir.path()).await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let dst = backend
        .create_folder(&root, "dst", UNIX_EPOCH)
        .await
        .expect("mkdir");
    engine.sync_events().await.expect("events");
    let dst_ino = found(hot(|| engine.lookup(ROOT_INO, b"dst")).expect("lookup")).ino;
    engine.ensure_listed(dst_ino).await.expect("list dst");
    backend
        .rename(&docs_link, Some(&dst), "docs", None)
        .await
        .expect("move");
    engine.sync_events().await.expect("events");
    assert_eq!(
        hot(|| engine.lookup(ROOT_INO, b"docs")).expect("lookup"),
        Lookup::Negative
    );
    assert_eq!(
        found(hot(|| engine.lookup(dst_ino, b"docs")).expect("lookup")).ino,
        docs
    );
    // Still listed: answered from RAM.
    found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup"));
}

#[tokio::test]
async fn pages_are_drained_and_the_cursor_survives_a_restart() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    backend.set_event_page_size(1);
    let root = backend.root().await.expect("root").link_id;
    {
        let (engine, _inval, _docs) = listed(&backend, dir.path()).await;
        for name in ["one", "two", "three"] {
            backend
                .upload_new(
                    &root,
                    name,
                    UploadSource::Bytes(Bytes::from_static(b"x")),
                    meta(),
                )
                .await
                .expect("upload");
        }
        engine.sync_events().await.expect("events");
        for name in ["one", "two", "three"] {
            found(hot(|| engine.lookup(ROOT_INO, name.as_bytes())).expect("lookup"));
        }
        engine.shutdown().await.expect("shutdown");
    }
    let (engine, _inval) = open(&backend, dir.path()).await;
    assert_eq!(
        engine.event_cursor.lock().await.clone(),
        Some(backend.latest_event_id().await.expect("latest"))
    );
    engine.sync_events().await.expect("events");
    assert_eq!(listings(&engine), 0, "nothing new since the stored cursor");
}

#[tokio::test]
async fn a_refresh_lists_again_and_adopts_a_new_cursor() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, _docs) = listed(&backend, dir.path()).await;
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
    backend.request_refresh();
    let before = listings(&engine);
    engine.sync_events().await.expect("events");
    refreshed(&engine).await;
    assert_eq!(listings(&engine) - before, 2, "root and docs listed again");
    found(hot(|| engine.lookup(ROOT_INO, b"new.txt")).expect("lookup"));
    let latest = backend.latest_event_id().await.expect("latest");
    assert_eq!(
        engine.event_cursor.lock().await.clone(),
        Some(latest.clone())
    );
    assert_eq!(stored_cursor(&engine).await, Some(latest));
}

#[tokio::test]
async fn events_flow_while_a_refresh_lists_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, docs) = listed(&backend, dir.path()).await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let old = stored_cursor(&engine).await;
    // The refresh's first listing stops; it holds the background turn, so
    // nothing else reaches the server meanwhile.
    let pause = backend.pause_at(FakePoint::ListBeforeRead);
    backend.request_refresh();
    engine.sync_events().await.expect("events");
    pause.reached().await;
    assert!(engine.events_refreshing());
    assert_eq!(
        stored_cursor(&engine).await,
        old,
        "no cursor is stored mid-refresh"
    );
    backend
        .upload_new(
            &docs_link,
            "during.txt",
            UploadSource::Bytes(Bytes::from_static(b"d")),
            meta(),
        )
        .await
        .expect("upload");
    // An event pass that holds the cursor lock before the refresh ends runs
    // mid-refresh: the refresh ends only under that lock.
    let events = tokio::spawn({
        let engine = Arc::clone(&engine);
        async move { engine.sync_events().await }
    });
    while engine.event_cursor.try_lock().is_ok() {
        tokio::task::yield_now().await;
    }
    pause.release();
    events.await.expect("task").expect("events");
    found(hot(|| engine.lookup(docs, b"during.txt")).expect("lookup"));
    // Read first: still refreshing afterwards means nothing was stored yet.
    let stored = stored_cursor(&engine).await;
    if engine.events_refreshing() {
        assert_eq!(stored, old, "no cursor is stored mid-refresh");
    }
    refreshed(&engine).await;
    assert_eq!(
        stored_cursor(&engine).await,
        Some(backend.latest_event_id().await.expect("latest"))
    );
}

#[tokio::test]
async fn the_last_event_poll_is_known() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, _docs) = queue_held(&backend, dir.path()).await;
    assert_eq!(engine.events_last_poll(), None);
    engine.sync_events().await.expect("events");
    assert!(engine.events_last_poll().is_some());
}
