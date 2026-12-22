//! Nodes whose signatures do not verify (D132 amended): the refusals and
//! their errno, accepts bound to the digest, the store across a remount,
//! `signatures check` and the notices.

use super::support::*;
use crate::config::SignatureMode;
use pdmount_backend::SignaturePart;

const RENAME: RenameMode = RenameMode::Replace;

/// An engine over `seeded()` in `mode`, with the root and `docs` listed.
async fn tree_in(
    backend: &FakeBackend,
    dir: &std::path::Path,
    mode: SignatureMode,
) -> (Arc<Engine>, Ino) {
    let mut config = lazy_config();
    config.signatures = mode;
    let (engine, _inval) = open_with(backend, dir, config).await;
    engine.gate.set_interval(Duration::ZERO);
    engine.ensure_listed(ROOT_INO).await.expect("list root");
    let docs = found(hot(|| engine.lookup(ROOT_INO, b"docs")).expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    (engine, docs)
}

async fn link_of(backend: &FakeBackend, parent: Option<&LinkId>, name: &str) -> LinkId {
    let root = backend.root().await.expect("root").link_id;
    remote_child(backend, parent.unwrap_or(&root), name)
        .await
        .link_id
}

fn denied<T: std::fmt::Debug>(result: Result<T>) {
    match result {
        Err(error) => {
            assert!(matches!(error, CoreError::AccessDenied), "{error:?}");
            assert_eq!(error.errno(), nix::libc::EACCES);
        }
        Ok(value) => panic!("not refused: {value:?}"),
    }
}

/// Each part alone: the file is listed and stats, but opening, renaming,
/// moving and deleting it answer EACCES; after an accept it opens.
#[tokio::test]
async fn an_unverified_file_is_refused_with_eacces_until_accepted() {
    for part in SignaturePart::ALL {
        let dir = tempfile::tempdir().expect("tempdir");
        let backend = seeded().await;
        let top = link_of(&backend, None, "top.bin").await;
        backend
            .set_unverified(&top, part, true, Some("x@example.test"))
            .expect("mark");
        let (engine, docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
        let ino = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;
        engine.getattr(ino).expect("stat works");
        denied(engine.open_file(ino, READ));
        denied(engine.open_file(ino, WRITE));
        denied(engine.create(ROOT_INO, b"top.bin", 0o644, false, WRITE));
        denied(engine.rename(ROOT_INO, b"top.bin", ROOT_INO, b"other", RENAME));
        denied(engine.rename(ROOT_INO, b"top.bin", docs, b"top.bin", RENAME));
        denied(engine.unlink(ROOT_INO, b"top.bin"));
        denied(engine.setattr(
            ino,
            &SetAttr {
                mode: Some(0o600),
                ..SetAttr::default()
            },
        ));
        // Replacing it is deleting it.
        write_file(&engine, ROOT_INO, "new", b"n");
        denied(engine.rename(ROOT_INO, b"new", ROOT_INO, b"top.bin", RENAME));

        let list = engine.signatures_list().await.expect("list");
        assert_eq!(list.len(), 1, "{list:?}");
        assert_eq!(list[0].path.as_deref(), Some("/top.bin"));
        assert_eq!(list[0].parts, [part.as_str()]);
        assert_eq!(list[0].signer, "x@example.test");
        assert!(list[0].refused && !list[0].accepted);
        assert_eq!(engine.signature_counts(), (1, 1));

        let accepted = engine
            .signature_accept(&list[0].id)
            .await
            .expect("accept")
            .expect("found");
        assert!(accepted.node.accepted && !accepted.node.refused);
        assert_eq!(accepted.retried, 0, "nothing was parked");
        assert_eq!(engine.signature_counts(), (1, 0));
        assert_eq!(read_file(&engine, ino).await, b"0123456789");
        engine
            .rename(ROOT_INO, b"top.bin", ROOT_INO, b"renamed.bin", RENAME)
            .expect("rename after the accept");
        assert!(
            engine
                .signature_accept("00000000")
                .await
                .expect("accept")
                .is_none(),
            "an unknown id"
        );
    }
}

/// `warn` records the node and refuses nothing.
#[tokio::test]
async fn warn_only_records_an_unverified_node() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let docs_link = link_of(&backend, None, "docs").await;
    backend
        .set_unverified(&docs_link, SignaturePart::Key, true, None)
        .expect("mark");
    let (engine, docs) = tree_in(&backend, dir.path(), SignatureMode::Warn).await;
    write_file(&engine, docs, "in.txt", b"x");
    engine.opendir(docs).expect("opendir");
    let list = engine.signatures_list().await.expect("list");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].signer, "anonymous");
    assert!(!list[0].refused);
    assert_eq!(engine.signature_counts(), (1, 0));
}

/// A folder whose key did not verify takes no new entry and no move;
/// one whose name alone did not verify does, but is itself refused.
#[tokio::test]
async fn a_folder_whose_key_does_not_verify_takes_nothing_in() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let docs_link = link_of(&backend, None, "docs").await;
    backend
        .set_unverified(&docs_link, SignaturePart::Key, true, None)
        .expect("mark");
    let (engine, docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
    denied(engine.create(docs, b"new.txt", 0o644, true, WRITE));
    denied(engine.mkdir(docs, b"sub", 0o755));
    denied(engine.rename(ROOT_INO, b"top.bin", docs, b"top.bin", RENAME));
    denied(engine.rename(docs, b"a.txt", docs, b"b.txt", RENAME));
    denied(engine.opendir(docs));
    denied(engine.rmdir(ROOT_INO, b"docs"));
    // Its children are nodes of their own.
    let a = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    assert_eq!(read_file(&engine, a).await, b"hello world");

    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let docs_link = link_of(&backend, None, "docs").await;
    backend
        .set_unverified(&docs_link, SignaturePart::Name, true, None)
        .expect("mark");
    let (engine, docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
    write_file(&engine, docs, "new.txt", b"x");
    engine
        .rename(ROOT_INO, b"top.bin", docs, b"top.bin", RENAME)
        .expect("move in");
    denied(engine.rename(ROOT_INO, b"docs", ROOT_INO, b"docs2", RENAME));
    denied(engine.opendir(docs));
}

/// An accept holds while the failures stay the same or fewer; another
/// signer asks again. A node that verifies again leaves the list.
#[tokio::test]
async fn an_accept_is_bound_to_the_digest() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let top = link_of(&backend, None, "top.bin").await;
    backend
        .set_unverified(&top, SignaturePart::Key, true, Some("x@example.test"))
        .expect("mark");
    backend
        .set_unverified(&top, SignaturePart::Name, true, Some("x@example.test"))
        .expect("mark");
    let (engine, _docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
    let ino = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;
    let id = engine.signatures_list().await.expect("list")[0].id.clone();
    engine.signature_accept(&id).await.expect("accept");
    engine
        .open_file(ino, READ)
        .map(|(h, _)| engine.release_file(h))
        .expect("open");

    // Fewer failures: still accepted.
    backend
        .set_unverified(&top, SignaturePart::Name, false, None)
        .expect("clear");
    engine.sync_events().await.expect("events");
    engine
        .open_file(ino, READ)
        .map(|(h, _)| engine.release_file(h))
        .expect("open");

    // Another signer: asked again.
    backend
        .set_unverified(&top, SignaturePart::Key, true, Some("y@example.test"))
        .expect("mark");
    engine.sync_events().await.expect("events");
    denied(engine.open_file(ino, READ));
    let list = engine.signatures_list().await.expect("list");
    assert_eq!(list[0].signer, "y@example.test");
    assert!(list[0].refused && !list[0].accepted);
    assert_eq!(list[0].id, id, "the same node, the same id");

    // Verified again: gone from the list, opens.
    backend
        .set_unverified(&top, SignaturePart::Key, false, None)
        .expect("clear");
    engine.sync_events().await.expect("events");
    assert!(engine.signatures_list().await.expect("list").is_empty());
    assert_eq!(engine.signature_counts(), (0, 0));
    engine
        .open_file(ino, READ)
        .map(|(h, _)| engine.release_file(h))
        .expect("open");
}

/// The found nodes and the accepts are in the tree's store: a remount
/// refuses and lists without listing anything first.
#[tokio::test]
async fn found_nodes_and_accepts_survive_a_remount() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let top = link_of(&backend, None, "top.bin").await;
    let docs_link = link_of(&backend, None, "docs").await;
    let a = link_of(&backend, Some(&docs_link), "a.txt").await;
    for link in [&top, &a] {
        backend
            .set_unverified(link, SignaturePart::Content, true, None)
            .expect("mark");
    }
    let accepted = {
        let (engine, _docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
        let list = engine.signatures_list().await.expect("list");
        assert_eq!(list.len(), 2);
        let top_id = crate::signatures::id_of(&top);
        engine.signature_accept(&top_id).await.expect("accept");
        engine.shutdown().await.expect("shutdown");
        top_id
    };
    let mut config = lazy_config();
    config.signatures = SignatureMode::Refuse;
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    let listings = listings(&engine);
    let list = engine.signatures_list().await.expect("list");
    assert_eq!(list.len(), 2, "{list:?}");
    let by_path = |path: &str| {
        list.iter()
            .find(|v| v.path.as_deref() == Some(path))
            .expect(path)
    };
    assert!(by_path("/top.bin").accepted);
    assert_eq!(by_path("/top.bin").id, accepted);
    assert!(by_path("/docs/a.txt").refused);
    let docs = found(hot(|| engine.lookup(ROOT_INO, b"docs")).expect("lookup")).ino;
    let a_ino = found(hot(|| engine.lookup(docs, b"a.txt")).expect("lookup")).ino;
    denied(engine.open_file(a_ino, READ));
    let top_ino = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;
    engine
        .open_file(top_ino, READ)
        .map(|(h, _)| engine.release_file(h))
        .expect("open");
    assert_eq!(
        listings,
        crate::engine::tests::support::listings(&engine),
        "nothing listed"
    );
}

/// Rewrites `link`'s row in the `signatures` table of the store in `dir`
/// (no engine open) as a release before D144 stored a `content key`
/// failure: the part bit 4, a `content-key:` token, and with `accepted` an
/// accept given for it.
fn store_content_key_row(dir: &std::path::Path, link: &LinkId, accepted: bool) {
    let conn = rusqlite::Connection::open(dir.join("state.db")).expect("store");
    let old = "content-key:0123456789abcdef";
    let changed = conn
        .execute(
            "UPDATE signatures SET parts = 4, digest = ?2,
               accepted_digest = CASE WHEN ?3 THEN ?2 END
             WHERE link_id = ?1",
            rusqlite::params![link.as_str(), old, accepted],
        )
        .expect("update");
    assert_eq!(changed, 1, "the row is there");
}

/// An engine in `refuse` mode on `dir`'s store, nothing listed.
async fn remount(backend: &FakeBackend, dir: &std::path::Path) -> Arc<Engine> {
    let mut config = lazy_config();
    config.signatures = SignatureMode::Refuse;
    let (engine, _inval) = open_with(backend, dir, config).await;
    engine.gate.set_interval(Duration::ZERO);
    engine
}

/// D144: a row stored before (the part bit 4, then `content key`) keeps
/// refusing its node, listed as `content`, until the node is decoded again.
#[tokio::test]
async fn a_content_key_row_from_before_refuses_until_decoded_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let top = link_of(&backend, None, "top.bin").await;
    backend
        .set_unverified(&top, SignaturePart::Content, true, None)
        .expect("mark");
    {
        let (engine, _docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
        assert_eq!(engine.signatures_list().await.expect("list").len(), 1);
        engine.shutdown().await.expect("shutdown");
    }
    store_content_key_row(dir.path(), &top, false);
    // The fork no longer reports it there (a content key's failure is
    // `key` now): the node verifies at its next decode.
    backend
        .set_unverified(&top, SignaturePart::Content, false, None)
        .expect("clear");
    let engine = remount(&backend, dir.path()).await;
    let ino = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;
    denied(engine.open_file(ino, READ));
    let list = engine.signatures_list().await.expect("list");
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0].parts, ["content"]);
    assert!(list[0].refused);

    engine.sync_events().await.expect("events");
    assert!(engine.signatures_list().await.expect("list").is_empty());
    assert_eq!(engine.signature_counts(), (0, 0));
    engine
        .open_file(ino, READ)
        .map(|(h, _)| engine.release_file(h))
        .expect("open");
}

/// D144: an accept given before for a `content key` failure holds while
/// its row stays, and asks again once the node is decoded with its
/// `content` failure.
#[tokio::test]
async fn an_accept_of_a_content_key_failure_asks_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let top = link_of(&backend, None, "top.bin").await;
    backend
        .set_unverified(&top, SignaturePart::Content, true, Some("x@example.test"))
        .expect("mark");
    {
        let (engine, _docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
        engine.shutdown().await.expect("shutdown");
    }
    store_content_key_row(dir.path(), &top, true);
    let engine = remount(&backend, dir.path()).await;
    let ino = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;
    engine
        .open_file(ino, READ)
        .map(|(h, _)| engine.release_file(h))
        .expect("the stored accept covers the stored row");
    assert_eq!(engine.signature_counts(), (1, 0));

    // Decoded again: the same failure, now a `content` token.
    backend
        .set_unverified(&top, SignaturePart::Content, true, Some("x@example.test"))
        .expect("mark");
    engine.sync_events().await.expect("events");
    denied(engine.open_file(ino, READ));
    let list = engine.signatures_list().await.expect("list");
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0].parts, ["content"]);
    assert!(list[0].refused && !list[0].accepted);
    assert_eq!(engine.signature_counts(), (1, 1));
}

/// D144: an accept of a `content` failure holds for the revision it was
/// given for; a new revision with the same failure asks again.
#[tokio::test]
async fn an_accept_of_a_content_failure_holds_for_one_revision() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let top = link_of(&backend, None, "top.bin").await;
    backend
        .set_unverified(&top, SignaturePart::Content, true, Some("x@example.test"))
        .expect("mark");
    let (engine, _docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
    let ino = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;
    let id = engine.signatures_list().await.expect("list")[0].id.clone();
    engine.signature_accept(&id).await.expect("accept");
    engine
        .open_file(ino, READ)
        .map(|(h, _)| engine.release_file(h))
        .expect("open");

    // Another client uploads a revision whose attributes fail the same way.
    let base = remote_child(
        &backend,
        &backend.root().await.expect("root").link_id,
        "top.bin",
    )
    .await
    .active_revision
    .expect("a revision");
    backend
        .upload_revision(
            &top,
            &base,
            UploadSource::Bytes(Bytes::from_static(b"other")),
            meta(),
        )
        .await
        .expect("upload");
    backend
        .set_unverified(&top, SignaturePart::Content, true, Some("x@example.test"))
        .expect("mark");
    engine.sync_events().await.expect("events");
    denied(engine.open_file(ino, READ));
    let list = engine.signatures_list().await.expect("list");
    assert!(list[0].refused && !list[0].accepted, "{list:?}");
    assert_eq!(list[0].id, id);
}

/// D146: an accept of a `key` failure holds for the key material it was
/// given for: a swap of the node's key material under the same claimed
/// signer asks again, and a new accept covers it again.
#[tokio::test]
async fn an_accept_of_a_key_failure_holds_for_its_key_material() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let top = link_of(&backend, None, "top.bin").await;
    backend
        .set_unverified(&top, SignaturePart::Key, true, Some("x@example.test"))
        .expect("mark");
    let (engine, _docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
    let ino = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;
    let id = engine.signatures_list().await.expect("list")[0].id.clone();
    engine.signature_accept(&id).await.expect("accept");
    let open = || {
        engine
            .open_file(ino, READ)
            .map(|(h, _)| engine.release_file(h))
    };
    open().expect("open");

    // A rename by another client: the key material stays, so does the accept.
    backend
        .rename(&top, None, "top2.bin", None)
        .await
        .expect("rename");
    engine.sync_events().await.expect("events");
    open().expect("open after a rename");

    backend.rekey(&top).expect("rekey");
    engine.sync_events().await.expect("events");
    denied(engine.open_file(ino, READ));
    let list = engine.signatures_list().await.expect("list");
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0].id, id, "the same node, the same id");
    assert_eq!(list[0].parts, ["key"]);
    assert_eq!(list[0].signer, "x@example.test", "the same signer");
    assert!(list[0].refused && !list[0].accepted);
    assert_eq!(engine.signature_counts(), (1, 1));

    engine.signature_accept(&id).await.expect("accept again");
    open().expect("open after a new accept");
    assert_eq!(engine.signature_counts(), (1, 0));
}

/// Rewrites `link`'s row in the `signatures` table of the store in `dir`
/// (no engine open) as a release before D146 stored an accepted `key`
/// failure: a `key:` token that is not over the key material (that the
/// exact old form does not match is `pdmount-backend`'s
/// `a_key_digest_follows_the_key_material`).
fn store_old_key_accept(dir: &std::path::Path, link: &LinkId) {
    let old = "key:0123456789abcdef";
    let conn = rusqlite::Connection::open(dir.join("state.db")).expect("store");
    let changed = conn
        .execute(
            "UPDATE signatures SET digest = ?2, accepted_digest = ?2 WHERE link_id = ?1",
            rusqlite::params![link.as_str(), old],
        )
        .expect("update");
    assert_eq!(changed, 1, "the row is there");
}

/// D146: an accept stored before, of the old `key:` form, holds while its
/// row stays, and asks again once the node is decoded with the same
/// failure; a new accept then holds.
#[tokio::test]
async fn an_accept_of_the_old_key_form_asks_again_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let top = link_of(&backend, None, "top.bin").await;
    backend
        .set_unverified(&top, SignaturePart::Key, true, Some("x@example.test"))
        .expect("mark");
    {
        let (engine, _docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
        engine.shutdown().await.expect("shutdown");
    }
    store_old_key_accept(dir.path(), &top);
    let engine = remount(&backend, dir.path()).await;
    let ino = found(hot(|| engine.lookup(ROOT_INO, b"top.bin")).expect("lookup")).ino;
    engine
        .open_file(ino, READ)
        .map(|(h, _)| engine.release_file(h))
        .expect("the stored accept covers the stored row");
    assert_eq!(engine.signature_counts(), (1, 0));

    // Decoded again: the same failure, now a token over the key material.
    backend
        .set_unverified(&top, SignaturePart::Key, true, Some("x@example.test"))
        .expect("mark");
    engine.sync_events().await.expect("events");
    denied(engine.open_file(ino, READ));
    let list = engine.signatures_list().await.expect("list");
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0].parts, ["key"]);
    assert!(list[0].refused && !list[0].accepted);

    engine
        .signature_accept(&list[0].id)
        .await
        .expect("accept again");
    backend
        .set_unverified(&top, SignaturePart::Key, true, Some("x@example.test"))
        .expect("mark");
    engine.sync_events().await.expect("events");
    engine
        .open_file(ino, READ)
        .map(|(h, _)| engine.release_file(h))
        .expect("asked once: the new accept holds at the next decode");
    assert_eq!(engine.signature_counts(), (1, 0));
}

/// `check` lists every folder under the path from the server, folders
/// never listed on this device included, and counts what it decoded.
#[tokio::test]
async fn check_finds_a_node_in_a_folder_never_listed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let docs_link = link_of(&backend, None, "docs").await;
    let deep = backend
        .create_folder(&docs_link, "deep", UNIX_EPOCH)
        .await
        .expect("mkdir");
    let (hidden, _) = backend
        .upload_new(
            &deep,
            "hidden.txt",
            UploadSource::Bytes(Bytes::from_static(b"h")),
            meta(),
        )
        .await
        .expect("upload");
    backend
        .set_unverified(&hidden, SignaturePart::Name, true, None)
        .expect("mark");
    let mut config = lazy_config();
    config.signatures = SignatureMode::Refuse;
    let (engine, _inval) = open_with(&backend, dir.path(), config).await;
    engine.gate.set_interval(Duration::ZERO);
    engine.ensure_listed(ROOT_INO).await.expect("root only");
    let mut notices = engine.subscribe_signatures();
    assert!(engine.signatures_list().await.expect("list").is_empty());

    let progress = CheckProgress::default();
    let counts = engine
        .signatures_check(Some("/docs"), &progress)
        .await
        .expect("check");
    assert_eq!(counts.folders, 2, "docs and deep");
    assert_eq!(counts.nodes, 3, "a.txt, deep, hidden.txt");
    assert_eq!(counts.unverified, 1);
    assert_eq!(counts.failed, 0);
    assert_eq!(progress.counts(), counts);
    let list = engine.signatures_list().await.expect("list");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].path.as_deref(), Some("/docs/deep/hidden.txt"));
    assert_eq!(notices.try_recv().expect("a notice"), 1);

    // Again: found before, nothing new to announce; the whole tree.
    let counts = engine
        .signatures_check(None, &CheckProgress::default())
        .await
        .expect("check");
    assert_eq!((counts.folders, counts.nodes, counts.unverified), (3, 5, 1));
    assert!(notices.try_recv().is_err(), "nothing newly found");
}

/// The log lines of this thread while the guard lives (a `#[tokio::test]`
/// runs its tasks on it).
fn capture_logs() -> (
    Arc<parking_lot::Mutex<Vec<u8>>>,
    tracing::subscriber::DefaultGuard,
) {
    #[derive(Clone)]
    struct Buffer(Arc<parking_lot::Mutex<Vec<u8>>>);
    impl std::io::Write for Buffer {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.0.lock().extend_from_slice(data);
            Ok(data.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let buffer = Arc::new(parking_lot::Mutex::new(Vec::new()));
    let writer = Buffer(Arc::clone(&buffer));
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    // With one dispatcher registered, tracing-core 0.1 builds a callsite's
    // interest from the default of the thread that hits it first (its
    // `has_just_one`): a log line another test's thread reaches first is
    // then never enabled here. A second registered dispatcher, for the
    // process, makes it ask every one.
    static SECOND: std::sync::OnceLock<tracing::Dispatch> = std::sync::OnceLock::new();
    SECOND.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));
    (buffer, tracing::subscriber::set_default(subscriber))
}

/// The key material the tree knows of `ino`.
fn known_key_material(engine: &Engine, ino: Ino) -> Option<pdmount_backend::KeyMaterial> {
    engine
        .tree
        .read()
        .get(ino)
        .and_then(|node| node.remote.as_ref())
        .and_then(|remote| remote.key_material.clone())
}

/// The key material the backend has of `link` now.
async fn current_key_material(
    backend: &FakeBackend,
    link: &LinkId,
) -> pdmount_backend::KeyMaterial {
    backend
        .get_nodes(std::slice::from_ref(link))
        .await
        .expect("get")[0]
        .clone()
        .expect("node")
        .key_material
        .expect("key material")
}

/// D146 amended (review finding 1 and 3): a server swaps the key material
/// of an accepted folder and tells no client. The next create in it
/// expects the key material the tree knows; the backend refuses it before
/// anything is written and the folder, read again, is refused again: the
/// create is not sent, the file answers EACCES at its `fsync`, the entry is
/// parked, and the folder is logged at WARN and counted in the
/// notification as refused again. A new accept alone uploads it (M7.0.7c),
/// expecting the new key material.
#[tokio::test]
async fn a_quiet_key_swap_of_an_accepted_folder_refuses_the_next_create_in_it() {
    let (logs, _guard) = capture_logs();
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let docs_link = link_of(&backend, None, "docs").await;
    backend
        .set_unverified(&docs_link, SignaturePart::Key, true, Some("x@example.test"))
        .expect("mark");
    let (engine, docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
    engine.start_background();
    let id = engine.signatures_list().await.expect("list")[0].id.clone();
    engine.signature_accept(&id).await.expect("accept");
    assert_eq!(
        known_key_material(&engine, docs),
        Some(current_key_material(&backend, &docs_link).await)
    );
    let mut notices = engine.subscribe_signatures();

    backend.rekey_quietly(&docs_link).expect("rekey");
    let ino = write_file(&engine, docs, "new.txt", b"new");
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!((counts.pending, counts.parked), (0, 1), "{counts:?}");
    let parked = engine.parked();
    assert_eq!(parked[0].0, "/docs/new.txt");
    assert!(parked[0].1.starts_with("refused:"), "{parked:?}");
    assert!(
        backend
            .list_children(&docs_link)
            .await
            .expect("list")
            .iter()
            .all(|node| node.name != "new.txt"),
        "nothing was created"
    );
    assert_eq!(
        known_key_material(&engine, docs),
        Some(current_key_material(&backend, &docs_link).await),
        "the tree took over the new key material"
    );
    let list = engine.signatures_list().await.expect("list");
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0].id, id);
    assert!(list[0].refused && !list[0].accepted);
    assert_eq!(engine.signature_counts(), (1, 1));
    assert_eq!(notices.try_recv().expect("a notice"), 1, "refused again");
    let logged = String::from_utf8_lossy(&logs.lock()).into_owned();
    let line = logged
        .lines()
        .find(|line| line.contains("accept no longer covers"))
        .unwrap_or_else(|| panic!("no WARN line: {logged}"));
    assert!(line.contains("WARN"), "{line}");
    assert!(line.contains(docs_link.as_str()), "{line}");
    assert!(
        line.contains("key material or its signer changed since the accept"),
        "{line}"
    );
    match engine.fsync(ino).await {
        Err(error) => assert_eq!(error.errno(), nix::libc::EACCES, "{error:?}"),
        Ok(()) => panic!("the refused create's fsync succeeded"),
    }
    denied(engine.create(docs, b"other.txt", 0o644, true, WRITE));

    // A retry alone is refused again, by the tree, without a request.
    engine
        .queue_retry(&crate::engine::queue::QueueTarget::All)
        .await
        .expect("retry");
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!(counts.parked, 1, "{counts:?}");
    assert!(notices.try_recv().is_err(), "counted once");

    let accepted = engine
        .signature_accept(&id)
        .await
        .expect("accept again")
        .expect("found");
    assert_eq!(
        accepted.retried, 1,
        "the parked create, without `queue retry`"
    );
    settle(&engine).await;
    remote_child(&backend, &docs_link, "new.txt").await;
}

/// M7.0.7c: an accept retries the parked entries whose write the accepted
/// node refused, as `queue retry` would for them, and no other: a create
/// refused by another folder and an entry parked with `queue park` stay
/// parked. The accept also lifts the EACCES the refusal left for the
/// file's next `fsync` (user, 2026-12-15); `queue retry` alone keeps it.
#[tokio::test]
async fn an_accept_retries_the_writes_its_node_refused_and_no_other() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let root = backend.root().await.expect("root").link_id;
    let more_link = backend
        .create_folder(&root, "more", UNIX_EPOCH)
        .await
        .expect("mkdir");
    let docs_link = link_of(&backend, None, "docs").await;
    for link in [&docs_link, &more_link] {
        backend
            .set_unverified(link, SignaturePart::Key, true, Some("x@example.test"))
            .expect("mark");
    }
    let (engine, docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
    let more = found(hot(|| engine.lookup(ROOT_INO, b"more")).expect("lookup")).ino;
    engine.ensure_listed(more).await.expect("list more");
    engine.start_background();
    let ids: Vec<String> = engine
        .signatures_list()
        .await
        .expect("list")
        .into_iter()
        .map(|view| view.id)
        .collect();
    assert_eq!(ids.len(), 2, "{ids:?}");
    for id in &ids {
        engine.signature_accept(id).await.expect("accept");
    }
    let docs_id = crate::signatures::id_of(&docs_link);

    // Both folders' key material changes quietly: a create in each is
    // refused, by its own folder.
    backend.rekey_quietly(&docs_link).expect("rekey");
    backend.rekey_quietly(&more_link).expect("rekey");
    let in_docs = write_file(&engine, docs, "in-docs.txt", b"d");
    let in_more = write_file(&engine, more, "in-more.txt", b"m");
    let plain = write_file(&engine, ROOT_INO, "plain.txt", b"p");
    engine
        .queue_park(&crate::engine::queue::QueueTarget::Id(plain))
        .await
        .expect("park");
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!((counts.pending, counts.parked), (0, 3), "{counts:?}");

    let accepted = engine
        .signature_accept(&docs_id)
        .await
        .expect("accept docs again")
        .expect("found");
    assert_eq!(accepted.retried, 1, "only the create docs refused");
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!((counts.pending, counts.parked), (0, 2), "{counts:?}");
    remote_child(&backend, &docs_link, "in-docs.txt").await;
    let mut parked = engine.parked();
    parked.sort();
    assert_eq!(parked[0].0, "/more/in-more.txt");
    assert!(parked[0].1.starts_with("refused:"), "{parked:?}");
    assert_eq!(
        parked[1],
        ("/plain.txt".to_owned(), "parked by user".to_owned())
    );
    assert!(
        backend
            .list_children(&more_link)
            .await
            .expect("list")
            .iter()
            .all(|node| node.name != "in-more.txt"),
        "the other folder's create was not sent"
    );
    assert!(
        backend
            .list_children(&root)
            .await
            .expect("list")
            .iter()
            .all(|node| node.name != "plain.txt"),
        "the entry parked by the user stays parked"
    );
    engine
        .fsync(in_docs)
        .await
        .expect("the accept lifted the refusal's EACCES");

    // `more` verifies again: `queue retry` sends its create, but the
    // EACCES its refusal left stays for the next `fsync`.
    backend
        .set_unverified(&more_link, SignaturePart::Key, false, None)
        .expect("unmark");
    engine.sync_events().await.expect("events");
    assert_eq!(engine.signature_counts(), (1, 0), "only docs is found");
    engine
        .queue_retry(&crate::engine::queue::QueueTarget::Id(in_more))
        .await
        .expect("retry");
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!((counts.pending, counts.parked), (0, 1), "{counts:?}");
    remote_child(&backend, &more_link, "in-more.txt").await;
    match engine.fsync(in_more).await {
        Err(error) => assert_eq!(error.errno(), nix::libc::EACCES, "{error:?}"),
        Ok(()) => panic!("`queue retry` lifted the refusal's EACCES"),
    }
}

/// D146 amended: the key material of a folder that verifies changed
/// quietly. The create expecting the old key material is refused by the
/// backend, the folder read again still verifies, the tree takes over its
/// key material, and the create goes through on its second try; nothing
/// is found or counted. A folder made here learns its key material from
/// its event's echo, and the store keeps it across a remount.
#[tokio::test]
async fn a_quiet_key_swap_of_a_verified_folder_is_taken_over_and_the_write_tried_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = seeded().await;
    let docs_link = link_of(&backend, None, "docs").await;
    let (engine, docs) = tree_in(&backend, dir.path(), SignatureMode::Refuse).await;
    engine.start_background();
    let mut notices = engine.subscribe_signatures();
    backend.rekey_quietly(&docs_link).expect("rekey");
    write_file(&engine, docs, "new.txt", b"new");
    settle(&engine).await;
    remote_child(&backend, &docs_link, "new.txt").await;
    assert_eq!(
        known_key_material(&engine, docs),
        Some(current_key_material(&backend, &docs_link).await)
    );
    assert!(notices.try_recv().is_err());
    assert_eq!(engine.signature_counts(), (0, 0));

    let made = engine.mkdir(ROOT_INO, b"made", 0o755).expect("mkdir").ino;
    settle(&engine).await;
    assert_eq!(known_key_material(&engine, made), None, "not decoded yet");
    engine.sync_events().await.expect("events");
    let root = backend.root().await.expect("root").link_id;
    let made_link = remote_child(&backend, &root, "made").await.link_id;
    assert_eq!(
        known_key_material(&engine, made),
        Some(current_key_material(&backend, &made_link).await),
        "from the echo"
    );
    engine.shutdown().await.expect("shutdown");
    drop(engine);
    let engine = remount(&backend, dir.path()).await;
    assert_eq!(
        known_key_material(&engine, docs),
        Some(current_key_material(&backend, &docs_link).await),
        "kept in the store"
    );
}
