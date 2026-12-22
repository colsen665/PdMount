use super::*;

/// D132 (fork P27): a node whose name signature does not verify is
/// logged once and converted with its failed part and claimed signer
/// (M6.0.6); a verified node has none.
#[test]
fn an_unverified_node_is_logged_once_and_shown() {
    use proton_drive_sdk::node::NodeBase;
    use proton_drive_sdk::node::folder::FolderNode;
    let folder = |link: &str, verified: bool| {
        Node::Folder(FolderNode {
            base: NodeBase {
                uid: NodeUid::from_parts("volume", link),
                parent_uid: Some(NodeUid::from_parts("volume", "parent")),
                name: link.to_owned(),
                name_author: if verified {
                    PotentialObject::Node(Default::default())
                } else {
                    PotentialObject::Degraded(
                        proton_drive_sdk::protobuf::SignatureVerificationError {
                            claimed_author: None,
                            message: "Could not verify the author of this item".into(),
                        },
                    )
                },
                ..NodeBase::default()
            },
            claimed_modification_time: None,
        })
    };
    let unverified = folder("p27-unverified", false);
    assert_eq!(
        unverified_signatures(&unverified),
        [(SignaturePart::Name, None)]
    );
    let converted = convert_node(unverified.clone());
    assert_eq!(converted.name, "p27-unverified");
    let found = converted.unverified.expect("unverified");
    assert_eq!(found.parts(), [SignaturePart::Name]);
    assert_eq!(found.signer, "anonymous");
    assert!(
        !warn_unverified(unverified.uid(), &found),
        "logged once per node, by the conversion"
    );
    assert_eq!(convert_node(folder("p27-verified", true)).unverified, None);
}

/// D144 (fork P27 amended): a file whose active revision's extended
/// attributes do not verify (`content_author`) is unverified in
/// `content`, with a digest over its link and active revision, so a new
/// revision with the same failure asks again; a content key that does not
/// verify comes in `author` and is reported as `key`, over the link only.
#[test]
fn a_file_is_unverified_in_content_per_revision_and_in_key_for_its_content_key() {
    use proton_drive_sdk::author::Author;
    use proton_drive_sdk::node::NodeBase;
    use proton_drive_sdk::node::file::{FileContentDigests, FileNode, FileOrFileDraftNode};
    use proton_drive_sdk::node::revision::Revision;
    use proton_drive_sdk::protobuf::SignatureVerificationError;
    let stranger = || {
        PotentialObject::Degraded(SignatureVerificationError {
            claimed_author: Some(proton_drive_sdk::protobuf::Author {
                email_address: "x@example.test".into(),
            }),
            message: "Could not verify the author of this item".into(),
        })
    };
    let verified = || PotentialObject::Node(Author::default());
    let file = |revision: &str, key_fails: bool, content_fails: bool| {
        let uid = NodeUid::from_parts("volume", "d144-file");
        Node::File(FileNode {
            base: FileOrFileDraftNode {
                base: NodeBase {
                    uid: uid.clone(),
                    parent_uid: Some(NodeUid::from_parts("volume", "parent")),
                    name: "f.txt".to_owned(),
                    name_author: verified(),
                    author: if key_fails { stranger() } else { verified() },
                    ..NodeBase::default()
                },
                media_type: "text/plain".to_owned(),
            },
            active_revision: Revision {
                uid: RevisionUid::new(
                    uid,
                    proton_drive_sdk::revision::RevisionId::new(revision.to_owned()),
                ),
                creation_time: Default::default(),
                size_on_cloud_storage: 0,
                claimed_size: None,
                claimed_digests: FileContentDigests::default(),
                claimed_modification_time: None,
                thumbnails: Vec::new(),
                additional_claimed_metadata: None,
                content_author: Some(if content_fails {
                    stranger()
                } else {
                    verified()
                }),
                claimed_block_sizes: None,
            },
            total_size_on_cloud_storage: 0,
        })
    };
    let link = LinkId::new("d144-file");
    let r1 = RevisionId::new("r1");

    let first = convert_node(file("r1", false, true))
        .unverified
        .expect("unverified");
    assert_eq!(first.parts(), [SignaturePart::Content]);
    assert_eq!(first.signer, "x@example.test");
    let expected = Unverified::of(
        &link,
        "f.txt",
        Some(&r1),
        &proton_drive_sdk::node::KeyMaterialDigest::default().to_hex(),
        &[(SignaturePart::Content, Some("x@example.test"))],
    )
    .expect("failure");
    assert_eq!(first.digest, expected.digest, "over the link and r1");
    assert!(first.digest.starts_with("content:"), "{}", first.digest);

    let second = convert_node(file("r2", false, true))
        .unverified
        .expect("unverified");
    assert_ne!(second.digest, first.digest);
    assert!(
        !second.covered_by(&first.digest),
        "a new revision with the same failure asks again"
    );

    let key = convert_node(file("r1", true, false))
        .unverified
        .expect("unverified");
    assert_eq!(
        key.parts(),
        [SignaturePart::Key],
        "the content key is `key`"
    );
    assert_eq!(key.signer, "x@example.test");
    let key_r2 = convert_node(file("r2", true, false))
        .unverified
        .expect("unverified");
    assert!(
        key_r2.covered_by(&key.digest),
        "the key's digest: the link only"
    );

    assert_eq!(convert_node(file("r1", false, false)).unverified, None);
}

/// D146 (fork P27 amended again): the `key` part's digest covers the
/// fork's digest of the link's key material, so it changes when that
/// does (the server swapped the node key or a file's content key under
/// the same claimed signer) and not with a rename or a new revision;
/// an accept of `key` still covers a later failure of fewer parts.
#[test]
fn the_key_digest_follows_the_key_material_digest() {
    use proton_drive_sdk::author::Author;
    use proton_drive_sdk::node::file::{FileContentDigests, FileNode, FileOrFileDraftNode};
    use proton_drive_sdk::node::revision::Revision;
    use proton_drive_sdk::node::{KeyMaterialDigest, NodeBase};
    use proton_drive_sdk::protobuf::SignatureVerificationError;
    let stranger = || {
        PotentialObject::Degraded(SignatureVerificationError {
            claimed_author: Some(proton_drive_sdk::protobuf::Author {
                email_address: "x@example.test".into(),
            }),
            message: "Could not verify the author of this item".into(),
        })
    };
    let verified = || PotentialObject::Node(Author::default());
    let file = |name: &str, revision: &str, keys: u8, name_fails: bool| {
        let uid = NodeUid::from_parts("volume", "d146-file");
        Node::File(FileNode {
            base: FileOrFileDraftNode {
                base: NodeBase {
                    uid: uid.clone(),
                    parent_uid: Some(NodeUid::from_parts("volume", "parent")),
                    name: name.to_owned(),
                    name_author: if name_fails { stranger() } else { verified() },
                    author: stranger(),
                    key_material_digest: KeyMaterialDigest([keys; 32]),
                    ..NodeBase::default()
                },
                media_type: "text/plain".to_owned(),
            },
            active_revision: Revision {
                uid: RevisionUid::new(
                    uid,
                    proton_drive_sdk::revision::RevisionId::new(revision.to_owned()),
                ),
                creation_time: Default::default(),
                size_on_cloud_storage: 0,
                claimed_size: None,
                claimed_digests: FileContentDigests::default(),
                claimed_modification_time: None,
                thumbnails: Vec::new(),
                additional_claimed_metadata: None,
                content_author: Some(verified()),
                claimed_block_sizes: None,
            },
            total_size_on_cloud_storage: 0,
        })
    };
    let key = |node: Node| convert_node(node).unverified.expect("unverified");

    let accepted = key(file("f.txt", "r1", 1, false));
    assert_eq!(accepted.parts(), [SignaturePart::Key]);
    let expected = Unverified::of(
        &LinkId::new("d146-file"),
        "f.txt",
        Some(&RevisionId::new("r1")),
        &KeyMaterialDigest([1; 32]).to_hex(),
        &[(SignaturePart::Key, Some("x@example.test"))],
    )
    .expect("failure");
    assert_eq!(accepted.digest, expected.digest, "over the fork's digest");

    let swapped = key(file("f.txt", "r1", 2, false));
    assert_ne!(swapped.digest, accepted.digest);
    assert!(
        !swapped.covered_by(&accepted.digest),
        "other key material under the same signer asks again"
    );
    assert!(
        key(file("g.txt", "r2", 1, false)).covered_by(&accepted.digest),
        "a rename or a new revision keeps the accept"
    );

    let both = key(file("f.txt", "r1", 1, true));
    assert_eq!(both.parts(), [SignaturePart::Name, SignaturePart::Key]);
    assert!(
        accepted.covered_by(&both.digest),
        "an accept of more parts covers fewer"
    );
}

/// The SDK's own path: an active key that no stored passphrase opens.
mod locked_keys {
    use proton_drive_sdk::proton_sdk_rs2::account::ProtonAccountClient;
    use proton_drive_sdk::proton_sdk_rs2::addresses::AddressesApiClient;
    use proton_drive_sdk::proton_sdk_rs2::api::cache::DefaultAccountClientCache;
    use proton_drive_sdk::proton_sdk_rs2::api::client::{
        AccountApiClients, DefaultAccountApiClients,
    };
    use proton_drive_sdk::proton_sdk_rs2::cache::InMemoryCacheRepository;
    use proton_drive_sdk::proton_sdk_rs2::keys::KeysApiClient;
    use proton_drive_sdk::proton_sdk_rs2::secret::SessionSecretCache;
    use proton_drive_sdk::proton_sdk_rs2::users::{UserResponse, UsersApiClient};
    use std::sync::Arc;

    struct OneLockedKey;

    #[async_trait::async_trait]
    impl UsersApiClient for OneLockedKey {
        async fn get_user(&self) -> anyhow::Result<UserResponse> {
            Ok(serde_json::from_value(serde_json::json!({
                "Code": 1000,
                "User": {"Keys": [{"ID": "k", "PrivateKey": "not armored", "Active": 1}]},
            }))?)
        }
    }

    struct Clients(DefaultAccountApiClients);

    impl AccountApiClients for Clients {
        fn keys(&self) -> Arc<dyn KeysApiClient> {
            self.0.keys()
        }
        fn users(&self) -> Arc<dyn UsersApiClient> {
            Arc::new(OneLockedKey)
        }
        fn addresses(&self) -> Arc<dyn AddressesApiClient> {
            self.0.addresses()
        }
    }

    struct NoPassphrase;

    #[async_trait::async_trait]
    impl SessionSecretCache for NoPassphrase {
        async fn set_account_key_passphrase(
            &self,
            _key_id: &String,
            _passphrase: &[u8],
        ) -> anyhow::Result<()> {
            Ok(())
        }
        async fn try_get_account_key_passphrase(
            &self,
            _key_id: &String,
        ) -> anyhow::Result<Option<Vec<u8>>> {
            Ok(None)
        }
    }

    pub async fn error() -> anyhow::Error {
        let client = ProtonAccountClient {
            api: Arc::new(Clients(DefaultAccountApiClients::new(
                reqwest::Client::new(),
            ))),
            cache: Arc::new(DefaultAccountClientCache::new(
                Arc::new(InMemoryCacheRepository::new()),
                Arc::new(InMemoryCacheRepository::new()),
                Arc::new(NoPassphrase),
            )),
        };
        client.get_user_keys().await.expect_err("locked")
    }
}

#[tokio::test]
async fn keys_that_cannot_be_unlocked_ask_for_a_login() {
    assert_eq!(
        map_error(locked_keys::error().await),
        BackendError::Unauthorized
    );
    assert_eq!(
        map_error(locked_keys::error().await.context("get my files")),
        BackendError::Unauthorized,
        "with context around it"
    );
}

/// A block longer than the buffer is told apart from other failures.
#[tokio::test]
async fn a_full_block_buffer_is_an_overflow() {
    use tokio::io::AsyncWriteExt;
    let mut buf = [0u8; 2];
    let mut out = std::io::Cursor::new(&mut buf[..]);
    let error = out.write_all(b"abc").await.expect_err("full");
    assert!(overflowed(&anyhow::Error::from(error)));
    assert!(!overflowed(&anyhow::anyhow!("other")));
}

#[test]
fn mode_metadata_is_octal_permission_bits() {
    assert_eq!(parse_mode("644"), Some(0o644));
    assert_eq!(parse_mode("0755"), Some(0o755));
    assert_eq!(parse_mode("4755"), Some(0o4755));
    assert_eq!(parse_mode("99"), None);
    assert_eq!(parse_mode("100000"), None);
    assert_eq!(parse_mode(""), None);
}

fn api_error(status: u16, body: &str) -> anyhow::Error {
    ApiError::from_http(
        reqwest::StatusCode::from_u16(status).expect("status"),
        &reqwest::header::HeaderMap::new(),
        body,
    )
    .into()
}

#[test]
fn api_errors_map_to_backend_errors() {
    let map = |status, body| map_error(api_error(status, body).context("while listing"));
    assert_eq!(
        map(422, r#"{"Code":2501,"Error":"x"}"#),
        BackendError::NotFound
    );
    assert_eq!(
        map(422, r#"{"Code":2500,"Error":"x"}"#),
        BackendError::AlreadyExists { existing: None }
    );
    assert_eq!(
        map(422, r#"{"Code":2011,"Error":"x"}"#),
        BackendError::PermissionDenied
    );
    assert_eq!(
        map(422, r#"{"Code":200002,"Error":"x"}"#),
        BackendError::QuotaExceeded
    );
    assert_eq!(
        map(422, r#"{"Code":200003,"Error":"x"}"#),
        BackendError::FileTooLarge
    );
    assert_eq!(
        map(422, r#"{"Code":200300,"Error":"x"}"#),
        BackendError::TooManyChildren
    );
    assert_eq!(
        map(422, r#"{"Code":200301,"Error":"x"}"#),
        BackendError::NestingTooDeep
    );
    assert_eq!(map(401, "{}"), BackendError::Unauthorized);
    assert_eq!(
        map(429, "{}"),
        BackendError::RateLimited { retry_after: None }
    );
    assert!(matches!(map(503, "busy"), BackendError::Transient(_)));
    assert!(matches!(
        map(400, r#"{"Code":2001,"Error":"bad"}"#),
        BackendError::Other(_)
    ));
}

#[test]
fn refused_renames_and_moves_are_told_apart_by_message() {
    let refused = |status: Option<u16>, message: &str| -> anyhow::Error {
        let api = match status {
            Some(status) => ApiError::from_http(
                reqwest::StatusCode::from_u16(status).expect("status"),
                &reqwest::header::HeaderMap::new(),
                &format!(r#"{{"Code":2000,"Error":"{message}"}}"#),
            ),
            None => ApiError::from_code(2000, message),
        };
        anyhow::Error::from(api).context("while renaming")
    };
    // Rename: HTTP 422. Move: a 2xx body with an error code.
    for status in [Some(422), None] {
        assert_eq!(
            map_error(refused(
                status,
                "This file or folder was out of date, rename failed."
            )),
            BackendError::NameConflict
        );
    }
    assert_eq!(
        map_error(refused(
            None,
            "This file or folder was out of date, move failed."
        )),
        BackendError::NameConflict
    );
    assert_eq!(
        map_error(refused(None, "Cannot move a folder into a sub-folder")),
        BackendError::InvalidMove
    );
    assert!(matches!(
        map_error(refused(Some(422), "something else")),
        BackendError::Other(_)
    ));
    assert!(is_refused(&refused(Some(422), "reworded")));
    assert!(is_refused(&refused(None, "reworded")));
    assert!(!is_refused(&anyhow::Error::from(ApiError::from_code(
        2500, "exists"
    ))));
}

/// A refusal (code 2000) is decided by the node's state on the fake, as
/// the server would have it, never by the message (N2); `by_message`
/// is a reading that is wrong for each case.
#[tokio::test]
async fn refused_renames_and_moves_are_decided_by_the_nodes_state() {
    use crate::fake::{FakeBackend, FakeOp};
    let fake = FakeBackend::new();
    let root = fake.root().await.expect("root").link_id;
    let folder = |parent: LinkId, name: &'static str| {
        let fake = fake.clone();
        async move {
            fake.create_folder(&parent, name, SystemTime::UNIX_EPOCH)
                .await
                .expect("folder")
        }
    };
    let (a, other) = (
        folder(root.clone(), "a").await,
        folder(root.clone(), "other").await,
    );
    let b = folder(a.clone(), "b").await;
    let c = folder(b.clone(), "c").await;
    let file = |name: &'static str| {
        let (fake, root) = (fake.clone(), root.clone());
        async move {
            fake.upload_new(
                &root,
                name,
                UploadSource::Bytes(Bytes::from_static(b"x")),
                FileMeta {
                    mtime: SystemTime::UNIX_EPOCH,
                    mode: None,
                    media_type: "text/plain".into(),
                    sha1: None,
                },
            )
            .await
            .expect("file")
            .0
        }
    };
    let (f, taken) = (file("f").await, file("taken").await);
    let hash = |link: LinkId| {
        let fake = fake.clone();
        async move {
            fake.get_nodes(&[link]).await.expect("get")[0]
                .as_ref()
                .and_then(|node| node.name_hash.clone())
                .expect("hash")
        }
    };
    let decide = |node: LinkId, parent: Option<LinkId>, name: &'static str, expected| {
        let fake = fake.clone();
        async move {
            refused_move(
                &fake,
                &node,
                parent.as_ref(),
                name,
                Some(&expected),
                BackendError::Other("the message".into()),
            )
            .await
        }
    };
    let (hash_a, hash_f) = (hash(a.clone()).await, hash(f.clone()).await);

    // A move into the node's own subtree, or into itself.
    assert_eq!(
        decide(a.clone(), Some(c.clone()), "a", hash_a.clone()).await,
        BackendError::InvalidMove
    );
    assert_eq!(
        decide(a.clone(), Some(a.clone()), "a", hash_a.clone()).await,
        BackendError::InvalidMove
    );
    // The name is taken in the target folder, by a rename or a move.
    assert_eq!(
        decide(f.clone(), None, "taken", hash_f.clone()).await,
        BackendError::AlreadyExists {
            existing: Some(taken.clone())
        }
    );
    let in_other = fake
        .upload_new(
            &other,
            "x",
            UploadSource::Bytes(Bytes::from_static(b"y")),
            FileMeta {
                mtime: SystemTime::UNIX_EPOCH,
                mode: None,
                media_type: "text/plain".into(),
                sha1: None,
            },
        )
        .await
        .expect("x")
        .0;
    assert_eq!(
        decide(f.clone(), Some(other.clone()), "x", hash_f.clone()).await,
        BackendError::AlreadyExists {
            existing: Some(in_other)
        }
    );
    // A move that is no cycle and finds its name free: an unchanged
    // node whose hash was refused.
    assert_eq!(
        decide(f.clone(), Some(c.clone()), "f", hash_f.clone()).await,
        BackendError::NameConflict
    );
    // Renamed meanwhile (another device, or this one's lost answer).
    fake.rename(&f, None, "g", None).await.expect("rename");
    assert_eq!(
        decide(f.clone(), None, "h", hash_f.clone()).await,
        BackendError::NameConflict
    );
    // The target folder is gone, then the node itself.
    let hash_g = hash(f.clone()).await;
    fake.trash(std::slice::from_ref(&other))
        .await
        .expect("trash");
    assert_eq!(
        decide(f.clone(), Some(other.clone()), "g", hash_g.clone()).await,
        BackendError::NotFound
    );
    fake.trash(std::slice::from_ref(&f)).await.expect("trash");
    assert_eq!(
        decide(f.clone(), None, "h", hash_g.clone()).await,
        BackendError::NotFound
    );
    // A read that fails leaves it to the message.
    fake.inject_failure(FakeOp::GetNodes, BackendError::Offline("down".into()));
    assert_eq!(
        decide(a.clone(), Some(c.clone()), "a", hash_a.clone()).await,
        BackendError::Other("the message".into())
    );
    // So does a listing that fails.
    fake.inject_failure(FakeOp::ListChildren, BackendError::Offline("down".into()));
    assert_eq!(
        decide(b.clone(), None, "taken", hash(b.clone()).await).await,
        BackendError::Other("the message".into())
    );
}

#[test]
fn a_draft_removed_before_the_commit_is_transient() {
    let error = api_error(
        422,
        r#"{"Code":2511,"Error":"Given revision is not in draft"}"#,
    );
    assert!(matches!(
        map_error(error.context("while committing")),
        BackendError::Transient(_)
    ));
}

#[test]
fn name_hashes_are_lowercase_hex_and_round_trip() {
    let digest = [0x00, 0x0a, 0xab, 0xff, 0x10];
    let hash = hash_to_hex(&digest);
    assert_eq!(hash.as_str(), "000aabff10");
    assert_eq!(hash_from_hex(hash.as_str()), Some(digest.to_vec()));
    assert_eq!(hash_from_hex("ABff"), Some(vec![0xab, 0xff]));
    assert_eq!(hash_from_hex("abc"), None);
    assert_eq!(hash_from_hex("zz"), None);
    assert_eq!(hash_from_hex("é"), None);
    assert_eq!(hash_from_hex(""), Some(Vec::new()));
}

#[test]
fn a_200_body_with_code_401_is_unauthorized() {
    let body_401: anyhow::Error = ApiError::from_code(401, "Invalid access token").into();
    assert_eq!(
        map_error(body_401.context("while listing")),
        BackendError::Unauthorized
    );
    // Other body codes without an HTTP status stay unclassified.
    let other: anyhow::Error = ApiError::from_code(2001, "bad").into();
    assert!(matches!(map_error(other), BackendError::Other(_)));
}

/// Nothing listens on port 1: the connection is refused at once.
const REFUSED: &str = "http://127.0.0.1:1/";

#[tokio::test]
async fn connection_errors_through_the_middleware_are_offline() {
    let client = reqwest_middleware::ClientBuilder::new(reqwest::Client::new()).build();
    let failure = client.get(REFUSED).send().await.expect_err("refused");
    // The middleware error hides the reqwest error from the chain.
    let error = anyhow::Error::from(failure).context("while listing");
    assert!(
        error
            .chain()
            .all(|cause| cause.downcast_ref::<reqwest::Error>().is_none()),
        "the chain exposes the reqwest error, so the helper is not needed"
    );
    assert!(matches!(map_error(error), BackendError::Offline(_)));
}

#[tokio::test]
async fn plain_reqwest_connection_errors_are_offline() {
    let failure = reqwest::get(REFUSED).await.expect_err("refused");
    let error = anyhow::Error::from(failure).context("while downloading");
    assert!(matches!(map_error(error), BackendError::Offline(_)));
}

#[tokio::test]
async fn timeouts_are_transient() {
    // Accepts the connection and never answers.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let url = format!("http://{}/", listener.local_addr().expect("address"));
    let _held = tokio::spawn(async move {
        let _connection = listener.accept().await;
        std::future::pending::<()>().await;
    });
    let http = reqwest::Client::builder()
        .timeout(Duration::from_millis(100))
        .build()
        .expect("client");
    let plain = http.get(&url).send().await.expect_err("timeout");
    assert!(matches!(
        map_error(anyhow::Error::from(plain)),
        BackendError::Transient(_)
    ));
    let wrapped = reqwest_middleware::ClientBuilder::new(http).build();
    let failure = wrapped.get(&url).send().await.expect_err("timeout");
    assert!(matches!(
        map_error(anyhow::Error::from(failure)),
        BackendError::Transient(_)
    ));
}

/// A connection that breaks before the answer is complete is retried, not
/// a permanent failure.
#[tokio::test]
async fn connections_that_break_mid_request_are_transient() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    // Closes after reading the request, before any answer.
    let closing = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let closing_url = format!("http://{}/", closing.local_addr().expect("address"));
    tokio::spawn(async move {
        if let Ok((mut socket, _)) = closing.accept().await {
            let mut request = [0u8; 1024];
            let _ = socket.read(&mut request).await;
        }
    });
    let failure = reqwest::get(&closing_url).await.expect_err("closed");
    assert!(
        matches!(
            map_error(anyhow::Error::from(failure)),
            BackendError::Transient(_)
        ),
        "closed before the answer"
    );
    // Promises 100 bytes, sends 10, closes.
    let short = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let short_url = format!("http://{}/", short.local_addr().expect("address"));
    tokio::spawn(async move {
        if let Ok((mut socket, _)) = short.accept().await {
            let mut request = [0u8; 1024];
            let _ = socket.read(&mut request).await;
            let _ = socket
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\n0123456789")
                .await;
        }
    });
    let answer = reqwest::get(&short_url).await.expect("headers");
    let failure = answer.bytes().await.expect_err("cut short");
    assert!(
        matches!(
            map_error(anyhow::Error::from(failure)),
            BackendError::Transient(_)
        ),
        "body cut short"
    );
}

#[test]
fn block_transfer_errors_are_classified() {
    let transfer = |status: u16, retry_after| -> anyhow::Error {
        HttpTransferError::new(
            reqwest::StatusCode::from_u16(status).expect("status"),
            "blob",
            retry_after,
        )
        .into()
    };
    let wait = Some(Duration::from_secs(7));
    assert_eq!(
        map_error(transfer(429, wait).context("block 3")),
        BackendError::RateLimited { retry_after: wait }
    );
    for status in [408, 425, 500, 503] {
        assert!(
            matches!(
                map_error(transfer(status, None)),
                BackendError::Transient(_)
            ),
            "{status}"
        );
    }
    assert_eq!(map_error(transfer(401, None)), BackendError::Unauthorized);
    for status in [400, 404] {
        assert!(
            matches!(map_error(transfer(status, None)), BackendError::Other(_)),
            "{status}"
        );
    }
    let throttled: anyhow::Error = TooManyRequestsException { retry_after: wait }.into();
    assert_eq!(
        map_error(throttled.context("block 1")),
        BackendError::RateLimited { retry_after: wait }
    );
    let unhinted: anyhow::Error = TooManyRequestsException { retry_after: None }.into();
    assert_eq!(
        map_error(unhinted),
        BackendError::RateLimited { retry_after: None }
    );
}

#[test]
fn the_block_sizes_decide_a_file_size() {
    // A claimed size no block list backs (S-5).
    let block = 4 << 20;
    assert_eq!(
        file_size(Some(1 << 62), Some(&[block, 1])),
        Some((4 << 20) + 1)
    );
    assert_eq!(file_size(Some(7), None), Some(7));
    assert_eq!(file_size(Some(7), Some(&[])), Some(7));
    assert_eq!(file_size(None, Some(&[3, 4])), Some(7));
    assert_eq!(file_size(Some(-1), None), None);
    assert_eq!(
        file_size(None, Some(&[i32::MAX; 4])),
        Some(4 * u64::from(i32::MAX as u32))
    );
}

/// A revision that claims neither a size nor block sizes (fork P4 as
/// amended in M6.0.4.11) shows its encrypted size, logged once.
#[test]
fn a_file_without_a_claimed_size_shows_its_encrypted_size() {
    let uid = NodeUid::from_parts("volume", "p4-no-size");
    assert_eq!(file_size(None, None), None);
    assert_eq!(estimated_size(&uid, 5_100_000), Some(5_100_000));
    assert!(!first_for_node(&ESTIMATED_SIZES, &uid), "logged once");
    assert_eq!(estimated_size(&uid, -1), None);
}

/// Fork P2 amended (M6.0.4.12): a block still missing after its target
/// was refreshed comes as a `DataIntegrityException` and reads as an
/// integrity error (EIO, not cached, logged at ERROR); before, the raw
/// 404 was a plain failure.
#[test]
fn a_block_missing_after_its_refresh_is_an_integrity_error() {
    let missing: anyhow::Error = DataIntegrityException::new(
        "File contents are incomplete: block #3 is still missing after its target was refreshed",
    )
    .into();
    assert!(matches!(
        map_error(missing.context("block 3")),
        BackendError::Integrity(_)
    ));
    let raw: anyhow::Error =
        HttpTransferError::new(reqwest::StatusCode::NOT_FOUND, "blob", None).into();
    assert!(matches!(map_error(raw), BackendError::Other(_)));
}

/// A thumbnail's URL that the storage refuses may have expired while the
/// batch waited for a download slot: not permanent, so the photo is tried
/// again (D153). What is wrong with the thumbnail itself stays permanent.
#[tokio::test]
async fn a_refused_thumbnail_url_is_not_permanent() {
    use sha2::Digest;
    let (url, _) = serve(vec![
        answer("404 Not Found", b"gone"),
        answer("422 Unprocessable Content", b"expired"),
        answer("200 OK", b"other bytes"),
    ])
    .await;
    let session = offline::session_at("s", &url);
    let drive = offline::drive(&session);
    let wanted = |size| ThumbnailRef {
        link: LinkId::new("photo"),
        revision: RevisionId::new("rev"),
        id: "thumb".into(),
        digest: sha2::Sha256::digest(b"the signed bytes").to_vec(),
        size,
    };
    let target = ThumbnailUrl {
        url: format!("{url}blob"),
        token: "secret-token".into(),
    };
    for status in ["404", "422"] {
        let error = download_thumbnail(&drive, "volume", &wanted(16), &target)
            .await
            .expect_err("refused");
        assert!(!error.is_permanent(), "{error:?}");
        let text = error.to_string();
        assert!(text.contains(status), "{text}");
        assert!(!text.contains("secret-token"), "{text}");
    }
    // Other bytes than the signed ones, and a size no thumbnail has.
    for size in [16, MAX_THUMBNAIL_BYTES as u64 + 1] {
        let error = download_thumbnail(&drive, "volume", &wanted(size), &target)
            .await
            .expect_err("not the thumbnail");
        assert!(matches!(error, BackendError::Integrity(_)), "{error:?}");
        assert!(error.is_permanent());
    }
}

/// `Debug` of a located thumbnail shows its storage token's length only
/// (P16, M7.0.2).
#[test]
fn a_thumbnails_token_is_not_in_debug_output() {
    let located = LocatedThumbnail {
        thumbnail: ThumbnailRef {
            link: LinkId::new("photo"),
            revision: RevisionId::new("rev"),
            id: "thumb".into(),
            digest: vec![1],
            size: 1,
        },
        url: Some(ThumbnailUrl {
            url: "https://storage/blob".into(),
            token: "secret-token".into(),
        }),
    };
    let shown = format!("{located:?} {located:#?}");
    assert!(!shown.contains("secret-token"), "{shown}");
    assert!(shown.contains("<12 bytes>"), "{shown}");
}

#[test]
fn integrity_and_unknown_errors_are_classified() {
    let integrity: anyhow::Error = DataIntegrityException::new("hash mismatch").into();
    assert!(matches!(map_error(integrity), BackendError::Integrity(_)));
    // A block map whose listing fails the manifest check (P17): every
    // read of that revision is EIO.
    let manifest: anyhow::Error =
        CompletedDownloadManifestVerificationException::new("not signed").into();
    assert!(matches!(
        map_error(manifest.context("get_block_map")),
        BackendError::Integrity(_)
    ));
    // A block that does not decrypt to its plaintext with the
    // verification session key, after one more encryption (P20): the
    // upload is retried and parked as for any integrity failure.
    let block: anyhow::Error =
        proton_drive_sdk::error::IntegrityException::new("block failed verification").into();
    assert!(matches!(
        map_error(block.context("Block 3 failed verification after 2 encryptions")),
        BackendError::Integrity(_)
    ));
    assert!(matches!(
        map_error(anyhow::anyhow!("something else")),
        BackendError::Other(_)
    ));
}

/// A credential whose refreshes succeed and are counted.
#[derive(Default)]
struct MockReauth {
    refreshes: std::sync::atomic::AtomicU32,
}

impl MockReauth {
    fn refreshes(&self) -> u32 {
        self.refreshes.load(std::sync::atomic::Ordering::Relaxed)
    }
}

#[async_trait::async_trait]
impl Reauth for MockReauth {
    async fn access_token(&self) -> anyhow::Result<String> {
        Ok(format!("token{}", self.refreshes()))
    }

    async fn refreshed(&self, rejected: String) -> anyhow::Result<String> {
        assert_eq!(rejected, format!("token{}", self.refreshes()));
        let n = self
            .refreshes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(format!("token{}", n + 1))
    }
}

/// Calls that answer from a script, counting how often they ran.
fn scripted(
    answers: Vec<Result<u32>>,
) -> (
    Arc<std::sync::atomic::AtomicU32>,
    impl Fn() -> std::future::Ready<Result<u32>>,
) {
    let calls = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let seen = Arc::clone(&calls);
    let call = move || {
        let at = seen.fetch_add(1, std::sync::atomic::Ordering::Relaxed) as usize;
        std::future::ready(answers[at.min(answers.len() - 1)].clone())
    };
    (calls, call)
}

fn call_count(calls: &std::sync::atomic::AtomicU32) -> u32 {
    calls.load(std::sync::atomic::Ordering::Relaxed)
}

#[tokio::test]
async fn a_rejected_token_is_refreshed_once_and_the_call_repeated() {
    let reauth = MockReauth::default();
    let (calls, call) = scripted(vec![Err(BackendError::Unauthorized), Ok(7)]);
    assert_eq!(with_reauth(&reauth, call).await, Ok(7));
    assert_eq!(reauth.refreshes(), 1);
    assert_eq!(call_count(&calls), 2);
}

#[tokio::test]
async fn a_second_rejection_is_unauthorized_after_one_retry() {
    let reauth = MockReauth::default();
    let (calls, call) = scripted(vec![Err(BackendError::Unauthorized)]);
    assert_eq!(
        with_reauth(&reauth, call).await,
        Err(BackendError::Unauthorized)
    );
    assert_eq!(reauth.refreshes(), 1);
    assert_eq!(call_count(&calls), 2);
}

#[tokio::test]
async fn other_answers_pass_without_a_refresh() {
    let reauth = MockReauth::default();
    let (calls, call) = scripted(vec![Err(BackendError::NotFound)]);
    assert_eq!(
        with_reauth(&reauth, call).await,
        Err(BackendError::NotFound)
    );
    let (_, call) = scripted(vec![Ok(1)]);
    assert_eq!(with_reauth(&reauth, call).await, Ok(1));
    assert_eq!(reauth.refreshes(), 0);
    assert_eq!(call_count(&calls), 1);
}

/// A credential whose refresh fails with `error`.
struct FailingReauth(fn() -> anyhow::Error);

#[async_trait::async_trait]
impl Reauth for FailingReauth {
    async fn access_token(&self) -> anyhow::Result<String> {
        Ok("token".into())
    }

    async fn refreshed(&self, _: String) -> anyhow::Result<String> {
        Err((self.0)())
    }
}

#[tokio::test]
async fn a_refresh_the_server_refuses_is_unauthorized() {
    let reauth = FailingReauth(|| api_error(401, "{}").context("refreshing the token"));
    let (calls, call) = scripted(vec![Err(BackendError::Unauthorized)]);
    assert_eq!(
        with_reauth(&reauth, call).await,
        Err(BackendError::Unauthorized)
    );
    assert_eq!(call_count(&calls), 1, "no retry without a new token");
}

#[tokio::test]
async fn a_failed_refresh_that_is_not_a_refusal_is_transient() {
    let reauth = FailingReauth(|| api_error(503, "busy"));
    let (_, call) = scripted(vec![Err(BackendError::Unauthorized)]);
    assert!(matches!(
        with_reauth(&reauth, call).await,
        Err(BackendError::Transient(_))
    ));
}

#[test]
fn event_types_map_one_to_one() {
    assert_eq!(convert_event_kind(0), Some(EventKind::Delete));
    assert_eq!(convert_event_kind(1), Some(EventKind::Create));
    assert_eq!(convert_event_kind(2), Some(EventKind::UpdateMetadata));
    assert_eq!(convert_event_kind(3), Some(EventKind::UpdateContent));
    assert_eq!(convert_event_kind(7), None);
}

/// One photo with a tag the SDK's enum does not know (10 and up) or a
/// capture time chrono cannot hold failed the SDK's whole page, and so
/// the timeline and the Photos events for good; PdMount's own types
/// read every item (D119).
#[test]
fn a_timeline_page_with_new_tags_and_far_capture_times_is_read() {
    let body = r#"{"Code":1000,"Photos":[
        {"LinkID":"a","CaptureTime":1700000000,"Hash":"h1","ContentHash":null,
         "Tags":[0,3,10,300,-1],
         "RelatedPhotos":[{"LinkID":"v","CaptureTime":-99999999999999999,"Hash":"h2"}]},
        {"LinkID":"b","CaptureTime":99999999999999999,"Hash":"h3","Tags":[]},
        {"LinkID":"c","CaptureTime":1.7e9,"Hash":"h4"},
        {"LinkID":"d","CaptureTime":null,"Hash":"h5"},
        {"LinkID":"e","CaptureTime":18446744073709551615,"Hash":"h6"}]}"#;
    assert!(
        serde_json::from_str::<proton_drive_sdk::api::file::photos::TimelinePhotoListResponse>(
            body
        )
        .is_err(),
        "the SDK's types refuse the page (else this test needs a new case)"
    );
    let page = parse_timeline(reqwest::StatusCode::OK, &Default::default(), body)
        .expect("the page is read");
    let items: Vec<TimelineItem> = page
        .photos
        .into_iter()
        .map(TimelinePhotoDto::item)
        .collect();
    let links: Vec<&str> = items.iter().map(|item| item.link.as_str()).collect();
    assert_eq!(links, ["a", "b", "c", "d", "e"]);
    assert_eq!(
        items[0].tags,
        [0, 3, 10],
        "known and new tags; none over 255"
    );
    assert_eq!(items[0].capture_time, 1_700_000_000);
    assert_eq!(
        items[0].related,
        [RelatedPhoto {
            link: LinkId::new("v"),
            capture_time: -99_999_999_999_999_999,
        }]
    );
    assert_eq!(items[1].capture_time, 99_999_999_999_999_999);
    assert_eq!(items[2].capture_time, 1_700_000_000);
    assert_eq!(items[3].capture_time, 0);
    assert_eq!(items[4].capture_time, i64::MAX);
}

/// An error answer is the API's error, never an empty page: an empty
/// first page would end the timeline with nothing in it.
#[test]
fn a_timeline_error_is_never_an_empty_page() {
    let read = |status: u16, body: &str| {
        parse_timeline(
            reqwest::StatusCode::from_u16(status).expect("status"),
            &Default::default(),
            body,
        )
        .map(|page| page.photos.len())
        .map_err(map_error)
    };
    assert_eq!(
        read(200, r#"{"Code":2501,"Error":"Volume not found"}"#),
        Err(BackendError::NotFound)
    );
    assert_eq!(
        read(422, r#"{"Code":2501,"Error":"Volume not found"}"#),
        Err(BackendError::NotFound)
    );
    assert!(matches!(
        read(429, r#"{"Code":2028,"Error":"Too many requests"}"#),
        Err(BackendError::RateLimited { .. })
    ));
    assert!(read(200, r#"{"Code":1000}"#).is_err(), "no Photos, no page");
    assert!(read(200, "not json").is_err());
    assert_eq!(read(200, r#"{"Code":1000,"Photos":[]}"#), Ok(0));
}

/// A local HTTP server that answers its connections in order, each with
/// the next of `answers` (a whole raw response), and closes them; it
/// returns its URL and the request lines it got.
async fn serve(answers: Vec<Vec<u8>>) -> (String, Arc<Mutex<Vec<String>>>) {
    let (listener, url) = listen().await;
    (url, serve_on(listener, answers))
}

/// A local listener and its URL, for [`serve_on`].
async fn listen() -> (tokio::net::TcpListener, String) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let url = format!("http://{}/", listener.local_addr().expect("address"));
    (listener, url)
}

/// [`serve`] on a listener whose URL the answers need.
fn serve_on(listener: tokio::net::TcpListener, answers: Vec<Vec<u8>>) -> Arc<Mutex<Vec<String>>> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&requests);
    tokio::spawn(async move {
        for answer in answers {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let mut head = Vec::new();
            let mut chunk = [0u8; 4096];
            while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                match socket.read(&mut chunk).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => head.extend_from_slice(&chunk[..n]),
                }
            }
            let line = String::from_utf8_lossy(&head)
                .lines()
                .next()
                .unwrap_or_default()
                .to_owned();
            seen.lock().push(line);
            let _ = socket.write_all(&answer).await;
            let _ = socket.shutdown().await;
        }
    });
    requests
}

/// A complete HTTP answer with `status` and `body`.
fn answer(status: &str, body: &[u8]) -> Vec<u8> {
    let mut answer = format!(
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    answer.extend_from_slice(body);
    answer
}

/// A shared-with-me page with a link of a type nobody knows yet, and
/// types PdMount does not mount, keeps its folders and files: the SDK's
/// types refused the whole page, and a Shared mount stayed empty (F1).
#[test]
fn shared_links_of_unknown_types_are_left_out_alone() {
    let body = r#"{"Code":1000,"More":false,"AnchorID":null,"Links":[
        {"VolumeID":"v1","ShareID":"s1","LinkID":"l1","ShareTargetType":1},
        {"VolumeID":"v1","ShareID":"s2","LinkID":"l2","ShareTargetType":9},
        {"VolumeID":"v2","ShareID":"s3","LinkID":"l3","ShareTargetType":2},
        {"VolumeID":"v2","ShareID":"s4","LinkID":"l4","ShareTargetType":"new"},
        {"VolumeID":"v2","ShareID":"s5","LinkID":"l5","ShareTargetType":3},
        {"VolumeID":"v2","ShareID":"s6","LinkID":"l6","ShareTargetType":5},
        {"VolumeID":"v3","ShareID":"s7","LinkID":"l7"}]}"#;
    assert!(
        serde_json::from_str::<proton_drive_sdk::api::share::SharedWithMeResponse>(body).is_err(),
        "the SDK's types refuse the page (else this test needs a new case)"
    );
    let read = |body: &str| {
        parse_api_page(
            "shared-with-me",
            reqwest::StatusCode::OK,
            &Default::default(),
            body,
            |page: &SharedPageDto| page.code,
        )
    };
    let entries: Vec<_> = read(body)
        .expect("the page is read")
        .links
        .into_iter()
        .filter_map(SharedLinkDto::entry)
        .collect();
    assert_eq!(
        entries,
        [
            ("s1".into(), "v1".into(), "l1".into(), NodeKind::Folder),
            ("s3".into(), "v2".into(), "l3".into(), NodeKind::File),
        ]
    );
    assert!(read(r#"{"Code":1000}"#).is_err(), "no links, no listing");
    assert!(
        read(r#"{"Code":2011,"Error":"Not allowed"}"#)
            .map_err(map_error)
            .is_err_and(|error| error == BackendError::PermissionDenied)
    );
}

/// The listing is read page by page, by `More` and `AnchorID`, and an
/// unknown type on the first page does not end it.
#[tokio::test]
async fn the_shared_listing_is_read_by_its_anchors() {
    let first = br#"{"Code":1000,"More":true,"AnchorID":"next-1","Links":[
        {"VolumeID":"v1","ShareID":"s1","LinkID":"l1","ShareTargetType":42},
        {"VolumeID":"v1","ShareID":"s2","LinkID":"l2","ShareTargetType":1}]}"#;
    let last = br#"{"Code":1000,"More":false,"AnchorID":"next-2","Links":[
        {"VolumeID":"v2","ShareID":"s3","LinkID":"l3","ShareTargetType":2}]}"#;
    let (url, requests) = serve(vec![answer("200 OK", first), answer("200 OK", last)]).await;
    let api = SharedApi {
        http: reqwest_middleware::ClientBuilder::new(reqwest::Client::new()).build(),
        base: reqwest::Url::parse(&url).expect("url"),
    };
    let session = offline::session("s");
    let links = shared_links(&api, &session.token_credential)
        .await
        .expect("listing");
    assert_eq!(
        links,
        [
            ("s2".into(), "v1".into(), "l2".into(), NodeKind::Folder),
            ("s3".into(), "v2".into(), "l3".into(), NodeKind::File),
        ]
    );
    assert_eq!(
        *requests.lock(),
        [
            "GET /v2/sharedwithme HTTP/1.1",
            "GET /v2/sharedwithme?AnchorID=next-1 HTTP/1.1"
        ]
    );
}

/// Reads block 1 of a one-block revision through the adapter, the fork's
/// downloader and a local server for the storage and the API: `answers`
/// gets the server's URL and the encrypted block and gives the answers
/// in the order the requests come. Returns the plaintext or the error,
/// and the request lines.
/// A listed revision, as a block page carries it.
fn listed_revision() -> RevisionDto {
    serde_json::from_value(serde_json::json!({
        "ID": "rev", "CreateTime": 0, "Size": 1, "State": 1,
        "ManifestSignature": null, "SignatureEmail": null, "XAttr": null,
        "Thumbnails": [],
    }))
    .expect("revision")
}

async fn read_one_block(
    answers: impl FnOnce(&str, &[u8]) -> Vec<Vec<u8>>,
) -> (Result<Vec<u8>>, Vec<String>) {
    use proton_drive_sdk::proton_sdk_rs2::crypto::proton_rpgp;
    use proton_rpgp::pgp::ser::Serialize;
    use sha2::Digest;
    let plain = b"the block's plaintext".to_vec();
    let key = proton_drive_sdk::crypto::CryptoGenerator::generate_session_key();
    let encrypted = proton_rpgp::Encryptor::default()
        .with_session_key(key.to_rpgp_sk().expect("key"))
        .encrypt(&plain)
        .expect("encrypt")
        .to_bytes()
        .expect("bytes");
    let (listener, url) = listen().await;
    let requests = serve_on(listener, answers(&url, &encrypted));
    let session = offline::session_at("s", &url);
    let backend = ProtonBackend::with_root(
        offline::drive(&session),
        session.token_credential.clone(),
        "user".into(),
        "volume",
        LinkId::new("root"),
    );
    let (file, revision) = (LinkId::new("file"), RevisionId::new("rev"));
    // Block 1 listed and its manifest verified already.
    backend.block_lists.seed(
        &file,
        &revision,
        vec![Listed {
            index: 1,
            hash: sha2::Sha256::digest(&encrypted).to_vec(),
            target: BlockTarget {
                bare_url: format!("{url}blob/old"),
                token: "token".into(),
                content_key: key,
            },
        }],
        listed_revision(),
        true,
    );
    let mut buf = vec![0; plain.len()];
    let read = backend
        .fetch_block_into(&file, &revision, 1, &mut buf)
        .await
        .map(|len| buf[..len].to_vec());
    if let Ok(read) = &read {
        assert_eq!(*read, plain);
    }
    let requests = requests.lock().clone();
    (read, requests)
}

/// The headers and half of `body`, then the connection closes.
fn cut(body: &[u8]) -> Vec<u8> {
    let mut answer = answer("200 OK", body);
    answer.truncate(answer.len() - body.len() / 2);
    answer
}

/// The revision's block listing of the fork's target refresh, with a
/// fresh target for block 1.
fn fresh_target(url: &str, encrypted: &[u8]) -> Vec<u8> {
    use sha2::Digest;
    let body = serde_json::json!({
        "Code": 1000,
        "Revision": {
            "ID": "rev", "CreateTime": 0, "Size": encrypted.len(), "State": 1,
            "ManifestSignature": null, "SignatureEmail": null, "XAttr": null,
            "Thumbnails": [],
            "Blocks": [{
                "Index": 1,
                "Hash": hex::encode(sha2::Sha256::digest(encrypted)),
                "BareURL": format!("{url}blob/fresh"),
                "Token": "fresh",
            }],
        },
    });
    answer("200 OK", body.to_string().as_bytes())
}

const OLD_BLOB: &str = "GET /blob/old HTTP/1.1";
const FRESH_BLOB: &str = "GET /blob/fresh HTTP/1.1";
const TARGET_REFRESH: &str = "GET /drive/v2/volumes/volume/files/file/revisions/rev?FromBlockIndex=1&PageSize=1&NoBlockUrls=0 HTTP/1.1";

/// A block whose transfer is cut off is fetched once more and read
/// (R6); the fork alone failed at once.
#[tokio::test]
async fn a_block_cut_off_on_the_way_is_fetched_once_more() {
    let (read, requests) =
        read_one_block(|_, encrypted| vec![cut(encrypted), answer("200 OK", encrypted)]).await;
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(requests, [OLD_BLOB, OLD_BLOB]);
}

/// A second cut is a failed read (`Transient`, EIO), after two
/// requests, not more.
#[tokio::test]
async fn a_block_cut_off_twice_fails() {
    let (read, requests) = read_one_block(|_, encrypted| {
        vec![cut(encrypted), cut(encrypted), answer("200 OK", encrypted)]
    })
    .await;
    assert!(matches!(read, Err(BackendError::Transient(_))), "{read:?}");
    assert_eq!(requests, [OLD_BLOB, OLD_BLOB]);
}

/// An expired target (404) is refreshed through the revision's block
/// listing and the block read from the fresh one (the fork's refresh,
/// P2), within one read of the adapter.
#[tokio::test]
async fn an_expired_block_target_is_refreshed_and_read() {
    let (read, requests) = read_one_block(|url, encrypted| {
        vec![
            answer("404 Not Found", br#"{"Code":2501,"Error":"Expired"}"#),
            fresh_target(url, encrypted),
            answer("200 OK", encrypted),
        ]
    })
    .await;
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(requests, [OLD_BLOB, TARGET_REFRESH, FRESH_BLOB]);
}

/// A fresh target that is missing too is an integrity error (EIO, the
/// block not cached), with no further request.
#[tokio::test]
async fn a_block_missing_after_its_refresh_fails() {
    let (read, requests) = read_one_block(|url, encrypted| {
        vec![
            answer("404 Not Found", b""),
            fresh_target(url, encrypted),
            answer("404 Not Found", b""),
            answer("200 OK", encrypted),
        ]
    })
    .await;
    assert!(matches!(read, Err(BackendError::Integrity(_))), "{read:?}");
    assert_eq!(requests, [OLD_BLOB, TARGET_REFRESH, FRESH_BLOB]);
}

/// Sessions made offline, for the clients' bookkeeping.
/// D146 amended: the key material the core knows reaches the fork as
/// its expectation, per node uid; the fork's `KeyMaterialChanged`
/// becomes the backend's, and the adapter reads that node again (here
/// it cannot: the server refuses) before reporting it; other results
/// pass through without a request. All zeros is unknown key material.
#[tokio::test]
async fn a_changed_key_material_is_read_again_and_reported() {
    use proton_drive_sdk::node::KeyMaterialDigest;
    let (url, requests) = serve(vec![
        answer(
            "422 Unprocessable Entity",
            br#"{"Code":2501,"Error":"gone"}"#
        );
        3
    ])
    .await;
    let session = offline::session_at("s", &url);
    let backend = ProtonBackend::with_root(
        offline::drive(&session),
        session.token_credential.clone(),
        "user".into(),
        "volume",
        LinkId::new("root"),
    );

    let seven = KeyMaterialDigest([7; 32]);
    let keys = KnownKeys::none()
        .with(&LinkId::new("a"), Some(&KeyMaterial::new(seven.to_hex())))
        .with(&LinkId::new("b"), Some(&KeyMaterial::new("not a digest")));
    let expected = backend.expected_keys(&keys);
    assert_eq!(
        expected.get(&NodeUid::from_parts("volume", "a")),
        Some(seven)
    );
    assert_eq!(expected.get(&NodeUid::from_parts("volume", "b")), None);
    assert!(backend.expected_keys(&KnownKeys::none()).is_empty());
    assert_eq!(key_material_of(&KeyMaterialDigest([0; 32])), None);
    assert_eq!(
        key_material_of(&seven),
        Some(KeyMaterial::new(seven.to_hex()))
    );

    let fork = anyhow::Error::new(KeyMaterialChanged {
        node_uid: NodeUid::from_parts("volume", "a"),
    })
    .context("creating a folder");
    let changed = classify(&fork);
    assert_eq!(
        changed,
        BackendError::KeyMaterialChanged {
            node: LinkId::new("a"),
            fresh: None
        }
    );

    assert_eq!(backend.with_fresh(Ok(1)).await, Ok(1));
    assert_eq!(
        backend.with_fresh::<()>(Err(BackendError::NotFound)).await,
        Err(BackendError::NotFound)
    );
    assert!(requests.lock().is_empty(), "nothing read again");
    assert_eq!(
        backend.with_fresh::<()>(Err(changed)).await,
        Err(BackendError::KeyMaterialChanged {
            node: LinkId::new("a"),
            fresh: None
        })
    );
    let requests = requests.lock().clone();
    assert!(
        requests
            .first()
            .is_some_and(|line| line.starts_with("POST /drive/v2/volumes/volume/links ")),
        "the node read again: {requests:?}"
    );
}

mod offline {
    use super::*;
    use proton_drive_sdk::proton_sdk_rs2::cache::InMemoryCacheRepository;
    use proton_drive_sdk::proton_sdk_rs2::{
        AppVersionConfiguration, PasswordMode, SessionId, UserId,
    };

    /// A session whose API is the local server at `base` (its block
    /// listing for a refreshed target, say), never Proton's.
    pub fn session_at(id: &str, base: &str) -> ProtonAPISession {
        ProtonAPISession::resume_with_options(
            SessionId::new(id.to_owned()),
            "user",
            UserId::new("user-id".to_owned()),
            "access".to_owned(),
            "refresh".to_owned(),
            Vec::new(),
            false,
            PasswordMode::Single,
            AppVersionConfiguration::new("pdmount-test", 0, 0, 1),
            Arc::new(InMemoryCacheRepository::new()),
            proton_drive_sdk::proton_sdk_rs2::client::ProtonClientOptions {
                base_url: Some(base.parse().expect("uri")),
                ..Default::default()
            },
        )
    }

    /// A session with id `id` that never reaches a server.
    pub fn session(id: &str) -> ProtonAPISession {
        ProtonAPISession::resume(
            SessionId::new(id.to_owned()),
            "user",
            UserId::new("user-id".to_owned()),
            "access".to_owned(),
            "refresh".to_owned(),
            Vec::new(),
            false,
            PasswordMode::Single,
            AppVersionConfiguration::new("pdmount-test", 0, 0, 1),
            Arc::new(InMemoryCacheRepository::new()),
        )
    }

    /// The Photos clients of `session`, their Photos volume found.
    pub fn photos(session: &ProtonAPISession) -> PhotosClients {
        let photos = PhotosClients::new(session, None, |client| client).expect("clients");
        photos
            .ready
            .set(PhotosVolume {
                volume: "photos-volume".into(),
                root: LinkId::new("photos-root"),
            })
            .expect("not set yet");
        photos
    }

    pub fn drive(session: &ProtonAPISession) -> ProtonDriveClient {
        ProtonDriveClient::new(session, None).expect("drive client")
    }
}

/// A Photos call takes the drive client and credential of one session's
/// Photos clients, never My Files' client and never another session's
/// credential; a new login replaces both in one write (D119).
#[tokio::test]
async fn a_photos_call_uses_one_sessions_photos_clients() {
    let (a, b) = (offline::session("a"), offline::session("b"));
    let backend = ProtonBackend::with_root(
        offline::drive(&a),
        a.token_credential.clone(),
        "user".into(),
        "volume",
        LinkId::new("root"),
    );
    let photos_tree = backend.photos_tree("photos-volume", LinkId::new("photos-root"));
    let session_of = |call: Result<(ProtonDriveClient, TokenCredential)>| {
        call.map(|(_, credential)| credential.session_id().raw().clone())
    };
    // Without Photos clients a Photos call fails: My Files' client
    // cannot read the Photos volume.
    assert!(matches!(
        photos_tree.session_for_call().await,
        Err(BackendError::Unsupported(_))
    ));
    backend.set_photos(Some(offline::photos(&a)));
    assert_eq!(
        session_of(photos_tree.session_for_call().await),
        Ok("a".into())
    );
    // A new login: its drive client, credential and Photos clients at once.
    backend.replace_session(
        offline::drive(&b),
        b.token_credential.clone(),
        Some(offline::photos(&b)),
    );
    assert_eq!(
        session_of(photos_tree.session_for_call().await),
        Ok("b".into())
    );
    assert_eq!(session_of(backend.session_for_call().await), Ok("b".into()));
    // A login whose Photos clients could not be made: Photos calls fail
    // rather than use another session's.
    backend.replace_session(offline::drive(&a), a.token_credential.clone(), None);
    assert!(photos_tree.session_for_call().await.is_err());
    assert_eq!(session_of(backend.session_for_call().await), Ok("a".into()));
}
