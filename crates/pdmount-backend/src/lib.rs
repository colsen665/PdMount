//! Storage backend interface (docs/design/03-architecture.md §3.2).
//!
//! The filesystem core talks only to [`Backend`]. Two implementations exist:
//! [`proton::ProtonBackend`] (the community SDK) and [`fake::FakeBackend`]
//! (an in-memory model of Proton Drive for tests). SDK types never cross
//! this boundary.
//!
//! # Module map
//!
//! - `lib.rs` (here): the [`Backend`] trait, [`RemoteNode`], [`BlockInfo`],
//!   [`BackendError`].
//! - `proton`: the SDK adapter: block-map memo, error classification, one
//!   token refresh and retry on 401 (docs/design/03-architecture.md §3.2, docs/sdk-patches.md).
//! - `fake`: the in-memory Proton model: clones share a drive, events,
//!   faults, latency (docs/design/15-testing-strategy.md §15.1.1; its map in `fake/mod.rs`).
//! - `block_lists`: a revision's block list, read by range (docs/design/06-read-path.md §6.1, D135).
//! - `shared`: shared-with-me: the listing, the core event stream and
//!   `ShareTree`, the backend of one share's tree (docs/design/14-cli-socket-operations.md §14.5.2, D107, D112).
//! - `photos`: the user's Photos volume and its timeline (docs/design/14-cli-socket-operations.md §14.5.4, D113).

pub mod block_lists;
pub mod fake;
pub mod photos;
pub mod proton;
pub mod shared;

use bytes::Bytes;
use std::fmt;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id_type!(
    /// Remote node id, stable across renames and moves.
    LinkId
);
id_type!(
    /// Revision id; revisions are immutable.
    RevisionId
);
id_type!(
    /// Position in the volume event stream.
    EventId
);
id_type!(
    /// Server-side hash of a node's name, used as rename precondition.
    NameHash
);
id_type!(
    /// A backend's digest of a node's key material as it last decoded it
    /// (fork P27's `key_material_digest` in hex, D146): opaque to the core,
    /// which keeps it and hands it back with a write ([`KnownKeys`]).
    KeyMaterial
);

/// The key material a write expects of the nodes it encrypts to (D146
/// amended): per node, the [`KeyMaterial`] of the decode the caller last
/// saw. The backend checks the nodes of each write that are in it (a
/// parent it creates in or moves into, the node it renames, moves or adds
/// a revision to) and fails with [`BackendError::KeyMaterialChanged`]
/// before anything is encrypted to keys that changed since; a node not in
/// it is not checked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownKeys(Vec<(LinkId, KeyMaterial)>);

impl KnownKeys {
    /// Expects nothing.
    pub fn none() -> Self {
        Self::default()
    }

    /// Adds `link`'s key material when it is known.
    pub fn insert(&mut self, link: &LinkId, key_material: Option<&KeyMaterial>) {
        if let Some(key_material) = key_material
            && self.get(link).is_none()
        {
            self.0.push((link.clone(), key_material.clone()));
        }
    }

    /// [`KnownKeys::insert`], by value.
    pub fn with(mut self, link: &LinkId, key_material: Option<&KeyMaterial>) -> Self {
        self.insert(link, key_material);
        self
    }

    /// The key material expected of `link`.
    pub fn get(&self, link: &LinkId) -> Option<&KeyMaterial> {
        self.0
            .iter()
            .find(|(known, _)| known == link)
            .map(|(_, key_material)| key_material)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&LinkId, &KeyMaterial)> {
        self.0
            .iter()
            .map(|(link, key_material)| (link, key_material))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NodeKind {
    File,
    Folder,
}

/// Metadata of a remote node, decrypted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteNode {
    pub link_id: LinkId,
    /// `None` only for the root.
    pub parent_link_id: Option<LinkId>,
    pub name: String,
    pub kind: NodeKind,
    /// Active revision; `None` for folders.
    pub active_revision: Option<RevisionId>,
    /// Plaintext size of the active revision; `None` when unknown.
    pub size: Option<u64>,
    pub mtime: Option<SystemTime>,
    /// POSIX permission bits stored by PdMount (`pdmount.mode`).
    pub mode: Option<u32>,
    pub sha1: Option<[u8; 20]>,
    pub name_hash: Option<NameHash>,
    pub trashed: bool,
    /// Signatures of the node that did not verify when it was decoded
    /// (fork P27, D132); `None` when all of them did.
    pub unverified: Option<Unverified>,
    /// The backend's digest of the node's key material at this decode
    /// (D146); `None` when the backend does not know it.
    pub key_material: Option<KeyMaterial>,
}

/// One signed part of a node's metadata (fork P27, D132).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SignaturePart {
    /// The name, signed by the name's author.
    Name,
    /// What the node's author signed on the link: the node key's
    /// passphrase, a folder's hash key (the key that a folder's content is
    /// encrypted to) and extended attributes, and a file's content key
    /// (D144).
    Key,
    /// A file's active revision: its extended attributes (mtime, size,
    /// digests), signed by the revision's signer, did not verify or did not
    /// decrypt (D144).
    Content,
}

impl SignaturePart {
    pub const ALL: [Self; 3] = [Self::Name, Self::Key, Self::Content];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Key => "key",
            Self::Content => "content",
        }
    }

    /// `name`, `key`, `content`.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "name" => Some(Self::Name),
            "key" => Some(Self::Key),
            "content" => Some(Self::Content),
            _ => None,
        }
    }

    /// The bit in a store; `Content` has the bit of the `content key` part
    /// before D144.
    fn bit(self) -> u8 {
        match self {
            Self::Name => 1,
            Self::Key => 2,
            Self::Content => 4,
        }
    }
}

/// The signatures of a node that did not verify, as the adapter decoded it
/// (D132): which parts, who claims to have signed them, and a digest of
/// what they cover, so that an accept holds only while that stays the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unverified {
    /// [`SignaturePart`] bits.
    parts: u8,
    /// The claimed signers' addresses, `anonymous` for none, comma-separated.
    pub signer: String,
    /// One `<part>:<16 hex digits>` token per failed part, space-separated
    /// ([`Unverified::of`]).
    pub digest: String,
}

impl Unverified {
    /// The failures of the node `link` named `name`, with the active
    /// revision `revision` for a file and the backend's digest of its key
    /// material `key_material` (hex), each failure with its claimed signer;
    /// `None` when there are none. Each part's token is a SHA-256 over the
    /// part, its claimed signer and what the signature covers: the name for
    /// the name; the link and its key material for the key (the node key,
    /// the passphrase's signature, a file's content key or a folder's hash
    /// key and extended attributes, as the server sent them: fork P27's
    /// `key_material_digest`, D146), so an accept holds for that key
    /// material only; the link and the active revision for the content,
    /// whose extended attributes change with each revision (D144).
    pub fn of(
        link: &LinkId,
        name: &str,
        revision: Option<&RevisionId>,
        key_material: &str,
        failed: &[(SignaturePart, Option<&str>)],
    ) -> Option<Self> {
        use sha2::Digest;
        let mut failed = failed.to_vec();
        failed.sort();
        failed.dedup_by_key(|(part, _)| *part);
        if failed.is_empty() {
            return None;
        }
        let mut parts = 0;
        let mut signers: Vec<&str> = Vec::new();
        let mut tokens = Vec::new();
        for (part, signer) in &failed {
            parts |= part.bit();
            let signer = signer.filter(|s| !s.is_empty()).unwrap_or("anonymous");
            if !signers.contains(&signer) {
                signers.push(signer);
            }
            let covered: &[&str] = match part {
                SignaturePart::Name => &[name],
                SignaturePart::Key => &[link.as_str(), key_material],
                SignaturePart::Content => &[
                    link.as_str(),
                    revision.map(RevisionId::as_str).unwrap_or_default(),
                ],
            };
            let mut hasher = sha2::Sha256::new();
            for field in ["pdmount-signature-1", part.as_str(), signer]
                .iter()
                .chain(covered)
            {
                hasher.update(field.as_bytes());
                hasher.update([0]);
            }
            let hash = hex::encode(hasher.finalize());
            tokens.push(format!("{}:{}", part.as_str(), &hash[..16]));
        }
        Some(Self {
            parts,
            signer: signers.join(", "),
            digest: tokens.join(" "),
        })
    }

    /// As stored: the part bits, the signer and the digest.
    pub fn from_stored(parts: u8, signer: String, digest: String) -> Option<Self> {
        (parts & 7 != 0).then_some(Self {
            parts: parts & 7,
            signer,
            digest,
        })
    }

    /// The part bits, for a store.
    pub fn bits(&self) -> u8 {
        self.parts
    }

    pub fn has(&self, part: SignaturePart) -> bool {
        self.parts & part.bit() != 0
    }

    /// The failed parts, in [`SignaturePart::ALL`] order.
    pub fn parts(&self) -> Vec<SignaturePart> {
        SignaturePart::ALL
            .into_iter()
            .filter(|part| self.has(*part))
            .collect()
    }

    /// Whether an accept given for `accepted` (a digest of an earlier
    /// decode) covers this one: each failed part's token is among the
    /// accepted ones. A part that verifies now needs nothing; a new part,
    /// another signer, another name, other key material (D146) or another
    /// revision's content asks again, and so does a `key` token of the form
    /// before D146 (over the link and signer only).
    pub fn covered_by(&self, accepted: &str) -> bool {
        let accepted: Vec<&str> = accepted.split_whitespace().collect();
        self.digest
            .split_whitespace()
            .all(|token| accepted.contains(&token))
    }
}

/// What [`Backend::get_nodes_checked`] found of one id.
// `Found` is the common case: boxing it would cost an allocation per node.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeLookup {
    Found(RemoteNode),
    /// The server does not return it: it does not exist, or not for this
    /// user.
    Absent,
    /// The server returns it, but its metadata cannot be decrypted (or the
    /// SDK refuses it): it exists, so what is known of it stays.
    Degraded,
}

impl NodeLookup {
    /// The node, if it was found and read.
    pub fn found(self) -> Option<RemoteNode> {
        match self {
            Self::Found(node) => Some(node),
            Self::Absent | Self::Degraded => None,
        }
    }
}

/// A folder's children as [`Backend::list_children_checked`] lists them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    /// The children that were read.
    pub children: Vec<RemoteNode>,
    /// Children the server lists but whose metadata cannot be decrypted:
    /// they exist, so what is known of them stays (D119, D132).
    pub degraded: Vec<LinkId>,
}

/// Layout of one block of a revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockInfo {
    /// 1-based block index.
    pub index: u32,
    /// Plaintext size; `None` when the revision does not declare it.
    pub plain_size: Option<u32>,
}

/// Content to upload. The size must be known up front.
#[derive(Debug, Clone)]
pub enum UploadSource {
    Bytes(Bytes),
    File(PathBuf),
}

/// Metadata sent with a new revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMeta {
    pub mtime: SystemTime,
    pub mode: Option<u32>,
    pub media_type: String,
    /// SHA-1 of the content, checked by the server-side commit when given.
    pub sha1: Option<[u8; 20]>,
}

/// One revision of a file, for tests and diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionMeta {
    pub id: RevisionId,
    pub created: SystemTime,
    pub size: Option<u64>,
    /// `None` when the uploading client did not claim a SHA-1.
    pub sha1: Option<[u8; 20]>,
    /// Client UID that uploaded the revision, when recorded.
    pub client_uid: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EventKind {
    Delete,
    Create,
    UpdateMetadata,
    UpdateContent,
}

/// One volume event. Events carry ids only; the node is fetched separately.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RemoteEvent {
    pub kind: EventKind,
    pub link_id: LinkId,
    pub parent_link_id: Option<LinkId>,
    pub trashed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventPage {
    /// Cursor to poll from next.
    pub next: EventId,
    /// More events are available immediately.
    pub more: bool,
    /// The server asks the client to re-list everything.
    pub refresh: bool,
    pub events: Vec<RemoteEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StorageInfo {
    pub used: u64,
    pub max: u64,
}

/// Account and drive identity, for `pdmount status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountInfo {
    pub username: String,
    pub root: LinkId,
}

/// Classified backend failure (docs/design/13-storage.md §13 and docs/design/appendix-a-error-mapping.md).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BackendError {
    #[error("not found")]
    NotFound,
    #[error("a node with this name already exists")]
    AlreadyExists { existing: Option<LinkId> },
    #[error("permission denied")]
    PermissionDenied,
    #[error("storage quota exceeded")]
    QuotaExceeded,
    #[error("file too large for this plan")]
    FileTooLarge,
    #[error("folder has too many children")]
    TooManyChildren,
    #[error("folder nesting too deep")]
    NestingTooDeep,
    #[error("the base revision is no longer the active revision")]
    RevisionConflict { current: Option<RevisionId> },
    #[error("the node changed since it was read")]
    NameConflict,
    #[error("the move would put a folder inside itself")]
    InvalidMove,
    #[error("rate limited")]
    RateLimited { retry_after: Option<Duration> },
    #[error("temporary failure: {0}")]
    Transient(String),
    #[error("not signed in or session expired")]
    Unauthorized,
    #[error("integrity check failed: {0}")]
    Integrity(String),
    #[error("offline: {0}")]
    Offline(String),
    #[error("not supported yet: {0}")]
    Unsupported(&'static str),
    /// A node the write encrypts to has other key material than the caller
    /// expected ([`KnownKeys`], D146 amended); nothing was written. `fresh`
    /// is the node as the backend decoded it again, when it could.
    #[error("the key material of {node} changed since it was read")]
    KeyMaterialChanged {
        node: LinkId,
        fresh: Option<Box<RemoteNode>>,
    },
    #[error("{0}")]
    Other(String),
}

impl BackendError {
    /// A failed local file operation of the backend (`context` names it). Out
    /// of descriptors is a shortage that passes, so it is `Transient`: as
    /// `Other` it parked the entry, and the entries behind it, for good.
    pub fn local_io(context: impl std::fmt::Display, error: std::io::Error) -> Self {
        use nix::errno::Errno;
        let message = format!("{context}: {error}");
        match error.raw_os_error().map(Errno::from_raw) {
            Some(Errno::EMFILE | Errno::ENFILE) => Self::Transient(message),
            _ => Self::Other(message),
        }
    }

    /// Whether repeating the operation later may succeed.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::RateLimited { .. } | Self::Transient(_) | Self::Offline(_)
        )
    }

    /// No connection or no session: the operation is not at fault and
    /// succeeds once the drive is reachable again.
    pub fn is_unreachable(&self) -> bool {
        matches!(self, Self::Offline(_) | Self::Unauthorized)
    }

    /// Neither waiting nor a new session helps: the same request fails again.
    pub fn is_permanent(&self) -> bool {
        !self.is_retryable() && !self.is_unreachable()
    }

    /// Permanent failures that no retry can fix and that need the user (quota,
    /// plan limits, permissions): no point in trying again before parking.
    pub fn needs_the_user(&self) -> bool {
        matches!(
            self,
            Self::QuotaExceeded
                | Self::FileTooLarge
                | Self::Unsupported(_)
                | Self::PermissionDenied
                | Self::TooManyChildren
                | Self::NestingTooDeep
        )
    }
}

pub type Result<T> = std::result::Result<T, BackendError>;

/// The largest plaintext block Proton Drive stores (and PdMount uploads).
pub const MAX_BLOCK_BYTES: usize = 4 << 20;

/// Operations PdMount needs from Proton Drive "My Files".
///
/// The four writes that encrypt to a node's keys (`upload_new`,
/// `upload_revision`, `create_folder`, `rename`) are implemented in their
/// `_with_keys` form, which checks the nodes it uses against the key
/// material the caller knows ([`KnownKeys`], D146 amended); the plain form
/// expects nothing (tests, probes, tools). A wrapper forwards the
/// `_with_keys` form, so the check reaches the backend.
#[async_trait::async_trait]
pub trait Backend: Send + Sync + 'static {
    /// Account name and My Files root.
    async fn account(&self) -> Result<AccountInfo>;

    /// Plaintext block size of uploads: revisions uploaded by PdMount are
    /// split into blocks of this size, last one shorter. The block cache is
    /// seeded with that layout after an upload.
    fn upload_block_size(&self) -> u64 {
        4 << 20
    }

    /// The My Files root folder.
    async fn root(&self) -> Result<RemoteNode>;

    /// All children of a folder (paginated internally). Trashed children
    /// are not listed.
    async fn list_children(&self, folder: &LinkId) -> Result<Vec<RemoteNode>>;

    /// [`Backend::list_children`] naming the children the server lists but
    /// whose metadata cannot be read ([`Listing::degraded`]), which
    /// `list_children` leaves out. A caller that drops what it knows of a
    /// child missing from a listing uses this, so a node that does not
    /// decrypt never removes anything (D119, D132). Wrappers forward it; the
    /// default knows no degraded nodes.
    async fn list_children_checked(&self, folder: &LinkId) -> Result<Listing> {
        Ok(Listing {
            children: self.list_children(folder).await?,
            degraded: Vec::new(),
        })
    }

    /// Nodes by id, in request order; `None` for ids that do not exist.
    async fn get_nodes(&self, ids: &[LinkId]) -> Result<Vec<Option<RemoteNode>>>;

    /// [`Backend::get_nodes`] telling an id the server does not return
    /// ([`NodeLookup::Absent`]) from one it returns but whose metadata
    /// cannot be read ([`NodeLookup::Degraded`]), which `get_nodes` reports
    /// as `None` alike. A caller that drops what it knows of a node on
    /// "absent" uses this, so a decryption failure, or a name the owner
    /// made unreadable, never removes anything (D119). Wrappers forward it;
    /// the default knows no degraded nodes.
    async fn get_nodes_checked(&self, ids: &[LinkId]) -> Result<Vec<NodeLookup>> {
        Ok(self
            .get_nodes(ids)
            .await?
            .into_iter()
            .map(|node| node.map_or(NodeLookup::Absent, NodeLookup::Found))
            .collect())
    }

    /// Block layout of a revision.
    async fn blocks(&self, file: &LinkId, revision: &RevisionId) -> Result<Vec<BlockInfo>>;

    /// One step of the metadata requests that a following
    /// [`Backend::fetch_block_into`] of the block would make, at most one page
    /// of the block listing with the storage URLs: the block's own page,
    /// else one the manifest still lacks; once every hash is known, the
    /// manifest's verification too. A listing of one page takes one call, a
    /// longer one a call per page; a block [`Backend::block_located`] takes
    /// none. For background work, whose metadata requests belong in a turn,
    /// one call per turn, and its download after it (D153, D155). No
    /// default: a wrapper that forgot to forward it would move the listing
    /// out of the turn unnoticed.
    async fn locate_block(&self, file: &LinkId, revision: &RevisionId, index: u32) -> Result<()>;

    /// Whether a [`Backend::fetch_block_into`] of the block would make no
    /// metadata request, now and after a short wait for its download slot:
    /// its storage target listed less than 8 of its 10 minutes ago and the
    /// revision's manifest verified. Makes no request and never waits, so
    /// background work asks it before it takes a turn for
    /// [`Backend::locate_block`] (D155). No default, for the same reason.
    fn block_located(&self, file: &LinkId, revision: &RevisionId, index: u32) -> bool;

    /// Verified plaintext of one block (1-based index) into `buf`, returning
    /// the block's length. A block longer than `buf` is an
    /// [`BackendError::Integrity`] error. The block cache reads through
    /// this, so every backend and wrapper implements it.
    async fn fetch_block_into(
        &self,
        file: &LinkId,
        revision: &RevisionId,
        index: u32,
        buf: &mut [u8],
    ) -> Result<usize>;

    /// [`Backend::fetch_block_into`] into a new buffer (probes and tests).
    async fn fetch_block(&self, file: &LinkId, revision: &RevisionId, index: u32) -> Result<Bytes> {
        let mut buf = vec![0; MAX_BLOCK_BYTES];
        let len = self
            .fetch_block_into(file, revision, index, &mut buf)
            .await?;
        buf.truncate(len);
        Ok(Bytes::from(buf))
    }

    /// Creates a file with its first revision.
    async fn upload_new(
        &self,
        parent: &LinkId,
        name: &str,
        source: UploadSource,
        meta: FileMeta,
    ) -> Result<(LinkId, RevisionId)> {
        self.upload_new_with_keys(parent, name, source, meta, &KnownKeys::none())
            .await
    }

    /// [`Backend::upload_new`], checking `parent` against `keys` (D146
    /// amended).
    async fn upload_new_with_keys(
        &self,
        parent: &LinkId,
        name: &str,
        source: UploadSource,
        meta: FileMeta,
        keys: &KnownKeys,
    ) -> Result<(LinkId, RevisionId)>;

    /// Adds a revision on top of `base`. Fails with
    /// [`BackendError::RevisionConflict`] when `base` is no longer active.
    async fn upload_revision(
        &self,
        file: &LinkId,
        base: &RevisionId,
        source: UploadSource,
        meta: FileMeta,
    ) -> Result<RevisionId> {
        self.upload_revision_with_keys(file, base, source, meta, &KnownKeys::none())
            .await
    }

    /// [`Backend::upload_revision`], checking `file` against `keys`.
    async fn upload_revision_with_keys(
        &self,
        file: &LinkId,
        base: &RevisionId,
        source: UploadSource,
        meta: FileMeta,
        keys: &KnownKeys,
    ) -> Result<RevisionId>;

    async fn create_folder(
        &self,
        parent: &LinkId,
        name: &str,
        mtime: SystemTime,
    ) -> Result<LinkId> {
        self.create_folder_with_keys(parent, name, mtime, &KnownKeys::none())
            .await
    }

    /// [`Backend::create_folder`], checking `parent` against `keys`.
    async fn create_folder_with_keys(
        &self,
        parent: &LinkId,
        name: &str,
        mtime: SystemTime,
        keys: &KnownKeys,
    ) -> Result<LinkId>;

    /// Renames and/or moves a node. With `expected`, fails with
    /// [`BackendError::NameConflict`] when the current name hash differs.
    async fn rename(
        &self,
        node: &LinkId,
        new_parent: Option<&LinkId>,
        new_name: &str,
        expected: Option<&NameHash>,
    ) -> Result<()> {
        self.rename_with_keys(node, new_parent, new_name, expected, &KnownKeys::none())
            .await
    }

    /// [`Backend::rename`], checking the node and the folder it ends up in
    /// (`new_parent`, or its own) against `keys`.
    async fn rename_with_keys(
        &self,
        node: &LinkId,
        new_parent: Option<&LinkId>,
        new_name: &str,
        expected: Option<&NameHash>,
        keys: &KnownKeys,
    ) -> Result<()>;

    /// Moves nodes to the trash; one result per node, in request order.
    async fn trash(&self, nodes: &[LinkId]) -> Result<Vec<Result<()>>>;

    /// Revisions of a file, oldest first.
    async fn revisions(&self, _file: &LinkId) -> Result<Vec<RevisionMeta>> {
        Err(BackendError::Unsupported("revision list"))
    }

    async fn latest_event_id(&self) -> Result<EventId>;

    async fn poll_events(&self, since: &EventId) -> Result<EventPage>;

    async fn storage_info(&self) -> Result<StorageInfo>;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key-material digest, as the backend gives it in hex.
    const KEYS: &str = "1111111111111111111111111111111111111111111111111111111111111111";

    #[test]
    fn running_out_of_descriptors_is_retryable() {
        let emfile = BackendError::local_io("open", std::io::Error::from_raw_os_error(24));
        assert!(emfile.is_retryable(), "{emfile}");
        let missing =
            BackendError::local_io("open", std::io::Error::from(std::io::ErrorKind::NotFound));
        assert!(matches!(missing, BackendError::Other(_)));
    }

    /// D132: the digest follows each part's signer and covered data, and an
    /// accept covers the same failures or fewer, not new ones.
    #[test]
    fn an_unverified_digest_covers_the_same_failures_or_fewer() {
        let link = LinkId::new("l1");
        assert!(Unverified::of(&link, "a", None, KEYS, &[]).is_none());
        let both = Unverified::of(
            &link,
            "a",
            None,
            KEYS,
            &[
                (SignaturePart::Key, Some("x@example.test")),
                (SignaturePart::Name, None),
            ],
        )
        .expect("failures");
        assert_eq!(both.parts(), [SignaturePart::Name, SignaturePart::Key]);
        assert_eq!(both.signer, "anonymous, x@example.test");
        assert!(both.digest.starts_with("name:"), "{}", both.digest);
        let key = Unverified::of(
            &link,
            "a",
            None,
            KEYS,
            &[(SignaturePart::Key, Some("x@example.test"))],
        )
        .expect("failure");
        assert!(key.covered_by(&both.digest), "fewer failures stay accepted");
        assert!(!both.covered_by(&key.digest), "a new part asks again");
        let renamed = Unverified::of(&link, "b", None, KEYS, &[(SignaturePart::Name, None)])
            .expect("failure");
        let named = Unverified::of(&link, "a", None, KEYS, &[(SignaturePart::Name, None)])
            .expect("failure");
        assert!(
            !renamed.covered_by(&named.digest),
            "another name asks again"
        );
        let other = Unverified::of(
            &link,
            "a",
            None,
            KEYS,
            &[(SignaturePart::Key, Some("y@example.test"))],
        )
        .expect("failure");
        assert!(!other.covered_by(&both.digest), "another signer asks again");
        let stored = Unverified::from_stored(both.bits(), both.signer.clone(), both.digest.clone());
        assert_eq!(stored.as_ref(), Some(&both));
        assert_eq!(
            Unverified::from_stored(0, String::new(), String::new()),
            None
        );
    }

    /// D144: the content's token covers the link and the active revision,
    /// so an accept holds for one revision; the key's covers the link only.
    #[test]
    fn a_content_digest_follows_the_active_revision() {
        let link = LinkId::new("l1");
        let (r1, r2) = (RevisionId::new("r1"), RevisionId::new("r2"));
        let content = |revision: &RevisionId| {
            Unverified::of(
                &link,
                "a",
                Some(revision),
                KEYS,
                &[(SignaturePart::Content, Some("x@example.test"))],
            )
            .expect("failure")
        };
        let first = content(&r1);
        assert_eq!(first.parts(), [SignaturePart::Content]);
        assert!(first.digest.starts_with("content:"), "{}", first.digest);
        assert_eq!(first, content(&r1), "the same revision, the same digest");
        assert!(
            !content(&r2).covered_by(&first.digest),
            "a new revision asks again"
        );
        let key = |revision: &RevisionId| {
            Unverified::of(
                &link,
                "a",
                Some(revision),
                KEYS,
                &[(SignaturePart::Key, None)],
            )
            .expect("failure")
        };
        assert!(
            key(&r2).covered_by(&key(&r1).digest),
            "the key: the link only"
        );
        assert_eq!(
            SignaturePart::parse("content"),
            Some(SignaturePart::Content)
        );
        assert_eq!(SignaturePart::parse("content-key"), None);
    }

    /// D146: the key's token covers the link, the claimed signer and the
    /// key material, so an accept holds for that key material only: another
    /// digest asks again, a rename or a new revision does not; the name's
    /// and the content's tokens do not follow the key material. A `key`
    /// token of the form before D146 (link and signer only) asks again.
    #[test]
    fn a_key_digest_follows_the_key_material() {
        let link = LinkId::new("l1");
        let swapped = "2222222222222222222222222222222222222222222222222222222222222222";
        let (r1, r2) = (RevisionId::new("r1"), RevisionId::new("r2"));
        let key = |name: &str, revision: &RevisionId, keys: &str| {
            Unverified::of(
                &link,
                name,
                Some(revision),
                keys,
                &[(SignaturePart::Key, Some("x@example.test"))],
            )
            .expect("failure")
        };
        let accepted = key("a", &r1, KEYS);
        assert!(accepted.digest.starts_with("key:"), "{}", accepted.digest);
        assert_eq!(accepted, key("a", &r1, KEYS), "the same key material");
        assert!(
            !key("a", &r1, swapped).covered_by(&accepted.digest),
            "swapped key material asks again"
        );
        assert!(
            key("b", &r2, KEYS).covered_by(&accepted.digest),
            "a rename or a new revision keeps it"
        );

        let others = |keys: &str| {
            Unverified::of(
                &link,
                "a",
                Some(&r1),
                keys,
                &[
                    (SignaturePart::Name, Some("x@example.test")),
                    (SignaturePart::Content, Some("x@example.test")),
                ],
            )
            .expect("failures")
        };
        assert_eq!(
            others(KEYS).digest,
            others(swapped).digest,
            "the name and the content do not follow the key material"
        );

        let before_d146 = {
            use sha2::Digest;
            let mut hasher = sha2::Sha256::new();
            for field in ["pdmount-signature-1", "key", "x@example.test", "l1"] {
                hasher.update(field.as_bytes());
                hasher.update([0]);
            }
            format!("key:{}", &hex::encode(hasher.finalize())[..16])
        };
        assert!(
            !accepted.covered_by(&before_d146),
            "an accept of the old form asks again"
        );
    }
}
