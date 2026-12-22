use super::*;
use std::time::Duration;

#[tokio::test]
async fn the_timeline_pages_newest_first_with_related_photos() {
    let fake = FakeBackend::new();
    assert_eq!(fake.photos_volume().await.expect("volume"), None);
    let photo = |n: usize| UploadSource::Bytes(Bytes::from(format!("photo {n}")));
    let count = TIMELINE_PAGE * 2 + 10;
    for n in 0..count {
        fake.add_photo(
            &format!("P{n}.jpg"),
            photo(n),
            n as i64 * 60,
            Vec::new(),
            None,
        )
        .await
        .expect("add");
    }
    let still = fake
        .add_photo("L.HEIC", photo(9999), 1_000_000, vec![3], None)
        .await
        .expect("still");
    let video = fake
        .add_photo(
            "L.MOV",
            photo(9998),
            1_000_001,
            vec![2],
            Some(still.clone()),
        )
        .await
        .expect("video");
    let volume = fake.photos_volume().await.expect("volume").expect("some");
    assert_eq!(volume.volume, PHOTOS_VOLUME);
    let mut pages = Vec::new();
    let mut after = None;
    loop {
        let page = fake
            .timeline_page(&volume.volume, after.as_ref())
            .await
            .expect("page");
        let last = page.last().map(|item| item.link.clone());
        let full = page.len() == TIMELINE_PAGE;
        pages.push(page);
        if !full {
            break;
        }
        after = last;
    }
    assert_eq!(
        pages.iter().map(Vec::len).collect::<Vec<_>>(),
        [TIMELINE_PAGE, TIMELINE_PAGE, 11],
        "the video is no item of its own"
    );
    let first = &pages[0][0];
    assert_eq!(first.link, still);
    assert_eq!(first.tags, [3]);
    assert_eq!(first.related.len(), 1);
    assert_eq!(first.related[0].link, video);
    let times: Vec<i64> = pages
        .iter()
        .flatten()
        .map(|item| item.capture_time)
        .collect();
    assert!(
        times.windows(2).all(|pair| pair[0] >= pair[1]),
        "newest first"
    );
    // Photos live on their own volume: the tree handle sees their
    // events and nodes, My Files' does not.
    let tree = fake.photos_tree().expect("tree");
    let nodes = tree
        .get_nodes(std::slice::from_ref(&video))
        .await
        .expect("nodes");
    assert_eq!(
        nodes[0].as_ref().map(|node| node.name.as_str()),
        Some("L.MOV")
    );
    let page = tree.poll_events(&EventId::new("0")).await.expect("events");
    assert!(page.more && !page.events.is_empty());
    assert!(
        page.events
            .iter()
            .all(|event| event.kind == EventKind::Create)
    );
    let mine = fake.poll_events(&EventId::new("0")).await.expect("events");
    assert!(mine.events.is_empty());
}

/// A thumbnail's URL works for 30 minutes; then, and for one the server did
/// not list, the answers are the adapter's: not permanent, and permanent
/// (D153).
#[tokio::test(start_paused = true)]
async fn a_thumbnails_url_expires() {
    let fake = FakeBackend::new();
    let photo = fake
        .add_photo("IMG.jpg", bytes(b"x"), 1_678_881_600, Vec::new(), None)
        .await
        .expect("photo");
    let tree = fake.photos_tree().expect("tree");
    let nodes = tree.get_nodes(std::slice::from_ref(&photo)).await;
    let node = nodes.expect("nodes").remove(0).expect("node");
    let revision = node.active_revision.expect("revision");
    let reference = fake
        .thumbnail_ref(PHOTOS_VOLUME, &photo, &revision)
        .await
        .expect("reference")
        .expect("a thumbnail");
    let located = fake
        .locate_thumbnails(PHOTOS_VOLUME, &[reference])
        .await
        .expect("located");
    let fetch = async |located: &[LocatedThumbnail]| {
        fake.fetch_thumbnails(PHOTOS_VOLUME, located)
            .await
            .expect("answers")
            .remove(0)
    };
    tokio::time::sleep(Duration::from_secs(29 * 60)).await;
    fetch(&located).await.expect("still good");
    tokio::time::sleep(Duration::from_secs(60)).await;
    let expired = fetch(&located).await.expect_err("expired");
    assert!(!expired.is_permanent(), "{expired:?}");
    let unlisted = LocatedThumbnail {
        url: None,
        ..located[0].clone()
    };
    let missing = fetch(&[unlisted]).await.expect_err("missing");
    assert_eq!(missing, BackendError::NotFound);
}

fn meta() -> FileMeta {
    FileMeta {
        mtime: SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        mode: Some(0o644),
        media_type: "application/octet-stream".into(),
        sha1: None,
    }
}

fn bytes(data: &'static [u8]) -> UploadSource {
    UploadSource::Bytes(Bytes::from_static(data))
}

async fn root(fake: &FakeBackend) -> LinkId {
    fake.root().await.expect("root").link_id
}

#[tokio::test]
async fn files_and_folders_are_listed_with_metadata() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    let docs = fake
        .create_folder(&root, "docs", SystemTime::UNIX_EPOCH)
        .await
        .expect("mkdir");
    let (file, rev) = fake
        .upload_new(&docs, "a.txt", bytes(b"hello"), meta())
        .await
        .expect("upload");

    let children = fake.list_children(&docs).await.expect("list");
    assert_eq!(children.len(), 1);
    let node = &children[0];
    assert_eq!(node.name, "a.txt");
    assert_eq!(node.kind, NodeKind::File);
    assert_eq!(node.active_revision.as_ref(), Some(&rev));
    assert_eq!(node.size, Some(5));
    assert_eq!(node.mtime, Some(meta().mtime));
    assert_eq!(node.mode, Some(0o644));
    assert_eq!(node.sha1, Some(sha1::Sha1::digest(b"hello").into()));
    assert_eq!(node.parent_link_id.as_ref(), Some(&docs));

    let root_children = fake.list_children(&root).await.expect("list root");
    assert_eq!(root_children[0].kind, NodeKind::Folder);
    let fetched = fake
        .get_nodes(&[file, LinkId::new("missing")])
        .await
        .expect("get");
    assert!(fetched[0].is_some() && fetched[1].is_none());
}

#[tokio::test]
async fn names_are_unique_per_folder() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    let (first, _) = fake
        .upload_new(&root, "x", bytes(b"1"), meta())
        .await
        .expect("upload");
    let error = fake
        .upload_new(&root, "x", bytes(b"2"), meta())
        .await
        .unwrap_err();
    assert_eq!(
        error,
        BackendError::AlreadyExists {
            existing: Some(first)
        }
    );
    assert!(matches!(
        fake.create_folder(&root, "x", SystemTime::UNIX_EPOCH).await,
        Err(BackendError::AlreadyExists { .. })
    ));
}

#[tokio::test]
async fn new_revisions_require_the_active_base() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    let (file, first) = fake
        .upload_new(&root, "f", bytes(b"v1"), meta())
        .await
        .expect("upload");
    let second = fake
        .upload_revision(&file, &first, bytes(b"v2"), meta())
        .await
        .expect("revision");
    let stale = fake
        .upload_revision(&file, &first, bytes(b"v3"), meta())
        .await
        .unwrap_err();
    assert_eq!(
        stale,
        BackendError::RevisionConflict {
            current: Some(second)
        }
    );
    assert_eq!(fake.content(&file).as_deref(), Some(&b"v2"[..]));
    assert_eq!(fake.revision_count(&file), 2);
}

#[tokio::test]
async fn rename_checks_name_hash_target_and_cycles() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    let a = fake
        .create_folder(&root, "a", SystemTime::UNIX_EPOCH)
        .await
        .expect("a");
    let b = fake
        .create_folder(&a, "b", SystemTime::UNIX_EPOCH)
        .await
        .expect("b");
    let (file, _) = fake
        .upload_new(&root, "f", bytes(b"x"), meta())
        .await
        .expect("f");

    let hash = fake
        .get_nodes(std::slice::from_ref(&file))
        .await
        .expect("get")[0]
        .as_ref()
        .and_then(|n| n.name_hash.clone())
        .expect("hash");
    fake.rename(&file, Some(&b), "g", Some(&hash))
        .await
        .expect("move and rename");
    assert_eq!(fake.list_children(&b).await.expect("list")[0].name, "g");
    assert_eq!(
        fake.rename(&file, None, "h", Some(&hash)).await,
        Err(BackendError::NameConflict)
    );
    assert!(fake.rename(&a, Some(&b), "a", None).await.is_err());
    assert_eq!(
        fake.rename(&root, None, "x", None).await,
        Err(BackendError::PermissionDenied)
    );
}

#[tokio::test]
async fn trash_reports_per_node_results_and_hides_nodes() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    let (file, _) = fake
        .upload_new(&root, "f", bytes(b"x"), meta())
        .await
        .expect("f");
    let results = fake
        .trash(&[file.clone(), LinkId::new("missing")])
        .await
        .expect("trash");
    assert_eq!(results, vec![Ok(()), Err(BackendError::NotFound)]);
    assert!(fake.list_children(&root).await.expect("list").is_empty());
    let trashed = fake.get_nodes(&[file]).await.expect("get");
    assert!(trashed[0].as_ref().is_some_and(|n| n.trashed));
    // The name is free again once the old node is trashed.
    fake.upload_new(&root, "f", bytes(b"y"), meta())
        .await
        .expect("reuse name");
}

#[tokio::test]
async fn events_are_paged_and_refresh_can_be_requested() {
    let fake = FakeBackend::new();
    fake.set_event_page_size(2);
    let root = root(&fake).await;
    let cursor = fake.latest_event_id().await.expect("cursor");
    let (file, rev) = fake
        .upload_new(&root, "f", bytes(b"1"), meta())
        .await
        .expect("f");
    fake.upload_revision(&file, &rev, bytes(b"2"), meta())
        .await
        .expect("rev");
    fake.rename(&file, None, "g", None).await.expect("rename");

    let first = fake.poll_events(&cursor).await.expect("poll");
    assert!(first.more && !first.refresh);
    let kinds: Vec<_> = first.events.iter().map(|e| e.kind).collect();
    assert_eq!(kinds, [EventKind::Create, EventKind::UpdateContent]);
    let second = fake.poll_events(&first.next).await.expect("poll");
    assert!(!second.more);
    assert_eq!(second.events[0].kind, EventKind::UpdateMetadata);
    assert_eq!(second.events[0].parent_link_id.as_ref(), Some(&root));
    assert!(
        fake.poll_events(&second.next)
            .await
            .expect("poll")
            .events
            .is_empty()
    );

    fake.request_refresh();
    assert!(fake.poll_events(&second.next).await.expect("poll").refresh);
    assert!(!fake.poll_events(&second.next).await.expect("poll").refresh);
    assert!(fake.poll_events(&EventId::new("999")).await.is_err());
}

#[tokio::test]
async fn blocks_split_content_at_the_block_size() {
    let fake = FakeBackend::new();
    fake.set_block_size(4);
    let root = root(&fake).await;
    let (file, rev) = fake
        .upload_new(&root, "f", bytes(b"0123456789"), meta())
        .await
        .expect("f");
    let blocks = fake.blocks(&file, &rev).await.expect("blocks");
    let sizes: Vec<_> = blocks.iter().map(|b| (b.index, b.plain_size)).collect();
    assert_eq!(sizes, [(1, Some(4)), (2, Some(4)), (3, Some(2))]);
    assert_eq!(
        fake.fetch_block(&file, &rev, 3).await.expect("block"),
        &b"89"[..]
    );
    assert_eq!(
        fake.fetch_block(&file, &rev, 4).await,
        Err(BackendError::NotFound)
    );
    assert_eq!(
        fake.fetch_block(&file, &rev, 0).await,
        Err(BackendError::NotFound)
    );
    let mut buf = [0u8; 4];
    assert_eq!(fake.fetch_block_into(&file, &rev, 2, &mut buf).await, Ok(4));
    assert_eq!(&buf, b"4567");
    assert_eq!(fake.fetch_block_into(&file, &rev, 3, &mut buf).await, Ok(2));
    assert!(matches!(
        fake.fetch_block_into(&file, &rev, 1, &mut buf[..3]).await,
        Err(BackendError::Integrity(_))
    ));
}

#[tokio::test]
async fn quota_counts_every_revision() {
    let fake = FakeBackend::new();
    fake.set_quota(5);
    let root = root(&fake).await;
    let (file, rev) = fake
        .upload_new(&root, "f", bytes(b"123"), meta())
        .await
        .expect("f");
    assert_eq!(
        fake.upload_revision(&file, &rev, bytes(b"456"), meta())
            .await,
        Err(BackendError::QuotaExceeded)
    );
    assert_eq!(
        fake.storage_info().await.expect("info"),
        StorageInfo { used: 3, max: 5 }
    );
}

#[tokio::test]
async fn injected_failures_fire_once_for_their_operation() {
    let fake = FakeBackend::new();
    fake.inject_failure(FakeOp::ListChildren, BackendError::Transient("503".into()));
    let root = root(&fake).await;
    assert_eq!(
        fake.list_children(&root).await,
        Err(BackendError::Transient("503".into()))
    );
    assert!(fake.list_children(&root).await.is_ok());
}

#[tokio::test]
async fn a_lost_rename_reply_fails_a_rename_that_took_effect() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    let (file, _) = fake
        .upload_new(&root, "a", bytes(b"x"), meta())
        .await
        .expect("upload");
    fake.lose_rename_reply(BackendError::Transient("timeout".into()));
    assert_eq!(
        fake.rename(&file, None, "b", None).await,
        Err(BackendError::Transient("timeout".into()))
    );
    let node = fake
        .get_nodes(std::slice::from_ref(&file))
        .await
        .expect("get")[0]
        .clone()
        .expect("node");
    assert_eq!(node.name, "b");
    fake.rename(&file, None, "c", None)
        .await
        .expect("once only");
}

#[tokio::test]
async fn clones_share_one_drive_like_two_devices() {
    let device_a = FakeBackend::new();
    let device_b = device_a.clone();
    let root = root(&device_a).await;
    let cursor = device_b.latest_event_id().await.expect("cursor");
    let (file, _) = device_a
        .upload_new(&root, "shared", bytes(b"x"), meta())
        .await
        .expect("upload");
    let page = device_b.poll_events(&cursor).await.expect("poll");
    assert_eq!(page.events[0].link_id, file);
    assert_eq!(
        device_a.changes(),
        vec![FakeChange::CreatedFile {
            link: file,
            name: "shared".into()
        }]
    );
}

#[tokio::test]
async fn a_persisted_fake_survives_reopening() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (file, rev) = {
        let fake = FakeBackend::open(dir.path()).expect("open");
        fake.set_block_size(4);
        let root = root(&fake).await;
        let docs = fake
            .create_folder(&root, "docs", SystemTime::UNIX_EPOCH)
            .await
            .expect("mkdir");
        fake.upload_new(&docs, "a", bytes(b"0123456789"), meta())
            .await
            .expect("upload")
    };
    let fake = FakeBackend::open(dir.path()).expect("reopen");
    assert_eq!(fake.content(&file).as_deref(), Some(&b"0123456789"[..]));
    assert_eq!(
        fake.fetch_block(&file, &rev, 3).await.expect("block"),
        &b"89"[..]
    );
    // From the blob file.
    let mut buf = [0u8; 4];
    assert_eq!(fake.fetch_block_into(&file, &rev, 2, &mut buf).await, Ok(4));
    assert_eq!(&buf, b"4567");
    let listed = fake
        .list_children(&LinkId::new("link-1"))
        .await
        .expect("list");
    assert_eq!(
        listed[0].sha1,
        Some(sha1::Sha1::digest(b"0123456789").into())
    );
    assert_eq!(fake.changes().len(), 2);
    // The next ids continue after the stored ones.
    let (other, _) = fake
        .upload_new(&root(&fake).await, "b", bytes(b"x"), meta())
        .await
        .expect("upload");
    assert_ne!(other, file);
}

#[tokio::test]
async fn two_handles_on_one_directory_see_each_others_changes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let first = FakeBackend::open(dir.path()).expect("open");
    let second = FakeBackend::open(dir.path()).expect("open");
    let root = root(&first).await;
    let (file, rev) = first
        .upload_new(&root, "f", bytes(b"v1"), meta())
        .await
        .expect("upload");
    second
        .upload_revision(&file, &rev, bytes(b"v2"), meta())
        .await
        .expect("revision from the other handle");
    assert_eq!(first.content(&file).as_deref(), Some(&b"v2"[..]));
    assert!(matches!(
        first
            .upload_revision(&file, &rev, bytes(b"v3"), meta())
            .await,
        Err(BackendError::RevisionConflict { .. })
    ));
}

#[tokio::test]
async fn failed_uploads_leave_no_temporary_blobs() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::open(dir.path()).expect("open");
    let root = root(&fake).await;
    fake.upload_new(&root, "f", bytes(b"1"), meta())
        .await
        .expect("upload");
    assert!(
        fake.upload_new(&root, "f", bytes(b"2"), meta())
            .await
            .is_err()
    );
    let blobs: Vec<_> = std::fs::read_dir(dir.path().join("blobs"))
        .expect("blobs")
        .map(|e| e.expect("entry").file_name())
        .collect();
    assert_eq!(blobs.len(), 1, "{blobs:?}");
}

#[tokio::test]
async fn import_copies_a_local_tree_with_modes_and_mtimes() {
    use std::os::unix::fs::PermissionsExt;
    let source = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(source.path().join("sub")).expect("mkdir");
    std::fs::write(source.path().join("sub/x"), b"xyz").expect("write");
    std::fs::set_permissions(
        source.path().join("sub/x"),
        std::fs::Permissions::from_mode(0o751),
    )
    .expect("chmod");
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    fake.import_dir(source.path(), &root).await.expect("import");
    let sub = &fake.list_children(&root).await.expect("list")[0];
    assert_eq!((sub.name.as_str(), sub.kind), ("sub", NodeKind::Folder));
    let x = &fake.list_children(&sub.link_id).await.expect("list")[0];
    assert_eq!((x.size, x.mode), (Some(3), Some(0o751)));
    let mtime = std::fs::metadata(source.path().join("sub/x"))
        .and_then(|m| m.modified())
        .expect("mtime");
    assert_eq!(x.mtime, Some(mtime));
}

fn blob_count(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir.join("blobs")).expect("blobs").count()
}

#[tokio::test]
async fn the_journal_and_compactions_reload_the_same_drive() {
    let dir = tempfile::tempdir().expect("tempdir");
    let file = {
        let fake = FakeBackend::open(dir.path()).expect("open");
        let root = root(&fake).await;
        let (file, mut rev) = fake
            .upload_new(&root, "f", bytes(b"v0"), meta())
            .await
            .expect("upload");
        for i in 1..5 {
            let data = Bytes::from(format!("v{i}"));
            rev = fake
                .upload_revision(&file, &rev, UploadSource::Bytes(data), meta())
                .await
                .expect("revision");
        }
        // Only one line per change is written; nothing rewrites a whole file.
        let journal = std::fs::read_to_string(dir.path().join("journal.jsonl")).expect("journal");
        assert_eq!(journal.lines().count(), 5);
        file
    };
    let fake = FakeBackend::open(dir.path()).expect("reopen from the journal");
    assert_eq!(fake.content(&file).as_deref(), Some(&b"v4"[..]));
    fake.state.lock().compact().expect("compact");
    assert_eq!(
        std::fs::metadata(dir.path().join("journal.jsonl"))
            .expect("journal")
            .len(),
        0
    );
    let other = FakeBackend::open(dir.path()).expect("reopen from the snapshot");
    assert_eq!(other.content(&file).as_deref(), Some(&b"v4"[..]));
    assert_eq!(other.changes().len(), 5);
    // A process that loaded before the compaction catches up too.
    let root_link = root(&other).await;
    other
        .upload_new(&root_link, "g", bytes(b"g"), meta())
        .await
        .expect("upload");
    assert_eq!(fake.list_children(&root_link).await.expect("list").len(), 2);
}

#[tokio::test]
async fn files_keep_only_their_last_revisions() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::open(dir.path()).expect("open");
    fake.set_revision_limit(3);
    let root = root(&fake).await;
    let (file, mut rev) = fake
        .upload_new(&root, "f", bytes(b"0"), meta())
        .await
        .expect("upload");
    for i in 1..10 {
        let data = Bytes::from(i.to_string());
        rev = fake
            .upload_revision(&file, &rev, UploadSource::Bytes(data), meta())
            .await
            .expect("revision");
    }
    assert_eq!(fake.revision_count(&file), 3);
    assert_eq!(blob_count(dir.path()), 3, "old blobs are deleted");
    assert_eq!(fake.content(&file).as_deref(), Some(&b"9"[..]));
    assert_eq!(
        fake.storage_info().await.expect("info").used,
        3,
        "quota counts kept revisions"
    );
}

#[tokio::test]
async fn change_numbers_survive_trimming() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    let mut rev = fake
        .upload_new(&root, "f", bytes(b"x"), meta())
        .await
        .expect("upload")
        .1;
    let file = fake.list_children(&root).await.expect("list")[0]
        .link_id
        .clone();
    let total = KEEP_CHANGES * 3 / 2 + 10;
    for _ in 1..total {
        rev = fake
            .upload_revision(&file, &rev, bytes(b"x"), meta())
            .await
            .expect("revision");
    }
    let kept = fake.changes_since(0);
    assert!(kept.len() <= KEEP_CHANGES * 3 / 2);
    assert_eq!(kept.last().map(|(seq, _)| *seq), Some(total as u64));
    assert_eq!(fake.changes_since(total as u64 - 2).len(), 2);
    // Events are trimmed the same way; an old cursor asks for a refresh.
    assert!(
        fake.poll_events(&EventId::new("0"))
            .await
            .expect("poll")
            .refresh
    );
}

#[tokio::test]
async fn a_torn_journal_line_is_skipped() {
    let dir = tempfile::tempdir().expect("tempdir");
    let file = {
        let fake = FakeBackend::open(dir.path()).expect("open");
        let root = root(&fake).await;
        fake.upload_new(&root, "f", bytes(b"kept"), meta())
            .await
            .expect("upload")
            .0
    };
    let mut journal = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.path().join("journal.jsonl"))
        .expect("journal");
    journal
        .write_all(b"{\"generation\": 99, \"rec")
        .expect("tear");
    drop(journal);
    let fake = FakeBackend::open(dir.path()).expect("reopen");
    assert_eq!(fake.content(&file).as_deref(), Some(&b"kept"[..]));
    let root = root(&fake).await;
    fake.upload_new(&root, "g", bytes(b"after"), meta())
        .await
        .expect("upload after the torn line");
    let again = FakeBackend::open(dir.path()).expect("reopen");
    assert_eq!(again.list_children(&root).await.expect("list").len(), 2);
}

fn client(uid: &str) -> FakeClient {
    FakeClient {
        uid: Some(uid.into()),
        ..FakeClient::default()
    }
}

async fn revision_ids(fake: &FakeBackend, file: &LinkId) -> Vec<RevisionId> {
    let revisions = fake.revisions(file).await.expect("revisions");
    revisions.into_iter().map(|r| r.id).collect()
}

#[tokio::test]
async fn a_paused_revision_lets_another_client_commit_first() {
    let fake = FakeBackend::new();
    let a = fake.with_client(client("a"));
    let b = fake.with_client(client("b"));
    fake.set_commit_checks(false);
    let root = root(&fake).await;
    let (file, r1) = a
        .upload_new(&root, "f", bytes(b"v1"), meta())
        .await
        .expect("upload");
    let pause = a.pause_at(FakePoint::RevisionBeforeCommit);
    let upload = tokio::spawn({
        let (a, file, r1) = (a.clone(), file.clone(), r1.clone());
        async move {
            a.upload_revision(&file, &r1, bytes(b"from a"), meta())
                .await
        }
    });
    pause.reached().await;
    let rb = b
        .upload_revision(&file, &r1, bytes(b"from b"), meta())
        .await
        .expect("b commits first");
    pause.release();
    let ra = upload.await.expect("task").expect("a commits last");
    assert_eq!(revision_ids(&fake, &file).await, [r1, rb, ra.clone()]);
    let revisions = fake.revisions(&file).await.expect("revisions");
    assert_eq!(
        revisions.iter().map(|r| r.active).collect::<Vec<_>>(),
        [false, false, true]
    );
    assert_eq!(revisions[1].client_uid.as_deref(), Some("b"));
    assert_eq!(revisions[2].id, ra);
    assert_eq!(fake.content(&file).as_deref(), Some(&b"from a"[..]));
}

#[tokio::test]
async fn commit_checks_reject_a_stale_base_by_default() {
    let fake = FakeBackend::new();
    let a = fake.with_client(client("a"));
    let b = fake.with_client(client("b"));
    let root = root(&fake).await;
    let (file, r1) = a
        .upload_new(&root, "f", bytes(b"v1"), meta())
        .await
        .expect("upload");
    let pause = a.pause_at(FakePoint::RevisionBeforeCommit);
    let upload = tokio::spawn({
        let (a, file, r1) = (a.clone(), file.clone(), r1.clone());
        async move {
            a.upload_revision(&file, &r1, bytes(b"from a"), meta())
                .await
        }
    });
    pause.reached().await;
    let rb = b
        .upload_revision(&file, &r1, bytes(b"from b"), meta())
        .await
        .expect("b commits first");
    pause.release();
    assert_eq!(
        upload.await.expect("task").unwrap_err(),
        BackendError::RevisionConflict { current: Some(rb) }
    );
    assert_eq!(fake.revision_count(&file), 2);
}

#[tokio::test]
async fn pauses_apply_only_to_their_client() {
    let fake = FakeBackend::new();
    let a = fake.with_client(client("a"));
    let b = fake.with_client(client("b"));
    let root = root(&fake).await;
    let pause = a.pause_at(FakePoint::CreateFolderBeforeCommit);
    let other = tokio::time::timeout(
        Duration::from_secs(5),
        b.create_folder(&root, "b", SystemTime::UNIX_EPOCH),
    )
    .await
    .expect("b is not paused")
    .expect("mkdir");
    assert_eq!(fake.list_children(&root).await.expect("list").len(), 1);
    let paused = tokio::spawn({
        let (a, root) = (a.clone(), root.clone());
        async move { a.create_folder(&root, "a", SystemTime::UNIX_EPOCH).await }
    });
    pause.reached().await;
    assert!(!paused.is_finished());
    assert_eq!(
        fake.list_children(&root).await.expect("list").len(),
        1,
        "nothing is applied while paused"
    );
    pause.release();
    let created = paused.await.expect("task").expect("mkdir");
    assert_ne!(created, other);
    assert_eq!(fake.list_children(&root).await.expect("list").len(), 2);
}

#[tokio::test]
async fn rename_hash_check_can_be_disabled() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    let (file, _) = fake
        .upload_new(&root, "f", bytes(b"x"), meta())
        .await
        .expect("upload");
    let stale = NameHash::new("fake:other");
    assert_eq!(
        fake.rename(&file, None, "g", Some(&stale)).await,
        Err(BackendError::NameConflict)
    );
    fake.set_name_hash_enforced(false);
    fake.rename(&file, None, "g", Some(&stale))
        .await
        .expect("not enforced");
    let renamed = fake.get_nodes(&[file]).await.expect("get").remove(0);
    assert_eq!(renamed.expect("node").name, "g");
}

#[tokio::test]
async fn moving_a_folder_into_itself_is_invalid_move() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    let top = fake
        .create_folder(&root, "top", SystemTime::UNIX_EPOCH)
        .await
        .expect("mkdir");
    let inner = fake
        .create_folder(&top, "inner", SystemTime::UNIX_EPOCH)
        .await
        .expect("mkdir");
    assert_eq!(
        fake.rename(&top, Some(&inner), "top", None).await,
        Err(BackendError::InvalidMove)
    );
    assert_eq!(
        fake.rename(&top, Some(&top), "top", None).await,
        Err(BackendError::InvalidMove)
    );
    assert!(!BackendError::InvalidMove.is_retryable());
}

#[tokio::test]
async fn official_app_revisions_carry_no_mode_and_optionally_no_sha1() {
    let fake = FakeBackend::new();
    let app = fake.with_client(FakeClient {
        uid: Some("web".into()),
        claims_sha1: false,
        claims_mode: false,
        ..FakeClient::default()
    });
    let half = fake.with_client(FakeClient {
        claims_sha1: true,
        claims_mode: false,
        ..FakeClient::default()
    });
    let root = root(&fake).await;
    let (plain, _) = fake
        .upload_new(&root, "plain", bytes(b"x"), meta())
        .await
        .expect("upload");
    let (web, _) = app
        .upload_new(&root, "web", bytes(b"y"), meta())
        .await
        .expect("upload");
    let (partial, _) = half
        .upload_new(&root, "half", bytes(b"z"), meta())
        .await
        .expect("upload");
    let node = |link: LinkId| {
        let fake = fake.clone();
        async move {
            fake.get_nodes(&[link])
                .await
                .expect("get")
                .remove(0)
                .expect("node")
        }
    };
    let plain = node(plain).await;
    assert_eq!((plain.mode, plain.sha1.is_some()), (Some(0o644), true));
    let web_node = node(web.clone()).await;
    assert_eq!((web_node.mode, web_node.sha1), (None, None));
    let partial = node(partial).await;
    assert_eq!((partial.mode, partial.sha1.is_some()), (None, true));
    let revisions = fake.revisions(&web).await.expect("revisions");
    assert_eq!(revisions[0].sha1, None);
    assert_eq!(revisions[0].client_uid.as_deref(), Some("web"));
    assert!(
        fake.all_revision_sha1s()
            .contains(&<[u8; 20]>::from(sha1::Sha1::digest(b"y"))),
        "the server still has the content hash"
    );
}

/// Removes the fields M3.3 added from every revision in `value`.
fn strip_new_revision_fields(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            if map.contains_key("sha1") && map.contains_key("size") {
                for key in ["client_uid", "sha1_claimed", "seq"] {
                    map.remove(key);
                }
            }
            map.values_mut().for_each(strip_new_revision_fields);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(strip_new_revision_fields),
        _ => {}
    }
}

/// D132: a signature marked as failing is reported on the node (each
/// part), announced by an event, kept across a reopen, and a rename
/// signs the new name.
#[tokio::test]
async fn an_unverified_signature_is_reported_until_the_name_is_signed_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let file = {
        let fake = FakeBackend::open(dir.path()).expect("open");
        let root = root(&fake).await;
        let (file, _) = fake
            .upload_new(&root, "f", bytes(b"v1"), meta())
            .await
            .expect("upload");
        let cursor = fake.latest_event_id().await.expect("cursor");
        for part in SignaturePart::ALL {
            fake.set_unverified(&file, part, true, Some("x@example.test"))
                .expect("mark");
        }
        let page = fake.poll_events(&cursor).await.expect("events");
        assert!(
            page.events
                .iter()
                .any(|e| e.link_id == file && e.kind == EventKind::UpdateMetadata)
        );
        file
    };
    let fake = FakeBackend::open(dir.path()).expect("reopen");
    let root = root(&fake).await;
    let listed = fake.list_children(&root).await.expect("list");
    let found = listed[0].unverified.clone().expect("unverified");
    assert_eq!(found.parts(), SignaturePart::ALL);
    assert_eq!(found.signer, "x@example.test");
    fake.rename(&file, None, "g", None).await.expect("rename");
    let node = fake
        .get_nodes(std::slice::from_ref(&file))
        .await
        .expect("get")
        .remove(0);
    let found = node.expect("node").unverified.expect("still unverified");
    assert_eq!(found.parts(), [SignaturePart::Key, SignaturePart::Content]);
    for part in [SignaturePart::Key, SignaturePart::Content] {
        fake.set_unverified(&file, part, false, None)
            .expect("clear");
    }
    let node = fake.get_nodes(&[file]).await.expect("get").remove(0);
    assert_eq!(node.expect("node").unverified, None);
}

/// D144: the content's mark is the active revision's: its digest covers
/// the revision, a new revision (signed by its uploader) verifies, and a
/// folder has none.
#[tokio::test]
async fn an_unverified_content_is_the_active_revisions() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    let (file, r1) = fake
        .upload_new(&root, "f", bytes(b"v1"), meta())
        .await
        .expect("upload");
    fake.set_unverified(&file, SignaturePart::Content, true, Some("x@example.test"))
        .expect("mark");
    let get = |link: LinkId| {
        let fake = &fake;
        async move {
            fake.get_nodes(&[link])
                .await
                .expect("get")
                .remove(0)
                .expect("node")
        }
    };
    let found = get(file.clone()).await.unverified.expect("unverified");
    assert_eq!(found.parts(), [SignaturePart::Content]);
    let keys = fake.key_material_of(&file);
    let expected = Unverified::of(
        &file,
        "f",
        Some(&r1),
        &keys,
        &[(SignaturePart::Content, Some("x@example.test"))],
    )
    .expect("failure");
    assert_eq!(found, expected);

    let r2 = fake
        .upload_revision(&file, &r1, bytes(b"v2"), meta())
        .await
        .expect("upload");
    assert_eq!(
        get(file.clone()).await.unverified,
        None,
        "a new revision verifies"
    );
    fake.set_unverified(&file, SignaturePart::Content, true, Some("x@example.test"))
        .expect("mark again");
    let again = get(file.clone()).await.unverified.expect("unverified");
    assert_ne!(
        again.digest, found.digest,
        "another revision, another digest"
    );
    assert_eq!(
        again,
        Unverified::of(
            &file,
            "f",
            Some(&r2),
            &keys,
            &[(SignaturePart::Content, Some("x@example.test"))],
        )
        .expect("failure")
    );

    let folder = fake
        .create_folder(&root, "d", UNIX_EPOCH)
        .await
        .expect("mkdir");
    assert!(
        fake.set_unverified(&folder, SignaturePart::Content, true, None)
            .is_err()
    );
}

/// D146: a swap of a node's key material keeps its marks and changes
/// the `key` part's digest, persisted and announced; a rename, a move
/// or a new revision leaves the fake's key material as it is.
/// D146 amended: a quiet rekey sends no event; each write that expects
/// the old key material of a node it uses fails before anything is
/// written, naming the node with a fresh decode of it; with the current
/// key material, or none expected, it goes through; a node the
/// expectation leaves out is not checked.
#[tokio::test]
async fn writes_expecting_old_key_material_fail_before_anything_is_written() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    let folder = fake
        .create_folder(&root, "d", UNIX_EPOCH)
        .await
        .expect("mkdir");
    let (file, r1) = fake
        .upload_new(&folder, "f", bytes(b"v1"), meta())
        .await
        .expect("upload");
    let known = |link: &LinkId| {
        let fake = fake.clone();
        let link = link.clone();
        async move {
            fake.get_nodes(std::slice::from_ref(&link))
                .await
                .expect("get")[0]
                .clone()
                .expect("node")
                .key_material
                .expect("key material")
        }
    };
    let (old_folder, old_file) = (known(&folder).await, known(&file).await);
    let cursor = fake.latest_event_id().await.expect("cursor");
    fake.rekey_quietly(&folder).expect("rekey");
    fake.rekey_quietly(&file).expect("rekey");
    let page = fake.poll_events(&cursor).await.expect("events");
    assert!(page.events.is_empty(), "quiet: {:?}", page.events);
    let (new_folder, new_file) = (known(&folder).await, known(&file).await);
    assert_ne!(old_folder, new_folder);

    let old = KnownKeys::none()
        .with(&folder, Some(&old_folder))
        .with(&file, Some(&old_file));
    let changed = |result: BackendError, link: &LinkId, key_material: &KeyMaterial| match result {
        BackendError::KeyMaterialChanged { node, fresh } => {
            assert_eq!(&node, link);
            let fresh = fresh.expect("decoded again");
            assert_eq!(&fresh.link_id, link);
            assert_eq!(fresh.key_material.as_ref(), Some(key_material));
        }
        other => panic!("not refused: {other:?}"),
    };
    let state = || {
        let fake = fake.clone();
        let (root, folder) = (root.clone(), folder.clone());
        async move {
            let names = |nodes: Vec<RemoteNode>| {
                let mut names: Vec<(String, Option<RevisionId>)> = nodes
                    .into_iter()
                    .map(|node| (node.name, node.active_revision))
                    .collect();
                names.sort();
                names
            };
            (
                fake.latest_event_id().await.expect("cursor"),
                names(fake.list_children(&root).await.expect("root")),
                names(fake.list_children(&folder).await.expect("folder")),
            )
        }
    };
    let before = state().await;
    changed(
        fake.create_folder_with_keys(&folder, "sub", UNIX_EPOCH, &old)
            .await
            .expect_err("create"),
        &folder,
        &new_folder,
    );
    changed(
        fake.upload_new_with_keys(&folder, "g", bytes(b"g"), meta(), &old)
            .await
            .expect_err("upload"),
        &folder,
        &new_folder,
    );
    changed(
        fake.upload_revision_with_keys(&file, &r1, bytes(b"v2"), meta(), &old)
            .await
            .expect_err("revision"),
        &file,
        &new_file,
    );
    changed(
        fake.rename_with_keys(&file, None, "renamed", None, &old)
            .await
            .expect_err("rename"),
        &file,
        &new_file,
    );
    let only_folder = KnownKeys::none().with(&folder, Some(&old_folder));
    changed(
        fake.rename_with_keys(&file, None, "renamed", None, &only_folder)
            .await
            .expect_err("rename in the folder"),
        &folder,
        &new_folder,
    );
    changed(
        fake.rename_with_keys(&file, Some(&root), "moved", None, &old)
            .await
            .expect_err("move"),
        &file,
        &new_file,
    );
    assert_eq!(state().await, before, "nothing was written");

    // The node moved out of: not used, not checked.
    fake.rename_with_keys(&file, Some(&root), "moved", None, &only_folder)
        .await
        .expect("move out of the folder");
    let current = KnownKeys::none()
        .with(&folder, Some(&new_folder))
        .with(&file, Some(&new_file));
    fake.rename_with_keys(&file, Some(&folder), "f", None, &current)
        .await
        .expect("move back with the current key material");
    fake.create_folder_with_keys(&folder, "sub", UNIX_EPOCH, &current)
        .await
        .expect("create");
    fake.upload_revision_with_keys(&file, &r1, bytes(b"v2"), meta(), &current)
        .await
        .expect("revision");
    fake.upload_new(&folder, "g", bytes(b"g"), meta())
        .await
        .expect("nothing expected");
}

#[tokio::test]
async fn a_rekey_changes_the_key_digest_and_nothing_else() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (file, before) = {
        let fake = FakeBackend::open(dir.path()).expect("open");
        let root = root(&fake).await;
        let (file, r1) = fake
            .upload_new(&root, "f", bytes(b"v1"), meta())
            .await
            .expect("upload");
        fake.set_unverified(&file, SignaturePart::Key, true, Some("x@example.test"))
            .expect("mark");
        let keys = fake.key_material_of(&file);
        let folder = fake
            .create_folder(&root, "d", UNIX_EPOCH)
            .await
            .expect("mkdir");
        fake.rename(&file, Some(&folder), "g", None)
            .await
            .expect("move");
        fake.upload_revision(&file, &r1, bytes(b"v2"), meta())
            .await
            .expect("revision");
        assert_eq!(fake.key_material_of(&file), keys, "kept");
        let node = fake
            .get_nodes(std::slice::from_ref(&file))
            .await
            .expect("get");
        let before = node[0]
            .clone()
            .expect("node")
            .unverified
            .expect("unverified");
        assert_eq!(before.parts(), [SignaturePart::Key]);

        let cursor = fake.latest_event_id().await.expect("cursor");
        fake.rekey(&file).expect("rekey");
        let page = fake.poll_events(&cursor).await.expect("events");
        assert!(
            page.events
                .iter()
                .any(|e| e.link_id == file && e.kind == EventKind::UpdateMetadata)
        );
        assert_ne!(fake.key_material_of(&file), keys);
        assert!(fake.rekey(&LinkId::new("missing")).is_err());
        (file, before)
    };
    let fake = FakeBackend::open(dir.path()).expect("reopen");
    let node = fake
        .get_nodes(std::slice::from_ref(&file))
        .await
        .expect("get");
    let after = node[0]
        .clone()
        .expect("node")
        .unverified
        .expect("unverified");
    assert_eq!(after.parts(), [SignaturePart::Key], "the mark stays");
    assert_eq!(after.signer, before.signer);
    assert!(
        !after.covered_by(&before.digest),
        "an accept for the old key material asks again"
    );
}

#[tokio::test]
async fn persisted_revisions_without_new_fields_still_load() {
    let dir = tempfile::tempdir().expect("tempdir");
    let file = {
        let fake = FakeBackend::open(dir.path()).expect("open");
        let root = root(&fake).await;
        let (file, r1) = fake
            .upload_new(&root, "f", bytes(b"v1"), meta())
            .await
            .expect("upload");
        fake.upload_revision(&file, &r1, bytes(b"v2"), meta())
            .await
            .expect("revision");
        file
    };
    let path = dir.path().join("journal.jsonl");
    let journal = std::fs::read_to_string(&path).expect("journal");
    assert!(
        journal.contains("sha1_claimed"),
        "the new format is written"
    );
    let old: Vec<String> = journal
        .lines()
        .map(|line| {
            let mut value: serde_json::Value = serde_json::from_str(line).expect("line");
            strip_new_revision_fields(&mut value);
            value.to_string()
        })
        .collect();
    assert!(!old.join("\n").contains("sha1_claimed"));
    std::fs::write(&path, old.join("\n") + "\n").expect("rewrite");
    let fake = FakeBackend::open(dir.path()).expect("reopen");
    assert_eq!(fake.content(&file).as_deref(), Some(&b"v2"[..]));
    let revisions = fake.revisions(&file).await.expect("revisions");
    assert_eq!(revisions.len(), 2);
    assert!(
        revisions.iter().all(|r| r.sha1.is_some()),
        "claimed by default"
    );
    assert!(revisions.iter().all(|r| r.client_uid.is_none()));
    let node = fake.get_nodes(&[file]).await.expect("get").remove(0);
    assert_eq!(node.expect("node").mode, Some(0o644));
}

#[tokio::test]
async fn fault_rules_apply_per_client_and_expire() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::open(dir.path()).expect("open");
    let a = fake.with_client(client("a"));
    let b = fake.with_client(client("b"));
    let now = unix_ms();
    add_fault(
        dir.path(),
        FaultRule {
            kind: FaultKind::Offline,
            until_ms: None,
            client: Some("a".into()),
        },
    )
    .expect("rule");
    assert_eq!(
        a.root().await.unwrap_err(),
        BackendError::Offline("injected".into())
    );
    b.root().await.expect("b is not affected");
    fake.root()
        .await
        .expect("a client without a uid is not affected");
    add_fault(
        dir.path(),
        FaultRule {
            kind: FaultKind::Unauthorized,
            until_ms: Some(now + 300),
            client: Some("b".into()),
        },
    )
    .expect("rule");
    assert_eq!(b.root().await.unwrap_err(), BackendError::Unauthorized);
    tokio::time::sleep(Duration::from_millis(400)).await;
    b.root().await.expect("the rule expired");
    assert!(a.storage_info().await.is_err(), "every call is covered");
    clear_faults(dir.path(), Some("a")).expect("clear");
    a.root().await.expect("cleared");
}

#[tokio::test]
async fn a_changed_fault_file_is_picked_up() {
    let dir = tempfile::tempdir().expect("tempdir");
    let daemon = FakeBackend::open(dir.path()).expect("open");
    daemon.root().await.expect("no file, no faults");
    let rule = |kind| FaultRule {
        kind,
        until_ms: None,
        client: None,
    };
    add_fault(dir.path(), rule(FaultKind::Offline)).expect("rule");
    assert!(matches!(daemon.root().await, Err(BackendError::Offline(_))));
    clear_faults(dir.path(), None).expect("clear");
    daemon.root().await.expect("cleared");
    add_fault(dir.path(), rule(FaultKind::Unauthorized)).expect("rule");
    assert_eq!(daemon.root().await.unwrap_err(), BackendError::Unauthorized);
    clear_faults(dir.path(), None).expect("clear");
    // Broken nodes: only node fetches fail, with an error that is not
    // transient.
    add_fault(dir.path(), rule(FaultKind::BrokenNodes)).expect("rule");
    let root = daemon.root().await.expect("other calls go through").link_id;
    let error = daemon.get_nodes(&[root]).await.unwrap_err();
    assert!(matches!(error, BackendError::Other(_)) && error.is_permanent());
    std::fs::remove_file(dir.path().join("faults.json")).expect("remove");
    daemon.root().await.expect("a missing file is no faults");
    std::fs::write(dir.path().join("faults.json"), b"not json").expect("write");
    daemon.root().await.expect("a malformed file is ignored");
}

fn rtt(ms: u64) -> NetProfile {
    NetProfile {
        rtt: Duration::from_millis(ms),
        ..NetProfile::default()
    }
}

#[tokio::test]
async fn round_trips_cost_time_but_overlap() {
    let fake = FakeBackend::new();
    let root = root(&fake).await;
    fake.set_profile(rtt(50));
    let start = std::time::Instant::now();
    fake.list_children(&root).await.expect("list");
    assert!(start.elapsed() >= Duration::from_millis(50));
    let start = std::time::Instant::now();
    let (a, b) = tokio::join!(fake.list_children(&root), fake.list_children(&root));
    a.and(b).expect("lists");
    let both = start.elapsed();
    assert!(
        both >= Duration::from_millis(50) && both < Duration::from_millis(100),
        "{both:?}"
    );
    // An upload is three round trips; a long listing one per 150 children.
    let start = std::time::Instant::now();
    fake.upload_new(&root, "f", bytes(b"x"), meta())
        .await
        .expect("upload");
    assert!(start.elapsed() >= Duration::from_millis(150));
    fake.set_profile(NetProfile::default());
    for i in 0..300 {
        fake.create_folder(&root, &format!("d{i}"), SystemTime::UNIX_EPOCH)
            .await
            .expect("mkdir");
    }
    fake.set_profile(rtt(50));
    let start = std::time::Instant::now();
    assert_eq!(fake.list_children(&root).await.expect("list").len(), 301);
    assert!(start.elapsed() >= Duration::from_millis(150), "3 pages");
}

/// The layout costs nothing (the claimed sizes); a read lists its
/// block's page, a round trip, then downloads it beside the listing of
/// the other pages for the manifest; a later read in a listed page
/// costs its download only (D135).
#[tokio::test]
async fn a_read_lists_its_block_page_and_the_rest_beside_it() {
    let fake = FakeBackend::new();
    fake.set_block_size(1000);
    let root = root(&fake).await;
    let large = Bytes::from(vec![1u8; 25 * 1000]);
    let (file, rev) = fake
        .upload_new(&root, "large", UploadSource::Bytes(large), meta())
        .await
        .expect("upload");
    fake.set_profile(rtt(40));
    let timed = |index| {
        let (fake, file, rev) = (&fake, &file, &rev);
        async move {
            let start = std::time::Instant::now();
            let mut buf = vec![0; 1000];
            fake.fetch_block_into(file, rev, index, &mut buf)
                .await
                .expect("block");
            start.elapsed()
        }
    };
    let start = std::time::Instant::now();
    assert_eq!(fake.blocks(&file, &rev).await.expect("blocks").len(), 25);
    assert!(start.elapsed() < Duration::from_millis(40), "no listing");
    let first = timed(25).await;
    assert!(
        first >= Duration::from_millis(80) && first < Duration::from_millis(120),
        "its page, then the download beside page 1: {first:?}"
    );
    let later = timed(3).await;
    assert!(
        later >= Duration::from_millis(40) && later < Duration::from_millis(80),
        "the download alone: {later:?}"
    );
}

#[tokio::test]
async fn transfers_share_one_pipe_per_direction() {
    let fake = FakeBackend::new();
    fake.set_block_size(1_000_000);
    let root = root(&fake).await;
    let data = Bytes::from(vec![7u8; 2_000_000]);
    let (file, rev) = fake
        .upload_new(&root, "f", UploadSource::Bytes(data), meta())
        .await
        .expect("upload");
    fake.set_profile(NetProfile {
        down_bytes_per_sec: Some(10_000_000),
        ..NetProfile::default()
    });
    let start = std::time::Instant::now();
    let mut buf = vec![0u8; 1_000_000];
    let (first, second) = tokio::join!(
        fake.fetch_block(&file, &rev, 1),
        fake.fetch_block_into(&file, &rev, 2, &mut buf)
    );
    assert_eq!(first.expect("block 1").len(), 1_000_000);
    assert_eq!(second, Ok(1_000_000));
    let both = start.elapsed();
    assert!(
        both >= Duration::from_millis(195) && both < Duration::from_millis(300),
        "two 100 ms transfers one after the other: {both:?}"
    );
    // Uploads use the other direction: unlimited here.
    let start = std::time::Instant::now();
    fake.upload_revision(&file, &rev, bytes(b"y"), meta())
        .await
        .expect("revision");
    assert!(start.elapsed() < Duration::from_millis(50));
}

#[tokio::test]
async fn a_daemon_picks_up_a_changed_profile_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    write_profile(dir.path(), rtt(40)).expect("profile");
    let daemon = FakeBackend::open(dir.path()).expect("open");
    let timed = || async {
        let start = std::time::Instant::now();
        daemon.root().await.expect("root");
        start.elapsed()
    };
    assert!(timed().await >= Duration::from_millis(40), "read at open");
    clear_profile(dir.path()).expect("clear");
    assert!(timed().await < Duration::from_millis(40), "cleared");
    let profile = NetProfile {
        rtt: Duration::from_millis(60),
        up_bytes_per_sec: Some(20_000_000),
        down_bytes_per_sec: None,
    };
    write_profile(dir.path(), profile).expect("profile");
    assert_eq!(read_profile(dir.path()), profile);
    assert!(timed().await >= Duration::from_millis(60), "changed");
    std::fs::write(dir.path().join("profile.json"), b"not json").expect("write");
    assert!(
        timed().await < Duration::from_millis(40),
        "malformed: no cost"
    );
}

#[tokio::test]
async fn faults_fire_before_the_round_trip() {
    let fake = FakeBackend::new();
    fake.set_profile(rtt(200));
    fake.inject_failure(FakeOp::Root, BackendError::Transient("503".into()));
    let start = std::time::Instant::now();
    assert!(fake.root().await.is_err());
    assert!(start.elapsed() < Duration::from_millis(200));
}

/// The child index and the used total equal a full scan.
fn assert_index_consistent(fake: &FakeBackend) {
    let state = fake.state.lock();
    let mut scanned: HashMap<LinkId, BTreeMap<String, LinkId>> = HashMap::new();
    for node in state.nodes.values().filter(|n| !n.trashed) {
        if let Some(parent) = &node.parent {
            let previous = scanned
                .entry(parent.clone())
                .or_default()
                .insert(node.name.clone(), node.link.clone());
            assert!(previous.is_none(), "duplicate name {}", node.name);
        }
    }
    assert_eq!(state.children, scanned);
    let used: u64 = state
        .nodes
        .values()
        .flat_map(|n| &n.revisions)
        .map(|r| r.size)
        .sum();
    assert_eq!(state.used, used);
}

#[tokio::test]
async fn the_child_index_follows_random_changes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::open(dir.path()).expect("open");
    // A second process on the same drive applies the first one's journal.
    let other = FakeBackend::open(dir.path()).expect("open");
    fake.set_revision_limit(2);
    let root = root(&fake).await;
    let mut folders = vec![root.clone()];
    let mut files: Vec<(LinkId, RevisionId)> = Vec::new();
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    for step in 0..400 {
        let handle = if next(3) == 0 { &other } else { &fake };
        let parent = folders[next(folders.len())].clone();
        let name = format!("n{}", next(12));
        // Failures (a taken name, a trashed parent, a cycle) are fine.
        match next(6) {
            0 => {
                if let Ok(link) = handle
                    .create_folder(&parent, &name, SystemTime::UNIX_EPOCH)
                    .await
                {
                    folders.push(link);
                }
            }
            1 => {
                let data = Bytes::from(vec![0u8; next(100)]);
                if let Ok(file) = handle
                    .upload_new(&parent, &name, UploadSource::Bytes(data), meta())
                    .await
                {
                    files.push(file);
                }
            }
            2 if !files.is_empty() => {
                let i = next(files.len());
                let data = Bytes::from(vec![1u8; next(100)]);
                let (file, base) = files[i].clone();
                if let Ok(revision) = handle
                    .upload_revision(&file, &base, UploadSource::Bytes(data), meta())
                    .await
                {
                    files[i].1 = revision;
                }
            }
            3 => {
                let node = if next(2) == 0 && !files.is_empty() {
                    files[next(files.len())].0.clone()
                } else {
                    folders[next(folders.len())].clone()
                };
                let _ = handle.rename(&node, Some(&parent), &name, None).await;
            }
            4 if step % 3 == 0 => {
                let node = if next(2) == 0 && !files.is_empty() {
                    files[next(files.len())].0.clone()
                } else {
                    folders[next(folders.len())].clone()
                };
                let _ = handle.trash(&[node]).await;
            }
            _ => {
                let _ = handle.list_children(&parent).await;
            }
        }
        if step % 50 == 0 {
            fake.state.lock().compact().expect("compact");
        }
        // Both handles catch up at their next call.
        fake.storage_info().await.expect("info");
        other.storage_info().await.expect("info");
        assert_index_consistent(&fake);
        assert_index_consistent(&other);
    }
    assert!(
        folders.len() > 20 && files.len() > 20,
        "the steps did something"
    );
    assert_index_consistent(&FakeBackend::open(dir.path()).expect("reopen"));
}

/// Volumes and shares (M5.10): each tree's handle sees its own root and
/// its own volume's events; roles decide what a member may change.
#[tokio::test]
async fn trees_on_other_volumes_have_their_own_events_and_roles() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::open(dir.path()).expect("open");
    let main_root = root(&fake).await;
    let added = fake
        .add_root("Team", Some("owner@example.test"), Some(FakeRole::Editor))
        .expect("add root");
    assert_ne!(added.volume, MAIN_VOLUME);
    let share = added.share.clone().expect("shared");
    let tree = fake.tree(&added.volume, added.root.clone());
    assert_eq!(tree.account().await.expect("account").root, added.root);
    assert_eq!(tree.root().await.expect("root").name, "Team");
    // A device-like root on the drive's own volume.
    let device = fake.add_root("Laptop", None, None).expect("device root");
    assert_eq!(device.volume, MAIN_VOLUME);
    assert_eq!(device.share, None);

    let main_since = fake.latest_event_id().await.expect("cursor");
    let tree_since = tree.latest_event_id().await.expect("cursor");
    let folder = tree
        .create_folder(&added.root, "docs", SystemTime::UNIX_EPOCH)
        .await
        .expect("an editor creates a folder");
    let (file, _) = fake
        .upload_new(&main_root, "mine", bytes(b"x"), meta())
        .await
        .expect("upload");
    let main_page = fake.poll_events(&main_since).await.expect("poll");
    let tree_page = tree.poll_events(&tree_since).await.expect("poll");
    let links = |page: &EventPage| -> Vec<LinkId> {
        page.events.iter().map(|e| e.link_id.clone()).collect()
    };
    assert_eq!(links(&main_page), std::slice::from_ref(&file));
    assert_eq!(links(&tree_page), std::slice::from_ref(&folder));
    assert!(!main_page.more && !tree_page.more);
    // Both cursors reach the end of the log, past the other's events.
    assert_eq!(main_page.next, tree_page.next);

    // A move between volumes is refused.
    assert_eq!(
        fake.rename(&file, Some(&folder), "mine", None).await,
        Err(BackendError::InvalidMove)
    );
    // A viewer reads but cannot change.
    fake.set_member_role(&share, "fake@example.test", Some(FakeRole::Viewer))
        .expect("role");
    assert_eq!(
        tree.create_folder(&added.root, "more", SystemTime::UNIX_EPOCH)
            .await,
        Err(BackendError::PermissionDenied)
    );
    assert_eq!(
        tree.list_children(&added.root).await.expect("list").len(),
        1
    );
    // A volume's root cannot be trashed.
    assert_eq!(
        tree.trash(std::slice::from_ref(&added.root))
            .await
            .expect("trash")[0],
        Err(BackendError::PermissionDenied)
    );
    // The owner may do anything on their volume.
    let owner = tree.with_client(FakeClient {
        user: Some("owner@example.test".into()),
        ..(*tree.client).clone()
    });
    owner
        .create_folder(&added.root, "more", SystemTime::UNIX_EPOCH)
        .await
        .expect("the owner writes");

    // Volumes, shares and roles survive reopening.
    let reopened = FakeBackend::open(dir.path()).expect("reopen");
    let tree = reopened.tree(&added.volume, added.root.clone());
    assert_eq!(
        tree.create_folder(&added.root, "again", SystemTime::UNIX_EPOCH)
            .await,
        Err(BackendError::PermissionDenied)
    );
    // Without the membership the share is gone for the member.
    reopened
        .set_member_role(&share, "fake@example.test", None)
        .expect("remove");
    assert_eq!(
        tree.list_children(&added.root).await,
        Err(BackendError::NotFound)
    );
    assert_eq!(tree.get_nodes(&[folder]).await.expect("get"), [None]);
    assert_eq!(tree.account().await, Err(BackendError::NotFound));
}

#[tokio::test]
async fn a_refresh_is_asked_per_volume() {
    let fake = FakeBackend::new();
    let added = fake
        .add_root("Team", Some("owner@example.test"), Some(FakeRole::Admin))
        .expect("add root");
    let tree = fake.tree(&added.volume, added.root.clone());
    let since = fake.latest_event_id().await.expect("cursor");
    fake.request_volume_refresh(&added.volume);
    assert!(!fake.poll_events(&since).await.expect("poll").refresh);
    assert!(tree.poll_events(&since).await.expect("poll").refresh);
    assert!(!tree.poll_events(&since).await.expect("poll").refresh);
}

/// M5.12: the listing holds the shares of other users with the drive's
/// user as a member, oldest first, files and folders; a revoked share
/// leaves it; the core stream signals only when told to, and keeps its
/// position in a persisted fake.
#[tokio::test]
async fn shared_with_me_lists_the_members_shares_and_the_core_stream_signals() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::open(dir.path()).expect("open");
    fake.add_root("Laptop", None, None).expect("own root");
    let team = fake
        .add_root("Team", Some("alice@example.test"), Some(FakeRole::Viewer))
        .expect("share");
    fake.add_root("Private", Some("alice@example.test"), None)
        .expect("not shared");
    let file = fake
        .add_shared_file("plan.txt", b"plan", "bob@example.test", FakeRole::Editor)
        .await
        .expect("file share");
    let listing = fake.shared_with_me().await.expect("listing");
    let names: Vec<(&str, NodeKind, &str, ShareRole)> = listing
        .iter()
        .map(|e| (e.name.as_str(), e.kind, e.owner.as_str(), e.role))
        .collect();
    assert_eq!(
        names,
        [
            (
                "Team",
                NodeKind::Folder,
                "alice@example.test",
                ShareRole::Viewer
            ),
            (
                "plan.txt",
                NodeKind::File,
                "bob@example.test",
                ShareRole::Editor
            ),
        ]
    );
    assert_eq!(listing[0].share, team.share.clone().expect("id"));
    assert_eq!(listing[1].root, file.root);
    assert_eq!(listing[1].volume, file.volume);
    assert!(listing[0].created < listing[1].created);
    // The owner sees none of them as shared with them.
    let alice = fake.with_client(FakeClient {
        user: Some("alice@example.test".into()),
        ..FakeClient::default()
    });
    assert!(
        alice
            .shared_with_me()
            .await
            .expect("listing")
            .iter()
            .all(|e| e.owner != "alice@example.test")
    );

    let since = fake.latest_core_event_id().await.expect("core id");
    let page = fake.poll_core_events(&since).await.expect("core");
    assert!(!page.shares_changed && !page.more && page.next == since);
    // A revocation changes the listing, not the core stream ...
    fake.set_own_role(team.share.as_deref().expect("id"), None)
        .expect("revoke");
    assert_eq!(fake.shared_with_me().await.expect("listing").len(), 1);
    assert!(
        !fake
            .poll_core_events(&since)
            .await
            .expect("core")
            .shares_changed
    );
    // ... until the signal, which a reopened fake keeps.
    fake.core_signal().expect("signal");
    let reopened = FakeBackend::open(dir.path()).expect("reopen");
    let page = reopened.poll_core_events(&since).await.expect("core");
    assert!(page.shares_changed);
    assert!(
        !reopened
            .poll_core_events(&page.next)
            .await
            .expect("core")
            .shares_changed
    );
    assert!(
        reopened
            .poll_core_events(&EventId::new("core-99"))
            .await
            .is_err()
    );
}

/// Locating a block without asking for the layout first (it came from the
/// store) lists its page alone, as the adapter (D153).
#[tokio::test]
async fn locating_a_block_lists_one_page_without_the_layout() {
    let fake = FakeBackend::new();
    let root = fake.root().await.expect("root").link_id;
    let (link, rev) = fake
        .upload_new(&root, "f", bytes(b"x"), meta())
        .await
        .expect("upload");
    fake.locate_block(&link, &rev, 1).await.expect("located");
    assert_eq!(fake.block_pages_listed(), 1);
    assert_eq!(
        &fake.fetch_block(&link, &rev, 1).await.expect("block")[..],
        b"x"
    );
    assert_eq!(fake.block_pages_listed(), 1);
}
