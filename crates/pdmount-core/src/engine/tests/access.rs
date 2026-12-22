//! The write gate, read-only rules and subtrees, owner bits (docs/design/11-access-control.md §11, A1–A6).

use super::support::*;

// ---- access rules (docs/design/11-access-control.md §11, A1–A6) ----

/// D080, D110: a closed write gate refuses every change as `mount -o ro`
/// does; it opens and closes at runtime, and the kernel's cached modes are
/// invalidated each time.
#[tokio::test]
async fn the_write_gate_closes_and_opens_at_runtime() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let mut options =
        EngineOptions::in_dir(dir.path(), config(), test_device("dev-a"), fixed_clock());
    options.write_gate = false;
    let (engine, mut invalidations) = Engine::open(Arc::new(backend.clone()), options)
        .await
        .expect("engine");
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let file = found(engine.lookup(docs, b"a.txt").expect("lookup")).ino;

    assert!(!engine.write_gate_open());
    assert!(!engine.is_read_only(), "not a read-only mount");
    assert!(is_read_only(
        engine.create(docs, b"new", 0o644, true, WRITE)
    ));
    assert!(is_read_only(engine.mkdir(ROOT_INO, b"d", 0o755)));
    assert!(is_read_only(engine.open_file(file, WRITE)));
    assert!(is_read_only(engine.unlink(docs, b"a.txt")));
    assert!(is_read_only(engine.rename(
        docs,
        b"a.txt",
        ROOT_INO,
        b"out",
        RenameMode::Replace
    )));
    let chmod = SetAttr {
        mode: Some(0o777),
        ..SetAttr::default()
    };
    assert!(is_read_only(engine.setattr(file, &chmod)));
    assert!(is_read_only(engine.access(file, MAY_WRITE)));
    assert_eq!(engine.getattr(file).expect("attr").perm, 0o400);
    assert_eq!(
        engine
            .xattr(file, "user.pdmount.access")
            .expect("xattr")
            .as_deref(),
        Some("ro")
    );
    assert!(engine.open_file(file, READ).is_ok(), "reads still work");

    // Open: the full write path, and the modes the kernel cached go.
    while invalidations.try_recv().is_ok() {}
    engine.set_write_gate(true);
    let mut invalidated = Vec::new();
    while let Ok(message) = invalidations.try_recv() {
        invalidated.push(message);
    }
    assert!(
        invalidated.contains(&Invalidation::Inode { ino: file }),
        "{invalidated:?}"
    );
    assert_eq!(engine.getattr(file).expect("attr").perm, 0o600);
    write_file(&engine, docs, "ok.txt", b"allowed");
    let (handle, _) = engine.open_file(file, WRITE).expect("open for writing");
    settle(&engine).await;
    assert!(fake_tree(&backend).await.contains_key("/docs/ok.txt"));

    // Closed again: a handle opened before can no longer write (docs/design/11-access-control.md §11.4).
    engine.set_write_gate(false);
    assert!(is_read_only(engine.write_local(handle, 0, b"x")));
    engine.release_file(handle);
    // Setting the same state again changes nothing.
    while invalidations.try_recv().is_ok() {}
    engine.set_write_gate(false);
    assert!(invalidations.try_recv().is_err());
}

#[tokio::test]
async fn read_only_subtrees_refuse_every_change() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let file = found(engine.lookup(docs, b"a.txt").expect("lookup")).ino;
    let sub = engine.mkdir(docs, b"sub", 0o755).expect("mkdir");
    engine
        .access_set("/docs", AccessMode::Ro, RuleSource::Cli)
        .await
        .expect("set");

    // A1: everything inside is refused, and no write bits are shown.
    assert!(is_read_only(
        engine.create(docs, b"new", 0o644, true, WRITE)
    ));
    assert!(is_read_only(engine.mkdir(docs, b"d", 0o755)));
    assert!(is_read_only(engine.open_file(file, WRITE)));
    assert!(is_read_only(engine.unlink(docs, b"a.txt")));
    assert!(is_read_only(engine.rmdir(docs, b"sub")));
    assert!(is_read_only(engine.rename(
        docs,
        b"a.txt",
        ROOT_INO,
        b"out",
        RenameMode::Replace
    )));
    assert!(is_read_only(engine.rename(
        ROOT_INO,
        b"top.bin",
        docs,
        b"in",
        RenameMode::Replace
    )));
    let chmod = SetAttr {
        mode: Some(0o777),
        ..SetAttr::default()
    };
    assert!(is_read_only(engine.setattr(file, &chmod)));
    assert_eq!(engine.getattr(file).expect("attr").perm, 0o400);
    assert!(engine.open_file(file, READ).is_ok(), "reads still work");

    // A2: a rw rule below the ro one wins inside it.
    engine
        .access_set("/docs/sub", AccessMode::Rw, RuleSource::Cli)
        .await
        .expect("set rw");
    write_file(&engine, sub.ino, "ok.txt", b"allowed");
    assert!(is_read_only(engine.create(
        docs,
        b"still-not",
        0o644,
        true,
        WRITE
    )));

    // A4: list and effective.
    let (rules, default) = engine.access_list(None).await.expect("list");
    let shown: Vec<(AccessMode, Option<&str>)> =
        rules.iter().map(|r| (r.mode, r.path.as_deref())).collect();
    assert_eq!(
        shown,
        [
            (AccessMode::Ro, Some("/docs")),
            (AccessMode::Rw, Some("/docs/sub"))
        ]
    );
    assert_eq!(default, AccessMode::Rw);
    assert_eq!(
        engine
            .access_effective("/docs/sub/ok.txt")
            .await
            .expect("effective"),
        (AccessMode::Rw, Some("/docs/sub".into()))
    );
    assert_eq!(
        engine
            .access_effective("/top.bin")
            .await
            .expect("effective"),
        (AccessMode::Rw, None)
    );

    // A3: unset at runtime restores everything, original modes included.
    assert!(engine.access_unset("/docs").await.expect("unset"));
    assert_eq!(engine.getattr(file).expect("attr").perm, 0o600);
    engine.unlink(docs, b"a.txt").expect("allowed again");
    settle(&engine).await;
    assert!(fake_tree(&backend).await.contains_key("/docs/sub/ok.txt"));
}

#[tokio::test]
async fn rules_follow_renames_and_orphan_on_deletion() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let a = engine.mkdir(ROOT_INO, b"a", 0o755).expect("mkdir");
    engine.mkdir(ROOT_INO, b"b", 0o755).expect("mkdir");
    engine
        .access_set("/a", AccessMode::Ro, RuleSource::Cli)
        .await
        .expect("set");
    engine
        .access_set("/b", AccessMode::Ro, RuleSource::Cli)
        .await
        .expect("set");
    engine
        .rename(ROOT_INO, b"a", ROOT_INO, b"a2", RenameMode::Replace)
        .expect("rename");
    engine.rmdir(ROOT_INO, b"b").expect("rmdir");
    let (rules, _) = engine.access_list(None).await.expect("list");
    let shown: Vec<(Option<&str>, &str)> = rules
        .iter()
        .map(|r| (r.path.as_deref(), r.path_at_set.as_str()))
        .collect();
    assert_eq!(shown, [(Some("/a2"), "/a"), (None, "/b")]);
    assert!(is_read_only(engine.mkdir(a.ino, b"x", 0o755)));
    // A new entry with the old name does not inherit the orphaned rule.
    let b2 = engine.mkdir(ROOT_INO, b"b", 0o755).expect("mkdir again");
    engine.mkdir(b2.ino, b"x", 0o755).expect("not read-only");
    assert!(engine.access_unset("/b").await.expect("unset orphan"));
}

#[tokio::test]
async fn content_written_before_a_switch_to_ro_still_uploads() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let d = engine.mkdir(ROOT_INO, b"d", 0o755).expect("mkdir");
    let (_, handle) = engine
        .create(d.ino, b"f", 0o644, true, WRITE)
        .expect("create");
    engine.write_local(handle, 0, b"first").expect("write");
    engine
        .access_set("/d", AccessMode::Ro, RuleSource::Cli)
        .await
        .expect("set");
    assert!(is_read_only(engine.write_local(handle, 5, b"second")));
    engine.release_file(handle);
    settle(&engine).await;
    assert_eq!(fake_tree(&backend).await["/d/f"].content, b"first");
}

#[tokio::test]
async fn the_owner_bits_decide_access() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let d = engine.mkdir(ROOT_INO, b"d", 0o755).expect("mkdir");
    let file = write_file(&engine, d.ino, "f", b"x");
    let mode = |m| SetAttr {
        mode: Some(m),
        ..SetAttr::default()
    };
    // A 0444 file (a git object) cannot be opened for writing...
    engine.setattr(file, &mode(0o444)).expect("chmod");
    assert!(matches!(
        engine.open_file(file, WRITE),
        Err(CoreError::AccessDenied)
    ));
    assert!(engine.open_file(file, READ).is_ok());
    // ...but can be removed, which needs write access to the directory.
    engine.setattr(d.ino, &mode(0o555)).expect("chmod dir");
    assert!(matches!(
        engine.unlink(d.ino, b"f"),
        Err(CoreError::AccessDenied)
    ));
    assert!(matches!(
        engine.access(d.ino, MAY_WRITE),
        Err(CoreError::AccessDenied)
    ));
    engine.setattr(d.ino, &mode(0o755)).expect("chmod dir back");
    engine.unlink(d.ino, b"f").expect("unlink");
    // Without search permission nothing inside can be looked up.
    engine.setattr(d.ino, &mode(0o644)).expect("chmod -x");
    assert!(matches!(
        engine.lookup(d.ino, b"anything"),
        Err(CoreError::AccessDenied)
    ));
    // In a ro subtree, write access is EROFS even where the bits allow it.
    engine.setattr(d.ino, &mode(0o755)).expect("chmod back");
    engine
        .access_set("/d", AccessMode::Ro, RuleSource::Cli)
        .await
        .expect("ro");
    assert!(is_read_only(engine.access(d.ino, MAY_WRITE)));
    assert!(engine.access(d.ino, MAY_READ | MAY_EXEC).is_ok());
}

#[tokio::test]
async fn a_read_only_engine_refuses_writes_and_uploads_what_is_pending() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (top, docs) = {
        let (engine, _inval, docs) = queue_held(&backend, dir.path()).await;
        write_file(&engine, ROOT_INO, "pending.txt", b"pending");
        let top = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup")).ino;
        engine.shutdown().await.expect("shutdown");
        (top, docs)
    };
    let mut options =
        EngineOptions::in_dir(dir.path(), config(), test_device("dev-a"), fixed_clock());
    options.read_only = true;
    let (engine, _inval) = Engine::open(Arc::new(backend.clone()), options)
        .await
        .expect("engine");
    engine.start_background();
    let ro = |result: Result<()>| assert!(matches!(result, Err(CoreError::ReadOnly)), "{result:?}");
    ro(engine
        .create(ROOT_INO, b"new", 0o644, true, WRITE)
        .map(|_| ()));
    ro(engine.mkdir(ROOT_INO, b"made", 0o755).map(|_| ()));
    ro(engine.unlink(ROOT_INO, b"top.bin"));
    ro(engine.rmdir(ROOT_INO, b"docs"));
    ro(engine.rename(ROOT_INO, b"top.bin", docs, b"t", RenameMode::Replace));
    ro(engine.open_file(top, WRITE).map(|_| ()));
    ro(engine.access(top, MAY_WRITE));
    ro(engine
        .setattr(
            top,
            &SetAttr {
                mode: Some(0o640),
                ..SetAttr::default()
            },
        )
        .map(|_| ()));
    assert_eq!(engine.getattr(top).expect("attr").perm & 0o222, 0);
    assert_eq!(read_file(&engine, top).await, b"0123456789");
    settle(&engine).await;
    assert!(
        remote_names(&backend)
            .await
            .contains(&"pending.txt".to_owned())
    );
}
