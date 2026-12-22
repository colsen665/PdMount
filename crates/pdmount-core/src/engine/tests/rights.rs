//! Write access a share's tree can lose (D114).

use super::support::*;

/// D114: a share's tree that follows the server: a refused change closes
/// the gate and holds the queue; the files stay readable, a local change
/// does not lift the hold, and access coming back uploads them.
#[tokio::test]
async fn a_refused_change_closes_the_gate_and_holds_the_queue() {
    use pdmount_backend::fake::FakeRole;
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::new();
    let added = fake
        .add_root("Team", Some("owner@example.test"), Some(FakeRole::Editor))
        .expect("share");
    let share = added.share.clone().expect("share id");
    let tree = fake.tree(&added.volume, added.root.clone());
    let mut options =
        EngineOptions::in_dir(dir.path(), config(), test_device("dev-a"), fixed_clock());
    options.cache.disk_bytes = 1 << 20;
    let (engine, _inval) = Engine::open(Arc::new(tree), options).await.expect("engine");
    let told = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let hook = {
        let told = Arc::clone(&told);
        Arc::new(move |held: usize| {
            told.fetch_add(held.max(1), Ordering::SeqCst);
        })
    };
    engine.follow_write_refusals(hook);
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    engine.reserve_inos(16).await.expect("inos");
    write_file(&engine, ROOT_INO, "a.txt", b"first");
    settle(&engine).await;

    // The owner makes the user a viewer; the next upload is refused.
    fake.set_own_role(&share, Some(FakeRole::Viewer))
        .expect("viewer");
    let b = write_file(&engine, ROOT_INO, "b.txt", b"second");
    let start = Instant::now();
    while engine.write_gate_open() && start.elapsed() < Duration::from_secs(10) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(!engine.write_gate_open(), "the refusal closes the gate");
    assert!(engine.write_was_refused());
    assert!(told.load(Ordering::SeqCst) >= 1, "the hook is told");
    let counts = engine.queue_counts();
    assert_eq!((counts.pending, counts.parked), (0, 1), "{counts:?}");
    assert_eq!(
        engine.parked(),
        [("/b.txt".to_owned(), rights::NO_WRITE_ACCESS.to_owned())]
    );
    assert!(is_read_only(
        engine.create(ROOT_INO, b"c.txt", 0o644, true, WRITE)
    ));
    assert_eq!(read_file(&engine, b).await, b"second", "still readable");
    // Reading and closing again does not lift the hold.
    let (handle, _) = engine.open_file(b, READ).expect("open");
    engine.release_file(handle);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(engine.queue_counts().parked, 1);

    // Editor again: the gate opens and the held change uploads.
    fake.set_own_role(&share, Some(FakeRole::Editor))
        .expect("editor");
    assert_eq!(engine.restore_write_access(), 1);
    assert!(engine.write_gate_open() && !engine.write_was_refused());
    settle(&engine).await;
    let names: Vec<String> = fake
        .tree(&added.volume, added.root.clone())
        .list_children(&added.root)
        .await
        .expect("list")
        .into_iter()
        .map(|node| node.name)
        .collect();
    assert!(names.contains(&"b.txt".to_owned()), "{names:?}");
}

/// D114: an engine that does not follow the server (My Files) parks only
/// the refused entry and keeps its gate open.
#[tokio::test]
async fn my_files_keeps_its_gate_when_a_change_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    backend.inject_failure(
        pdmount_backend::fake::FakeOp::UploadNew,
        BackendError::PermissionDenied,
    );
    write_file(&engine, ROOT_INO, "x.txt", b"x");
    let start = Instant::now();
    while engine.queue_counts().parked == 0 && start.elapsed() < Duration::from_secs(10) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(engine.queue_counts().parked, 1);
    assert!(engine.write_gate_open());
    assert!(!engine.write_was_refused());
}
