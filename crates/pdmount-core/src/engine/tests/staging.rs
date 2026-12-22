//! Staged files: base blocks, quota and size limits, staging across a crash.

use super::support::*;

#[tokio::test]
async fn a_remote_file_too_large_to_stage_is_efbig() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup"));
    // A size only the uploader's claim backs (S-5).
    engine.tree.write().get_mut(file.ino).expect("node").size = 1 << 62;

    let (handle, _) = engine.open_file(file.ino, WRITE).expect("open");
    let error = engine
        .write_local(handle, 1 << 61, b"x")
        .expect_err("staged");
    engine.release_file(handle);
    assert!(matches!(error, CoreError::FileTooLarge), "{error:?}");
    assert_eq!(error.errno(), nix::libc::EFBIG);
    assert!(!engine.staging.data_path(file.ino).exists());
    assert!(!engine.staged.lock().contains_key(&file.ino));
}

#[tokio::test]
async fn partial_overwrites_materialize_the_base_block() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup")).ino;
    let (handle, _) = engine.open_file(file, WRITE).expect("open");
    assert!(matches!(
        engine.write_local(handle, 3, b"ab"),
        Err(CoreError::NeedsMaterialize(_))
    ));
    engine
        .write(handle, 3, b"ab".to_vec())
        .await
        .expect("slow write");
    engine.write_local(handle, 10, b"++").expect("append");
    engine.release_file(handle);
    assert_eq!(read_file(&engine, file).await, b"012ab56789++");
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/top.bin"].content, b"012ab56789++");
}

/// A write lands while a staged read downloads its base: the read plans
/// again instead of failing with EIO.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_staged_read_survives_a_write_while_it_fetches_the_base() {
    use crate::staging::GRID;
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    let content: Vec<u8> = (0..3 * GRID).map(|i| (i % 251) as u8).collect();
    backend
        .upload_new(
            &root,
            "big.bin",
            UploadSource::Bytes(Bytes::from(content.clone())),
            meta(),
        )
        .await
        .expect("upload");
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = found(engine.lookup(ROOT_INO, b"big.bin").expect("lookup")).ino;
    let (writer, _) = engine.open_file(file, WRITE).expect("open");
    // A whole block written at the end: the file is staged on its base.
    let tail = vec![b'z'; GRID as usize];
    engine.write_local(writer, 2 * GRID, &tail).expect("stage");
    let (reader, _) = engine.open_file(file, READ).expect("open");

    // The read spans the first block boundary: one base piece at GRID - 10.
    backend.set_latency(Duration::from_millis(400));
    let read = {
        let engine = Arc::clone(&engine);
        tokio::spawn(async move { engine.read(reader, GRID - 10, 20).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    // Block 0 becomes staging data: the base piece now starts at GRID.
    let head = vec![b'a'; GRID as usize];
    engine.write_local(writer, 0, &head).expect("write");
    let data = read.await.expect("task").expect("read");
    backend.set_latency(Duration::ZERO);

    let mut expected = vec![b'a'; 10];
    expected.extend_from_slice(&content[GRID as usize..GRID as usize + 10]);
    assert_eq!(&data[..], &expected[..]);
    engine.release_file(reader);
    engine.release_file(writer);
}

/// Uploads commit while writes and truncations keep coming: none of them is
/// lost, and the size always matches the content (fsx found a write that
/// landed between an upload's commit and its unstaging).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn writes_racing_upload_commits_are_kept() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let mut config = config();
    config.upload.debounce = HumanDuration(Duration::from_millis(1));
    config.upload.max_dirty_age = HumanDuration(Duration::from_millis(1));
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = write_file(&engine, ROOT_INO, "racy.bin", b"");
    let (handle, _) = engine.open_file(file, WRITE).expect("open");
    let writer = Arc::clone(&engine);
    let expected = tokio::spawn(async move {
        let mut expected = Vec::new();
        for round in 0..4000u32 {
            if round % 500 == 499 {
                let size = expected.len() as u64 / 2;
                let change = SetAttr {
                    size: Some(size),
                    handle: Some(handle),
                    ..SetAttr::default()
                };
                writer.setattr_slow(file, change).await.expect("truncate");
                expected.truncate(size as usize);
            } else {
                let chunk = round.to_le_bytes();
                writer
                    .write(handle, expected.len() as u64, chunk.to_vec())
                    .await
                    .expect("write");
                expected.extend_from_slice(&chunk);
            }
            let size = writer.getattr(file).expect("attr").size;
            assert_eq!(size, expected.len() as u64, "round {round}");
            if round % 4 == 0 {
                // Room for the uploads to start.
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        }
        expected
    })
    .await
    .expect("writer");
    engine.release_file(handle);
    assert_eq!(read_file(&engine, file).await, expected);
    settle(&engine).await;
    assert_eq!(read_file(&engine, file).await, expected);
    assert_eq!(fake_tree(&backend).await["/racy.bin"].content, expected);
    assert!(engine.metrics().uploads.load(Ordering::Relaxed) > 1);
}

/// A new file has no staging sidecar (D067): startup finds its staging by
/// the data file, not as missing content to recreate empty.
#[tokio::test]
async fn a_pending_new_file_without_a_sidecar_survives_a_crash() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let ino = {
        // No executor: the file is only local when the "daemon" dies.
        let (engine, _inval) = open(&backend, dir.path()).await;
        engine.ensure_listed(ROOT_INO).await.expect("list");
        let ino = write_file(&engine, ROOT_INO, "new.txt", b"no sidecar");
        engine.fsync(ino).await.expect("fsync");
        engine.store.crash();
        ino
    };
    let staging = dir.path().join("staging");
    assert!(staging.join(ino.to_string()).exists());
    assert!(!staging.join(format!("{ino}.state")).exists());
    let engine = running(&backend, dir.path()).await;
    assert_eq!(read_file(&engine, ino).await, b"no sidecar");
    settle(&engine).await;
    assert_eq!(fake_tree(&backend).await["/new.txt"].content, b"no sidecar");
}

/// A kill -9 loses the store writes still queued. Staging the stored rows
/// name must outlive it: after an upload and after an unlink.
#[tokio::test]
async fn staging_outlives_a_crash_before_its_rows_are_committed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let staging = |ino: Ino| dir.path().join("staging").join(ino.to_string());
    let (uploaded, unlinked) = {
        let engine = running(&backend, dir.path()).await;
        engine.ensure_listed(ROOT_INO).await.expect("list");
        let uploaded = write_file(&engine, ROOT_INO, "uploaded.txt", b"uploaded");
        engine.store.flush().await.expect("commit");
        engine.store.crash();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !fake_tree(&backend).await.contains_key("/uploaded.txt") {
            assert!(Instant::now() < deadline, "the upload did not happen");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        settle(&engine).await;
        assert!(
            staging(uploaded).exists(),
            "staging deleted after the upload"
        );
        let _ = engine.shutdown().await;
        // No executor this time: the unlinked file never uploads.
        let (engine, _inval) = open(&backend, dir.path()).await;
        engine.reserve_inos(16).await.expect("inos");
        let unlinked = write_file(&engine, ROOT_INO, "unlinked.txt", b"unlinked");
        engine.store.flush().await.expect("commit");
        engine.store.crash();
        engine.unlink(ROOT_INO, b"unlinked.txt").expect("unlink");
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(
            staging(unlinked).exists(),
            "staging deleted after the unlink"
        );
        (uploaded, unlinked)
    };
    let engine = running(&backend, dir.path()).await;
    assert_eq!(read_file(&engine, uploaded).await, b"uploaded");
    assert_eq!(read_file(&engine, unlinked).await, b"unlinked");
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/uploaded.txt"].content, b"uploaded");
    assert_eq!(tree["/unlinked.txt"].content, b"unlinked");
    let created = backend
        .changes()
        .iter()
        .filter(|c| matches!(c, FakeChange::CreatedFile { name, .. } if name == "uploaded.txt"))
        .count();
    assert_eq!(created, 1, "the recorded upload was repeated");
}

#[tokio::test]
async fn writes_beyond_the_quota_fail_at_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    backend.set_quota(100);
    let engine = running(&backend, dir.path()).await;
    engine.refresh_storage().await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let (_, handle) = engine
        .create(ROOT_INO, b"f", 0o644, true, WRITE)
        .expect("create");
    engine.write_local(handle, 0, &[0; 50]).expect("fits");
    assert!(matches!(
        engine.write_local(handle, 50, &[0; 50]),
        Err(CoreError::NoSpace)
    ));
    // Overwriting within the file needs no new space.
    engine.write_local(handle, 0, &[1; 50]).expect("overwrite");
    engine.release_file(handle);
}

#[tokio::test]
async fn a_read_across_a_replaced_staging_reads_the_current_content() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, ino) = partly_staged(&backend, dir.path()).await;
    let (handle, _) = engine.open_file(ino, READ).expect("open");
    backend.set_latency(Duration::from_millis(500));
    // One byte of the staging file, and one of the base, still to fetch.
    let reader = {
        let engine = Arc::clone(&engine);
        tokio::spawn(async move {
            engine
                .read(handle, crate::staging::GRID - 1, 2)
                .await
                .map(ReadData::into_vec)
        })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    engine
        .queue_drop(&queue::QueueTarget::Id(ino), true)
        .await
        .expect("drop");
    overwrite(&engine, ino, b"Y");
    let read = reader.await.expect("reader");
    assert_eq!(read.expect("read"), b"", "the file is one byte long now");
}

#[tokio::test]
async fn a_late_materialize_does_not_write_into_a_newer_staging() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, ino) = partly_staged(&backend, dir.path()).await;
    backend.set_latency(Duration::from_millis(500));
    let late = {
        let engine = Arc::clone(&engine);
        tokio::spawn(async move { engine.materialize(ino, &[1], Priority::Interactive).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    engine
        .queue_drop(&queue::QueueTarget::Id(ino), true)
        .await
        .expect("drop");
    overwrite(&engine, ino, b"Y");
    late.await.expect("task").expect("materialize");
    let on_disk = std::fs::metadata(engine.staging.data_path(ino)).expect("staging");
    assert_eq!(
        on_disk.len(),
        1,
        "the old staging's block went into the new file"
    );
    backend.set_latency(Duration::ZERO);
    assert_eq!(read_file(&engine, ino).await, b"Y");
}
