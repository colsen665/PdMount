//! Conflict views and resolution, `user.pdmount.*` xattrs.

use super::support::*;

#[tokio::test]
async fn resolve_keep_local_replaces_the_server_file_with_the_local_copy() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, own, _server) = settled_create_create(&backend, dir.path()).await;

    let view = engine
        .conflict_resolve("1", Resolution::KeepLocal)
        .await
        .expect("resolve");
    assert_eq!(view.state, ConflictState::Resolved);
    settle(&engine).await;

    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/new.txt"].content, b"written on A");
    assert!(!tree.contains_key(&format!("/docs/{}", conflict_name("new", ".txt"))));
    let mine = found(hot(|| engine.lookup(docs, b"new.txt")).expect("lookup"));
    assert_eq!(mine.ino, own, "the local copy keeps its inode");
    assert_eq!(read_file(&engine, own).await, b"written on A");
    assert_eq!(engine.conflict_count(), 0);
    engine.tree.read().check_invariants().expect("consistent");
}

#[tokio::test]
async fn resolve_keep_remote_waits_for_the_upload_then_trashes_the_copy() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, own, server) = settled_create_create(&backend, dir.path()).await;
    let copy_link = remote_of(&engine, own).expect("uploaded").link;
    // Another change to the copy that has not been uploaded yet.
    overwrite(&engine, own, b"edited once more");

    let view = engine
        .conflict_resolve("/docs/new.txt", Resolution::KeepRemote)
        .await
        .expect("resolve");
    assert_eq!(view.state, ConflictState::Resolved);
    settle(&engine).await;

    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/new.txt"].content, b"written on B");
    assert!(!tree.contains_key(&format!("/docs/{}", conflict_name("new", ".txt"))));
    assert!(is_trashed(&backend, &copy_link).await);
    // The content in the trash is the last edit: nothing was lost.
    let revisions = backend.all_revision_sha1s();
    assert!(revisions.contains(&sha1_of(b"edited once more")));
    let kept = found(hot(|| engine.lookup(docs, b"new.txt")).expect("lookup"));
    assert_eq!(kept.ino, server);
    engine.tree.read().check_invariants().expect("consistent");
}

#[tokio::test]
async fn resolve_refuses_choices_that_do_not_apply() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _docs, own, _server) = settled_create_create(&backend, dir.path()).await;
    let cycle = engine.record_conflict(ConflictNote::new(
        ConflictKind::MoveCycle,
        own,
        "new.txt".into(),
    ));
    for choice in [Resolution::KeepLocal, Resolution::KeepRemote] {
        let error = engine
            .conflict_resolve(&cycle.to_string(), choice)
            .await
            .expect_err("does not apply");
        assert!(
            error.to_string().contains("not applicable to move_cycle"),
            "{error}"
        );
    }
    let error = engine
        .conflict_resolve("99", Resolution::KeepBoth)
        .await
        .expect_err("unknown id");
    assert!(error.to_string().contains("no conflict 99"), "{error}");
    let error = engine
        .conflict_resolve("/docs/nothing.txt", Resolution::KeepBoth)
        .await
        .expect_err("no such path");
    assert!(matches!(error, CoreError::NotFound), "{error}");

    engine
        .conflict_resolve(&cycle.to_string(), Resolution::KeepBoth)
        .await
        .expect("dismissed");
    let error = engine
        .conflict_resolve(&cycle.to_string(), Resolution::KeepBoth)
        .await
        .expect_err("resolved already");
    assert!(error.to_string().contains("resolved already"), "{error}");
    // Nothing was changed by the refusals.
    assert_eq!(engine.conflict_open_count(), 1);
}

#[tokio::test]
async fn resolve_keep_local_reports_a_missing_copy() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, _own, _server) = settled_create_create(&backend, dir.path()).await;
    engine
        .unlink(docs, b"new.txt")
        .expect("remove the server file");
    let error = engine
        .conflict_resolve("1", Resolution::KeepLocal)
        .await
        .expect_err("gone");
    assert!(
        error.to_string().contains("other copy no longer exists"),
        "{error}"
    );
    assert_eq!(engine.conflict_open_count(), 1, "still open");
}

#[tokio::test]
async fn conflicts_list_and_show_find_both_copies() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _docs, _own, _server) = settled_create_create(&backend, dir.path()).await;
    let copy = format!("/docs/{}", conflict_name("new", ".txt"));

    for target in ["1", "/docs/new.txt", copy.as_str()] {
        let view = engine.conflict_show(target).await.expect("show");
        assert_eq!(view.id, 1, "{target}");
        assert_eq!(view.kind, ConflictKind::CreateCreate);
        assert_eq!(view.path.as_deref(), Some(copy.as_str()));
        assert_eq!(view.other_path.as_deref(), Some("/docs/new.txt"));
        assert_eq!(view.local_device, "dev-a");
    }
    assert_eq!(
        engine.conflicts_list(None, false).await.expect("all").len(),
        1
    );
    assert_eq!(
        engine
            .conflicts_list(Some("/docs"), false)
            .await
            .expect("docs")
            .len(),
        1
    );
    assert!(
        engine
            .conflicts_list(Some("/docs/new.txt"), false)
            .await
            .expect("file")
            .len()
            == 1
    );

    engine
        .conflict_resolve("1", Resolution::KeepBoth)
        .await
        .expect("dismiss");
    assert!(
        engine
            .conflicts_list(None, false)
            .await
            .expect("open")
            .is_empty()
    );
    assert_eq!(
        engine.conflicts_list(None, true).await.expect("all").len(),
        1
    );
    let error = engine
        .conflict_show("/docs/new.txt")
        .await
        .expect_err("none");
    assert!(
        error.to_string().contains("no unresolved conflict"),
        "{error}"
    );
}

#[tokio::test]
async fn xattrs_report_state_and_conflict() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let state = |ino| engine.xattr(ino, "user.pdmount.state").expect("state");

    // Not started yet: the new file waits for its upload.
    let own = write_file(&engine, docs, "new.txt", b"written on A");
    assert_eq!(state(own).as_deref(), Some("pending"));
    assert_eq!(
        engine.xattr(own, "user.pdmount.link_id").expect("link"),
        None
    );
    assert_eq!(
        engine
            .xattr(own, "user.pdmount.access")
            .expect("access")
            .as_deref(),
        Some("rw")
    );
    assert_eq!(engine.xattr(own, "user.pdmount.other").expect("name"), None);
    assert!(matches!(
        engine.xattr(9_999_999, "user.pdmount.state"),
        Err(CoreError::NotFound)
    ));
    let ignored = write_file(&engine, ROOT_INO, "scratch.tmp", b"x");
    engine
        .tree
        .write()
        .get_mut(ignored)
        .expect("node")
        .local_only = true;
    assert_eq!(state(ignored).as_deref(), Some("local-only"));

    remote_file(&backend, &docs_link, "new.txt", b"written on B").await;
    engine.start_background();
    settle(&engine).await;
    let server = found(hot(|| engine.lookup(docs, b"new.txt")).expect("lookup")).ino;
    let copy = format!("/docs/{}", conflict_name("new", ".txt"));

    assert_eq!(state(own).as_deref(), Some("conflict"));
    assert_eq!(state(server).as_deref(), Some("conflict"));
    assert_eq!(
        engine
            .xattr(own, "user.pdmount.conflict")
            .expect("conflict")
            .as_deref(),
        Some("1 create_create /docs/new.txt")
    );
    assert_eq!(
        engine
            .xattr(server, "user.pdmount.conflict")
            .expect("conflict"),
        Some(format!("1 create_create {copy}"))
    );
    assert!(
        engine
            .xattr(own, "user.pdmount.link_id")
            .expect("link")
            .is_some()
    );
    assert!(
        engine
            .xattr(own, "user.pdmount.rev")
            .expect("rev")
            .is_some()
    );
    let names = engine.xattr_names(own).expect("names");
    assert_eq!(
        names,
        [
            "user.pdmount.state",
            "user.pdmount.link_id",
            "user.pdmount.rev",
            "user.pdmount.conflict",
            "user.pdmount.access"
        ]
    );
    assert_eq!(
        engine.xattr_names(ROOT_INO).expect("root"),
        [
            "user.pdmount.state",
            "user.pdmount.link_id",
            "user.pdmount.access"
        ]
    );

    engine
        .conflict_resolve("1", Resolution::KeepBoth)
        .await
        .expect("dismiss");
    assert_eq!(state(own).as_deref(), Some("clean"));
    assert_eq!(
        engine.xattr(own, "user.pdmount.conflict").expect("none"),
        None
    );

    // A newer remote revision under dirty content, and a parked upload.
    engine
        .tree
        .write()
        .get_mut(server)
        .expect("node")
        .remote_newer = true;
    assert_eq!(state(server).as_deref(), Some("remote-newer"));
}
