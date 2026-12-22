//! Prefetch pacing and readahead (D135).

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
    // Turns start at 0, 0.5 and 1.0 s; each prefetches one file with two
    // calls (block list, block). Unpaced, all 20 files would be done.
    let calls = engine.metrics().backend_calls.load(Ordering::Relaxed) - before;
    assert_eq!(calls, 6, "backend calls in 1.2 s");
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
