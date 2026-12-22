//! The shutdown grace for running uploads (M4.12).

use super::support::*;

// ---- shutdown grace, read-only mounts, remote fsync paths (M4.12) ----

/// A running upload finishes within the grace; nothing new starts. What did
/// not start is still pending at the next mount.
#[tokio::test]
async fn shutdown_waits_for_a_running_upload_and_starts_nothing_new() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _docs) = queue_forced_only(&backend, dir.path()).await;
    let running = write_file(&engine, ROOT_INO, "running.txt", b"run");
    let pause = backend.pause_at(FakePoint::NewBeforeCommit);
    engine
        .queue_retry(&queue::QueueTarget::Id(running))
        .await
        .expect("force");
    pause.reached().await;
    let later = write_file(&engine, ROOT_INO, "later.txt", b"later");
    engine.stop_starting();
    engine.journal.force(later);
    let stopping = tokio::spawn({
        let engine = Arc::clone(&engine);
        async move { engine.shutdown().await }
    });
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!stopping.is_finished(), "it waits for the upload");
    pause.release();
    stopping.await.expect("join").expect("shutdown");
    let names = remote_names(&backend).await;
    assert!(names.contains(&"running.txt".to_owned()), "{names:?}");
    assert!(!names.contains(&"later.txt".to_owned()), "{names:?}");
    drop(engine);

    let (engine, _docs) = queue_forced_only(&backend, dir.path()).await;
    let left: Vec<String> = queue_all(&engine)
        .await
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(left, ["/later.txt"]);
    settle(&engine).await;
    assert!(
        remote_names(&backend)
            .await
            .contains(&"later.txt".to_owned())
    );
}

#[tokio::test]
async fn shutdown_gives_up_on_a_running_upload_after_the_grace() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let mut config = config();
    config.upload.debounce = HumanDuration(Duration::from_secs(3600));
    config.timeouts.shutdown_grace = HumanDuration(Duration::from_millis(200));
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let ino = write_file(&engine, ROOT_INO, "slow.txt", b"slow");
    let pause = backend.pause_at(FakePoint::NewBeforeCommit);
    engine.journal.force(ino);
    pause.reached().await;
    let started = Instant::now();
    engine.shutdown().await.expect("shutdown");
    assert!(started.elapsed() >= Duration::from_millis(200));
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(engine.queue_counts().in_flight, 1);
    assert!(
        !remote_names(&backend)
            .await
            .contains(&"slow.txt".to_owned())
    );
    pause.release();
}
