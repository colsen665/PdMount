//! The journal executor: uploads in dependency order, crash recovery, the namespace steps, the
//! shutdown flush (docs/design/07-write-path.md §7, docs/design/08-namespace-operations.md §8.2–§8.4, D075).

use super::support::*;

// ---- writes ----

#[tokio::test]
async fn new_files_and_folders_upload_in_dependency_order() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let a = engine.mkdir(ROOT_INO, b"a", 0o750).expect("mkdir a");
    let b = engine.mkdir(a.ino, b"b", 0o755).expect("mkdir b");
    let file = write_file(&engine, b.ino, "f.txt", b"nested content");
    assert_eq!(engine.getattr(file).expect("attr").size, 14);
    settle(&engine).await;
    assert_eq!(
        fake_tree(&backend)
            .await
            .get("/a/b/f.txt")
            .map(|f| f.content.as_slice()),
        Some(&b"nested content"[..])
    );
    // Clean now, and served from the seeded cache without downloading.
    let calls = engine.metrics().cache_misses.load(Ordering::Relaxed);
    assert_eq!(read_file(&engine, file).await, b"nested content");
    assert_eq!(engine.metrics().cache_misses.load(Ordering::Relaxed), calls);
    assert_eq!(
        engine
            .metrics()
            .hot_path_network_calls
            .load(Ordering::Relaxed),
        0
    );
}

#[tokio::test]
async fn temporary_files_never_reach_the_server() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    // An rsync temp renamed into place, and a lock file removed at once.
    write_file(&engine, ROOT_INO, ".new.txt.XyZ123", b"final");
    engine
        .rename(
            ROOT_INO,
            b".new.txt.XyZ123",
            ROOT_INO,
            b"new.txt",
            RenameMode::Replace,
        )
        .expect("rename");
    write_file(&engine, ROOT_INO, "index.lock", b"lock");
    engine.unlink(ROOT_INO, b"index.lock").expect("unlink");
    settle(&engine).await;
    let names: Vec<String> = backend
        .changes()
        .into_iter()
        .filter_map(|change| match change {
            FakeChange::CreatedFile { name, .. } | FakeChange::Renamed { name, .. } => Some(name),
            _ => None,
        })
        .collect();
    assert_eq!(names, ["a.txt", "top.bin", "new.txt"]);
}

#[tokio::test]
async fn an_atomic_save_becomes_a_revision_of_the_target() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let top = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup")).ino;
    let link = engine
        .tree
        .read()
        .get(top)
        .and_then(|n| n.link().cloned())
        .expect("link");
    write_file(&engine, ROOT_INO, ".top.bin.tmp", b"replaced!");
    engine
        .rename(
            ROOT_INO,
            b".top.bin.tmp",
            ROOT_INO,
            b"top.bin",
            RenameMode::Replace,
        )
        .expect("rename over");
    settle(&engine).await;
    assert_eq!(
        backend.revision_count(&link),
        2,
        "a new revision of the same node"
    );
    assert_eq!(backend.content(&link).as_deref(), Some(&b"replaced!"[..]));
    assert!(
        !backend
            .changes()
            .iter()
            .any(|c| matches!(c, FakeChange::Trashed { .. }))
    );
}

#[tokio::test]
async fn truncation_and_metadata_changes_upload() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let file = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup")).ino;
    let cut = SetAttr {
        size: Some(6),
        ..SetAttr::default()
    };
    assert!(matches!(
        engine.setattr(file, &cut),
        Err(CoreError::NeedsMaterialize(_))
    ));
    engine.setattr_slow(file, cut).await.expect("truncate");
    let mtime = UNIX_EPOCH + Duration::from_secs(1_234_567_890);
    engine
        .setattr(
            file,
            &SetAttr {
                mode: Some(0o100_751),
                mtime: Some(mtime),
                ..SetAttr::default()
            },
        )
        .expect("chmod and touch");
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    let top = &tree["/top.bin"];
    assert_eq!(top.content, b"012345");
    assert_eq!((top.mode, top.mtime), (Some(0o751), Some(mtime)));

    // A metadata-only change of a clean file is a new revision too.
    engine
        .setattr(
            file,
            &SetAttr {
                mode: Some(0o644),
                ..SetAttr::default()
            },
        )
        .expect("chmod");
    settle(&engine).await;
    assert_eq!(fake_tree(&backend).await["/top.bin"].mode, Some(0o644));
}

#[tokio::test]
async fn deletions_go_to_the_trash() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    assert!(matches!(
        engine.rmdir(ROOT_INO, b"docs"),
        Err(CoreError::NeedsListing(_))
    ));
    engine.ensure_listed(docs).await.expect("list docs");
    assert!(matches!(
        engine.rmdir(ROOT_INO, b"docs"),
        Err(CoreError::NotEmpty)
    ));
    engine.unlink(docs, b"a.txt").expect("unlink");
    engine.rmdir(ROOT_INO, b"docs").expect("rmdir");
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert!(!tree.contains_key("/docs") && !tree.contains_key("/docs/a.txt"));
    assert!(tree.contains_key("/top.bin"));
}

#[tokio::test]
async fn swapped_names_are_resolved_through_a_temporary_name() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    write_file(&engine, ROOT_INO, "b.bin", b"bee");
    settle(&engine).await;
    // Hold the executor back so both renames are pending together.
    let mv = |from: &[u8], to: &[u8]| {
        engine
            .rename(ROOT_INO, from, ROOT_INO, to, RenameMode::Replace)
            .expect("rename")
    };
    mv(b"top.bin", b"t");
    mv(b"b.bin", b"top.bin");
    mv(b"t", b"b.bin");
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/top.bin"].content, b"bee");
    assert_eq!(tree["/b.bin"].content, b"0123456789");
    assert!(!tree.keys().any(|path| path.contains("pdmount-swap")));
}

#[tokio::test]
async fn unuploaded_changes_survive_a_crash() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    {
        // No executor: the change is only local when the "daemon" dies.
        let (engine, _inval) = open(&backend, dir.path()).await;
        engine.ensure_listed(ROOT_INO).await.expect("list");
        write_file(&engine, ROOT_INO, "pending.txt", b"survives");
        engine.store.flush().await.expect("commit");
    }
    let engine = running(&backend, dir.path()).await;
    let file = found(hot(|| engine.lookup(ROOT_INO, b"pending.txt")).expect("lookup")).ino;
    assert_eq!(read_file(&engine, file).await, b"survives");
    settle(&engine).await;
    assert_eq!(
        fake_tree(&backend).await["/pending.txt"].content,
        b"survives"
    );
}

#[tokio::test]
async fn an_upload_that_reached_the_server_before_a_crash_is_adopted() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    // The same content already exists remotely under the name, as if an
    // earlier upload of it succeeded but was never recorded.
    let root = backend.root().await.expect("root").link_id;
    backend
        .upload_new(
            &root,
            "again.txt",
            UploadSource::Bytes(Bytes::from_static(b"same")),
            meta(),
        )
        .await
        .expect("upload");
    write_file(&engine, ROOT_INO, "again.txt", b"same");
    settle(&engine).await;
    let created = backend
        .changes()
        .iter()
        .filter(|c| matches!(c, FakeChange::CreatedFile { name, .. } if name == "again.txt"))
        .count();
    assert_eq!(created, 1);
}

#[tokio::test]
async fn quota_errors_park_the_upload_and_are_reported_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    // The server refuses, although the local pre-check passed.
    backend.inject_failure(
        pdmount_backend::fake::FakeOp::UploadNew,
        pdmount_backend::BackendError::QuotaExceeded,
    );
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let (attr, handle) = engine
        .create(ROOT_INO, b"big", 0o644, true, WRITE)
        .expect("create");
    engine.write_local(handle, 0, &[1; 64]).expect("write");
    engine.release_file(handle);
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!((counts.pending, counts.parked), (0, 1));
    let (handle, _) = engine.open_file(attr.ino, WRITE).expect("open");
    assert!(matches!(
        engine.flush(handle),
        Err(CoreError::Errno(nix::libc::ENOSPC))
    ));
    assert!(engine.flush(handle).is_ok(), "reported once");
    engine.release_file(handle);
}

/// An upload that fails an integrity check (the SDK's check of each block
/// before upload, P20; a size mismatch at the commit) is retried after a
/// backoff, as other permanent errors, and is parked only after
/// `PARK_AFTER` attempts.
#[tokio::test]
async fn an_upload_that_fails_its_integrity_check_is_uploaded_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let failure = || BackendError::Integrity("block failed verification".into());
    backend.inject_failure(pdmount_backend::fake::FakeOp::UploadNew, failure());
    backend.inject_failure(pdmount_backend::fake::FakeOp::UploadRevision, failure());
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let ino = write_file(&engine, ROOT_INO, "checked.txt", b"first");
    settle(&engine).await;
    let link = remote_of(&engine, ino).expect("uploaded").link;
    assert_eq!(backend.content(&link).as_deref(), Some(&b"first"[..]));
    overwrite(&engine, ino, b"second");
    settle(&engine).await;
    assert_eq!(backend.content(&link).as_deref(), Some(&b"second"[..]));
}

/// `status` counts an entry's age from when it was queued, across a
/// restart (D105).
#[tokio::test]
async fn the_oldest_age_survives_a_restart() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let ino = {
        // No executor: the entry stays queued.
        let (engine, _inval) = open(&backend, dir.path()).await;
        engine.ensure_listed(ROOT_INO).await.expect("list");
        let ino = write_file(&engine, ROOT_INO, "queued.txt", b"left behind");
        assert_eq!(engine.queue_counts().pending, 1);
        assert!(engine.queue_oldest().expect("oldest") < Duration::from_secs(5));
        engine.store.flush().await.expect("flush");
        // The entry was queued five minutes before the session ended.
        let before = unix_ms_now() - 300_000;
        engine.store.write(move |conn| {
            conn.execute("UPDATE queued SET queued_at_ms = ?1", [before])
                .map(drop)
        });
        engine.shutdown().await.expect("shutdown");
        ino
    };
    let (engine, _inval) = open(&backend, dir.path()).await;
    assert_eq!(engine.queue_counts().pending, 1);
    let oldest = engine.queue_oldest().expect("oldest");
    assert!(oldest >= Duration::from_secs(300), "{oldest:?}");
    assert!(oldest < Duration::from_secs(330), "{oldest:?}");
    // The entry uploads as usual and its row goes.
    engine.start_background();
    settle(&engine).await;
    assert!(engine.queue_oldest().is_none());
    assert_eq!(read_file(&engine, ino).await, b"left behind");
    engine.store.flush().await.expect("flush");
    let rows: i64 = engine
        .store
        .read(|conn| conn.query_row("SELECT COUNT(*) FROM queued", [], |row| row.get(0)))
        .expect("rows");
    assert_eq!(rows, 0, "no row for an entry that left");
}

// ---- the namespace executor (docs/design/08-namespace-operations.md §8.3, §8.4, docs/design/10-multi-device-conflicts.md §10.5, D040) ----

#[tokio::test]
async fn m4_local_delete_vs_remote_edit_is_not_trashed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine.unlink(docs, b"a.txt").expect("unlink");
    remote_revision(&backend, &a.link_id, b"edited elsewhere").await;

    start_journal(&engine);
    settle(&engine).await;
    assert!(!is_trashed(&backend, &a.link_id).await);
    assert_eq!(
        fake_tree(&backend).await["/docs/a.txt"].content,
        b"edited elsewhere"
    );
    let back = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup"));
    assert_ne!(back.ino, a_ino);
    assert_eq!(read_file(&engine, back.ino).await, b"edited elsewhere");
    let all = engine.conflicts();
    assert_eq!(kinds(&engine), [ConflictKind::LocalDeleteRemoteEdit]);
    assert_eq!((all[0].ino, all[0].other_ino), (a_ino, Some(back.ino)));
    assert_eq!(all[0].state, ConflictState::Open);
    engine.tree.read().check_invariants().expect("consistent");
}

#[tokio::test]
async fn m4_trash_window_is_recoverable() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let a_backend = backend.with_client(client("pdmount-a"));
    let (engine, docs, docs_link) = listed_lazy(&a_backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    engine.unlink(docs, b"a.txt").expect("unlink");

    // The check passed; B writes before the trash commits (docs/design/10-multi-device-conflicts.md §10.5: the
    // server has no precondition on trash).
    let pause = a_backend.pause_at(FakePoint::TrashBeforeCommit);
    start_journal(&engine);
    pause.reached().await;
    remote_revision(&backend, &a.link_id, b"written while trashing").await;
    pause.release();
    settle(&engine).await;
    assert!(is_trashed(&backend, &a.link_id).await);
    assert!(
        backend
            .all_revision_sha1s()
            .contains(&sha1_of(b"written while trashing")),
        "B's revision stays reachable in the trash"
    );
    assert!(engine.conflicts().is_empty());
}

#[tokio::test]
async fn m5_rename_rename_caught_by_the_pre_check() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs, docs_link) = listed_lazy(&backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine
        .rename(docs, b"a.txt", docs, b"mine.txt", RenameMode::Replace)
        .expect("rename");
    backend
        .rename(&a.link_id, None, "theirs.txt", None)
        .await
        .expect("remote rename");

    start_journal(&engine);
    settle(&engine).await;
    // The remote committed first and keeps the name.
    assert_eq!(
        found(hot(|| engine.lookup(docs, b"theirs.txt")).expect("lookup")).ino,
        a_ino
    );
    assert_eq!(
        hot(|| engine.lookup(docs, b"mine.txt")).expect("lookup"),
        Lookup::Negative
    );
    assert_eq!(kinds(&engine), [ConflictKind::RenameRename]);
    let tree = fake_tree(&backend).await;
    assert!(tree.contains_key("/docs/theirs.txt"), "{tree:?}");
    assert!(!tree.contains_key("/docs/mine.txt"), "{tree:?}");
    engine.tree.read().check_invariants().expect("consistent");
}

#[tokio::test]
async fn m5_rename_rename_caught_by_the_server_hash() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let a_backend = backend.with_client(client("pdmount-a"));
    let (engine, docs, docs_link) = listed_lazy(&a_backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    engine
        .rename(docs, b"a.txt", docs, b"mine.txt", RenameMode::Replace)
        .expect("rename");

    // The pre-check passed; B renames before A's rename commits.
    let pause = a_backend.pause_at(FakePoint::RenameBeforeCommit);
    start_journal(&engine);
    pause.reached().await;
    backend
        .rename(&a.link_id, None, "theirs.txt", None)
        .await
        .expect("remote rename");
    pause.release();
    settle(&engine).await;
    assert_eq!(
        found(hot(|| engine.lookup(docs, b"theirs.txt")).expect("lookup")).ino,
        a_ino
    );
    assert_eq!(kinds(&engine), [ConflictKind::RenameRename]);
    let tree = fake_tree(&backend).await;
    assert!(tree.contains_key("/docs/theirs.txt"), "{tree:?}");
    assert!(!tree.contains_key("/docs/mine.txt"), "{tree:?}");
}

#[tokio::test]
async fn rename_race_without_hash_enforcement_is_last_writer_wins() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    backend.set_name_hash_enforced(false);
    let a_backend = backend.with_client(client("pdmount-a"));
    let (engine, docs, docs_link) = listed_lazy(&a_backend, dir.path()).await;
    let a = remote_child(&backend, &docs_link, "a.txt").await;
    engine
        .rename(docs, b"a.txt", docs, b"mine.txt", RenameMode::Replace)
        .expect("rename");

    let pause = a_backend.pause_at(FakePoint::RenameBeforeCommit);
    start_journal(&engine);
    pause.reached().await;
    backend
        .rename(&a.link_id, None, "theirs.txt", None)
        .await
        .expect("remote rename");
    pause.release();
    settle(&engine).await;
    // Documents the case in which the server does not enforce the hash
    // (docs/design/17-risks.md §17): A's rename lands after B's.
    let tree = fake_tree(&backend).await;
    assert!(tree.contains_key("/docs/mine.txt"), "{tree:?}");
    assert!(!tree.contains_key("/docs/theirs.txt"), "{tree:?}");
    assert!(engine.conflicts().is_empty());
}

#[tokio::test]
async fn move_cycles_keep_the_server_placement() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let x_link = backend
        .create_folder(&docs_link, "x", UNIX_EPOCH)
        .await
        .expect("x");
    let y_link = backend
        .create_folder(&docs_link, "y", UNIX_EPOCH)
        .await
        .expect("y");
    let (engine, docs, _) = listed_lazy(&backend, dir.path()).await;
    let x = found(hot(|| engine.lookup(docs, b"x")).expect("lookup")).ino;
    let y = found(hot(|| engine.lookup(docs, b"y")).expect("lookup")).ino;
    engine.ensure_listed(y).await.expect("list y");

    // A moves x into y; B moves y into x.
    engine
        .rename(docs, b"x", y, b"x", RenameMode::Replace)
        .expect("move");
    backend
        .rename(&y_link, Some(&x_link), "y", None)
        .await
        .expect("remote move");

    start_journal(&engine);
    settle(&engine).await;
    assert_eq!(
        found(hot(|| engine.lookup(docs, b"x")).expect("lookup")).ino,
        x,
        "x is back where the server has it"
    );
    assert_eq!(kinds(&engine), [ConflictKind::MoveCycle]);
    let tree = fake_tree(&backend).await;
    assert!(
        backend
            .list_children(&x_link)
            .await
            .expect("list")
            .iter()
            .any(|node| node.name == "y"),
        "{tree:?}"
    );
    engine.tree.read().check_invariants().expect("consistent");
}

#[tokio::test]
async fn a_local_folder_delete_keeps_what_is_new_in_a_nested_folder() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let sub_link = backend
        .create_folder(&docs_link, "sub", UNIX_EPOCH)
        .await
        .expect("sub");
    let inner_link = backend
        .create_folder(&sub_link, "inner", UNIX_EPOCH)
        .await
        .expect("inner");
    backend
        .upload_new(
            &inner_link,
            "old.txt",
            UploadSource::Bytes(Bytes::from_static(b"old")),
            meta(),
        )
        .await
        .expect("old");
    let (engine, docs, _) = listed_lazy(&backend, dir.path()).await;
    let sub = found(hot(|| engine.lookup(docs, b"sub")).expect("lookup")).ino;
    engine.ensure_listed(sub).await.expect("list sub");
    let inner = found(hot(|| engine.lookup(sub, b"inner")).expect("lookup")).ino;
    engine.ensure_listed(inner).await.expect("list inner");
    engine.unlink(inner, b"old.txt").expect("unlink");
    engine.rmdir(sub, b"inner").expect("rmdir inner");
    engine.rmdir(docs, b"sub").expect("rmdir sub");
    // B adds a file inside the nested folder.
    backend
        .upload_new(
            &inner_link,
            "new.txt",
            UploadSource::Bytes(Bytes::from_static(b"new")),
            meta(),
        )
        .await
        .expect("new");

    start_journal(&engine);
    settle(&engine).await;
    assert!(!is_trashed(&backend, &sub_link).await);
    assert!(!is_trashed(&backend, &inner_link).await);
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/sub/inner/new.txt"].content, b"new");
    assert!(!tree.contains_key("/docs/sub/inner/old.txt"), "{tree:?}");
    assert_eq!(
        kinds(&engine),
        [
            ConflictKind::LocalDeleteRemoteChildren,
            ConflictKind::LocalDeleteRemoteChildren
        ]
    );
    engine.tree.read().check_invariants().expect("consistent");
}

/// D132: a remote child that does not decrypt cannot be checked, so a
/// local delete of its folder keeps the folder instead of trashing the
/// child along with it.
#[tokio::test]
async fn a_local_folder_delete_keeps_a_remote_child_that_does_not_decrypt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let sub_link = backend
        .create_folder(&docs_link, "sub", UNIX_EPOCH)
        .await
        .expect("sub");
    let (engine, docs, _) = listed_lazy(&backend, dir.path()).await;
    let sub = found(hot(|| engine.lookup(docs, b"sub")).expect("lookup")).ino;
    engine.ensure_listed(sub).await.expect("list sub");
    engine.rmdir(docs, b"sub").expect("rmdir");
    // B adds a file this device cannot decrypt.
    let (unreadable, _) = backend
        .upload_new(
            &sub_link,
            "unreadable.txt",
            UploadSource::Bytes(Bytes::from_static(b"secret")),
            meta(),
        )
        .await
        .expect("unreadable");
    backend.set_degraded(&unreadable, true);

    start_journal(&engine);
    settle(&engine).await;
    assert!(!is_trashed(&backend, &sub_link).await);
    assert!(!is_trashed(&backend, &unreadable).await);
    let all = engine.conflicts();
    assert_eq!(kinds(&engine), [ConflictKind::LocalDeleteRemoteChildren]);
    assert_eq!(all[0].detail.as_deref(), Some("1"));
    engine.tree.read().check_invariants().expect("consistent");
}

#[tokio::test]
async fn a_local_folder_delete_keeps_remote_children_it_did_not_know() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let sub_link = backend
        .create_folder(&docs_link, "sub", UNIX_EPOCH)
        .await
        .expect("sub");
    backend
        .upload_new(
            &sub_link,
            "old.txt",
            UploadSource::Bytes(Bytes::from_static(b"old")),
            meta(),
        )
        .await
        .expect("old");
    let (engine, docs, _) = listed_lazy(&backend, dir.path()).await;
    let sub = found(hot(|| engine.lookup(docs, b"sub")).expect("lookup")).ino;
    engine.ensure_listed(sub).await.expect("list sub");
    engine.unlink(sub, b"old.txt").expect("unlink");
    engine.rmdir(docs, b"sub").expect("rmdir");
    // B adds a file the engine has not heard of.
    backend
        .upload_new(
            &sub_link,
            "new.txt",
            UploadSource::Bytes(Bytes::from_static(b"new")),
            meta(),
        )
        .await
        .expect("new");

    start_journal(&engine);
    settle(&engine).await;
    assert!(!is_trashed(&backend, &sub_link).await);
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/sub/new.txt"].content, b"new");
    assert!(!tree.contains_key("/docs/sub/old.txt"), "{tree:?}");
    let all = engine.conflicts();
    assert_eq!(kinds(&engine), [ConflictKind::LocalDeleteRemoteChildren]);
    assert_eq!(all[0].detail.as_deref(), Some("1"));
    let back = found(hot(|| engine.lookup(docs, b"sub")).expect("lookup"));
    assert_eq!(all[0].other_ino, Some(back.ino));
    engine.tree.read().check_invariants().expect("consistent");
}

#[tokio::test]
async fn a_folder_waits_for_children_moved_out() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let sub_link = backend
        .create_folder(&docs_link, "sub", UNIX_EPOCH)
        .await
        .expect("sub");
    backend
        .upload_new(
            &sub_link,
            "old.txt",
            UploadSource::Bytes(Bytes::from_static(b"old")),
            meta(),
        )
        .await
        .expect("old");
    let (engine, docs, _) = listed_lazy(&backend, dir.path()).await;
    let sub = found(hot(|| engine.lookup(docs, b"sub")).expect("lookup")).ino;
    engine.ensure_listed(sub).await.expect("list sub");
    engine
        .rename(sub, b"old.txt", docs, b"moved.txt", RenameMode::Replace)
        .expect("move out");
    engine.rmdir(docs, b"sub").expect("rmdir");
    // The move fails once; the folder must not be trashed around the file.
    backend.inject_failure(
        pdmount_backend::fake::FakeOp::Rename,
        pdmount_backend::BackendError::Transient("try again".into()),
    );

    start_journal(&engine);
    settle(&engine).await;
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/moved.txt"].content, b"old");
    assert!(is_trashed(&backend, &sub_link).await);
    assert!(engine.conflicts().is_empty(), "{:?}", engine.conflicts());
}

/// Each folder's trash waits for the folders deleted inside it, so a deep
/// tree goes to the trash one level at a time. A level must start as soon
/// as the one inside it is trashed: as a failing step with its back-off,
/// level n waited about 2^n seconds (minutes from the tenth level on).
#[tokio::test]
async fn a_deep_tree_removed_locally_is_trashed_level_after_level() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let links = deep_remote_tree(&backend, &docs_link).await;
    let (engine, docs, _) = listed_lazy(&backend, dir.path()).await;
    let inos = list_deep(&engine, docs).await;
    remove_levels(&engine, &inos, (0..DEEP).rev());

    start_journal(&engine);
    settle_deep(&engine).await;
    for link in &links {
        assert!(is_trashed(&backend, link).await, "{link:?}");
    }
    assert!(engine.conflicts().is_empty(), "{:?}", engine.conflicts());
}

/// The report: an `rm -rf` cut off by a stop, finished after the next
/// start. The folders deleted before the stop wait for each other like
/// those deleted after it.
#[tokio::test]
async fn a_deep_rm_rf_cut_off_by_a_stop_is_trashed_after_the_restart() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let links = deep_remote_tree(&backend, &docs_link).await;
    let inos = {
        let (engine, docs, _) = listed_lazy(&backend, dir.path()).await;
        let inos = list_deep(&engine, docs).await;
        // Cut off halfway: the deeper half is gone locally, none trashed.
        remove_levels(&engine, &inos, (DEEP / 2..DEEP).rev());
        engine.shutdown().await.expect("shutdown");
        inos
    };
    let (engine, _inval) = open_with(&backend, dir.path(), lazy_config()).await;
    remove_levels(&engine, &inos, (0..DEEP / 2).rev());

    start_journal(&engine);
    settle_deep(&engine).await;
    for link in &links {
        assert!(is_trashed(&backend, link).await, "{link:?}");
    }
    assert!(engine.conflicts().is_empty(), "{:?}", engine.conflicts());
}

/// A remote file moved into a `.pdignore`d folder stays in its old folder
/// remotely: no node moves into a local-only folder (docs/design/07-write-path.md §7.7). When that old
/// folder is deleted, its trash cannot wait for the file to move out, nor
/// take it along: the folder is kept like one with a child the local delete
/// does not account for, and the server is not asked again. Its trash used
/// to wait on the file's entry, which left at once and woke it: two calls
/// about once a second, forever (D121).
#[tokio::test]
async fn a_folder_whose_child_went_into_a_local_only_folder_is_kept() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(&backend, &root, "docs").await.link_id;
    let engine = running(&backend, dir.path()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    write_file(&engine, ROOT_INO, ".pdignore", b"ignored/\n");
    eventually("the ignore rules", || {
        engine.is_ignored(ROOT_INO, "ignored", true)
    })
    .await;
    let ignored = engine
        .mkdir(ROOT_INO, b"ignored", 0o755)
        .expect("mkdir")
        .ino;
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    engine
        .rename(docs, b"a.txt", ignored, b"a.txt", RenameMode::NoReplace)
        .expect("into the local-only folder");
    engine.rmdir(ROOT_INO, b"docs").expect("rmdir");

    eventually("the folder is kept", || {
        kinds(&engine).contains(&ConflictKind::LocalDeleteRemoteChildren)
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    engine.metrics().reset_latency();
    tokio::time::sleep(Duration::from_secs(3)).await;
    // A trash check is a `get_nodes` and a `list_children` of the folder;
    // applying an event may fetch one node.
    let calls = backend_calls(&engine);
    let count = |op: &str| {
        calls
            .iter()
            .find(|(name, _)| *name == op)
            .map_or(0, |(_, count)| *count)
    };
    assert_eq!(
        count("backend_list_children"),
        0,
        "the folder is not checked again: {calls:?}"
    );
    assert!(count("backend_get_nodes") <= 1, "{calls:?}");
    assert!(!is_trashed(&backend, &docs_link).await);
    let tree = fake_tree(&backend).await;
    assert!(tree.contains_key("/docs/a.txt"), "{:?}", tree.keys());
    assert!(!tree.contains_key("/ignored"));
    let a = found(hot(|| engine.lookup(ignored, b"a.txt")).expect("lookup")).ino;
    assert_eq!(read_file(&engine, a).await, b"hello world");
    found(hot(|| engine.lookup(ROOT_INO, b"docs")).expect("the folder is back"));
}

/// A deleted folder whose name a node took is trashed under a temporary
/// name (D117); until then its entry is shown, and found, at the folder's
/// own path, also after a restart (D121).
#[tokio::test]
async fn a_folder_moved_aside_keeps_its_path_in_the_queue() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let docs_path = || "/docs".to_owned();
    {
        let (engine, docs, _) = listed_lazy(&backend, dir.path()).await;
        let a = found(engine.lookup(docs, b"a.txt").expect("lookup")).ino;
        let mv = |from: Ino, name: &[u8], to: Ino, new: &[u8]| {
            engine
                .rename(from, name, to, new, RenameMode::NoReplace)
                .expect("rename")
        };
        mv(docs, b"a.txt", ROOT_INO, b"b");
        engine.rmdir(ROOT_INO, b"docs").expect("rmdir");
        mv(ROOT_INO, b"b", ROOT_INO, b"docs");
        // The file waits; the folder's trash goes on as far as it can.
        engine
            .queue_park(&queue::QueueTarget::Id(a))
            .await
            .expect("park");
        start_journal(&engine);
        eventually("the folder moved aside", || {
            remote_of(&engine, docs)
                .is_some_and(|remote| remote.name.starts_with(crate::journal::SWAP_PREFIX))
        })
        .await;
        let path_of = |entries: &[queue::QueueEntry]| {
            entries
                .iter()
                .find(|entry| entry.id == docs)
                .map(|entry| entry.path.clone())
        };
        assert_eq!(path_of(&queue_all(&engine).await), Some(docs_path()));
        // Once the file leaves the name, the path finds the folder's entry.
        mv(ROOT_INO, b"docs", ROOT_INO, b"x");
        let by_path = engine
            .queue_entries(&queue_path("/docs"))
            .await
            .expect("found by its own path");
        assert_eq!(path_of(&by_path), Some(docs_path()));
        engine.shutdown().await.expect("shutdown");
    }
    let (engine, _inval) = open_with(&backend, dir.path(), lazy_config()).await;
    let entries = queue_all(&engine).await;
    assert!(
        entries.iter().any(|entry| entry.path == docs_path()),
        "{:?}",
        entries.iter().map(|e| &e.path).collect::<Vec<_>>()
    );
}

// ---- shutdown flush (D075) ----

/// The barrier's files upload at once, within an hour's debounce; a file
/// written after the barrier does not extend the wait and stays queued.
#[tokio::test]
async fn a_flush_uploads_the_barrier_without_the_debounce() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs) = queue_forced_only(&backend, dir.path()).await;
    write_file(&engine, docs, "one.txt", b"1");
    write_file(&engine, ROOT_INO, "two.txt", b"2");
    let barrier = engine.flush_barrier();
    assert_eq!(barrier.len(), 2);
    write_file(&engine, ROOT_INO, "later.txt", b"3");
    let outcome = engine
        .flush_to(&barrier, Instant::now() + Duration::from_secs(10))
        .await;
    assert_eq!(outcome.ended, crate::journal::FlushEnd::Reached);
    assert_eq!(
        (outcome.barrier, outcome.left, outcome.flushed()),
        (2, 0, 2)
    );
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/one.txt"].content, b"1");
    assert_eq!(tree["/two.txt"].content, b"2");
    assert!(
        !tree.contains_key("/later.txt"),
        "a later write was waited for"
    );
    let left: Vec<String> = queue_all(&engine)
        .await
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(left, ["/later.txt"]);
}

/// Offline or in `needs_login` the flush does not wait (D075).
#[tokio::test]
async fn a_flush_does_not_wait_while_offline() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs) = queue_forced_only(&backend, dir.path()).await;
    write_file(&engine, docs, "one.txt", b"1");
    for state in [Connectivity::Offline, Connectivity::NeedsLogin] {
        engine.health().set(state);
        let barrier = engine.flush_barrier();
        let outcome = engine
            .flush_to(&barrier, Instant::now() + Duration::from_secs(10))
            .await;
        assert_eq!(outcome.ended, crate::journal::FlushEnd::NotOnline(state));
        assert_eq!(outcome.left, 1);
        assert!(outcome.elapsed < Duration::from_secs(1));
    }
}

/// The grace ends the wait: an upload slower than the deadline is left.
#[tokio::test]
async fn a_flush_ends_at_the_deadline() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, docs) = queue_forced_only(&backend, dir.path()).await;
    let pause = backend.pause_at(FakePoint::NewBeforeCommit);
    write_file(&engine, docs, "one.txt", b"1");
    let barrier = engine.flush_barrier();
    let outcome = engine
        .flush_to(&barrier, Instant::now() + Duration::from_millis(300))
        .await;
    assert_eq!(outcome.ended, crate::journal::FlushEnd::Deadline);
    assert_eq!(outcome.left, 1);
    assert!(outcome.elapsed < Duration::from_secs(1));
    pause.release();
    settle(&engine).await;
}

/// D058, D110: the trees of a session share its upload limit and its
/// background gate: two trees that each write several files upload at most
/// `upload.concurrency` of them at once together.
#[tokio::test]
async fn trees_sharing_the_session_limits_upload_concurrency_files_at_most() {
    let backend = FakeBackend::new();
    backend.set_block_size(4);
    backend.set_profile(pdmount_backend::fake::NetProfile {
        rtt: Duration::from_millis(50),
        up_bytes_per_sec: None,
        down_bytes_per_sec: None,
    });
    let mut config = config();
    config.upload.concurrency = 2;
    let limits = crate::limits::SessionLimits::new(&config);
    let dir = tempfile::tempdir().expect("tempdir");
    let mut engines = Vec::new();
    for name in ["One", "Two"] {
        let root = backend.add_root(name, None, None).expect("root");
        let mut options = EngineOptions::in_dir(
            &dir.path().join(name),
            config.clone(),
            test_device("dev-a"),
            fixed_clock(),
        );
        options.limits = Some(Arc::clone(&limits));
        let (engine, _inval) = Engine::open(
            Arc::new(backend.tree(&root.volume, root.root.clone())),
            options,
        )
        .await
        .expect("engine");
        engine.ensure_listed(ROOT_INO).await.expect("list");
        engine.reserve_inos(16).await.expect("inos");
        engines.push(engine);
    }
    assert!(Arc::ptr_eq(&engines[0].gate, &engines[1].gate));
    backend.take_peak_uploads();
    for engine in &engines {
        for index in 0..6 {
            write_file(engine, ROOT_INO, &format!("f{index}"), b"0123456789");
        }
    }
    for engine in &engines {
        engine.start_background();
    }
    for engine in &engines {
        settle(engine).await;
    }
    assert_eq!(backend.take_peak_uploads(), 2, "two trees, one session");
    for engine in &engines {
        engine.shutdown().await.expect("shutdown");
    }
}
