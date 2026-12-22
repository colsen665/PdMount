//! File content: reads, the read pool, unlinked open files, `ftruncate`, `fsync` (docs/design/06-read-path.md §6, docs/design/07-write-path.md §7).

use super::support::*;

/// fsync reports a deferred error once, and the cleared error is on disk
/// when it returns: a crash right after does not report it again.
#[tokio::test]
async fn fsync_reports_a_deferred_error_once_across_a_crash() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    backend.inject_failure(
        pdmount_backend::fake::FakeOp::UploadNew,
        pdmount_backend::BackendError::QuotaExceeded,
    );
    let ino = {
        let engine = running(&backend, dir.path()).await;
        engine.ensure_listed(ROOT_INO).await.expect("list");
        let (attr, handle) = engine
            .create(ROOT_INO, b"big", 0o644, true, WRITE)
            .expect("create");
        engine.write_local(handle, 0, &[1; 64]).expect("write");
        engine.release_file(handle);
        let counts = engine.drain(Duration::from_secs(10)).await;
        assert_eq!(counts.parked, 1);
        assert!(matches!(
            engine.fsync(attr.ino).await,
            Err(CoreError::Errno(nix::libc::ENOSPC))
        ));
        engine.store.crash();
        let _ = engine.shutdown().await;
        attr.ino
    };
    let (engine, _inval) = open(&backend, dir.path()).await;
    assert!(engine.fsync(ino).await.is_ok(), "reported once");
}

#[tokio::test]
async fn an_open_unlinked_file_stays_readable() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup")).ino;
    let (handle, _) = engine.open_file(file, READ).expect("open");
    engine.unlink(ROOT_INO, b"top.bin").expect("unlink");
    assert_eq!(
        engine.read(handle, 0, 100).await.expect("read"),
        b"0123456789"
    );
    engine.release_file(handle);
    engine.forget(file, 1);
    settle(&engine).await;
    assert!(!fake_tree(&backend).await.contains_key("/top.bin"));
}

#[tokio::test]
async fn read_all_helper_matches_reads() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup")).ino;
    assert_eq!(read_all(&engine, file).await, b"0123456789");
}

#[tokio::test]
async fn a_read_over_more_blocks_than_pool_slots_holds_few() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    // 400 blocks of 4 bytes against 79 slots of the smallest pool class.
    let content: Vec<u8> = (0..1600u32).map(|i| (i % 251) as u8).collect();
    let root = backend.root().await.expect("root").link_id;
    backend
        .upload_new(
            &root,
            "many.bin",
            UploadSource::Bytes(Bytes::from(content.clone())),
            meta(),
        )
        .await
        .expect("upload");
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = found(engine.lookup(ROOT_INO, b"many.bin").expect("lookup")).ino;
    // Holding every block would make each download past the 79th wait 5 s
    // for a slot.
    let started = std::time::Instant::now();
    let read = tokio::time::timeout(Duration::from_secs(5), read_file(&engine, file));
    assert_eq!(read.await.expect("the read waited for slots"), content);
    let (handle, _) = engine.open_file(file, READ).expect("open");
    let local = hot(|| engine.read_local(handle, 0, 1600)).expect("local");
    assert_eq!(local.map(|(data, _)| data).as_deref(), Some(&content[..]));
    engine.release_file(handle);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(
        engine
            .metrics()
            .cache_pool_fallbacks
            .load(Ordering::Relaxed),
        0
    );
}

#[tokio::test]
async fn ftruncate_through_a_writable_handle_ignores_the_mode() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    // open(O_CREAT | O_RDWR, 0) hands the creator a writable handle.
    let (attr, handle) = engine
        .create(ROOT_INO, b"mode0", 0, true, WRITE)
        .expect("create");
    engine.write_local(handle, 0, b"data").expect("write");
    let truncate = SetAttr {
        size: Some(0),
        ..SetAttr::default()
    };
    assert!(
        matches!(
            engine.setattr(attr.ino, &truncate),
            Err(CoreError::AccessDenied)
        ),
        "truncate(2) by path checks the mode"
    );
    let ftruncate = SetAttr {
        handle: Some(handle),
        ..truncate
    };
    assert_eq!(
        engine
            .setattr(attr.ino, &ftruncate)
            .expect("ftruncate")
            .size,
        0
    );
    engine.release_file(handle);
}

#[tokio::test]
async fn remote_fsync_paths_select_by_the_path_from_the_mount_root() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let mut config = config();
    config.fsync.remote_paths = vec!["/docs/**".to_owned()];
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list");
    let inside = write_file(&engine, docs, "x", b"x");
    let outside = write_file(&engine, ROOT_INO, "y", b"y");
    assert!(engine.fsync_is_remote(inside));
    assert!(!engine.fsync_is_remote(outside));
    // The path at fsync time counts.
    engine
        .rename(docs, b"x", ROOT_INO, b"z", RenameMode::NoReplace)
        .expect("rename");
    assert!(!engine.fsync_is_remote(inside));
}
