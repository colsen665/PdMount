//! Opening a stored tree: inode numbers, a remount, another account's state database.

use super::support::*;

#[tokio::test]
async fn a_remount_serves_the_stored_tree_with_the_same_inodes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let first = {
        let (engine, _inval) = open(&backend, dir.path()).await;
        engine.ensure_listed(ROOT_INO).await.expect("list");
        let attr = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup"));
        engine.shutdown().await.expect("shutdown");
        attr
    };
    let (engine, _inval) = open(&backend, dir.path()).await;
    let calls = engine.metrics().backend_calls.load(Ordering::Relaxed);
    let again = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup"));
    assert_eq!(again, first);
    assert_eq!(
        engine.metrics().backend_calls.load(Ordering::Relaxed),
        calls
    );
}

#[tokio::test]
async fn inode_numbers_are_never_reused_across_reopen() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let reserved = {
        let (engine, _inval) = open(&backend, dir.path()).await;
        engine.ensure_listed(ROOT_INO).await.expect("list");
        let reserved = engine.inos.lock().reserved;
        engine.shutdown().await.expect("shutdown");
        reserved
    };
    let (engine, _inval) = open(&backend, dir.path()).await;
    assert!(engine.inos.lock().next > reserved);
}

#[tokio::test]
async fn a_state_database_of_another_account_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    drop(open(&backend, dir.path()).await);
    let store = Store::open(&dir.path().join("state.db")).expect("store");
    store
        .write_durable(|conn| meta_set(conn, "root_link", "someone-else"))
        .await
        .expect("write");
    drop(store);
    let result = Engine::open(
        Arc::new(backend),
        EngineOptions::in_dir(
            dir.path(),
            Config::default(),
            test_device("dev-a"),
            fixed_clock(),
        ),
    )
    .await;
    assert!(
        matches!(result, Err(CoreError::Store(message)) if message.contains("another account"))
    );
}
