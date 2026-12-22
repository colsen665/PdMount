//! Connectivity: offline, back online, `needs_login` (docs/design/09-sync-engine.md §9.6, D041).

use super::support::*;

// ---- connectivity (docs/design/09-sync-engine.md §9.6, D041) ----

#[tokio::test]
async fn offline_after_three_connection_failures_and_back_after_a_probe() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (backend, config) = faulty(dir.path()).await;
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.gate.set_interval(Duration::ZERO);
    let fake_dir = dir.path().join("fake");
    pdmount_backend::fake::add_fault(&fake_dir, offline_rule()).expect("fault");
    for _ in 0..2 {
        engine.backend.storage_info().await.unwrap_err();
    }
    assert_eq!(engine.health().state(), Connectivity::Online);
    engine.backend.storage_info().await.unwrap_err();
    assert_eq!(engine.health().state(), Connectivity::Offline);

    let task = Arc::clone(&engine);
    tokio::spawn(async move { task.run_health().await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        engine.health().state(),
        Connectivity::Offline,
        "a failed probe changes nothing"
    );
    pdmount_backend::fake::clear_faults(&fake_dir, None).expect("clear");
    eventually("the probe to find the server", || {
        engine.health().state() == Connectivity::Online
    })
    .await;
}

#[tokio::test]
async fn writes_are_accepted_and_uploaded_after_reconnect() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (backend, config) = faulty(dir.path()).await;
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.gate.set_interval(Duration::ZERO);
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let fake_dir = dir.path().join("fake");
    pdmount_backend::fake::add_fault(&fake_dir, offline_rule()).expect("fault");
    engine.health().set(Connectivity::Offline);
    engine.start_background();

    let remote_changes = backend.changes().len();
    let ino = write_file(&engine, ROOT_INO, "made-offline.txt", b"written offline");
    let calls = engine.metrics().backend_calls.load(Ordering::Relaxed);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(engine.health().state(), Connectivity::Offline);
    assert_eq!(engine.queue_counts().pending, 1);
    assert!(engine.parked().is_empty());
    assert_eq!(
        backend.changes().len(),
        remote_changes,
        "nothing reaches the drive while offline"
    );
    assert!(
        engine.metrics().backend_calls.load(Ordering::Relaxed) - calls <= 6,
        "only probes ask the server while offline"
    );
    assert_eq!(read_file(&engine, ino).await, b"written offline");

    pdmount_backend::fake::clear_faults(&fake_dir, None).expect("clear");
    settle(&engine).await;
    assert_eq!(
        fake_tree(&backend).await["/made-offline.txt"].content,
        b"written offline"
    );
    assert_eq!(engine.health().state(), Connectivity::Online);
}

#[tokio::test]
async fn offline_uncached_reads_fail_within_offline_read() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (backend, config) = faulty(dir.path()).await;
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let top = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;
    pdmount_backend::fake::add_fault(&dir.path().join("fake"), offline_rule()).expect("fault");
    let (handle, _) = engine.open_file(top, READ).expect("open");
    let started = Instant::now();
    let error = engine.read(handle, 0, 10).await.expect_err("uncached");
    assert!(
        matches!(error, CoreError::Backend(BackendError::Offline(_))),
        "{error:?}"
    );
    assert!(
        started.elapsed() < engine.config().timeouts.offline_read.0,
        "the answer must not wait for a timeout"
    );
    // The listing of an unlisted directory fails the same way.
    let docs = found(hot(|| engine.lookup(ROOT_INO, b"docs")).expect("lookup")).ino;
    assert!(engine.ensure_listed(docs).await.is_err());
}

#[tokio::test]
async fn needs_login_short_circuits_network_calls() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (backend, config) = faulty(dir.path()).await;
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    let fake_dir = dir.path().join("fake");
    pdmount_backend::fake::add_fault(
        &fake_dir,
        pdmount_backend::fake::FaultRule {
            kind: pdmount_backend::fake::FaultKind::Unauthorized,
            until_ms: None,
            client: None,
        },
    )
    .expect("fault");
    assert_eq!(
        engine.backend.storage_info().await.unwrap_err(),
        BackendError::Unauthorized
    );
    assert_eq!(engine.health().state(), Connectivity::NeedsLogin);

    // The server would answer now, but nothing is sent.
    pdmount_backend::fake::clear_faults(&fake_dir, None).expect("clear");
    assert_eq!(
        engine.backend.storage_info().await.unwrap_err(),
        BackendError::Unauthorized
    );
    assert_eq!(engine.health().state(), Connectivity::NeedsLogin);
    // A login ends it.
    engine.health().set(Connectivity::Online);
    engine.backend.storage_info().await.expect("online again");
}

/// A rejected session keeps the mount up (D042): local writes are accepted
/// and queued, and a login's kick ends the state once the server answers
/// again; then the queue drains.
#[tokio::test]
async fn needs_login_accepts_writes_and_a_kick_after_the_login_drains_them() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (backend, config) = faulty(dir.path()).await;
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.gate.set_interval(Duration::ZERO);
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let fake_dir = dir.path().join("fake");
    pdmount_backend::fake::add_fault(
        &fake_dir,
        pdmount_backend::fake::FaultRule {
            kind: pdmount_backend::fake::FaultKind::Unauthorized,
            until_ms: None,
            client: None,
        },
    )
    .expect("fault");
    engine.health().set(Connectivity::NeedsLogin);
    start_journal(&engine);
    let task = Arc::clone(&engine);
    tokio::spawn(async move { task.run_health().await });

    write_file(&engine, ROOT_INO, "queued.txt", b"queued");
    assert_eq!(engine.queue_counts().pending, 1);
    assert_eq!(engine.queue_counts().parked, 0);

    // The new session is not accepted yet: the probe is rejected again.
    engine.health().kick();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(engine.health().state(), Connectivity::NeedsLogin);
    assert_eq!(engine.queue_counts().pending, 1);

    pdmount_backend::fake::clear_faults(&fake_dir, None).expect("clear");
    engine.health().kick();
    eventually("the kick to end needs_login", || {
        engine.health().state() == Connectivity::Online
    })
    .await;
    settle(&engine).await;
    assert!(fake_tree(&backend).await.contains_key("/queued.txt"));
}

#[tokio::test]
async fn journal_does_not_park_while_offline() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (backend, config) = faulty(dir.path()).await;
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.gate.set_interval(Duration::ZERO);
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let fake_dir = dir.path().join("fake");
    pdmount_backend::fake::add_fault(&fake_dir, offline_rule()).expect("fault");
    // The journal alone: its own failures take the engine offline.
    start_journal(&engine);
    write_file(&engine, ROOT_INO, "queued.txt", b"queued");
    eventually("the journal's failures to take the engine offline", || {
        engine.health().state() == Connectivity::Offline
    })
    .await;
    assert_eq!(engine.queue_counts().parked, 0);
    assert_eq!(engine.queue_counts().pending, 1);

    pdmount_backend::fake::clear_faults(&fake_dir, None).expect("clear");
    let task = Arc::clone(&engine);
    tokio::spawn(async move { task.run_health().await });
    settle(&engine).await;
    assert!(fake_tree(&backend).await.contains_key("/queued.txt"));
}
