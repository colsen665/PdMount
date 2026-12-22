//! A retired tree acknowledges no change committed after it (D114).

use super::support::*;

/// D114 (review): once a tree is retired (a gone share), the reply of a
/// change whose commit ends later answers EIO, so a write is never
/// acknowledged and then left out of the export; the write gate is closed.
/// A change that committed before is acknowledged.
#[tokio::test]
async fn a_retired_engine_acknowledges_no_change_after_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let reply = |engine: &Engine| {
        let (sender, receiver) = std::sync::mpsc::channel();
        engine.after_commit_kept(move |kept| {
            let _ = sender.send(kept);
        });
        receiver
    };
    let (attr, handle) = engine
        .create(ROOT_INO, b"kept.txt", 0o644, true, WRITE)
        .expect("create");
    engine.write_local(handle, 0, b"before").expect("write");
    let before = reply(&engine);
    engine.store.flush().await.expect("flush");
    assert!(before.recv().expect("reply").is_ok());

    // A write in flight when the tree is retired: queued, then retired,
    // then committed (the writer thread waits for `release` first).
    let (release, wait) = std::sync::mpsc::channel::<()>();
    engine.store.write(move |_| {
        let _ = wait.recv();
        Ok(())
    });
    engine.write_local(handle, 6, b" in flight").expect("write");
    let in_flight = reply(&engine);
    engine.retire();
    release.send(()).expect("release");
    engine.store.flush().await.expect("flush");
    assert!(matches!(
        in_flight.recv().expect("reply"),
        Err(CoreError::Errno(nix::libc::EIO))
    ));
    assert!(engine.is_retired() && !engine.write_gate_open());
    assert!(matches!(
        engine.write_local(handle, 0, b"after"),
        Err(CoreError::ReadOnly)
    ));
    engine.release_file(handle);
    // Its content stays queued for the export.
    assert!(engine.queue_counts().pending > 0);
    assert_eq!(read_file(&engine, attr.ino).await, b"before in flight");
    engine.shutdown().await.expect("shutdown");
}
