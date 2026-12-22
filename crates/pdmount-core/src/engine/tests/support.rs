//! Helpers of the engine tests: fake drives, engines, waits and the imports
//! every topic file shares.

pub(super) use super::super::*;
pub(super) use crate::access::RuleSource;
pub(super) use crate::config::AccessMode;
pub(super) use crate::conflicts::{ConflictKind, Resolution};
pub(super) use crate::fake_fs::{fake_tree, read_all};
pub(super) use crate::metrics::hot;
pub(super) use crate::units::HumanDuration;
pub(super) use bytes::Bytes;
pub(super) use pdmount_backend::fake::{FakeBackend, FakeChange, FakeClient, FakePoint};
pub(super) use pdmount_backend::{BackendError, FileMeta, LinkId, RevisionId, UploadSource};
pub(super) use std::time::{Instant, UNIX_EPOCH};

/// The metadata of the seeded files.
pub(super) fn meta() -> FileMeta {
    FileMeta {
        mtime: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        mode: Some(0o600),
        media_type: "application/octet-stream".into(),
        sha1: None,
    }
}

/// A fake drive with `docs/a.txt` and `top.bin`, in blocks of 4 bytes.
pub(super) async fn seeded() -> FakeBackend {
    seed(FakeBackend::new()).await
}

/// Adds `docs/a.txt` and `top.bin` to `backend`, in blocks of 4 bytes.
pub(super) async fn seed(backend: FakeBackend) -> FakeBackend {
    backend.set_block_size(4);
    let root = backend.root().await.expect("root").link_id;
    let docs = backend
        .create_folder(&root, "docs", UNIX_EPOCH)
        .await
        .expect("mkdir");
    backend
        .upload_new(
            &docs,
            "a.txt",
            UploadSource::Bytes(Bytes::from_static(b"hello world")),
            meta(),
        )
        .await
        .expect("upload");
    backend
        .upload_new(
            &root,
            "top.bin",
            UploadSource::Bytes(Bytes::from_static(b"0123456789")),
            meta(),
        )
        .await
        .expect("upload");
    backend
}

/// 2026-10-22 10:00:00 UTC.
pub(in crate::engine) const CLOCK_SECS: u64 = 1_792_663_200;

/// A device whose id is made from its name, so two names are two devices.
pub(in crate::engine) fn test_device(name: &str) -> DeviceIdentity {
    let mut id = [0u8; 16];
    for (slot, byte) in id.iter_mut().zip(name.bytes()) {
        *slot = byte;
    }
    DeviceIdentity {
        id: crate::device::Uuid::from_bytes(id),
        name: name.to_owned(),
    }
}

/// A clock that always reads [`CLOCK_SECS`].
pub(in crate::engine) fn fixed_clock() -> Clock {
    Arc::new(|| UNIX_EPOCH + Duration::from_secs(CLOCK_SECS))
}

/// The test configuration: an upload debounce of 20 ms.
pub(super) fn config() -> Config {
    let mut config = Config::default();
    config.upload.debounce = HumanDuration(Duration::from_millis(20));
    config
}

/// An engine of `dev-a` with `config`.
pub(super) async fn open_with(
    backend: &FakeBackend,
    dir: &std::path::Path,
    config: Config,
) -> (Arc<Engine>, mpsc::UnboundedReceiver<Invalidation>) {
    open_device(backend, dir, config, "dev-a").await
}

/// An engine of the device called `name`, with the fixed clock.
pub(super) async fn open_device(
    backend: &FakeBackend,
    dir: &std::path::Path,
    config: Config,
    name: &str,
) -> (Arc<Engine>, mpsc::UnboundedReceiver<Invalidation>) {
    let mut options = EngineOptions::in_dir(dir, config, test_device(name), fixed_clock());
    options.cache.disk_bytes = 1 << 20;
    Engine::open(Arc::new(backend.clone()), options)
        .await
        .expect("engine")
}

/// An engine of `dev-a` with the test configuration.
pub(super) async fn open(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, mpsc::UnboundedReceiver<Invalidation>) {
    open_with(backend, dir, config()).await
}

/// An engine with its executor running.
pub(super) async fn running(backend: &FakeBackend, dir: &std::path::Path) -> Arc<Engine> {
    let (engine, _inval) = open(backend, dir).await;
    engine.start_background();
    engine
}

/// Drains the queue and asserts that nothing is pending or parked.
pub(super) async fn settle(engine: &Engine) {
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!(counts.pending, 0, "the queue did not drain: {counts:?}");
    assert_eq!(counts.parked, 0, "parked: {:?}", engine.parked());
}

/// The attributes of a lookup that found an entry.
pub(super) fn found(lookup: Lookup) -> Attr {
    match lookup {
        Lookup::Found(attr) => attr,
        other => panic!("expected an entry, got {other:?}"),
    }
}

/// Open for writing.
pub(super) const WRITE: OpenMode = OpenMode {
    read: false,
    write: true,
    truncate: false,
};

/// Open for reading.
pub(super) const READ: OpenMode = OpenMode {
    read: true,
    write: false,
    truncate: false,
};

/// Writes a whole new file and closes it.
pub(super) fn write_file(engine: &Engine, parent: Ino, name: &str, data: &[u8]) -> Ino {
    let (attr, handle) = engine
        .create(parent, name.as_bytes(), 0o644, true, WRITE)
        .expect("create");
    engine.write_local(handle, 0, data).expect("write");
    engine.release_file(handle);
    attr.ino
}

/// Reads a whole file through a handle.
pub(super) async fn read_file(engine: &Arc<Engine>, ino: Ino) -> Vec<u8> {
    let (handle, _) = engine.open_file(ino, READ).expect("open");
    let size = engine.getattr(ino).expect("attr").size;
    let data = engine.read(handle, 0, size as u32 + 1).await.expect("read");
    engine.release_file(handle);
    data.into_vec()
}

/// Backend calls per method since the last reset (the latency counts).
pub(super) fn backend_calls(engine: &Engine) -> Vec<(&'static str, u64)> {
    engine
        .metrics()
        .snapshot_latency()
        .into_iter()
        .filter(|(name, _)| name.starts_with("backend_"))
        .map(|(name, summary)| (name, summary.count))
        .collect()
}

/// Unix milliseconds now.
pub(super) fn unix_ms_now() -> i64 {
    crate::journal::unix_ms(std::time::SystemTime::now())
}

/// Whether `result` is the refusal of a read-only place.
pub(super) fn is_read_only<T: std::fmt::Debug>(result: Result<T>) -> bool {
    matches!(result, Err(CoreError::ReadOnly))
}

/// An engine of a tree on another user's volume (D124): the profile's
/// rules in `local`, the root's `/.pdignore` not taken.
pub(super) async fn share_engine(
    backend: &FakeBackend,
    dir: &std::path::Path,
    config: Config,
    local: &[u8],
) -> Arc<Engine> {
    let rules = dir.join("profile.pdignore");
    std::fs::write(&rules, local).expect("profile rules");
    let mut options = EngineOptions::in_dir(dir, config, test_device("dev-a"), fixed_clock());
    options.cache.disk_bytes = 1 << 20;
    options.local_ignore = Some(rules);
    options.remote_ignore = false;
    let (engine, _inval) = Engine::open(Arc::new(backend.clone()), options)
        .await
        .expect("engine");
    engine
}

/// An uploaded file moved into a local-only folder of a share tree and
/// edited there: the edit stays local (docs/design/07-write-path.md §7.7), so it is neither in the
/// journal nor `local_only`.
pub(super) async fn edited_in_a_local_only_folder(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> Arc<Engine> {
    let engine = share_engine(backend, dir, config(), b"build/\n").await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let build = engine.mkdir(ROOT_INO, b"build", 0o755).expect("mkdir").ino;
    engine
        .rename(docs, b"a.txt", build, b"a.txt", RenameMode::NoReplace)
        .expect("into the local-only folder");
    let a = found(engine.lookup(build, b"a.txt").expect("lookup")).ino;
    settle(&engine).await;
    let state = |ino| engine.xattr(ino, "user.pdmount.state").expect("state");
    assert_eq!(state(a).as_deref(), Some("clean"), "moved, not edited");
    let truncate = OpenMode {
        truncate: true,
        ..WRITE
    };
    let (handle, _) = engine.open_file(a, truncate).expect("open");
    engine
        .write_local(handle, 0, b"edited locally")
        .expect("write");
    engine.release_file(handle);
    settle(&engine).await;
    {
        let tree = engine.tree.read();
        let node = tree.get(a).expect("a.txt");
        assert!(!node.local_only && node.remote.is_some());
        assert!(node.content_pending());
    }
    // Not uploaded, not queued: shown as `pending` for as long (docs/design/07-write-path.md §7.7).
    assert_eq!(state(a).as_deref(), Some("pending"));
    engine
}

/// The remote child called `name` of `parent`.
pub(super) async fn remote_child(
    backend: &FakeBackend,
    parent: &LinkId,
    name: &str,
) -> pdmount_backend::RemoteNode {
    backend
        .list_children(parent)
        .await
        .expect("list")
        .into_iter()
        .find(|node| node.name == name)
        .unwrap_or_else(|| panic!("no remote {name}"))
}

/// Listings the engine made so far.
pub(super) fn listings(engine: &Engine) -> u64 {
    engine.metrics().listings.load(Ordering::Relaxed)
}

/// An engine over `seeded()` with the root and `docs` listed.
pub(super) async fn listed(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, mpsc::UnboundedReceiver<Invalidation>, Ino) {
    let (engine, inval) = open(backend, dir).await;
    engine.ensure_listed(ROOT_INO).await.expect("list root");
    let docs = found(hot(|| engine.lookup(ROOT_INO, b"docs")).expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    (engine, inval, docs)
}

/// Waits for a refresh to finish.
pub(super) async fn refreshed(engine: &Engine) {
    eventually_within("the refresh", Duration::from_secs(20), || {
        !engine.events_refreshing()
    })
    .await;
}

/// The event cursor in the store, after a flush.
pub(super) async fn stored_cursor(engine: &Engine) -> Option<EventId> {
    engine.store.flush().await.expect("flush");
    crate::events::load_cursor(&engine.store).expect("cursor")
}

/// A conflict note with every field set.
pub(super) fn note(kind: ConflictKind, ino: Ino, name: &str) -> ConflictNote {
    ConflictNote {
        link: Some(LinkId::new("l1")),
        conflict_name: Some(format!("{name} (copy)")),
        local_rev: Some(RevisionId("r1".to_owned())),
        remote_rev: Some(RevisionId("r2".to_owned())),
        detail: Some("why".to_owned()),
        ..ConflictNote::new(kind, ino, name.to_owned())
    }
}

/// A config whose uploads wait for `drain`: nothing is sent unasked.
pub(super) fn lazy_config() -> Config {
    let mut config = Config::default();
    config.upload.debounce = HumanDuration(Duration::from_secs(60));
    config
}

/// `listed()` with the root and `docs` listed, uploads held back.
pub(super) async fn listed_lazy(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, Ino, LinkId) {
    let (engine, _inval) = open_with(backend, dir, lazy_config()).await;
    engine.ensure_listed(ROOT_INO).await.expect("list root");
    let docs = found(hot(|| engine.lookup(ROOT_INO, b"docs")).expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list docs");
    let root = backend.root().await.expect("root").link_id;
    let docs_link = remote_child(backend, &root, "docs").await.link_id;
    (engine, docs, docs_link)
}

/// Another device's new revision of `link`.
pub(super) async fn remote_revision(backend: &FakeBackend, link: &LinkId, data: &'static [u8]) {
    let node = backend
        .get_nodes(std::slice::from_ref(link))
        .await
        .expect("get")
        .remove(0)
        .expect("node");
    backend
        .upload_revision(
            link,
            node.active_revision.as_ref().expect("rev"),
            UploadSource::Bytes(Bytes::from_static(data)),
            meta(),
        )
        .await
        .expect("revision");
}

/// Overwrites a whole file through the engine and closes it.
pub(super) fn overwrite(engine: &Engine, ino: Ino, data: &[u8]) {
    let (handle, _) = engine
        .open_file(
            ino,
            OpenMode {
                read: false,
                write: true,
                truncate: true,
            },
        )
        .expect("open");
    engine.write_local(handle, 0, data).expect("write");
    engine.release_file(handle);
}

/// The kinds of the conflicts the engine knows.
pub(super) fn kinds(engine: &Engine) -> Vec<ConflictKind> {
    engine.conflicts().iter().map(|c| c.kind).collect()
}

/// The remote state of `ino`.
pub(super) fn remote_of(engine: &Engine, ino: Ino) -> Option<RemoteState> {
    engine.tree.read().get(ino).and_then(|n| n.remote.clone())
}

/// Waits up to 10 s for `check`.
pub(super) async fn eventually(what: &str, check: impl FnMut() -> bool) {
    eventually_within(what, Duration::from_secs(10), check).await;
}

/// Waits until `check` holds, failing after `timeout`.
pub(super) async fn eventually_within(
    what: &str,
    timeout: Duration,
    mut check: impl FnMut() -> bool,
) {
    let deadline = Instant::now() + timeout;
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// A fake client with the uid `uid`.
pub(super) fn client(uid: &str) -> FakeClient {
    FakeClient {
        uid: Some(uid.to_owned()),
        ..FakeClient::default()
    }
}

/// An official app: it claims no SHA-1 and no mode.
pub(super) fn official_app() -> FakeClient {
    FakeClient {
        uid: Some("app".to_owned()),
        claims_sha1: false,
        claims_mode: false,
        ..FakeClient::default()
    }
}

/// The conflict copy name of `a.txt` made by `dev-a` at the fixed clock.
pub(super) const CONFLICT_COPY: &str = "a (conflict dev-a 2026-10-22 10-00-00 UTC).txt";

/// Another device's new file `name` in `parent`.
pub(super) async fn remote_file(
    backend: &FakeBackend,
    parent: &LinkId,
    name: &str,
    data: &'static [u8],
) {
    backend
        .with_client(client("pdmount-b"))
        .upload_new(
            parent,
            name,
            UploadSource::Bytes(Bytes::from_static(data)),
            meta(),
        )
        .await
        .expect("remote file");
}

/// Another device's new folder `name` in `parent`.
pub(super) async fn remote_folder(backend: &FakeBackend, parent: &LinkId, name: &str) -> LinkId {
    backend
        .with_client(client("pdmount-b"))
        .create_folder(parent, name, UNIX_EPOCH)
        .await
        .expect("remote folder")
}

/// The conflict copy name of `name` made by `dev-a` at the fixed clock.
pub(super) fn conflict_name(name: &str, ext: &str) -> String {
    format!("{name} (conflict dev-a 2026-10-22 10-00-00 UTC){ext}")
}

/// Runs the journal alone: no event loop, so the executor's own checks
/// are what meets the remote changes.
pub(super) fn start_journal(engine: &Arc<Engine>) {
    let engine = Arc::clone(engine);
    tokio::spawn(async move { engine.run_journal().await });
}

/// The SHA-1 of `data`.
pub(super) fn sha1_of(data: &[u8]) -> [u8; 20] {
    use sha1::Digest;
    sha1::Sha1::digest(data).into()
}

/// Whether the remote node `link` is in the trash.
pub(super) async fn is_trashed(backend: &FakeBackend, link: &LinkId) -> bool {
    backend
        .get_nodes(std::slice::from_ref(link))
        .await
        .expect("get")
        .remove(0)
        .is_some_and(|node| node.trashed)
}

/// Levels of the deep tree below `docs` (pjdfstest's PATH_MAX trees have
/// about 30).
pub(super) const DEEP: usize = 10;

/// `docs/d0/d1/.../d9`, a file `f` in each folder. Returns the links, top
/// first.
pub(super) async fn deep_remote_tree(backend: &FakeBackend, docs_link: &LinkId) -> Vec<LinkId> {
    let mut links: Vec<LinkId> = Vec::new();
    for level in 0..DEEP {
        let parent = links.last().unwrap_or(docs_link).clone();
        let link = backend
            .create_folder(&parent, &format!("d{level}"), UNIX_EPOCH)
            .await
            .expect("mkdir");
        backend
            .upload_new(
                &link,
                "f",
                UploadSource::Bytes(Bytes::from_static(b"f")),
                meta(),
            )
            .await
            .expect("f");
        links.push(link);
    }
    links
}

/// Lists the deep tree; returns its folders' inodes, `docs` first.
pub(super) async fn list_deep(engine: &Arc<Engine>, docs: Ino) -> Vec<Ino> {
    let mut inos = vec![docs];
    for level in 0..DEEP {
        let parent = *inos.last().expect("docs");
        let name = format!("d{level}");
        let ino = found(hot(|| engine.lookup(parent, name.as_bytes())).expect("lookup")).ino;
        engine.ensure_listed(ino).await.expect("list");
        inos.push(ino);
    }
    inos
}

/// `rm -rf` of the levels `levels` (deepest first): the file, then the
/// folder.
pub(super) fn remove_levels(engine: &Engine, inos: &[Ino], levels: impl Iterator<Item = usize>) {
    for level in levels {
        engine.unlink(inos[level + 1], b"f").expect("unlink");
        engine
            .rmdir(inos[level], format!("d{level}").as_bytes())
            .expect("rmdir");
    }
}

/// [`settle`] that shows what is left.
pub(super) async fn settle_deep(engine: &Engine) {
    let counts = engine.drain(Duration::from_secs(10)).await;
    assert_eq!(
        (counts.pending, counts.parked),
        (0, 0),
        "{:#?}",
        engine.describe_pending()
    );
}

/// A create/create conflict, uploaded: `/docs/new.txt` holds B's content, the
/// local copy A's under its conflict name. Returns the engine, the local
/// copy's inode and the server file's inode.
pub(super) async fn settled_create_create(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, Ino, Ino, Ino) {
    let (engine, docs, docs_link) = listed_lazy(backend, dir).await;
    let own = write_file(&engine, docs, "new.txt", b"written on A");
    remote_file(backend, &docs_link, "new.txt", b"written on B").await;
    engine.start_background();
    settle(&engine).await;
    assert_eq!(kinds(&engine), [ConflictKind::CreateCreate]);
    let server = found(hot(|| engine.lookup(docs, b"new.txt")).expect("lookup")).ino;
    (engine, docs, own, server)
}

/// A fault rule that makes every call fail as offline.
pub(super) fn offline_rule() -> pdmount_backend::fake::FaultRule {
    pdmount_backend::fake::FaultRule {
        kind: pdmount_backend::fake::FaultKind::Offline,
        until_ms: None,
        client: None,
    }
}

/// A fake whose faults can be switched from the test, and a config that
/// probes every 50 ms.
pub(super) async fn faulty(dir: &std::path::Path) -> (FakeBackend, Config) {
    let backend = seed(FakeBackend::open(&dir.join("fake")).expect("fake")).await;
    let mut config = config();
    config.sync.probe_interval = HumanDuration(Duration::from_millis(50));
    (backend, config)
}

/// An engine with only the pin task running (no event polling), unpaced.
pub(super) async fn pinning(backend: &FakeBackend, dir: &std::path::Path) -> Arc<Engine> {
    let (engine, _inval) = open(backend, dir).await;
    engine.gate.set_interval(Duration::ZERO);
    engine.runtime().spawn(Arc::clone(&engine).run_pins());
    engine
}

/// Waits until the pin on `path` is complete and fetched.
pub(super) async fn pin_complete(engine: &Arc<Engine>, path: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let pins = engine.pin_list().await.expect("list");
        let pin = pins
            .iter()
            .find(|pin| pin.path.as_deref() == Some(path))
            .unwrap_or_else(|| panic!("no pin on {path}: {pins:?}"));
        if pin.state == pins::PinState::Complete && pin.fetched_bytes == pin.total_bytes {
            return;
        }
        assert!(Instant::now() < deadline, "not complete: {pin:?}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The bytes of pinned blocks in the cache.
pub(super) fn pinned_bytes(engine: &Engine) -> u64 {
    engine.cache_stats().pinned_bytes
}

/// An engine whose executor does not run, so entries stay as they are.
pub(super) async fn queue_held(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, mpsc::UnboundedReceiver<Invalidation>, Ino) {
    let (engine, inval) = open(backend, dir).await;
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list");
    (engine, inval, docs)
}

/// A running engine that uploads only when forced.
pub(super) async fn queue_forced_only(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, Ino) {
    let mut config = config();
    config.upload.debounce = HumanDuration(Duration::from_secs(3600));
    let (engine, _inval) = open_with(backend, dir, config).await;
    engine.start_background();
    engine.ensure_listed(ROOT_INO).await.expect("list");
    let docs = found(engine.lookup(ROOT_INO, b"docs").expect("lookup")).ino;
    engine.ensure_listed(docs).await.expect("list");
    (engine, docs)
}

/// A queue target by path.
pub(super) fn queue_path(path: &str) -> queue::QueueTarget {
    queue::QueueTarget::Path(path.to_owned())
}

/// Every queue entry.
pub(super) async fn queue_all(engine: &Arc<Engine>) -> Vec<queue::QueueEntry> {
    engine
        .queue_entries(&queue::QueueTarget::All)
        .await
        .expect("entries")
}

/// The names in the remote root.
pub(super) async fn remote_names(backend: &FakeBackend) -> Vec<String> {
    let root = backend.root().await.expect("root").link_id;
    backend
        .list_children(&root)
        .await
        .expect("list")
        .into_iter()
        .map(|node| node.name)
        .collect()
}

/// A file of two staging blocks, staged with the first replaced, so the
/// second still comes from the base.
pub(super) async fn partly_staged(
    backend: &FakeBackend,
    dir: &std::path::Path,
) -> (Arc<Engine>, Ino) {
    let root = backend.root().await.expect("root").link_id;
    backend.set_block_size(crate::staging::GRID as usize);
    backend
        .upload_new(
            &root,
            "big.bin",
            UploadSource::Bytes(Bytes::from(vec![b'r'; crate::staging::GRID as usize + 11])),
            meta(),
        )
        .await
        .expect("upload");
    let (engine, _inval, _docs) = queue_held(backend, dir).await;
    let ino = found(engine.lookup(ROOT_INO, b"big.bin").expect("lookup")).ino;
    let write = OpenMode {
        read: true,
        write: true,
        truncate: false,
    };
    let (handle, _) = engine.open_file(ino, write).expect("open");
    // A whole block: nothing is fetched, so nothing is read ahead either.
    engine
        .write_local(handle, 0, &vec![b'X'; crate::staging::GRID as usize])
        .expect("write");
    engine.release_file(handle);
    (engine, ino)
}

/// A drive with `/docs` and blocks of the real size, so a marker is one
/// block.
pub(super) async fn marker_drive() -> FakeBackend {
    let backend = FakeBackend::new();
    let root = backend.root().await.expect("root").link_id;
    backend
        .create_folder(&root, "docs", UNIX_EPOCH)
        .await
        .expect("mkdir");
    backend
}

/// The test configuration with the pending marker on and a debounce of an hour.
pub(super) fn marker_config() -> Config {
    let mut config = config();
    config.upload.debounce = HumanDuration(Duration::from_secs(3600));
    config.sync.pending_marker = true;
    config
}

/// The content of `/.pdmount/<device>.pending` on the drive.
pub(super) async fn marker_on_drive(backend: &FakeBackend, device: &str) -> Option<Vec<u8>> {
    let name = marker::marker_name(&test_device(device).id);
    fake_tree(backend)
        .await
        .remove(&format!("/{}/{name}", marker::MARKER_DIR))
        .map(|file| file.content)
}

/// A marker another device left, uploaded as that device would.
pub(super) async fn upload_marker(backend: &FakeBackend, device: &str, body: &[u8]) {
    let root = backend.root().await.expect("root").link_id;
    let existing = backend
        .list_children(&root)
        .await
        .expect("list")
        .into_iter()
        .find(|node| node.name == marker::MARKER_DIR);
    let folder = match existing {
        Some(node) => node.link_id,
        None => backend
            .create_folder(&root, marker::MARKER_DIR, UNIX_EPOCH)
            .await
            .expect("mkdir"),
    };
    backend
        .upload_new(
            &folder,
            &marker::marker_name(&test_device(device).id),
            UploadSource::Bytes(Bytes::copy_from_slice(body)),
            meta(),
        )
        .await
        .expect("upload");
}

/// Waits until the async `check` holds, failing after 10 s.
pub(super) async fn wait_for<F: std::future::Future<Output = bool>>(
    what: &str,
    mut check: impl FnMut() -> F,
) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check().await {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

// ---- long files located in background turns (D155) ----

/// Bytes per block and blocks of a long file: three pages of the block
/// listing.
pub(super) const LONG_BLOCK: usize = 243;
pub(super) const LONG_BLOCKS: usize = 50;

/// A download rate of 24.3 s a block: page 1, listed first, is about 463 s
/// old when block 20 starts, less than the 480 s a target counts as
/// located; page 2, listed a turn later, is past 480 s at block 21. Page 3
/// is as old at block 41, and a page listed again before its first block
/// is less than 480 s old at its last. The margins (17 s, 6 s) take the
/// turns of other background work.
pub(super) const SLOW_RATE: u64 = 10;

/// The size of a long file: its last block is partial.
pub(super) const LONG_SIZE: usize = LONG_BLOCK * (LONG_BLOCKS - 1) + 100;

/// The content of a long file, [`LONG_SIZE`] bytes.
pub(super) fn long_content() -> Bytes {
    Bytes::from((0..LONG_SIZE).map(|i| (i % 251) as u8).collect::<Vec<u8>>())
}

/// Downloads from `backend` at `rate` bytes a second; `None`: at once.
pub(super) fn download_rate(backend: &FakeBackend, rate: Option<u64>) {
    backend.set_profile(pdmount_backend::fake::NetProfile {
        down_bytes_per_sec: rate,
        ..Default::default()
    });
}

/// A background turn of the session's gate for the test, at once.
pub(super) async fn hold_turn(engine: &Engine) -> crate::gate::Turn<'_> {
    let turn = engine.gate.background_patient(Duration::ZERO);
    tokio::time::timeout(Duration::from_secs(5), turn)
        .await
        .expect("a turn")
}

/// Waits, at most `within` on the paused clock, until `count` blocks are
/// in the cache.
pub(super) async fn blocks_cached(engine: &Engine, count: u64, within: Duration) {
    let waited = tokio::time::timeout(within, async {
        while engine.cache_stats().blocks < count {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });
    waited
        .await
        .unwrap_or_else(|_| panic!("{} of {count} blocks", engine.cache_stats().blocks));
}
