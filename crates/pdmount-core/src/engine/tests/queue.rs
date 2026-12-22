//! Queue tooling: list, retry, park, drop, `sync` of a path (D061).

use super::support::*;

// ---- queue tooling (D061) ----

#[tokio::test]
async fn queue_lists_each_kind_with_its_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, docs) = queue_held(&backend, dir.path()).await;
    let top = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup")).ino;
    write_file(&engine, docs, "new.txt", b"new");
    engine.mkdir(ROOT_INO, b"made", 0o755).expect("mkdir");
    engine
        .rename(
            docs,
            b"a.txt",
            ROOT_INO,
            b"moved.txt",
            RenameMode::NoReplace,
        )
        .expect("rename");
    engine.unlink(ROOT_INO, b"top.bin").expect("unlink");
    let entries = queue_all(&engine).await;
    let kind_of = |path: &str| {
        entries
            .iter()
            .find(|entry| entry.path == path)
            .map(|entry| entry.kind)
    };
    assert_eq!(kind_of("/docs/new.txt"), Some(queue::QueueKind::Upload));
    assert_eq!(kind_of("/made"), Some(queue::QueueKind::CreateFolder));
    assert_eq!(kind_of("/moved.txt"), Some(queue::QueueKind::Move));
    // A deleted file is listed where its remote file is.
    assert_eq!(kind_of("/top.bin"), Some(queue::QueueKind::Trash));
    assert!(
        entries
            .iter()
            .all(|entry| entry.state == queue::QueueState::Waiting)
    );

    let under_docs = engine
        .queue_entries(&queue_path("/docs"))
        .await
        .expect("entries");
    let paths: Vec<&str> = under_docs.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["/docs/new.txt"]);
    let deleted = engine
        .queue_entries(&queue_path("/top.bin"))
        .await
        .expect("a deleted file is found by its old path");
    assert_eq!(deleted[0].id, top);
    assert!(deleted[0].base_rev.is_some());
    let by_id = engine
        .queue_entries(&queue::QueueTarget::Id(top))
        .await
        .expect("entries");
    assert_eq!(by_id.len(), 1);
    assert!(matches!(
        engine.queue_entries(&queue::QueueTarget::Id(999_999)).await,
        Err(CoreError::Refused(_))
    ));
}

#[tokio::test]
async fn queue_lists_metadata_and_shows_dependencies() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, _docs) = queue_held(&backend, dir.path()).await;
    let top = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup")).ino;
    engine
        .setattr(
            top,
            &SetAttr {
                mode: Some(0o640),
                ..SetAttr::default()
            },
        )
        .expect("chmod");
    let made = engine.mkdir(ROOT_INO, b"made", 0o755).expect("mkdir").ino;
    write_file(&engine, made, "inner.txt", b"x");
    let entries = queue_all(&engine).await;
    let entry = |path: &str| {
        entries
            .iter()
            .find(|entry| entry.path == path)
            .expect("entry")
    };
    assert_eq!(entry("/top.bin").kind, queue::QueueKind::Metadata);
    assert_eq!(entry("/made/inner.txt").dependencies, ["/made"]);
    assert!(entry("/made").dependencies.is_empty());
}

#[tokio::test]
async fn queue_retry_uploads_a_parked_entry() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    backend.inject_failure(
        pdmount_backend::fake::FakeOp::UploadNew,
        pdmount_backend::BackendError::QuotaExceeded,
    );
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    write_file(&engine, ROOT_INO, "big", b"content");
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!(counts.parked, 1);
    let entries = queue_all(&engine).await;
    assert!(matches!(entries[0].state, queue::QueueState::Parked { .. }));
    assert!(entries[0].last_error.is_some());

    let retried = engine
        .queue_retry(&queue_path("/big"))
        .await
        .expect("retry");
    assert_eq!(retried[0].path, "/big");
    settle(&engine).await;
    let root = backend.root().await.expect("root").link_id;
    let link = remote_child(&backend, &root, "big").await.link_id;
    assert_eq!(backend.content(&link).expect("uploaded"), &b"content"[..]);
}

#[tokio::test]
async fn queue_park_holds_an_entry_until_retry() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _docs) = queue_forced_only(&backend, dir.path()).await;
    let ino = write_file(&engine, ROOT_INO, "held.txt", b"one");
    engine
        .queue_park(&queue::QueueTarget::Id(ino))
        .await
        .expect("park");
    // Neither a force nor a local change lets it go.
    overwrite(&engine, ino, b"two");
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!((counts.pending, counts.parked), (0, 1));
    assert_eq!(engine.parked()[0].1, "parked by user");
    let root = backend.root().await.expect("root").link_id;
    let names: Vec<String> = backend
        .list_children(&root)
        .await
        .expect("list")
        .into_iter()
        .map(|node| node.name)
        .collect();
    assert!(!names.iter().any(|name| name == "held.txt"), "{names:?}");

    engine
        .queue_retry(&queue::QueueTarget::Id(ino))
        .await
        .expect("retry");
    settle(&engine).await;
    let link = remote_child(&backend, &root, "held.txt").await.link_id;
    assert_eq!(backend.content(&link).expect("uploaded"), &b"two"[..]);
}

#[tokio::test]
async fn queue_drop_of_a_modified_file_restores_the_remote_content() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, mut inval, docs) = queue_held(&backend, dir.path()).await;
    let ino = found(engine.lookup(docs, b"a.txt").expect("lookup")).ino;
    overwrite(&engine, ino, b"LOCAL");
    assert_eq!(read_file(&engine, ino).await, b"LOCAL");
    while inval.try_recv().is_ok() {}

    // Without --yes nothing happens.
    let preview = engine
        .queue_drop(&queue_path("/docs/a.txt"), false)
        .await
        .expect("preview");
    assert_eq!(preview.len(), 1);
    assert_eq!(read_file(&engine, ino).await, b"LOCAL");
    assert_eq!(queue_all(&engine).await.len(), 1);

    let dropped = engine
        .queue_drop(&queue_path("/docs/a.txt"), true)
        .await
        .expect("drop");
    assert_eq!(dropped[0].refused, None);
    assert_eq!(read_file(&engine, ino).await, b"hello world");
    assert_eq!(
        engine.xattr(ino, "user.pdmount.state").unwrap().as_deref(),
        Some("clean")
    );
    assert!(engine.staged_entry(ino).is_none());
    assert!(queue_all(&engine).await.is_empty());
    let mut invalidated = false;
    while let Ok(invalidation) = inval.try_recv() {
        invalidated |= matches!(invalidation, Invalidation::Inode { ino: seen } if seen == ino);
    }
    assert!(invalidated, "the kernel must forget the local content");
    // A later change works from the remote content.
    overwrite(&engine, ino, b"J");
    assert_eq!(read_file(&engine, ino).await, b"J");
}

#[tokio::test]
async fn queue_drop_of_a_modified_file_survives_a_restart() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let ino = {
        let (engine, _inval, docs) = queue_held(&backend, dir.path()).await;
        let ino = found(engine.lookup(docs, b"a.txt").expect("lookup")).ino;
        overwrite(&engine, ino, b"LOCAL");
        engine
            .queue_drop(&queue::QueueTarget::Id(ino), true)
            .await
            .expect("drop");
        engine.shutdown().await.expect("shutdown");
        ino
    };
    let (engine, _inval) = open(&backend, dir.path()).await;
    assert_eq!(read_file(&engine, ino).await, b"hello world");
    assert!(queue_all(&engine).await.is_empty());
}

#[tokio::test]
async fn queue_drop_of_a_never_uploaded_file_removes_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, mut inval, _docs) = queue_held(&backend, dir.path()).await;
    let ino = write_file(&engine, ROOT_INO, "new.txt", b"new");
    while inval.try_recv().is_ok() {}
    engine
        .queue_drop(&queue_path("/new.txt"), true)
        .await
        .expect("drop");
    assert_eq!(engine.tree.read().child(ROOT_INO, "new.txt").unwrap(), None);
    assert!(queue_all(&engine).await.is_empty());
    let mut invalidated = false;
    while let Ok(invalidation) = inval.try_recv() {
        invalidated |= matches!(
            invalidation,
            Invalidation::Delete { child, .. } if child == ino
        ) || matches!(invalidation, Invalidation::Entry { name, .. } if name == "new.txt");
    }
    assert!(invalidated, "the kernel must forget the entry");
}

#[tokio::test]
async fn queue_drop_of_a_folder_undoes_its_subtree() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, docs) = queue_held(&backend, dir.path()).await;
    let a = found(engine.lookup(docs, b"a.txt").expect("lookup")).ino;
    let made = engine.mkdir(ROOT_INO, b"made", 0o755).expect("mkdir").ino;
    let sub = engine.mkdir(made, b"sub", 0o755).expect("mkdir").ino;
    write_file(&engine, sub, "inner.txt", b"x");
    engine
        .rename(docs, b"a.txt", made, b"taken.txt", RenameMode::NoReplace)
        .expect("rename");
    write_file(&engine, ROOT_INO, "other.txt", b"stays");

    let dropped = engine
        .queue_drop(&queue_path("/made"), true)
        .await
        .expect("drop");
    assert!(
        dropped.iter().all(|item| item.refused.is_none()),
        "{dropped:?}"
    );
    let tree = engine.tree.read();
    assert_eq!(tree.child(ROOT_INO, "made").unwrap(), None);
    // The file moved into the folder is back in its remote place.
    assert_eq!(tree.child(docs, "a.txt").unwrap(), Some(a));
    assert!(!tree.placement_pending(a));
    drop(tree);
    assert_eq!(read_file(&engine, a).await, b"hello world");
    let left: Vec<String> = queue_all(&engine)
        .await
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(left, ["/other.txt"]);
}

#[tokio::test]
async fn queue_drop_of_a_delete_brings_the_remote_file_back() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, _docs) = queue_held(&backend, dir.path()).await;
    engine.unlink(ROOT_INO, b"top.bin").expect("unlink");
    engine
        .queue_drop(&queue_path("/top.bin"), true)
        .await
        .expect("drop");
    let back = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup"));
    assert_eq!(read_file(&engine, back.ino).await, b"0123456789");
    assert!(queue_all(&engine).await.is_empty());
}

/// `mv a.txt b.txt; echo new > a.txt`: `a.txt` cannot go back while the new
/// file has its name, and can in one drop with it.
#[tokio::test]
async fn queue_drop_refuses_a_taken_name_and_settles_it_with_the_holder() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, docs) = queue_held(&backend, dir.path()).await;
    let a = found(engine.lookup(docs, b"a.txt").expect("lookup")).ino;
    engine
        .rename(docs, b"a.txt", docs, b"b.txt", RenameMode::NoReplace)
        .expect("rename");
    write_file(&engine, docs, "a.txt", b"new");

    let refused = engine
        .queue_drop(&queue::QueueTarget::Id(a), true)
        .await
        .expect("drop");
    assert!(refused[0].refused.is_some(), "{refused:?}");
    // It stays queued, and the executor may take it again.
    assert_eq!(queue_all(&engine).await.len(), 2);
    assert!(!engine.journal.entries().is_empty());
    assert_eq!(engine.tree.read().child(docs, "b.txt").unwrap(), Some(a));

    let dropped = engine
        .queue_drop(&queue_path("/docs"), true)
        .await
        .expect("drop");
    assert!(
        dropped.iter().all(|item| item.refused.is_none()),
        "{dropped:?}"
    );
    assert_eq!(engine.tree.read().child(docs, "a.txt").unwrap(), Some(a));
    assert_eq!(engine.tree.read().child(docs, "b.txt").unwrap(), None);
    assert_eq!(read_file(&engine, a).await, b"hello world");
}

#[tokio::test]
async fn queue_drop_is_refused_while_the_upload_runs() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _docs) = queue_forced_only(&backend, dir.path()).await;
    let ino = write_file(&engine, ROOT_INO, "new.txt", b"new");
    let pause = backend.pause_at(FakePoint::NewBeforeCommit);
    engine
        .queue_retry(&queue::QueueTarget::Id(ino))
        .await
        .expect("force");
    pause.reached().await;
    assert_eq!(
        queue_all(&engine).await[0].state,
        queue::QueueState::Running
    );
    assert!(matches!(
        engine.queue_drop(&queue::QueueTarget::All, true).await,
        Err(CoreError::Refused(_))
    ));
    assert_eq!(
        engine.tree.read().child(ROOT_INO, "new.txt").unwrap(),
        Some(ino)
    );
    pause.release();
    settle(&engine).await;
}

/// A step planned before the park or the drop must not start after it.
#[tokio::test]
async fn a_held_or_parked_entry_starts_no_step() {
    let journal = Journal::new(&config().upload);
    journal.touch(1);
    journal.touch(2);
    journal.park_by_user(&[1]);
    journal.hold(&[2]).expect("hold");
    assert!(!journal.start(1));
    assert!(!journal.start(2));
    assert!(journal.try_start_upload(1).is_none());
    assert!(journal.try_start_upload(2).is_none());
    journal.release(&[2]);
    assert!(journal.start(2));
    assert_eq!(journal.hold(&[1, 2]), Err(2));
}

#[tokio::test]
async fn sync_of_a_folder_returns_after_that_subtree_alone() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs) = queue_forced_only(&backend, dir.path()).await;
    write_file(&engine, docs, "inside.txt", b"in");
    write_file(&engine, ROOT_INO, "outside.txt", b"out");
    let outcome = engine
        .sync_path(Some("/docs"), Duration::from_secs(10))
        .await
        .expect("sync");
    assert_eq!(outcome, queue::SyncOutcome::default());
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let names = |nodes: Vec<RemoteNode>| -> Vec<String> {
        nodes.into_iter().map(|node| node.name).collect()
    };
    assert!(
        names(backend.list_children(&docs_link).await.expect("list"))
            .contains(&"inside.txt".to_owned())
    );
    assert!(
        !names(backend.list_children(&root).await.expect("list"))
            .contains(&"outside.txt".to_owned())
    );
    let left: Vec<String> = queue_all(&engine)
        .await
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(left, ["/outside.txt"]);

    // Without a path everything goes.
    let outcome = engine
        .sync_path(None, Duration::from_secs(10))
        .await
        .expect("sync");
    assert_eq!(outcome, queue::SyncOutcome::default());
    assert!(
        names(backend.list_children(&root).await.expect("list"))
            .contains(&"outside.txt".to_owned())
    );
}

/// The folder a synced file needs is forced too, and when it is parked the
/// sync says so at once instead of waiting for the timeout.
#[tokio::test]
async fn sync_reports_what_a_parked_entry_holds_up() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _docs) = queue_forced_only(&backend, dir.path()).await;
    let made = engine.mkdir(ROOT_INO, b"made", 0o755).expect("mkdir").ino;
    engine
        .queue_park(&queue::QueueTarget::Id(made))
        .await
        .expect("park");
    write_file(&engine, made, "inner.txt", b"x");
    let started = Instant::now();
    let outcome = engine
        .sync_path(Some("/made"), Duration::from_secs(60))
        .await
        .expect("sync");
    assert!(
        started.elapsed() < Duration::from_secs(30),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(outcome.pending, 1);
    assert_eq!(
        outcome.parked,
        [("/made".to_owned(), "parked by user".to_owned())]
    );
    engine
        .queue_retry(&queue_path("/made"))
        .await
        .expect("retry");
    let outcome = engine
        .sync_path(Some("/made"), Duration::from_secs(10))
        .await
        .expect("sync");
    assert_eq!(outcome, queue::SyncOutcome::default());
}

#[tokio::test]
async fn sync_gives_up_at_its_timeout() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _docs) = queue_forced_only(&backend, dir.path()).await;
    write_file(&engine, ROOT_INO, "new.txt", b"new");
    let pause = backend.pause_at(FakePoint::NewBeforeCommit);
    let outcome = engine
        .sync_path(None, Duration::from_millis(300))
        .await
        .expect("sync");
    assert_eq!(outcome.pending, 1);
    pause.reached().await;
    pause.release();
    settle(&engine).await;
}

#[tokio::test]
async fn queue_drop_leaves_a_local_only_file_alone() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, _docs) = queue_held(&backend, dir.path()).await;
    let ino = write_file(&engine, ROOT_INO, "only-here.log", b"no other copy");
    engine.tree.write().get_mut(ino).expect("node").local_only = true;
    engine.journal.touch(ino);

    let dropped = engine
        .queue_drop(&queue::QueueTarget::All, true)
        .await
        .expect("drop");
    assert!(dropped.iter().all(|item| item.id != ino), "{dropped:?}");
    assert_eq!(read_file(&engine, ino).await, b"no other copy");
}

#[tokio::test]
async fn a_step_of_a_dropped_entry_does_not_start() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval, _docs) = queue_held(&backend, dir.path()).await;
    assert!(!engine.journal.start(9_999_999), "no entry, nothing to run");
}
