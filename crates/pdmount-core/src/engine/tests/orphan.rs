//! Exporting the queued changes of a tree that goes away (D114).

use super::support::*;

/// D114: the queued changes of a tree that goes away are written out with
/// their content, and a file whose base cannot be read is listed with the
/// reason.
#[tokio::test]
async fn queued_changes_are_exported_with_their_content() {
    use crate::engine::orphan::{FILES_DIR, OrphanManifest};
    let dir = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let mut config = config();
    // Nothing uploads: no executor runs.
    config.upload.debounce = HumanDuration(Duration::from_secs(3600));
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let a = found(engine.lookup(docs, b"a.txt").expect("lookup")).ino;
    let top = found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup")).ino;
    // An edit of a remote file whose base is read (cached) ...
    assert_eq!(read_file(&engine, a).await, b"hello world");
    let (handle, _) = engine.open_file(a, WRITE).expect("open");
    engine
        .write(handle, 11, b"!!".to_vec())
        .await
        .expect("append");
    engine.release_file(handle);
    // ... a new file in a new folder, and a delete.
    let sub = engine.mkdir(ROOT_INO, b"sub", 0o755).expect("mkdir").ino;
    write_file(&engine, sub, "new.txt", b"brand new");
    engine.unlink(docs, b"a.txt").expect("unlink");
    // The other remote file is only read.
    assert_eq!(read_file(&engine, top).await, b"0123456789");
    assert_eq!(engine.withdraw_write_access(), engine.journal.inos().len());

    let entries = engine.export_queued(out.path()).await.expect("export");
    let manifest = OrphanManifest::new("Team", "the share was revoked", entries);
    manifest.write(out.path()).expect("manifest");
    let back = OrphanManifest::read(out.path()).expect("read back");
    assert_eq!(back, manifest);
    let files = out.path().join(FILES_DIR);
    assert_eq!(
        std::fs::read(files.join("sub/new.txt")).expect("new.txt"),
        b"brand new"
    );
    assert!(files.join("sub").is_dir());
    let by_path = |path: &str| {
        manifest
            .entries
            .iter()
            .find(|entry| entry.path == path)
            .unwrap_or_else(|| panic!("{path} in {:?}", manifest.entries))
            .clone()
    };
    assert_eq!(by_path("/sub").change, "create-folder");
    let new = by_path("/sub/new.txt");
    assert_eq!(new.change, "upload");
    assert_eq!(new.file.as_deref(), Some("files/sub/new.txt"));
    assert_eq!(manifest.incomplete(), 0, "{:?}", manifest.entries);
    // The deleted file is listed as a trash, without content.
    let trashed = by_path("/docs/a.txt");
    assert_eq!(trashed.change, "trash");
    assert!(trashed.file.is_none());
}

/// D114: an edit whose base blocks cannot be read any more is listed with
/// the reason instead of its content.
#[tokio::test]
async fn an_edit_whose_base_cannot_be_read_is_listed_with_the_reason() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    let size = crate::staging::GRID as usize + 10;
    backend
        .upload_new(
            &root,
            "big.bin",
            UploadSource::Bytes(Bytes::from(vec![7u8; size])),
            meta(),
        )
        .await
        .expect("upload");
    let mut config = config();
    config.upload.debounce = HumanDuration(Duration::from_secs(3600));
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let big = found(engine.lookup(ROOT_INO, b"big.bin").expect("lookup")).ino;
    // An edit of the tail: the first staging block stays on the server.
    let (handle, _) = engine.open_file(big, WRITE).expect("open");
    engine
        .write(handle, crate::staging::GRID, b"tail".to_vec())
        .await
        .expect("write");
    engine.release_file(handle);
    engine.withdraw_write_access();
    for _ in 0..8 {
        backend.inject_failure(
            pdmount_backend::fake::FakeOp::FetchBlock,
            BackendError::NotFound,
        );
    }
    let entries = engine.export_queued(out.path()).await.expect("export");
    let entry = entries
        .iter()
        .find(|entry| entry.path == "/big.bin")
        .expect("big.bin");
    assert!(entry.file.is_none(), "{entry:?}");
    assert!(entry.error.is_some(), "{entry:?}");
    assert!(!out.path().join("files/big.bin").exists());
}

/// V-1, D124: a gone tree's local-only files are exported like queued ones
/// (their content is only in the staging), listed as `local-only`, though
/// the queue is empty: the journal let them go.
#[tokio::test]
async fn local_only_files_are_exported_with_the_queued_changes() {
    use crate::engine::orphan::{FILES_DIR, LOCAL_ONLY, OrphanManifest};
    let dir = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = share_engine(&backend, dir.path(), config(), b"*.env\nbuild/\n").await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    write_file(&engine, ROOT_INO, "secret.env", b"local secret");
    let build = engine.mkdir(ROOT_INO, b"build", 0o755).expect("mkdir").ino;
    write_file(&engine, build, "out.o", b"object");
    settle(&engine).await;
    let counts = engine.queue_counts();
    assert_eq!(counts.pending + counts.parked, 0, "nothing queued");
    assert_eq!(engine.unqueued_staged().len(), 2);

    engine.withdraw_write_access();
    let entries = engine.export_queued(out.path()).await.expect("export");
    let manifest = OrphanManifest::new("Team", "the share was revoked", entries);
    assert_eq!(manifest.incomplete(), 0, "{:?}", manifest.entries);
    let files = out.path().join(FILES_DIR);
    for (path, content) in [
        ("secret.env", &b"local secret"[..]),
        ("build/out.o", b"object"),
    ] {
        assert_eq!(std::fs::read(files.join(path)).expect(path), content);
    }
    let change = |path: &str| {
        manifest
            .entries
            .iter()
            .find(|entry| entry.path == path)
            .unwrap_or_else(|| panic!("{path} in {:?}", manifest.entries))
            .change
            .clone()
    };
    assert_eq!(change("/secret.env"), LOCAL_ONLY);
    assert_eq!(change("/build/out.o"), LOCAL_ONLY);
    assert_eq!(manifest.entries.len(), 2, "{:?}", manifest.entries);
    assert!(!fake_tree(&backend).await.contains_key("/secret.env"));
    engine.shutdown().await.expect("shutdown");
}

/// M6.0.3 V-1: a gone tree exports the staged edit of an uploaded file in a
/// local-only folder, listed as `not-uploaded`; the drive keeps the old
/// revision at the old place.
#[tokio::test]
async fn an_edit_in_a_local_only_folder_is_exported_as_not_uploaded() {
    use crate::engine::orphan::{FILES_DIR, NOT_UPLOADED, OrphanManifest};
    let dir = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = edited_in_a_local_only_folder(&backend, dir.path()).await;

    engine.withdraw_write_access();
    let entries = engine.export_queued(out.path()).await.expect("export");
    let manifest = OrphanManifest::new("Team", "the share was revoked", entries);
    assert_eq!(manifest.incomplete(), 0, "{:?}", manifest.entries);
    assert_eq!(manifest.entries.len(), 1, "{:?}", manifest.entries);
    let entry = &manifest.entries[0];
    assert_eq!(entry.path, "/build/a.txt");
    assert_eq!(entry.change, NOT_UPLOADED);
    assert_eq!(entry.file.as_deref(), Some("files/build/a.txt"));
    assert_eq!(
        std::fs::read(out.path().join(FILES_DIR).join("build/a.txt")).expect("a.txt"),
        b"edited locally"
    );
    let tree = fake_tree(&backend).await;
    assert_eq!(tree["/docs/a.txt"].content, b"hello world");
    assert!(!tree.contains_key("/build"));
    engine.shutdown().await.expect("shutdown");
}

/// M6.0.3 V-1: with nothing queued, that edit still counts as a change to
/// keep, so a gone share exports instead of deleting its state.
#[tokio::test]
async fn an_edit_in_a_local_only_folder_counts_as_a_change_to_keep() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let engine = edited_in_a_local_only_folder(&backend, dir.path()).await;
    let counts = engine.queue_counts();
    assert_eq!(counts.pending + counts.parked, 0, "nothing queued");
    assert_eq!(engine.unqueued_staged().len(), 1);
    assert_eq!(engine.changes_to_keep(), 1);
    engine.shutdown().await.expect("shutdown");
}

/// A share engine with `docs/a.txt` ("hello world") kept by the conflict
/// rule with the drive's content (its mode changed here, trashed by
/// another member) and renamed to the ignored `a.log`, so local-only. Only
/// the executor runs, which lets the file go from the journal; the task
/// that fetches its content does not: it has no staging.
async fn kept_local_only_not_fetched(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, Ino) {
    let mut config = config();
    config.upload.debounce = HumanDuration(Duration::from_secs(3600));
    let engine = share_engine(backend, dir, config, b"*.log\n").await;
    engine.runtime().spawn(Arc::clone(&engine).run_journal());
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let a = found(engine.lookup(docs, b"a.txt").expect("lookup")).ino;
    let chmod = SetAttr {
        mode: Some(0o640),
        ..SetAttr::default()
    };
    engine.setattr(a, &chmod).expect("chmod");
    let link = remote_of(&engine, a).expect("a's remote").link;
    backend.trash(&[link]).await.expect("trash");
    engine.sync_events().await.expect("events");
    assert!(remote_of(&engine, a).is_none(), "kept");
    engine
        .rename(docs, b"a.txt", docs, b"a.log", RenameMode::Replace)
        .expect("rename");
    assert!(
        engine
            .tree
            .read()
            .get(a)
            .is_some_and(|node| node.local_only)
    );
    eventually("out of the journal", || !engine.journal.inos().contains(&a)).await;
    assert!(engine.staged_entry(a).is_none(), "not fetched");
    (engine, a)
}

/// D151 review: a kept local-only file whose content was not fetched yet
/// counts as a change to keep and is exported with the drive's content,
/// read as an upload reads it; with the trash emptied, listed with the
/// error. Never left out.
#[tokio::test]
async fn a_kept_local_only_file_not_fetched_yet_is_exported() {
    use crate::engine::orphan::{FILES_DIR, LOCAL_ONLY, OrphanManifest};
    for emptied in [false, true] {
        let dir = tempfile::tempdir().expect("tempdir");
        let out = tempfile::tempdir().expect("tempdir");
        let backend = seeded().await;
        let (engine, a) = kept_local_only_not_fetched(&backend, dir.path()).await;
        assert_eq!(engine.unqueued_staged(), [a]);
        assert_eq!(engine.changes_to_keep(), 1, "{:?}", engine.queue_counts());
        if emptied {
            for _ in 0..8 {
                backend.inject_failure(
                    pdmount_backend::fake::FakeOp::Blocks,
                    BackendError::NotFound,
                );
            }
        }
        engine.withdraw_write_access();
        let entries = engine.export_queued(out.path()).await.expect("export");
        let manifest = OrphanManifest::new("Team", "the share was revoked", entries);
        let entry = manifest
            .entries
            .iter()
            .find(|entry| entry.path == "/docs/a.log")
            .unwrap_or_else(|| panic!("a.log in {:?}", manifest.entries));
        assert_eq!(entry.change, LOCAL_ONLY);
        if emptied {
            assert!(entry.error.is_some(), "{entry:?}");
            assert_eq!(entry.file, None);
        } else {
            assert_eq!(entry.error, None);
            assert_eq!(entry.file.as_deref(), Some("files/docs/a.log"));
            assert_eq!(
                std::fs::read(out.path().join(FILES_DIR).join("docs/a.log")).expect("a.log"),
                b"hello world"
            );
        }
        engine.shutdown().await.expect("shutdown");
    }
}

/// A file both queued and staged is exported once, as its queued change;
/// it is not counted twice.
#[tokio::test]
async fn a_queued_staged_file_is_exported_once() {
    use crate::engine::orphan::OrphanManifest;
    let dir = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let mut config = config();
    // Nothing uploads: no executor runs.
    config.upload.debounce = HumanDuration(Duration::from_secs(3600));
    let engine = share_engine(&backend, dir.path(), config, b"").await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    write_file(&engine, ROOT_INO, "new.txt", b"queued");
    assert_eq!(engine.queue_counts().pending, 1);
    assert!(engine.unqueued_staged().is_empty());
    assert_eq!(engine.changes_to_keep(), 1);

    engine.withdraw_write_access();
    let entries = engine.export_queued(out.path()).await.expect("export");
    let manifest = OrphanManifest::new("Team", "the share was revoked", entries);
    assert_eq!(manifest.entries.len(), 1, "{:?}", manifest.entries);
    assert_eq!(manifest.entries[0].path, "/new.txt");
    assert_eq!(manifest.entries[0].change, "upload");
    assert_eq!(
        std::fs::read(out.path().join("files/new.txt")).expect("new.txt"),
        b"queued"
    );
}

/// A share tree where this device made `d` and `d/e` on the drive and
/// wrote `d/n2.txt` and `d/e/n3.txt`, still queued (folders are not
/// debounced, files wait), and appended to the seeded `docs/a.txt`; the
/// queue is held, as at a revocation. Returns the engine and `d`'s link.
async fn created_folders_with_queued_files(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, LinkId) {
    let mut config = config();
    config.upload.debounce = HumanDuration(Duration::from_secs(3600));
    let engine = share_engine(backend, dir, config, b"").await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let d = engine.mkdir(ROOT_INO, b"d", 0o755).expect("mkdir").ino;
    let e = engine.mkdir(d, b"e", 0o755).expect("mkdir").ino;
    write_file(&engine, d, "n2.txt", b"n2");
    write_file(&engine, e, "n3.txt", b"n3");
    let a = found(engine.lookup(docs, b"a.txt").expect("lookup")).ino;
    assert_eq!(read_file(&engine, a).await, b"hello world");
    let (handle, _) = engine.open_file(a, WRITE).expect("open");
    engine
        .write(handle, 11, b"!".to_vec())
        .await
        .expect("append");
    engine.release_file(handle);
    eventually("d and e on the drive", || {
        remote_of(&engine, d).is_some() && remote_of(&engine, e).is_some()
    })
    .await;
    assert_eq!(engine.queue_counts().pending, 3, "the files wait");
    engine.withdraw_write_access();
    let link = remote_of(&engine, d).expect("d's remote").link;
    (engine, link)
}

/// `(path, change, file)` of each entry, in the export's order.
fn exported(
    entries: &[crate::engine::orphan::OrphanEntry],
) -> Vec<(String, String, Option<String>)> {
    entries
        .iter()
        .map(|entry| (entry.path.clone(), entry.change.clone(), entry.file.clone()))
        .collect()
}

/// D150: the share's going noticed by the listing (or a refresh that finds
/// its root gone): the tree is as it was, `d` and `e` have their remotes and
/// no queued change, and the export lists them as `create-folder` because
/// this device made them and they hold exported files; `docs`, which it did
/// not make, is not listed.
#[tokio::test]
async fn folders_this_device_created_are_listed_when_the_listing_notices_first() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let (engine, _d_link) = created_folders_with_queued_files(&backend, dir.path()).await;
    let entries = engine.export_queued(out.path()).await.expect("export");
    let some = |path: &str| Some(path.to_owned());
    let row =
        |path: &str, change: &str, file: Option<String>| (path.to_owned(), change.to_owned(), file);
    let mut listed = exported(&entries);
    listed.sort();
    assert_eq!(
        listed,
        [
            row("/d", "create-folder", some("files/d")),
            row("/d/e", "create-folder", some("files/d/e")),
            row("/d/e/n3.txt", "upload", some("files/d/e/n3.txt")),
            row("/d/n2.txt", "upload", some("files/d/n2.txt")),
            row("/docs/a.txt", "upload", some("files/docs/a.txt")),
        ]
    );
    assert_eq!(
        std::fs::read(out.path().join("files/d/e/n3.txt")).expect("n3"),
        b"n3"
    );
    engine.shutdown().await.expect("shutdown");
}

/// D150: the same changes, the share's going noticed first by an event pass
/// that finds `d` gone with queued files in it and brings it back as a
/// folder to create: the export is the same as when the listing notices
/// first.
#[tokio::test]
async fn the_export_is_the_same_whichever_way_the_going_is_noticed() {
    let backend = seeded().await;
    let first = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let (engine, _d_link) = created_folders_with_queued_files(&backend, first.path()).await;
    let by_listing = exported(&engine.export_queued(out.path()).await.expect("export"));
    engine.shutdown().await.expect("shutdown");

    let backend = seeded().await;
    let second = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let (engine, d_link) = created_folders_with_queued_files(&backend, second.path()).await;
    backend.trash(&[d_link]).await.expect("trash");
    engine.sync_events().await.expect("events");
    let d = found(engine.lookup(ROOT_INO, b"d").expect("lookup")).ino;
    assert!(
        remote_of(&engine, d).is_none(),
        "d is a folder to create again"
    );
    assert!(kinds(&engine).contains(&ConflictKind::RemoteDeleteLocalEdit));
    let by_events = exported(&engine.export_queued(out.path()).await.expect("export"));
    assert_eq!(by_events, by_listing);
    engine.shutdown().await.expect("shutdown");
}

/// `(path, change, file, error)` of each entry, in the export's order.
fn exported_with_errors(
    entries: &[crate::engine::orphan::OrphanEntry],
) -> Vec<(String, String, Option<String>, Option<String>)> {
    entries
        .iter()
        .map(|entry| {
            (
                entry.path.clone(),
                entry.change.clone(),
                entry.file.clone(),
                entry.error.clone(),
            )
        })
        .collect()
}

/// A share tree where this device made `d` on the drive and uploaded
/// `d/f.txt`, then changed only its mode (a metadata change waits 30 s);
/// the queue is held, as at a revocation. With `events`, an event pass
/// notices first: it finds `d` gone and brings it and `f.txt` back as
/// nodes to create. Returns the export.
async fn metadata_change_in_a_created_folder(
    events: bool,
) -> Vec<crate::engine::orphan::OrphanEntry> {
    let backend = seeded().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let engine = share_engine(&backend, dir.path(), config(), b"").await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let d = engine.mkdir(ROOT_INO, b"d", 0o755).expect("mkdir").ino;
    let f = write_file(&engine, d, "f.txt", b"f");
    eventually("d and f.txt uploaded", || {
        remote_of(&engine, f).is_some() && engine.queue_counts().pending == 0
    })
    .await;
    let chmod = SetAttr {
        mode: Some(0o600),
        ..SetAttr::default()
    };
    engine.setattr(f, &chmod).expect("chmod");
    assert_eq!(engine.queue_counts().pending, 1, "the mode waits");
    engine.withdraw_write_access();
    if events {
        let link = remote_of(&engine, d).expect("d's remote").link;
        backend.trash(&[link]).await.expect("trash");
        engine.sync_events().await.expect("events");
        assert!(remote_of(&engine, f).is_none(), "f.txt is to create again");
        assert!(kinds(&engine).contains(&ConflictKind::RemoteDeleteLocalEdit));
    }
    let entries = engine.export_queued(out.path()).await.expect("export");
    engine.shutdown().await.expect("shutdown");
    entries
}

/// D150 review: a created folder whose only queued change inside has no
/// content (a mode change) is listed whichever mechanism notices the going
/// first, and the file kept by the event pass, whose content is the
/// drive's, is listed as the metadata change it was, not as an upload
/// without content.
#[tokio::test]
async fn a_metadata_change_in_a_created_folder_gives_the_same_export_either_way() {
    let by_listing = exported_with_errors(&metadata_change_in_a_created_folder(false).await);
    let by_events = exported_with_errors(&metadata_change_in_a_created_folder(true).await);
    let row = |path: &str, change: &str, file: Option<&str>| {
        (
            path.to_owned(),
            change.to_owned(),
            file.map(str::to_owned),
            None,
        )
    };
    let expected = [
        row("/d", "create-folder", Some("files/d")),
        row("/d/f.txt", "metadata", None),
    ];
    assert_eq!(by_listing, expected);
    assert_eq!(by_events, expected);
}

/// D151: the file an event pass kept with the drive's content (its own
/// change a mode) exports the same after a restart: `metadata`, with no
/// content, not an upload of an empty file.
#[tokio::test]
async fn a_kept_metadata_change_exports_the_same_after_a_restart() {
    let backend = seeded().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let (first, second) = (
        tempfile::tempdir().expect("tempdir"),
        tempfile::tempdir().expect("tempdir"),
    );
    let (f, before) = {
        let engine = share_engine(&backend, dir.path(), config(), b"").await;
        engine.start_background();
        engine.ensure_listed(ROOT_INO).await.expect("list");
        let d = engine.mkdir(ROOT_INO, b"d", 0o755).expect("mkdir").ino;
        let f = write_file(&engine, d, "f.txt", b"precious content");
        eventually("d and f.txt uploaded", || {
            remote_of(&engine, f).is_some() && engine.queue_counts().pending == 0
        })
        .await;
        let chmod = SetAttr {
            mode: Some(0o600),
            ..SetAttr::default()
        };
        engine.setattr(f, &chmod).expect("chmod");
        engine.withdraw_write_access();
        let link = remote_of(&engine, d).expect("d's remote").link;
        backend.trash(&[link]).await.expect("trash");
        engine.sync_events().await.expect("events");
        assert!(remote_of(&engine, f).is_none(), "f.txt is to create again");
        let before = engine.export_queued(first.path()).await.expect("export");
        engine.shutdown().await.expect("shutdown");
        (f, exported_with_errors(&before))
    };
    let engine = share_engine(&backend, dir.path(), config(), b"").await;
    assert_eq!(engine.getattr(f).expect("getattr").size, 16);
    engine.withdraw_write_access();
    let after = engine.export_queued(second.path()).await.expect("export");
    engine.shutdown().await.expect("shutdown");
    let row = |path: &str, change: &str, file: Option<&str>| {
        (
            path.to_owned(),
            change.to_owned(),
            file.map(str::to_owned),
            None,
        )
    };
    let expected = [
        row("/d", "create-folder", Some("files/d")),
        row("/d/f.txt", "metadata", None),
    ];
    assert_eq!(before, expected);
    assert_eq!(exported_with_errors(&after), expected);
    assert!(!second.path().join("files/d/f.txt").exists());
}

/// D151 review round 3: a kept file whose upload staged all of its
/// revision and then parked is exported as that upload, with its content,
/// before and after a restart alike (before round 3 the restart dropped the
/// staging and listed `metadata` with no content); the drive's revision is
/// gone by the second export.
#[tokio::test]
async fn a_kept_files_upload_staging_exports_the_same_after_a_restart() {
    let backend = seeded().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let (first, second) = (
        tempfile::tempdir().expect("tempdir"),
        tempfile::tempdir().expect("tempdir"),
    );
    let before = {
        let engine = share_engine(&backend, dir.path(), config(), b"").await;
        engine.start_background();
        engine.ensure_listed(ROOT_INO).await.expect("list");
        let d = engine.mkdir(ROOT_INO, b"d", 0o755).expect("mkdir").ino;
        let f = write_file(&engine, d, "f.txt", b"precious content");
        eventually("d and f.txt uploaded", || {
            remote_of(&engine, f).is_some() && engine.queue_counts().pending == 0
        })
        .await;
        let chmod = SetAttr {
            mode: Some(0o600),
            ..SetAttr::default()
        };
        engine.setattr(f, &chmod).expect("chmod");
        engine.journal.hold_all("held by the test");
        let link = remote_of(&engine, d).expect("d's remote").link;
        backend.trash(&[link]).await.expect("trash");
        engine.sync_events().await.expect("events");
        assert!(remote_of(&engine, f).is_none(), "f.txt is to create again");
        engine.journal.release_held("held by the test");
        backend.inject_failure(
            pdmount_backend::fake::FakeOp::UploadNew,
            BackendError::QuotaExceeded,
        );
        let counts = engine.drain(Duration::from_secs(10)).await;
        assert_eq!(counts.parked, 1, "f.txt's upload parked");
        assert!(engine.staged_entry(f).is_some(), "staged by the upload");
        engine.withdraw_write_access();
        let before = engine.export_queued(first.path()).await.expect("export");
        engine.shutdown().await.expect("shutdown");
        exported_with_errors(&before)
    };
    for _ in 0..8 {
        backend.inject_failure(
            pdmount_backend::fake::FakeOp::Blocks,
            BackendError::NotFound,
        );
        backend.inject_failure(
            pdmount_backend::fake::FakeOp::FetchBlock,
            BackendError::NotFound,
        );
    }
    let _ = std::fs::remove_dir_all(dir.path().join("blocks"));
    let engine = share_engine(&backend, dir.path(), config(), b"").await;
    engine.withdraw_write_access();
    let after = engine.export_queued(second.path()).await.expect("export");
    engine.shutdown().await.expect("shutdown");
    let file = (
        "/d/f.txt".to_owned(),
        "upload".to_owned(),
        Some("files/d/f.txt".to_owned()),
        None,
    );
    // `d`, created again by this run, is listed only by it: the record of
    // created folders lasts one run (D150).
    let rows = |entries: &[_]| -> Vec<_> {
        exported_with_errors(entries)
            .into_iter()
            .filter(|row| row.0 != "/d")
            .collect()
    };
    let after = rows(&after);
    assert_eq!(
        before
            .iter()
            .filter(|row| row.0 != "/d")
            .collect::<Vec<_>>(),
        [&file]
    );
    assert_eq!(after, [file]);
    for out in [&first, &second] {
        assert_eq!(
            std::fs::read(out.path().join("files/d/f.txt")).expect("content"),
            b"precious content"
        );
    }
}

/// D150 review: a queued move into a created folder lists the folder too
/// when the listing notices the going first. An event pass that notices
/// first sends the moved file home (the rename loses against its folder's
/// remote delete, docs/design/10-multi-device-conflicts.md §10.5), so
/// nothing is left to list: one of the placement changes where the orders
/// differ (the others: the `*_by_order` tests, `assert_by_order`).
#[tokio::test]
async fn a_queued_move_into_a_created_folder_lists_the_folder() {
    for events in [false, true] {
        let backend = seeded().await;
        let dir = tempfile::tempdir().expect("tempdir");
        let out = tempfile::tempdir().expect("tempdir");
        let engine = share_engine(&backend, dir.path(), config(), b"").await;
        engine.start_background();
        engine.ensure_listed(ROOT_INO).await.expect("list");
        let d = engine.mkdir(ROOT_INO, b"d", 0o755).expect("mkdir").ino;
        eventually("d on the drive", || remote_of(&engine, d).is_some()).await;
        // Held before the move, so it stays queued.
        engine
            .journal
            .hold_all(crate::engine::rights::NO_WRITE_ACCESS);
        engine
            .rename(ROOT_INO, b"top.bin", d, b"top.bin", RenameMode::NoReplace)
            .expect("move");
        engine.withdraw_write_access();
        if events {
            let link = remote_of(&engine, d).expect("d's remote").link;
            backend.trash(&[link]).await.expect("trash");
            engine.sync_events().await.expect("events");
        }
        let entries = exported(&engine.export_queued(out.path()).await.expect("export"));
        let row = |path: &str, change: &str, file: Option<&str>| {
            (path.to_owned(), change.to_owned(), file.map(str::to_owned))
        };
        if events {
            assert_eq!(entries, [], "the move went back");
            assert!(found(engine.lookup(ROOT_INO, b"top.bin").expect("lookup")).ino > 0);
            assert_eq!(
                engine.lookup(ROOT_INO, b"d").expect("lookup"),
                Lookup::Negative,
                "d is gone"
            );
        } else {
            assert_eq!(
                entries,
                [
                    row("/d/top.bin", "move", None),
                    row("/d", "create-folder", Some("files/d")),
                ]
            );
        }
        engine.shutdown().await.expect("shutdown");
    }
}

/// A queued change in or of a created folder `d` holding the uploaded
/// `d/f.txt` (and, where named, the created and uploaded `d/e`): a move or
/// rename into, within or out of `d` or of `d` itself, alone or with other
/// changes, or a trash in or of `d`.
#[derive(Clone, Copy, Debug)]
enum Placement {
    /// `d` renamed to `e`.
    RenameFolder,
    /// `d` moved into the share's `docs`.
    MoveFolderIntoDocs,
    /// A new `d/n.txt`, then `d` renamed to `e`.
    NewFileThenRenameFolder,
    /// `f.txt`'s mode changed, then `d` renamed to `e`.
    ChmodThenRenameFolder,
    /// A new folder `d/s` (queued), then `d` renamed to `e`.
    QueuedSubfolderThenRenameFolder,
    /// `d/e` moved to `/e`.
    NestedMovedOut,
    /// A new `d/e/n.txt`, then `d/e` moved to `/e`.
    NestedMovedOutWithNewFile,
    /// `d/e` renamed to `d/e2`.
    NestedRenamedWithin,
    /// `d/f.txt` moved to `/f.txt`.
    MoveOut,
    /// `d/f.txt` edited, then moved to `/f.txt`.
    EditThenMoveOut,
    /// `d/f.txt`'s mode changed, then moved to `/f.txt`.
    ChmodThenMoveOut,
    /// `d/f.txt` renamed to `d/g.txt`.
    RenameWithin,
    /// `d/f.txt` edited, then renamed to `d/g.txt`.
    EditThenRenameWithin,
    /// `d/f.txt`'s mode changed, then renamed to `d/g.txt`.
    ChmodThenRenameWithin,
    /// A new `d/n.txt`, then the share's `top.bin` moved into `d`.
    MoveIntoWithNewFile,
    /// `d/f.txt` deleted.
    TrashInside,
    /// `d/f.txt` deleted and a new `d/n.txt` written.
    TrashInsideAndNewFile,
    /// `d/f.txt` deleted, then `d`.
    TrashFolder,
}

/// `(path, change, file, error)` of an entry.
type Row = (String, String, Option<String>, Option<String>);

/// A share tree where this device made `d` (and `d/e` for the nested
/// cases) on the drive and uploaded `d/f.txt`, then queued `change` while
/// the queue was held, as at a revocation. With `events`, an event pass
/// notices the going first and finds `d` gone. Returns the export and
/// `f.txt`'s inode.
async fn placement_change_in_a_created_folder(change: Placement, events: bool) -> (Vec<Row>, Ino) {
    let backend = seeded().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let engine = share_engine(&backend, dir.path(), config(), b"").await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let d = engine.mkdir(ROOT_INO, b"d", 0o755).expect("mkdir").ino;
    let nested = matches!(
        change,
        Placement::NestedMovedOut
            | Placement::NestedMovedOutWithNewFile
            | Placement::NestedRenamedWithin
    );
    let e = nested.then(|| engine.mkdir(d, b"e", 0o755).expect("mkdir").ino);
    let f = write_file(&engine, d, "f.txt", b"f");
    eventually("uploaded", || {
        remote_of(&engine, f).is_some()
            && e.is_none_or(|e| remote_of(&engine, e).is_some())
            && engine.queue_counts().pending == 0
    })
    .await;
    // Held before the change, so it stays queued.
    engine
        .journal
        .hold_all(crate::engine::rights::NO_WRITE_ACCESS);
    let chmod = SetAttr {
        mode: Some(0o600),
        ..SetAttr::default()
    };
    let rename = |from: Ino, name: &[u8], to: Ino, new: &[u8]| {
        engine
            .rename(from, name, to, new, RenameMode::NoReplace)
            .expect("rename");
    };
    match change {
        Placement::RenameFolder => rename(ROOT_INO, b"d", ROOT_INO, b"e"),
        Placement::MoveFolderIntoDocs => rename(ROOT_INO, b"d", docs, b"d"),
        Placement::NewFileThenRenameFolder => {
            write_file(&engine, d, "n.txt", b"n");
            rename(ROOT_INO, b"d", ROOT_INO, b"e");
        }
        Placement::ChmodThenRenameFolder => {
            engine.setattr(f, &chmod).expect("chmod");
            rename(ROOT_INO, b"d", ROOT_INO, b"e");
        }
        Placement::QueuedSubfolderThenRenameFolder => {
            engine.mkdir(d, b"s", 0o755).expect("mkdir");
            rename(ROOT_INO, b"d", ROOT_INO, b"e");
        }
        Placement::NestedMovedOut => rename(d, b"e", ROOT_INO, b"e"),
        Placement::NestedMovedOutWithNewFile => {
            write_file(&engine, e.expect("e"), "n.txt", b"n");
            rename(d, b"e", ROOT_INO, b"e");
        }
        Placement::NestedRenamedWithin => rename(d, b"e", d, b"e2"),
        Placement::MoveOut => rename(d, b"f.txt", ROOT_INO, b"f.txt"),
        Placement::EditThenMoveOut => {
            overwrite(&engine, f, b"changed");
            rename(d, b"f.txt", ROOT_INO, b"f.txt");
        }
        Placement::ChmodThenMoveOut => {
            engine.setattr(f, &chmod).expect("chmod");
            rename(d, b"f.txt", ROOT_INO, b"f.txt");
        }
        Placement::RenameWithin => rename(d, b"f.txt", d, b"g.txt"),
        Placement::EditThenRenameWithin => {
            overwrite(&engine, f, b"changed");
            rename(d, b"f.txt", d, b"g.txt");
        }
        Placement::ChmodThenRenameWithin => {
            engine.setattr(f, &chmod).expect("chmod");
            rename(d, b"f.txt", d, b"g.txt");
        }
        Placement::MoveIntoWithNewFile => {
            write_file(&engine, d, "n.txt", b"n");
            rename(ROOT_INO, b"top.bin", d, b"top.bin");
        }
        Placement::TrashInside => engine.unlink(d, b"f.txt").expect("unlink"),
        Placement::TrashInsideAndNewFile => {
            engine.unlink(d, b"f.txt").expect("unlink");
            write_file(&engine, d, "n.txt", b"n");
        }
        Placement::TrashFolder => {
            engine.unlink(d, b"f.txt").expect("unlink");
            engine.rmdir(ROOT_INO, b"d").expect("rmdir");
        }
    }
    engine.withdraw_write_access();
    if events {
        let link = remote_of(&engine, d).expect("d's remote").link;
        backend.trash(&[link]).await.expect("trash");
        engine.sync_events().await.expect("events");
    }
    let entries = engine.export_queued(out.path()).await.expect("export");
    engine.shutdown().await.expect("shutdown");
    (exported_with_errors(&entries), f)
}

/// `(path, change, file)` as a [`Row`] with no error.
fn row(path: &str, change: &str, file: Option<&str>) -> Row {
    (
        path.to_owned(),
        change.to_owned(),
        file.map(str::to_owned),
        None,
    )
}

/// A `create-folder` row with its folder under `files/`.
fn folder_row(path: &str) -> Row {
    row(path, "create-folder", Some(&format!("files{path}")))
}

/// An `upload` row with its content under `files/`.
fn upload_row(path: &str) -> Row {
    row(path, "upload", Some(&format!("files{path}")))
}

/// D150 review rounds 3 and 4: a queued move or rename into, within or out
/// of a created folder, or of the folder itself, alone or combined with
/// other changes, and a trash in it, may be listed differently or be
/// missing depending on what notices the going first: an event pass that
/// finds the folder gone sends a moved node home or keeps it in place
/// (docs/design/10-multi-device-conflicts.md §10.5's
/// `keep_pending(send_home=true)`). The user chose to leave them so
/// (2026-12-16). The `*_by_order` tests pin both orders' manifests, not as
/// the rule but so that a change of behaviour, either way, shows; the
/// content of every file is under `files/` in both. Each case is `(change,
/// by the listing, by an event pass)`; a row with an empty path stands for
/// `f.txt` detached by the event pass, listed by its inode.
async fn assert_by_order(cases: Vec<(Placement, Vec<Row>, Vec<Row>)>) {
    for (change, listing, events) in cases {
        let (by_listing, _) = placement_change_in_a_created_folder(change, false).await;
        assert_eq!(by_listing, listing, "{change:?} by the listing");
        let (by_events, f) = placement_change_in_a_created_folder(change, true).await;
        let events: Vec<Row> = events
            .into_iter()
            .map(|mut row| {
                if row.0.is_empty() {
                    row.0 = format!("(inode {f})");
                }
                row
            })
            .collect();
        assert_eq!(by_events, events, "{change:?} by an event pass");
    }
}

/// The created folder's own move or rename, alone or with other changes in
/// it, and its trash (`assert_by_order`).
#[tokio::test]
async fn a_created_folder_moved_or_trashed_by_order() {
    use Placement::*;
    assert_by_order(vec![
        (RenameFolder, vec![folder_row("/e")], vec![]),
        (MoveFolderIntoDocs, vec![folder_row("/docs/d")], vec![]),
        (
            NewFileThenRenameFolder,
            vec![folder_row("/e"), upload_row("/e/n.txt")],
            vec![folder_row("/e"), upload_row("/e/n.txt")],
        ),
        (
            ChmodThenRenameFolder,
            vec![folder_row("/e"), row("/e/f.txt", "metadata", None)],
            vec![folder_row("/e"), row("/e/f.txt", "metadata", None)],
        ),
        (
            QueuedSubfolderThenRenameFolder,
            vec![folder_row("/e"), folder_row("/e/s")],
            vec![folder_row("/e"), folder_row("/e/s")],
        ),
        // The folder's own trash is the same in both orders.
        (
            TrashFolder,
            vec![row("/d", "trash", None), row("/d/f.txt", "trash", None)],
            vec![row("/d", "trash", None), row("/d/f.txt", "trash", None)],
        ),
    ])
    .await;
}

/// A file of a created folder moved out of it or renamed within it, alone
/// or after an edit or a mode change (`assert_by_order`).
#[tokio::test]
async fn a_file_moved_out_of_or_within_a_created_folder_by_order() {
    use Placement::*;
    assert_by_order(vec![
        (MoveOut, vec![row("/f.txt", "move", None)], vec![]),
        (
            EditThenMoveOut,
            vec![row("/f.txt", "move", Some("files/f.txt"))],
            vec![upload_row("/f.txt")],
        ),
        (
            ChmodThenMoveOut,
            vec![row("/f.txt", "move", None)],
            vec![row("/f.txt", "metadata", None)],
        ),
        (
            RenameWithin,
            vec![folder_row("/d"), row("/d/g.txt", "move", None)],
            vec![],
        ),
        (
            EditThenRenameWithin,
            vec![
                folder_row("/d"),
                row("/d/g.txt", "move", Some("files/d/g.txt")),
            ],
            vec![folder_row("/d"), upload_row("/d/g.txt")],
        ),
        (
            ChmodThenRenameWithin,
            vec![folder_row("/d"), row("/d/g.txt", "move", None)],
            vec![folder_row("/d"), row("/d/g.txt", "metadata", None)],
        ),
    ])
    .await;
}

/// A created subfolder moved out or renamed within, a move into a created
/// folder with a new file, and a trash in it (`assert_by_order`).
#[tokio::test]
async fn subfolders_moves_into_and_trashes_in_a_created_folder_by_order() {
    use Placement::*;
    assert_by_order(vec![
        (NestedMovedOut, vec![folder_row("/e")], vec![]),
        (
            NestedMovedOutWithNewFile,
            vec![folder_row("/e"), upload_row("/e/n.txt")],
            vec![folder_row("/e"), upload_row("/e/n.txt")],
        ),
        (
            NestedRenamedWithin,
            vec![folder_row("/d"), folder_row("/d/e2")],
            vec![],
        ),
        (
            MoveIntoWithNewFile,
            vec![
                row("/d/top.bin", "move", None),
                folder_row("/d"),
                upload_row("/d/n.txt"),
            ],
            vec![folder_row("/d"), upload_row("/d/n.txt")],
        ),
        // Neither order lists `d`: a trashed file is not attached.
        (
            TrashInside,
            vec![row("/d/f.txt", "trash", None)],
            vec![row("", "trash", None)],
        ),
        (
            TrashInsideAndNewFile,
            vec![
                folder_row("/d"),
                row("/d/f.txt", "trash", None),
                upload_row("/d/n.txt"),
            ],
            vec![
                folder_row("/d"),
                row("", "trash", None),
                upload_row("/d/n.txt"),
            ],
        ),
    ])
    .await;
}

/// D150 review round 4: a created folder whose own queued change is a
/// rename or a move is listed as `create-folder` at its current place, with
/// its folder under `files/`, not as a `move`: its copy on the drive is in
/// the gone share, and the folder is the device's own.
#[tokio::test]
async fn a_moved_created_folder_is_listed_as_created() {
    let backend = seeded().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let engine = share_engine(&backend, dir.path(), config(), b"").await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let d = engine.mkdir(ROOT_INO, b"d", 0o755).expect("mkdir").ino;
    let e = engine.mkdir(ROOT_INO, b"e", 0o755).expect("mkdir").ino;
    eventually("d and e on the drive", || {
        remote_of(&engine, d).is_some() && remote_of(&engine, e).is_some()
    })
    .await;
    engine
        .journal
        .hold_all(crate::engine::rights::NO_WRITE_ACCESS);
    engine
        .rename(ROOT_INO, b"d", ROOT_INO, b"d2", RenameMode::NoReplace)
        .expect("rename");
    engine
        .rename(ROOT_INO, b"e", docs, b"e", RenameMode::NoReplace)
        .expect("move");
    engine.withdraw_write_access();
    let entries = exported(&engine.export_queued(out.path()).await.expect("export"));
    engine.shutdown().await.expect("shutdown");
    let row = |path: &str, file: &str| {
        (
            path.to_owned(),
            "create-folder".to_owned(),
            Some(file.to_owned()),
        )
    };
    assert_eq!(
        entries,
        [row("/d2", "files/d2"), row("/docs/e", "files/docs/e")]
    );
    assert!(out.path().join("files/d2").is_dir());
    assert!(out.path().join("files/docs/e").is_dir());
}

/// D150 review rounds 3 and 4: recording a created folder drops those that
/// left the tree once the set reaches its mark, max(64, twice the count the
/// last pruning kept), with no other call; below 64 nothing is dropped,
/// from the first record on.
#[tokio::test]
async fn recording_a_created_folder_prunes_at_the_mark() {
    let backend = seeded().await;
    let dir = tempfile::tempdir().expect("tempdir");
    // No executor runs: nothing records itself.
    let engine = share_engine(&backend, dir.path(), config(), b"").await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let kept: HashSet<Ino> = (0..40)
        .map(|n| {
            let name = format!("k{n}");
            engine
                .mkdir(ROOT_INO, name.as_bytes(), 0o755)
                .expect("mkdir")
                .ino
        })
        .collect();
    // Inodes are never reused: these name no node in the tree, as those of
    // removed folders.
    let mut gone = 1_000_000..;
    let mut record_gone = |count: usize| {
        for ino in gone.by_ref().take(count) {
            engine.record_created_folder(ino);
        }
    };
    let len = || engine.created_folders().expect("a share records").len();
    record_gone(1);
    assert_eq!(len(), 1, "the first record prunes nothing");
    for &ino in &kept {
        engine.record_created_folder(ino);
    }
    record_gone(22);
    assert_eq!(len(), 63, "below 64 nothing is pruned");
    record_gone(1);
    assert_eq!(engine.created_folders(), Some(kept.clone()), "pruned at 64");
    // The mark is now twice the 40 kept.
    record_gone(39);
    assert_eq!(len(), 79, "below 80 nothing is pruned");
    record_gone(1);
    assert_eq!(engine.created_folders(), Some(kept), "pruned at 80");
    engine.shutdown().await.expect("shutdown");
}

/// D150 review: a created folder moved into a local-only folder keeps its
/// place on the drive (docs/design/07-write-path.md §7.7) and is not listed
/// as `create-folder` at its local path; a new file in it, local-only, is
/// exported under its folders.
#[tokio::test]
async fn a_created_folder_moved_into_a_local_only_folder_is_not_listed() {
    let backend = seeded().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let out = tempfile::tempdir().expect("tempdir");
    let engine = share_engine(&backend, dir.path(), config(), b"build/\n").await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let d = engine.mkdir(ROOT_INO, b"d", 0o755).expect("mkdir").ino;
    eventually("d on the drive", || remote_of(&engine, d).is_some()).await;
    let build = engine.mkdir(ROOT_INO, b"build", 0o755).expect("mkdir").ino;
    engine
        .rename(ROOT_INO, b"d", build, b"d", RenameMode::NoReplace)
        .expect("move");
    // The move into a local-only folder never uploads: the journal lets it go.
    eventually("the journal empty", || engine.journal.inos().is_empty()).await;
    write_file(&engine, d, "g.txt", b"g");
    engine.withdraw_write_access();
    let entries = exported(&engine.export_queued(out.path()).await.expect("export"));
    assert_eq!(
        entries,
        [(
            "/build/d/g.txt".to_owned(),
            "local-only".to_owned(),
            Some("files/build/d/g.txt".to_owned())
        )]
    );
    engine.shutdown().await.expect("shutdown");
}

/// D150 review: only a tree on another user's volume records the folders it
/// creates; there a folder that left the tree is dropped at the next
/// pruning, so the set stays bounded.
#[tokio::test]
async fn created_folders_are_recorded_only_in_shares_and_pruned() {
    let backend = seeded().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let (own, _inval) = open_with(&backend, dir.path(), config()).await;
    own.start_background();
    own.ensure_listed(ROOT_INO).await.expect("list");
    let mine = own.mkdir(ROOT_INO, b"mine", 0o755).expect("mkdir").ino;
    eventually("mine on the drive", || remote_of(&own, mine).is_some()).await;
    assert_eq!(own.created_folders(), None, "My Files records nothing");
    own.shutdown().await.expect("shutdown");

    let backend = seeded().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let engine = share_engine(&backend, dir.path(), config(), b"").await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let a = engine.mkdir(ROOT_INO, b"a", 0o755).expect("mkdir").ino;
    let b = engine.mkdir(ROOT_INO, b"b", 0o755).expect("mkdir").ino;
    eventually("a and b on the drive", || {
        remote_of(&engine, a).is_some() && remote_of(&engine, b).is_some()
    })
    .await;
    assert_eq!(engine.created_folders(), Some(HashSet::from([a, b])));
    engine.rmdir(ROOT_INO, b"a").expect("rmdir");
    // The kernel lets go of it: once trashed, it leaves the tree.
    engine.forget(a, 1);
    eventually("a trashed and gone", || {
        engine.queue_counts().pending == 0 && engine.tree.read().get(a).is_none()
    })
    .await;
    engine.prune_created_folders(vec![a, b]);
    assert_eq!(engine.created_folders(), Some(HashSet::from([b])));
    engine.shutdown().await.expect("shutdown");
}
