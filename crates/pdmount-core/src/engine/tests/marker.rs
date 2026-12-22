//! This device's pending marker (D076).

use super::support::*;

// ---- pending marker (D076) ----

/// Device A leaves a marker with what is queued, no file names; B reads it
/// through its event stream and announces it once; A's drain trashes it,
/// and B forgets it.
#[tokio::test]
async fn a_marker_is_written_read_by_another_device_and_trashed_after_the_drain() {
    let backend = marker_drive().await;
    let dir_b = tempfile::tempdir().expect("tempdir");
    let (b, _inval_b) = open_device(&backend, dir_b.path(), config(), "dev-b").await;
    b.gate.set_interval(Duration::ZERO);
    b.ensure_listed(ROOT_INO).await.expect("list");
    let mut notices = b.subscribe_incoming();

    let dir_a = tempfile::tempdir().expect("tempdir");
    let (a, _inval_a) = open_device(&backend, dir_a.path(), marker_config(), "dev-a").await;
    a.gate.set_interval(Duration::ZERO);
    a.start_background();
    a.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(a.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    a.ensure_listed(docs).await.expect("list");
    write_file(&a, docs, "secret-name.txt", b"0123456789");
    write_file(&a, ROOT_INO, "other.txt", b"abc");
    let deadline = Instant::now() + Duration::from_secs(5);
    assert_eq!(
        a.leave_pending_marker(deadline).await,
        marker::MarkerOutcome::Written {
            entries: 2,
            bytes: 13
        }
    );
    let body = marker_on_drive(&backend, "dev-a").await.expect("a marker");
    let text = String::from_utf8(body.clone()).expect("utf-8");
    assert!(!text.contains("secret-name"), "{text}");
    let json: serde_json::Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(
        json,
        serde_json::json!({
            "version": 1, "device": "dev-a", "time": CLOCK_SECS, "entries": 2, "bytes": 13
        })
    );
    // A second unfinished stop gives it a new revision, not a second file.
    assert!(matches!(
        a.leave_pending_marker(deadline).await,
        marker::MarkerOutcome::Written { .. }
    ));
    let tree = fake_tree(&backend).await;
    assert_eq!(
        tree.keys()
            .filter(|path| path.starts_with("/.pdmount/"))
            .count(),
        1,
        "{tree:?}"
    );
    assert!(a.own_pending_marker().is_some());

    b.sync_events().await.expect("events");
    b.scan_markers().await.expect("scan");
    let incoming = b.incoming_markers();
    assert_eq!(incoming.len(), 1, "{incoming:?}");
    assert_eq!(incoming[0].device.as_deref(), Some("dev-a"));
    assert_eq!((incoming[0].entries, incoming[0].bytes), (2, 13));
    assert_eq!(
        notices.try_recv().expect("a notice").markers[0].device_id,
        incoming[0].device_id
    );
    b.scan_markers().await.expect("scan");
    assert!(notices.try_recv().is_err(), "announced twice");

    // The drain: the watcher trashes the marker.
    a.drain(Duration::from_secs(10)).await;
    wait_for("the marker's trash", || async {
        marker_on_drive(&backend, "dev-a").await.is_none()
    })
    .await;
    wait_for("the watcher", || async { a.own_pending_marker().is_none() }).await;
    b.sync_events().await.expect("events");
    b.scan_markers().await.expect("scan");
    assert!(b.incoming_markers().is_empty());
}

/// Nothing queued, no marker.
#[tokio::test]
async fn an_empty_queue_leaves_no_marker() {
    let backend = marker_drive().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let (engine, _inval) = open_with(&backend, dir.path(), marker_config()).await;
    assert_eq!(
        engine
            .leave_pending_marker(Instant::now() + Duration::from_secs(5))
            .await,
        marker::MarkerOutcome::Empty
    );
    assert!(!fake_tree(&backend).await.contains_key("/.pdmount"));
}

/// A marker from another device is untrusted: too large, malformed or of
/// an unknown version, it is ignored; its device name is cleaned.
#[tokio::test]
async fn markers_of_other_devices_are_bounded_and_cleaned() {
    let backend = marker_drive().await;
    upload_marker(&backend, "big", &vec![b' '; marker::MAX_MARKER_BYTES + 1]).await;
    upload_marker(&backend, "junk", b"{\"version\":1,\"entries\":\"x\"}").await;
    upload_marker(
        &backend,
        "v2",
        br#"{"version":2,"time":1,"entries":1,"bytes":1}"#,
    )
    .await;
    let evil = serde_json::json!({
        "version": 1, "device": "\u{1b}]0;title\u{7}evil\u{202e}", "time": 5, "entries": 4, "bytes": 9
    });
    upload_marker(&backend, "evil", &serde_json::to_vec(&evil).expect("json")).await;
    let dir = tempfile::tempdir().expect("tempdir");
    let (engine, _inval) = open_device(&backend, dir.path(), config(), "dev-b").await;
    engine.gate.set_interval(Duration::ZERO);
    engine.ensure_listed(ROOT_INO).await.expect("list");
    engine.scan_markers().await.expect("scan");
    let incoming = engine.incoming_markers();
    assert_eq!(incoming.len(), 1, "{incoming:?}");
    assert_eq!(incoming[0].device.as_deref(), Some("?]0;title?evil?"));
    assert_eq!(incoming[0].entries, 4);
}

/// `.pdmount` is read-only in the mount (EROFS, D019): its name in the
/// root cannot be taken or removed, nothing in it changes, and its
/// attributes have no write bits. Reading works.
#[tokio::test]
async fn the_marker_folder_is_read_only() {
    let backend = marker_drive().await;
    upload_marker(
        &backend,
        "dev-x",
        &marker::encode(Some("x"), CLOCK_SECS, 1, 1),
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let folder = found(engine.lookup(ROOT_INO, b".pdmount").expect("lookup"));
    assert_eq!(folder.perm & 0o222, 0);
    engine.ensure_listed(folder.ino).await.expect("list");
    let name = marker::marker_name(&test_device("dev-x").id);
    let file = found(engine.lookup(folder.ino, name.as_bytes()).expect("lookup"));
    assert_eq!(file.perm & 0o222, 0);
    assert_eq!(engine.getattr(file.ino).expect("attr").perm & 0o222, 0);
    assert!(!read_file(&engine, file.ino).await.is_empty());
    assert_eq!(
        engine
            .xattr(file.ino, surface::XATTR_ACCESS)
            .expect("xattr")
            .as_deref(),
        Some("ro")
    );

    let ro = |result: Result<()>| assert!(matches!(result, Err(CoreError::ReadOnly)), "{result:?}");
    let chmod = |mode| SetAttr {
        mode: Some(mode),
        ..SetAttr::default()
    };
    ro(engine.rmdir(ROOT_INO, b".pdmount"));
    ro(engine.unlink(folder.ino, name.as_bytes()));
    ro(engine
        .create(folder.ino, b"new", 0o644, true, WRITE)
        .map(drop));
    ro(engine.mkdir(folder.ino, b"d", 0o755).map(drop));
    ro(engine.open_file(file.ino, WRITE).map(drop));
    ro(engine.setattr(file.ino, &chmod(0o644)).map(drop));
    ro(engine.setattr(folder.ino, &chmod(0o777)).map(drop));
    ro(engine.access(file.ino, MAY_WRITE));
    let rename = |from: Ino, name: &[u8], to: Ino, new_name: &[u8]| {
        engine.rename(from, name, to, new_name, RenameMode::Replace)
    };
    ro(rename(ROOT_INO, b".pdmount", ROOT_INO, b"moved"));
    ro(rename(folder.ino, name.as_bytes(), ROOT_INO, b"out"));
    let top = write_file(&engine, ROOT_INO, "top.txt", b"t");
    ro(rename(ROOT_INO, b"top.txt", folder.ino, b"in"));
    ro(rename(ROOT_INO, b"top.txt", ROOT_INO, b".pdmount"));
    assert!(engine.getattr(top).is_ok());
    engine.access(file.ino, MAY_READ).expect("readable");
}

/// The name is taken in the root even before the folder exists, and only
/// in the root.
#[tokio::test]
async fn the_marker_folder_name_cannot_be_created_in_the_root() {
    let backend = marker_drive().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let (engine, _inval) = open(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    assert!(matches!(
        engine.mkdir(ROOT_INO, b".pdmount", 0o755),
        Err(CoreError::ReadOnly)
    ));
    assert!(matches!(
        engine.create(ROOT_INO, b".pdmount", 0o644, true, WRITE),
        Err(CoreError::ReadOnly)
    ));
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list");
    engine
        .mkdir(docs, b".pdmount", 0o755)
        .expect("elsewhere it is a name");
}

/// A marker that another client trashed, or that the store remembers after
/// it was trashed, is forgotten at the drain without a second trash.
#[tokio::test]
async fn a_marker_trashed_elsewhere_is_forgotten_at_the_drain() {
    let backend = marker_drive().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let (engine, _inval) = open_with(&backend, dir.path(), marker_config()).await;
    engine.gate.set_interval(Duration::ZERO);
    engine.ensure_listed(ROOT_INO).await.expect("list");
    write_file(&engine, ROOT_INO, "f.txt", b"f");
    assert!(matches!(
        engine
            .leave_pending_marker(Instant::now() + Duration::from_secs(5))
            .await,
        marker::MarkerOutcome::Written { .. }
    ));
    let link = engine.own_pending_marker().expect("recorded");
    backend
        .trash(std::slice::from_ref(&link))
        .await
        .expect("trash")
        .remove(0)
        .expect("trashed");
    engine.start_background();
    settle(&engine).await;
    wait_for("the watcher", || async {
        engine.own_pending_marker().is_none()
    })
    .await;
    assert!(marker_on_drive(&backend, "dev-a").await.is_none());
}

/// A flush that left a marker and then reached its barrier with nothing
/// left trashes the marker itself, before the stop ends the drain watcher
/// (D096); with entries left it keeps it.
#[tokio::test]
async fn the_end_of_a_flush_trashes_a_marker_it_no_longer_needs() {
    let backend = marker_drive().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let (engine, _inval) = open_with(&backend, dir.path(), marker_config()).await;
    engine.gate.set_interval(Duration::ZERO);
    engine.ensure_listed(ROOT_INO).await.expect("list");
    write_file(&engine, ROOT_INO, "f.txt", b"f");
    let deadline = Instant::now() + Duration::from_secs(10);
    assert!(matches!(
        engine.leave_pending_marker(deadline).await,
        marker::MarkerOutcome::Written { .. }
    ));
    assert!(
        !engine.trash_pending_marker_by(deadline).await,
        "the queue is not empty"
    );
    assert!(marker_on_drive(&backend, "dev-a").await.is_some());

    // No drain watcher: only the journal runs, as at the end of a stop.
    start_journal(&engine);
    let barrier = engine.flush_barrier();
    let outcome = engine.flush_to(&barrier, deadline).await;
    assert_eq!(
        outcome.ended,
        crate::journal::FlushEnd::Reached,
        "{outcome:?}"
    );
    assert!(engine.trash_pending_marker_by(deadline).await);
    assert!(engine.own_pending_marker().is_none());
    assert!(marker_on_drive(&backend, "dev-a").await.is_none());
    // Nothing left to trash.
    assert!(engine.trash_pending_marker_by(deadline).await);
}

/// A marker announced before a restart is not announced again when its
/// first fetch after the restart fails once.
#[tokio::test]
async fn a_failed_fetch_after_a_restart_does_not_announce_a_marker_again() {
    let backend = marker_drive().await;
    upload_marker(
        &backend,
        "dev-x",
        &marker::encode(Some("x"), CLOCK_SECS, 1, 1),
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    {
        let (engine, _inval) = open_device(&backend, dir.path(), config(), "dev-b").await;
        engine.gate.set_interval(Duration::ZERO);
        let mut notices = engine.subscribe_incoming();
        engine.ensure_listed(ROOT_INO).await.expect("list");
        engine.scan_markers().await.expect("scan");
        assert!(notices.try_recv().is_ok(), "announced");
        engine.shutdown().await.expect("shutdown");
    }
    let (engine, _inval) = open_device(&backend, dir.path(), config(), "dev-b").await;
    engine.gate.set_interval(Duration::ZERO);
    let mut notices = engine.subscribe_incoming();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    backend.inject_failure(
        pdmount_backend::fake::FakeOp::Blocks,
        BackendError::Transient("once".into()),
    );
    engine.scan_markers().await.expect("scan");
    assert!(engine.incoming_markers().is_empty(), "not read yet");
    engine.scan_markers().await.expect("scan");
    assert_eq!(engine.incoming_markers().len(), 1);
    assert!(notices.try_recv().is_err(), "announced again");
}
