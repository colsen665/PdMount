//! In-memory model of Proton Drive "My Files" for tests (docs/design/15-testing-strategy.md §15.1).
//!
//! It enforces the server rules PdMount relies on: unique names per folder,
//! the base-revision precondition of new revisions, the name-hash
//! precondition of renames, trash semantics, quota, and a paged event
//! stream with `more` and `refresh`. Clones share one drive, so two clones
//! act as two devices. One-shot failures can be injected per operation.
//!
//! [`FakeBackend::open`] persists the drive to a directory, so two daemons
//! can share one fake (`pdmount mount --backend fake:<dir>`):
//! - `snapshot.json`: the whole state as of a generation;
//! - `journal.jsonl`: one line per change after it (the nodes it touched,
//!   new events and changes, settings), appended before the call returns,
//!   so a killed daemon loses nothing; compacted into a new snapshot when
//!   it grows;
//! - `blobs/<revision>`: content; `epoch`: bumped by every compaction;
//! - `lock`: every operation holds an exclusive `flock` and first applies
//!   what other processes appended.
//!
//! Clones share one drive but can act as different clients
//! ([`FakeBackend::with_client`]): a client has a UID, and may leave out the
//! SHA-1 and the mode the way the official apps do. Tests can stop the next
//! upload, folder creation, rename or trash of a client just before its
//! commit ([`FakeBackend::pause_at`]) and switch the server's commit-time
//! checks off. For a daemon running in another process, `faults.json` in
//! the fake's directory makes calls fail as if offline or signed out, or
//! makes node fetches fail as if a node could not be decrypted.
//!
//! A network profile ([`NetProfile`]; `profile.json` in the fake's
//! directory for running daemons, [`FakeBackend::set_profile`] in memory)
//! gives every call round trips and every transfer a share of one pipe per
//! direction. The cost is slept after the fault checks and before the call
//! changes or reads the drive, outside the state lock.
//!
//! Several volumes and shares (M5.10, D110): the drive's own volume
//! ([`MAIN_VOLUME`]) holds My Files; [`FakeBackend::add_root`] adds a root
//! folder without a parent, on the drive's own volume (as a device's) or on
//! another user's volume, optionally shared with the drive's user in a
//! role ([`FakeRole`]). A handle made by [`FakeBackend::tree`] serves one
//! such tree like `ProtonBackend` does: `account` and `root` name the tree's
//! root, and `latest_event_id` and `poll_events` follow that volume's events
//! only (event ids stay absolute over all volumes). A handle acts as the
//! drive's user unless [`FakeClient::user`] names another; nodes on another
//! user's volume can be read only through a share with that user as a
//! member, and changed only as an `Editor` or `Admin`
//! ([`BackendError::PermissionDenied`] otherwise; unreachable nodes read as
//! not found). Moves between volumes are [`BackendError::InvalidMove`].
//!
//! Photos (M5.13, D113): the drive user's Photos volume ([`PHOTOS_VOLUME`])
//! has a root folder holding the photos ([`FakeBackend::add_photo`]), each
//! with a capture time, tags and, for a related photo, its main photo. The
//! [`Photos`] timeline lists them newest first, 500 per page; a handle from
//! [`FakeBackend::photos_tree`] reads them and polls their events.
//!
//! Growth is bounded for long runs (fsx, the scenario matrix): files keep
//! their last revisions (`PDMOUNT_FAKE_KEEP_REVISIONS`, default 16), the
//! most recent trashed nodes are kept, and the event and change logs are
//! trimmed, keeping absolute sequence numbers. Injected failures,
//! latency and the network's pipes stay per process.
//!
//! # Module map
//!
//! - `mod.rs` (here): [`FakeBackend`] and its `Backend` implementation,
//!   injected failures, latency and the simulated network.
//! - `state`: the drive's state (`State`), its journal records and the
//!   loading of a persisted fake (D147).
//! - `tests`: unit tests.

use crate::block_lists::{BlockLists, Listed, Page, PageSource, Revision as ListedRevision};
use crate::photos::{
    LocatedThumbnail, MAX_THUMBNAIL_BYTES, Photos, PhotosVolume, RelatedPhoto, THUMBNAIL_BATCH,
    TIMELINE_PAGE, ThumbnailRef, ThumbnailUrl, TimelineItem,
};
use crate::shared::{CorePage, DegradedShare, ShareRole, SharedEntry, SharedListing, SharedWithMe};
use crate::{
    AccountInfo, Backend, BackendError, BlockInfo, EventId, EventKind, EventPage, FileMeta,
    KeyMaterial, KnownKeys, LinkId, Listing, NameHash, NodeKind, NodeLookup, RemoteEvent,
    RemoteNode, Result, RevisionId, RevisionMeta, SignaturePart, StorageInfo, Unverified,
    UploadSource,
};
use bytes::Bytes;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sha1::Digest;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;

mod state;
use state::{State, load_state};

/// Revisions kept per file unless configured otherwise.
const DEFAULT_KEEP_REVISIONS: usize = 16;
/// Trashed nodes kept (their content stays readable, as in Proton's trash).
const KEEP_TRASHED: usize = 1024;
/// Events and changes kept; older ones are trimmed in batches.
const KEEP_EVENTS: usize = 10_000;
const KEEP_CHANGES: usize = 50_000;
/// Journal size that triggers a compaction.
const COMPACT_BYTES: u64 = 8 << 20;
/// Children per listing page, and ids per `get_nodes` batch: each costs a
/// round trip under a network profile.
const NET_PAGE: usize = 150;
/// Round trips of an upload: draft, blocks, commit.
const UPLOAD_RTTS: u32 = 3;
/// How long a thumbnail's storage token is good for, as the server's
/// (docs/sdk-patches.md, P2).
const THUMBNAIL_URL_TTL: Duration = Duration::from_secs(1800);

/// Operations of the [`Backend`] trait, for fault injection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FakeOp {
    Account,
    Root,
    ListChildren,
    GetNodes,
    Blocks,
    FetchBlock,
    UploadNew,
    UploadRevision,
    CreateFolder,
    Rename,
    Trash,
    Revisions,
    LatestEventId,
    PollEvents,
    StorageInfo,
    /// The shared-with-me listing ([`SharedWithMe`]).
    SharedWithMe,
    /// The core event stream ([`SharedWithMe`]).
    CoreEvents,
    /// The Photos volume and its timeline ([`Photos`]).
    Timeline,
    /// A photo's thumbnail: its reference or the URLs of a batch
    /// ([`Photos::thumbnail_ref`], [`Photos::locate_thumbnails`]).
    Thumbnails,
    /// A batch of thumbnail downloads ([`Photos::fetch_thumbnails`]).
    FetchThumbnails,
}

/// Who is calling: handles made by [`FakeBackend::with_client`] differ in
/// what their uploads record, like the daemon and the official apps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeClient {
    /// The account and root of an earlier online run: `account` then
    /// answers from it without a request, like `ProtonBackend::with_root`,
    /// so a daemon can start while the drive is unreachable (docs/design/09-sync-engine.md §9.6).
    pub known_account: Option<AccountInfo>,
    /// The SDK client UID (`pdmount-<device id>`); `None` for tests that
    /// do not care.
    pub uid: Option<String>,
    /// Uploads carry a SHA-1 that reads report.
    pub claims_sha1: bool,
    /// Uploads carry `pdmount.mode` (the official apps leave it out).
    pub claims_mode: bool,
    /// The user the handle acts as; `None`: the drive's user.
    pub user: Option<String>,
    /// The tree the handle serves ([`FakeBackend::tree`]); `None`: My Files.
    pub tree: Option<FakeTree>,
}

impl Default for FakeClient {
    fn default() -> Self {
        Self {
            known_account: None,
            uid: None,
            claims_sha1: true,
            claims_mode: true,
            user: None,
            tree: None,
        }
    }
}

/// The volume of My Files on every fake drive (`proton-root.json` records
/// it as the volume of a fake profile).
pub const MAIN_VOLUME: &str = "fake";

/// The volume of the drive user's Photos ([`FakeBackend::add_photo`]).
pub const PHOTOS_VOLUME: &str = "photos";

/// A member's role in a share, as the server reports it on the share's root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FakeRole {
    Viewer,
    Editor,
    Admin,
}

impl FakeRole {
    /// Whether the role may change the share's content.
    pub fn may_write(self) -> bool {
        matches!(self, Self::Editor | Self::Admin)
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "viewer" => Some(Self::Viewer),
            "editor" => Some(Self::Editor),
            "admin" => Some(Self::Admin),
            _ => None,
        }
    }
}

/// A tree a handle serves: a volume and a root folder on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FakeTree {
    pub volume: String,
    pub root: LinkId,
}

/// A volume other than [`MAIN_VOLUME`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FakeVolume {
    owner: String,
}

/// A share: a folder or a file on a volume, with its members' roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FakeShare {
    volume: String,
    root: LinkId,
    members: BTreeMap<String, FakeRole>,
    /// Creation order (the id counter at creation); orders the listing.
    #[serde(default)]
    created: u64,
}

/// What [`FakeBackend::add_root`] made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedRoot {
    pub volume: String,
    pub root: LinkId,
    /// The share with the drive's user, when the root is another user's.
    pub share: Option<String>,
}

/// An event as kept: the volume it belongs to, `None` for [`MAIN_VOLUME`]
/// (the only one events of older fakes have).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FakeEvent {
    #[serde(flatten)]
    event: RemoteEvent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    volume: Option<String>,
}

impl FakeEvent {
    fn volume(&self) -> &str {
        self.volume.as_deref().unwrap_or(MAIN_VOLUME)
    }
}

/// Where a call can be stopped, just before the server applies it (or,
/// for a listing, reads the folder).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FakePoint {
    NewBeforeCommit,
    RevisionBeforeCommit,
    CreateFolderBeforeCommit,
    RenameBeforeCommit,
    TrashBeforeCommit,
    ListBeforeRead,
}

#[derive(Debug)]
struct PauseChannels {
    reached: watch::Sender<bool>,
    release: watch::Sender<bool>,
}

/// A stopped call, as seen by the test: wait for `reached`, change the
/// drive meanwhile, then `release`.
#[derive(Debug, Clone)]
pub struct FakePause(Arc<PauseChannels>);

impl FakePause {
    /// Returns once the call is stopped at its point.
    pub async fn reached(&self) {
        let mut reached = self.0.reached.subscribe();
        let _ = reached.wait_for(|reached| *reached).await;
    }

    /// Lets the call go on (also if it has not arrived yet).
    pub fn release(&self) {
        self.0.release.send_replace(true);
    }
}

struct PendingPause {
    point: FakePoint,
    client: Option<String>,
    channels: Arc<PauseChannels>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FaultKind {
    /// Every call fails with `Offline("injected")`.
    Offline,
    /// Every call fails with `Unauthorized`.
    Unauthorized,
    /// Every node fetch (`get_nodes`) fails with an error that is not
    /// transient, as the SDK's batch did for a node under a folder that
    /// cannot be decrypted (M6.0.3 V-3); other calls go through.
    BrokenNodes,
}

/// One rule of `faults.json`, for daemons in other processes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaultRule {
    pub kind: FaultKind,
    /// Unix milliseconds; `None` = until cleared.
    #[serde(default)]
    pub until_ms: Option<u64>,
    /// Client UID the rule applies to; `None` = all clients.
    #[serde(default)]
    pub client: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct FaultFile {
    #[serde(default)]
    rules: Vec<FaultRule>,
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn read_fault_file(path: &Path) -> Vec<FaultRule> {
    match std::fs::read(path) {
        Ok(json) => serde_json::from_slice::<FaultFile>(&json)
            .map(|file| file.rules)
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "fake backend: ignoring a malformed faults.json");
                Vec::new()
            }),
        Err(_) => Vec::new(),
    }
}

/// Adds a rule to `dir/faults.json`; daemons on this fake pick it up on
/// their next call. Rules that have expired are dropped.
pub fn add_fault(dir: &Path, rule: FaultRule) -> Result<()> {
    edit_faults(dir, |rules| rules.push(rule))
}

/// Removes the rules for `client`, or all rules.
pub fn clear_faults(dir: &Path, client: Option<&str>) -> Result<()> {
    edit_faults(dir, |rules| {
        rules.retain(|rule| client.is_some_and(|uid| rule.client.as_deref() != Some(uid)));
    })
}

fn edit_faults(dir: &Path, edit: impl FnOnce(&mut Vec<FaultRule>)) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|e| io_error("create dir", e))?;
    let _lock = lock_dir(dir)?;
    let path = dir.join("faults.json");
    let mut rules = read_fault_file(&path);
    let now = unix_ms();
    rules.retain(|rule| rule.until_ms.is_none_or(|until| until > now));
    edit(&mut rules);
    let json = serde_json::to_vec(&FaultFile { rules })
        .map_err(|e| BackendError::Other(format!("fake backend: encode faults: {e}")))?;
    write_replace(&path, &json).map_err(|e| io_error("save faults", e))
}

/// A simulated network (docs/design/15-testing-strategy.md §15.1). Every call costs `rtt`, listings
/// and node batches one per 150 entries, uploads three; block transfers
/// also take `len / bandwidth` on a pipe the process's calls share.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NetProfile {
    pub rtt: Duration,
    /// Upload bandwidth; `None` is unlimited.
    pub up_bytes_per_sec: Option<u64>,
    /// Download bandwidth; `None` is unlimited.
    pub down_bytes_per_sec: Option<u64>,
}

/// `profile.json`: `{"rtt_ms":80,"up_bytes_per_sec":20000000,"down_bytes_per_sec":20000000}`.
#[derive(Debug, Default, Serialize, Deserialize)]
struct ProfileFile {
    #[serde(default)]
    rtt_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    up_bytes_per_sec: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    down_bytes_per_sec: Option<u64>,
}

fn read_profile_file(path: &Path) -> NetProfile {
    let Ok(json) = std::fs::read(path) else {
        return NetProfile::default();
    };
    match serde_json::from_slice::<ProfileFile>(&json) {
        Ok(file) => NetProfile {
            rtt: Duration::from_millis(file.rtt_ms),
            up_bytes_per_sec: file.up_bytes_per_sec.filter(|rate| *rate > 0),
            down_bytes_per_sec: file.down_bytes_per_sec.filter(|rate| *rate > 0),
        },
        Err(error) => {
            tracing::warn!(%error, "fake backend: ignoring a malformed profile.json");
            NetProfile::default()
        }
    }
}

/// The profile in `dir/profile.json`; none (no cost) without the file.
pub fn read_profile(dir: &Path) -> NetProfile {
    read_profile_file(&dir.join("profile.json"))
}

/// Writes `dir/profile.json`; daemons on this fake use it from their next
/// call.
pub fn write_profile(dir: &Path, profile: NetProfile) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|e| io_error("create dir", e))?;
    let file = ProfileFile {
        rtt_ms: profile.rtt.as_millis() as u64,
        up_bytes_per_sec: profile.up_bytes_per_sec,
        down_bytes_per_sec: profile.down_bytes_per_sec,
    };
    let json = serde_json::to_vec(&file)
        .map_err(|e| BackendError::Other(format!("fake backend: encode profile: {e}")))?;
    write_replace(&dir.join("profile.json"), &json).map_err(|e| io_error("save profile", e))
}

/// Removes `dir/profile.json`: calls cost nothing again.
pub fn clear_profile(dir: &Path) -> Result<()> {
    match std::fs::remove_file(dir.join("profile.json")) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(io_error("remove profile", error))
        }
        _ => Ok(()),
    }
}

/// The pipes of a [`NetProfile`], one per direction, shared by every handle
/// of a process: each holds the time it is busy until. Two daemons on one
/// fake each have their own.
struct Links {
    up: Mutex<tokio::time::Instant>,
    down: Mutex<tokio::time::Instant>,
    /// Block downloads and file uploads in flight over the process's
    /// handles, for tests of the session's limits (D033, D110).
    fetches: InFlight,
    /// The revisions' block lists, read by range as the adapter reads them
    /// (D135): each page listed costs a round trip.
    block_lists: BlockLists<(), ()>,
    pages_listed: AtomicUsize,
    uploads: InFlight,
    /// When each thumbnail token still good was issued, and how many were.
    thumbnail_tokens: Mutex<(u64, HashMap<String, tokio::time::Instant>)>,
}

impl Links {
    fn new() -> Self {
        let now = tokio::time::Instant::now();
        Self {
            up: Mutex::new(now),
            down: Mutex::new(now),
            fetches: InFlight::default(),
            block_lists: BlockLists::default(),
            pages_listed: AtomicUsize::new(0),
            uploads: InFlight::default(),
            thumbnail_tokens: Mutex::default(),
        }
    }
}

/// Calls of one kind in flight, and the most seen at once.
#[derive(Default)]
struct InFlight {
    now: AtomicUsize,
    peak: AtomicUsize,
}

impl InFlight {
    /// Counts a call until the guard drops.
    fn enter(&self) -> InFlightGuard<'_> {
        let now = self.now.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(now, Ordering::SeqCst);
        InFlightGuard(self)
    }

    /// The most calls in flight at once since the last take; starts over.
    fn take_peak(&self) -> usize {
        self.peak
            .swap(self.now.load(Ordering::SeqCst), Ordering::SeqCst)
    }
}

struct InFlightGuard<'a>(&'a InFlight);

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        self.0.now.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Sleeps for `len` bytes at `rate` on `link`, after the transfers that
/// reserved it before.
async fn transfer(link: &Mutex<tokio::time::Instant>, len: u64, rate: Option<u64>) {
    let Some(rate) = rate.filter(|rate| *rate > 0) else {
        return;
    };
    let took = Duration::from_secs_f64(len as f64 / rate as f64);
    let end = {
        let mut busy = link.lock();
        *busy = (*busy).max(tokio::time::Instant::now()) + took;
        *busy
    };
    tokio::time::sleep_until(end).await;
}

/// Sleeps for `count` round trips.
async fn round_trips(profile: &NetProfile, count: u32) {
    if !profile.rtt.is_zero() && count > 0 {
        tokio::time::sleep(profile.rtt * count).await;
    }
}

/// Round trips for `entries` listed or fetched in pages.
fn pages(entries: usize) -> u32 {
    entries.div_ceil(NET_PAGE).max(1) as u32
}

/// The block pages of one revision of the fake (D135): a round trip per
/// page, the blocks' hashes made up, nothing to verify.
struct FakePages<'a> {
    fake: &'a FakeBackend,
    file: &'a LinkId,
    revision: &'a RevisionId,
}

#[async_trait::async_trait]
impl PageSource for FakePages<'_> {
    type Target = ();
    type Meta = ();

    async fn page(&self, from: u32, size: u32) -> Result<Page<(), ()>> {
        self.fake.delay().await;
        self.fake.enter(FakeOp::Blocks, 1).await?;
        let listed = &self.fake.links.pages_listed;
        listed.fetch_add(1, Ordering::SeqCst);
        let count = self.fake.block_count(self.file, self.revision)?;
        let end = from.saturating_add(size).min(count + 1);
        Ok(Page {
            blocks: (from..end.max(from))
                .map(|index| Listed {
                    index,
                    hash: index.to_le_bytes().to_vec(),
                    target: (),
                })
                .collect(),
            meta: (),
        })
    }

    async fn verify(&self, _: &(), _: &[&[u8]]) -> Result<()> {
        Ok(())
    }
}

/// A remote change applied by the fake, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FakeChange {
    CreatedFile { link: LinkId, name: String },
    CreatedFolder { link: LinkId, name: String },
    NewRevision { link: LinkId, revision: RevisionId },
    Renamed { link: LinkId, name: String },
    Trashed { link: LinkId },
}

/// The signer a signature that does not verify claims; `None`: anonymous.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ClaimedSigner {
    signer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Revision {
    id: RevisionId,
    size: u64,
    sha1: [u8; 20],
    mtime: SystemTime,
    mode: Option<u32>,
    /// The uploading client's UID, when it had one.
    #[serde(default)]
    client_uid: Option<String>,
    /// Whether the uploader claimed the SHA-1 (the official apps may not).
    #[serde(default = "yes")]
    sha1_claimed: bool,
    /// Creation order (the id counter at creation).
    #[serde(default)]
    seq: u64,
    /// Extended attributes whose signature "does not verify"
    /// ([`FakeBackend::set_unverified`] of [`SignaturePart::Content`], D144),
    /// with the signer they claim; a new revision has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unverified: Option<ClaimedSigner>,
    /// Held in memory by in-memory fakes; persisted fakes read
    /// `blobs/<id>` instead.
    #[serde(skip)]
    content: Option<Bytes>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Node {
    link: LinkId,
    parent: Option<LinkId>,
    name: String,
    kind: NodeKind,
    trashed: bool,
    folder_mtime: Option<SystemTime>,
    revisions: Vec<Revision>,
    /// Generation of the trashing, for retention.
    #[serde(default)]
    trashed_at: u64,
    /// The volume of a root folder other than My Files'
    /// ([`FakeBackend::add_root`]); `None` everywhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    volume: Option<String>,
    /// A photo's timeline fields ([`FakeBackend::add_photo`]); `None`
    /// everywhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    photo: Option<FakePhoto>,
    /// Signatures of the link that "do not verify"
    /// ([`FakeBackend::set_unverified`]): the part (`name`, `key`) and its
    /// claimed signer. The content's is on the revision (D144).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    unverified: BTreeMap<String, Option<String>>,
    /// How many times the node's key material was swapped
    /// ([`FakeBackend::rekey`]): with the link, what the fake's digest of
    /// its key material covers (D146).
    #[serde(default, skip_serializing_if = "is_zero")]
    keys: u64,
}

/// What the timeline knows of a photo (M5.13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FakePhoto {
    capture_time: i64,
    #[serde(default)]
    tags: Vec<u8>,
    /// The main photo of a related one (a Live Photo's video).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    main: Option<LinkId>,
    /// Its 512 px thumbnail (M5.13b); `None`: it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thumbnail: Option<FakeThumbnail>,
}

/// A photo's thumbnail on the fake (M5.13b, D115): a lossless WebP of one
/// colour, made from these fields when it is asked for, so the drive's
/// files stay small. Its digest is that of the bytes as the uploader made
/// them; the faults change what the server sends or what was signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FakeThumbnail {
    pub width: u32,
    pub height: u32,
    /// The server sends other bytes than those the manifest signs.
    #[serde(default)]
    pub tampered: bool,
    /// What was signed is no WebP.
    #[serde(default)]
    pub not_webp: bool,
}

impl FakeThumbnail {
    /// What `pdmount fake photo add|seed` give a photo: 512 x 384, the long
    /// side of Proton's thumbnail.
    pub const DEFAULT: Self = Self {
        width: 512,
        height: 384,
        tampered: false,
        not_webp: false,
    };

    /// The bytes as the uploader made and signed them; the colour comes
    /// from `seed` (the photo's link), so photos tell apart.
    pub fn signed_bytes(&self, seed: &str) -> Vec<u8> {
        if self.not_webp {
            return format!("not a WebP: {seed}").into_bytes();
        }
        let colour = sha2::Sha256::digest(seed.as_bytes());
        let pixels = (self.width as usize) * (self.height as usize);
        let rgb: Vec<u8> = std::iter::repeat_n([colour[0], colour[1], colour[2]], pixels)
            .flatten()
            .collect();
        let mut out = Vec::new();
        image_webp::WebPEncoder::new(&mut out)
            .encode(&rgb, self.width, self.height, image_webp::ColorType::Rgb8)
            .expect("a WebP of one colour encodes");
        out
    }

    /// What the server sends.
    fn served_bytes(&self, seed: &str) -> Vec<u8> {
        let mut bytes = self.signed_bytes(seed);
        if self.tampered {
            match bytes.last_mut() {
                Some(last) => *last ^= 0xff,
                None => bytes.push(0),
            }
        }
        bytes
    }
}

impl Node {
    fn active(&self) -> Option<&Revision> {
        self.revisions.last()
    }

    fn revision(&self, id: &RevisionId) -> Result<&Revision> {
        self.revisions
            .iter()
            .find(|r| &r.id == id)
            .ok_or(BackendError::NotFound)
    }

    fn to_remote(&self) -> RemoteNode {
        let active = self.active();
        RemoteNode {
            link_id: self.link.clone(),
            parent_link_id: self.parent.clone(),
            name: self.name.clone(),
            kind: self.kind,
            active_revision: active.map(|r| r.id.clone()),
            size: active.map(|r| r.size),
            mtime: active.map(|r| r.mtime).or(self.folder_mtime),
            mode: active.and_then(|r| r.mode),
            sha1: active.filter(|r| r.sha1_claimed).map(|r| r.sha1),
            name_hash: Some(name_hash(&self.name)),
            trashed: self.trashed,
            unverified: self.unverified(),
            key_material: Some(KeyMaterial::new(self.key_material())),
        }
    }

    /// The failed signatures as the adapter reports them (D132, D144): the
    /// link's, and the content's of the active revision.
    fn unverified(&self) -> Option<Unverified> {
        let active = self.active();
        let failed: Vec<(SignaturePart, Option<&str>)> = self
            .unverified
            .iter()
            .filter_map(|(part, signer)| Some((SignaturePart::parse(part)?, signer.as_deref())))
            .chain(active.and_then(|revision| {
                let claimed = revision.unverified.as_ref()?;
                Some((SignaturePart::Content, claimed.signer.as_deref()))
            }))
            .collect();
        if failed.is_empty() {
            return None;
        }
        Unverified::of(
            &self.link,
            &self.name,
            active.map(|revision| &revision.id),
            &self.key_material(),
            &failed,
        )
    }

    /// The fake's digest of the node's key material, in hex, as the fork's
    /// `key_material_digest` (P27, D146): it follows a swap of the keys
    /// ([`FakeBackend::rekey`]), not the name, the parent or the revisions.
    fn key_material(&self) -> String {
        let mut hasher = sha2::Sha256::new();
        hasher.update(b"pdmount-fake/node-key-material/v1\0");
        hasher.update(self.link.as_str().as_bytes());
        hasher.update([0, self.kind as u8]);
        hasher.update(self.keys.to_be_bytes());
        hex::encode(hasher.finalize())
    }
}

fn yes() -> bool {
    true
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

fn name_hash(name: &str) -> NameHash {
    NameHash::new(format!("fake:{name}"))
}

fn io_error(context: &str, error: std::io::Error) -> BackendError {
    BackendError::local_io(format_args!("fake backend: {context}"), error)
}

/// A block's bytes as located under the lock, read after it is released.
enum BlockRead {
    Memory(Bytes),
    Blob { path: PathBuf, start: u64, len: u64 },
}

impl BlockRead {
    fn len(&self) -> u64 {
        match self {
            BlockRead::Memory(bytes) => bytes.len() as u64,
            BlockRead::Blob { len, .. } => *len,
        }
    }
}

fn read_blob(path: &Path, start: u64, len: u64) -> Result<Bytes> {
    let mut file = std::fs::File::open(path).map_err(|e| io_error("open blob", e))?;
    file.seek(SeekFrom::Start(start))
        .map_err(|e| io_error("seek blob", e))?;
    let mut out = Vec::with_capacity(len as usize);
    file.take(len)
        .read_to_end(&mut out)
        .map_err(|e| io_error("read blob", e))?;
    Ok(Bytes::from(out))
}

/// Replaces `path` atomically (a killed process leaves the old content).
fn write_replace(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(data)?;
    drop(file);
    std::fs::rename(&tmp, path)
}

/// Exclusive lock on a persisted fake, held for one operation.
fn lock_dir(dir: &Path) -> Result<nix::fcntl::Flock<std::fs::File>> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lock"))
        .map_err(|e| io_error("open lock", e))?;
    nix::fcntl::Flock::lock(file, nix::fcntl::FlockArg::LockExclusive)
        .map_err(|(_, errno)| io_error("lock", errno.into()))
}

enum StagedContent {
    Memory(Bytes),
    /// A temporary file in `blobs/`, renamed to the revision id on commit.
    Blob(PathBuf),
}

/// Upload content, read before the drive is locked.
struct Staged {
    size: u64,
    sha1: [u8; 20],
    content: Option<StagedContent>,
}

impl Drop for Staged {
    /// Removes a temporary blob that was never committed.
    fn drop(&mut self) {
        if let Some(StagedContent::Blob(tmp)) = &self.content {
            let _ = std::fs::remove_file(tmp);
        }
    }
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// In-memory Proton Drive. `Clone` shares the drive.
#[derive(Clone)]
pub struct FakeBackend {
    state: Arc<Mutex<State>>,
    client: Arc<FakeClient>,
    links: Arc<Links>,
}

impl Default for FakeBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeBackend {
    const DEFAULT_BLOCK_SIZE: usize = 4 << 20;

    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(State::empty())),
            client: Arc::default(),
            links: Arc::new(Links::new()),
        }
    }

    /// A handle on the same drive that acts as another client.
    pub fn with_client(&self, client: FakeClient) -> Self {
        Self {
            state: Arc::clone(&self.state),
            client: Arc::new(client),
            links: Arc::clone(&self.links),
        }
    }

    /// Opens the fake persisted in `dir`, creating an empty drive there if
    /// needed, with the network profile of `dir/profile.json`.
    /// `PDMOUNT_FAKE_KEEP_REVISIONS` sets how many revisions files keep.
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir.join("blobs")).map_err(|e| io_error("create dir", e))?;
        let _lock = lock_dir(dir)?;
        let mut state = load_state(dir)?;
        if !dir.join("snapshot.json").exists() {
            // New: start the snapshot and journal.
            state.compact()?;
        }
        if let Some(keep) = std::env::var("PDMOUNT_FAKE_KEEP_REVISIONS")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|keep| *keep > 0 && *keep != state.keep_revisions)
        {
            state.keep_revisions = keep;
            state.delta.meta = true;
            state.finish()?;
        }
        state.check_profile_file();
        Ok(Self {
            state: Arc::new(Mutex::new(state)),
            client: Arc::default(),
            links: Arc::new(Links::new()),
        })
    }

    /// Makes the next call of `op` fail with `error` (one-shot, FIFO).
    pub fn inject_failure(&self, op: FakeOp, error: BackendError) {
        self.state.lock().faults.push_back((op, error));
    }

    /// Makes the next rename that succeeds fail afterwards with `error`, as
    /// a request whose reply was lost: the drive has the new name, the
    /// caller sees the error (one-shot, FIFO). In this process only.
    pub fn lose_rename_reply(&self, error: BackendError) {
        self.state.lock().lost_rename_replies.push_back(error);
    }

    /// Makes `link`'s metadata unreadable, as a node whose name or keys the
    /// SDK cannot decrypt (D119): `get_nodes` answers `None` for it, as for
    /// a node that does not exist, `get_nodes_checked` tells it apart
    /// (`Degraded`), a folder listing leaves it out and
    /// `list_children_checked` names it degraded (D132), and the
    /// shared-with-me listing names a share whose root it is as degraded.
    /// In this process only.
    pub fn set_degraded(&self, link: &LinkId, degraded: bool) {
        let mut state = self.state.lock();
        if degraded {
            state.degraded.insert(link.clone());
        } else {
            state.degraded.remove(link);
        }
    }

    /// Marks one signature of `link` as one that does not verify (fork
    /// P27, D132), claimed by `signer` (`None`: anonymous), or with
    /// `failed = false` as one that does; persisted, and announced with an
    /// event as a change of the node's metadata. A rename by a client signs
    /// the new name, which then verifies. [`SignaturePart::Content`] marks
    /// the file's active revision (D144): a new revision is signed by its
    /// uploader and verifies; a folder has no content to mark.
    pub fn set_unverified(
        &self,
        link: &LinkId,
        part: SignaturePart,
        failed: bool,
        signer: Option<&str>,
    ) -> Result<()> {
        self.with_state(|s| {
            if s.node(link)?.active().is_none() && part == SignaturePart::Content {
                return Err(BackendError::Other(format!(
                    "{link} has no content to mark"
                )));
            }
            s.update_node(link, |entry| {
                if part == SignaturePart::Content {
                    if let Some(active) = entry.revisions.last_mut() {
                        active.unverified = failed.then(|| ClaimedSigner {
                            signer: signer.map(str::to_owned),
                        });
                    }
                } else if failed {
                    entry
                        .unverified
                        .insert(part.as_str().to_owned(), signer.map(str::to_owned));
                } else {
                    entry.unverified.remove(part.as_str());
                }
            });
            s.touch(link);
            s.push_event(EventKind::UpdateMetadata, link);
            Ok(())
        })
    }

    /// The fake's digest of `link`'s key material (D146), for tests.
    #[cfg(test)]
    fn key_material_of(&self, link: &LinkId) -> String {
        self.state.lock().nodes[link].key_material()
    }

    /// Swaps `link`'s key material, as a server that replaces the node key
    /// (and a file's content key or a folder's hash key) with new signatures
    /// under the same claimed signers (D132's key-swap gap, D146): the marks
    /// of [`FakeBackend::set_unverified`] stay, and the fake's digest of
    /// the key material, which the `key` part's digest covers, changes.
    /// Persisted, and announced with an event as a change of the node's
    /// metadata.
    pub fn rekey(&self, link: &LinkId) -> Result<()> {
        self.rekey_with(link, true)
    }

    /// [`FakeBackend::rekey`] without an event, as a server that swaps the
    /// keys and tells no client (D146 amended): a daemon sees it at its
    /// next listing of the node, or when a write that expects the old key
    /// material fails ([`BackendError::KeyMaterialChanged`]).
    pub fn rekey_quietly(&self, link: &LinkId) -> Result<()> {
        self.rekey_with(link, false)
    }

    fn rekey_with(&self, link: &LinkId, event: bool) -> Result<()> {
        self.with_state(|s| {
            s.node(link)?;
            s.update_node(link, |entry| entry.keys += 1);
            s.touch(link);
            if event {
                s.push_event(EventKind::UpdateMetadata, link);
            }
            Ok(())
        })
    }

    /// Makes the next event poll of My Files' volume answer `refresh = true`.
    pub fn request_refresh(&self) {
        self.request_volume_refresh(MAIN_VOLUME);
    }

    /// Makes the next event poll of `volume` answer `refresh = true`.
    pub fn request_volume_refresh(&self, volume: &str) {
        self.state.lock().refresh_pending.insert(volume.to_owned());
    }

    /// A handle on the same drive that serves the tree with root `root` on
    /// `volume` (see the module doc).
    pub fn tree(&self, volume: &str, root: LinkId) -> Self {
        let mut client = (*self.client).clone();
        client.tree = Some(FakeTree {
            volume: volume.to_owned(),
            root,
        });
        self.with_client(client)
    }

    /// The volume this handle's events come from.
    fn volume(&self) -> &str {
        self.client
            .tree
            .as_ref()
            .map_or(MAIN_VOLUME, |tree| tree.volume.as_str())
    }

    /// Adds a root folder named `name` without a parent: with `owner`
    /// `None` (or the drive's user) on the drive's own volume, like a
    /// device's root; otherwise on `owner`'s volume, made at its first use,
    /// and shared with the drive's user as `role` when one is given.
    pub fn add_root(
        &self,
        name: &str,
        owner: Option<&str>,
        role: Option<FakeRole>,
    ) -> Result<AddedRoot> {
        self.with_state(|s| {
            let owner = owner
                .filter(|owner| *owner != s.username)
                .map(str::to_owned);
            let volume = match &owner {
                None => MAIN_VOLUME.to_owned(),
                Some(owner) => match s.volumes.iter().find(|(_, v)| &v.owner == owner) {
                    Some((id, _)) => id.clone(),
                    None => {
                        let id = s.new_id("vol-");
                        s.volumes.insert(
                            id.clone(),
                            FakeVolume {
                                owner: owner.clone(),
                            },
                        );
                        s.delta.volumes.insert(id.clone());
                        id
                    }
                },
            };
            let link = LinkId::new(s.new_id("link-"));
            s.put_node(Node {
                link: link.clone(),
                parent: None,
                name: name.to_owned(),
                kind: NodeKind::Folder,
                trashed: false,
                folder_mtime: Some(SystemTime::now()),
                revisions: Vec::new(),
                trashed_at: 0,
                volume: (volume != MAIN_VOLUME).then(|| volume.clone()),
                photo: None,
                unverified: BTreeMap::new(),
                keys: 0,
            });
            s.touch(&link);
            s.push_event(EventKind::Create, &link);
            let share = role.map(|role| s.add_share(&volume, &link, role));
            Ok(AddedRoot {
                volume,
                root: link,
                share,
            })
        })
    }

    /// Adds a file named `name` with `content` on `owner`'s volume, in a
    /// folder of its own that is not shared, and shares the file alone with
    /// the drive's user as `role` (a shared single file, M5.12).
    pub async fn add_shared_file(
        &self,
        name: &str,
        content: &[u8],
        owner: &str,
        role: FakeRole,
    ) -> Result<AddedRoot> {
        let holder = self.add_root(&format!("holder of {name}"), Some(owner), None)?;
        let as_owner = self.with_client(FakeClient {
            user: Some(owner.to_owned()),
            ..FakeClient::default()
        });
        let meta = FileMeta {
            mtime: SystemTime::now(),
            mode: Some(0o644),
            media_type: "application/octet-stream".into(),
            sha1: None,
        };
        let source = UploadSource::Bytes(Bytes::copy_from_slice(content));
        let (link, _) = as_owner
            .upload_new(&holder.root, name, source, meta)
            .await?;
        let volume = holder.volume;
        let share = self.with_state(|s| Ok(s.add_share(&volume, &link, role)))?;
        Ok(AddedRoot {
            volume,
            root: link,
            share: Some(share),
        })
    }

    /// Sends one `DriveShareRefresh` on the core event stream: a Shared
    /// mount polling it reads the listing again (M5.12). Changes to shares
    /// send none by themselves, so a test decides when the signal comes.
    pub fn core_signal(&self) -> Result<()> {
        self.with_state(|s| {
            s.core_events += 1;
            s.delta.meta = true;
            Ok(())
        })
    }

    /// Gives `user` the role `role` in `share`, or with `None` removes the
    /// membership.
    pub fn set_member_role(&self, share: &str, user: &str, role: Option<FakeRole>) -> Result<()> {
        self.with_state(|s| {
            let entry = s.shares.get_mut(share).ok_or(BackendError::NotFound)?;
            match role {
                Some(role) => entry.members.insert(user.to_owned(), role),
                None => entry.members.remove(user),
            };
            s.delta.shares.insert(share.to_owned());
            Ok(())
        })
    }

    /// Gives the drive's user the role `role` in `share`; `None` revokes
    /// the share for them.
    pub fn set_own_role(&self, share: &str, role: Option<FakeRole>) -> Result<()> {
        let user = self.with_state(|s| Ok(s.username.clone()))?;
        self.set_member_role(share, &user, role)
    }

    /// Adds a photo named `name` to the drive user's Photos (M5.13): a file
    /// in the Photos root, on [`PHOTOS_VOLUME`] (made at the first photo),
    /// with its timeline fields; with `main`, a related photo of that one
    /// (a Live Photo's video). Sends a `Create` event on the Photos volume.
    /// Returns the photo's link.
    pub async fn add_photo(
        &self,
        name: &str,
        source: UploadSource,
        capture_time: i64,
        tags: Vec<u8>,
        main: Option<LinkId>,
    ) -> Result<LinkId> {
        let staged = self.stage(source).await?;
        let meta = FileMeta {
            mtime: UNIX_EPOCH + Duration::from_secs(capture_time.max(0) as u64),
            mode: None,
            media_type: "image/jpeg".into(),
            sha1: None,
        };
        self.with_state(|s| {
            let root = s.photos_root();
            s.ensure_name_free(&root, name, None)?;
            if let Some(main) = &main {
                let node = s.node(main)?;
                if node.photo.is_none() || node.parent.as_ref() != Some(&root) {
                    return Err(BackendError::Other(format!("{main} is not a photo")));
                }
            }
            s.ensure_quota(staged.size)?;
            let link = LinkId::new(s.new_id("photo-"));
            let (_, rev) = s.new_revision(staged, &meta, &self.client)?;
            s.put_node(Node {
                link: link.clone(),
                parent: Some(root),
                name: name.to_owned(),
                kind: NodeKind::File,
                trashed: false,
                folder_mtime: None,
                revisions: vec![rev],
                trashed_at: 0,
                volume: None,
                photo: Some(FakePhoto {
                    capture_time,
                    tags,
                    main,
                    thumbnail: Some(FakeThumbnail::DEFAULT),
                }),
                unverified: BTreeMap::new(),
                keys: 0,
            });
            s.touch(&link);
            s.push_event(EventKind::Create, &link);
            s.push_change(FakeChange::CreatedFile {
                link: link.clone(),
                name: name.to_owned(),
            });
            Ok(link)
        })
    }

    /// Sets or removes the thumbnail of photo `link` (M5.13b);
    /// [`FakeBackend::add_photo`] gives every photo
    /// [`FakeThumbnail::DEFAULT`].
    pub fn set_photo_thumbnail(
        &self,
        link: &LinkId,
        thumbnail: Option<FakeThumbnail>,
    ) -> Result<()> {
        self.with_state(|s| {
            let node = s.nodes.get_mut(link).ok_or(BackendError::NotFound)?;
            let photo = node
                .photo
                .as_mut()
                .ok_or_else(|| BackendError::Other(format!("{link} is not a photo")))?;
            photo.thumbnail = thumbnail;
            s.touch(link);
            Ok(())
        })
    }

    /// Makes the file `link` in the Photos root a photo of the timeline,
    /// as a draft whose upload finishes: the timeline lists it from now on,
    /// and an `UpdateMetadata` event of the Photos volume says so (D119).
    pub fn commit_photo(&self, link: &LinkId, capture_time: i64, tags: Vec<u8>) -> Result<()> {
        self.with_state(|s| {
            let root = s.photos_root();
            let node = s.nodes.get_mut(link).ok_or(BackendError::NotFound)?;
            if node.parent.as_ref() != Some(&root) || node.kind != NodeKind::File {
                return Err(BackendError::Other(format!(
                    "{link} is not a file in the Photos root"
                )));
            }
            node.photo = Some(FakePhoto {
                capture_time,
                tags,
                main: None,
                thumbnail: Some(FakeThumbnail::DEFAULT),
            });
            s.touch(link);
            s.push_event(EventKind::UpdateMetadata, link);
            Ok(())
        })
    }

    /// The photo named `name` in the Photos root, if any.
    pub fn photo_named(&self, name: &str) -> Option<LinkId> {
        self.with_state(|s| {
            let root = s.photos_root_if_any();
            Ok(root.and_then(|root| s.child_named(&root, name).map(|node| node.link.clone())))
        })
        .ok()
        .flatten()
    }

    /// The Photos volume and root, if the drive has photos (no request).
    pub fn photos_volume_now(&self) -> Option<PhotosVolume> {
        let root = self.with_state(|s| Ok(s.photos_root_if_any())).ok()??;
        Some(PhotosVolume {
            volume: PHOTOS_VOLUME.to_owned(),
            root,
        })
    }

    /// A handle on the Photos tree (made if missing): its volume and root.
    pub fn photos_tree(&self) -> Result<Self> {
        let root = self.with_state(|s| Ok(s.photos_root()))?;
        Ok(self.tree(PHOTOS_VOLUME, root))
    }

    /// The user calls of this handle act as.
    fn user(&self, s: &State) -> String {
        self.client
            .user
            .clone()
            .unwrap_or_else(|| s.username.clone())
    }

    /// Whether this handle's user may read `link`.
    fn may_read(&self, s: &State, link: &LinkId) -> bool {
        s.may_read(&self.user(s), link)
    }

    /// The root this handle serves.
    fn tree_root(&self, s: &State) -> LinkId {
        self.client
            .tree
            .as_ref()
            .map_or_else(|| s.root.clone(), |tree| tree.root.clone())
    }

    pub fn set_quota(&self, max: u64) {
        let _ = self.with_state(|s| {
            s.quota_max = max;
            s.delta.meta = true;
            Ok(())
        });
    }

    pub fn set_block_size(&self, block_size: usize) {
        assert!(block_size > 0, "block size must be positive");
        let _ = self.with_state(|s| {
            s.block_size = block_size;
            s.delta.meta = true;
            Ok(())
        });
    }

    /// How many revisions each file keeps (older ones are deleted).
    pub fn set_revision_limit(&self, keep: usize) {
        assert!(keep > 0, "files keep at least one revision");
        let _ = self.with_state(|s| {
            s.keep_revisions = keep;
            s.delta.meta = true;
            Ok(())
        });
    }

    /// Stops the next call at `point` made through a handle with this
    /// handle's client UID, until the returned pause is released.
    pub fn pause_at(&self, point: FakePoint) -> FakePause {
        let channels = Arc::new(PauseChannels {
            reached: watch::channel(false).0,
            release: watch::channel(false).0,
        });
        self.state.lock().pauses.push(PendingPause {
            point,
            client: self.client.uid.clone(),
            channels: Arc::clone(&channels),
        });
        FakePause(channels)
    }

    async fn checkpoint(&self, point: FakePoint) {
        let pause = {
            let mut state = self.state.lock();
            let position = state
                .pauses
                .iter()
                .position(|p| p.point == point && p.client == self.client.uid);
            position.map(|i| state.pauses.remove(i))
        };
        if let Some(pause) = pause {
            pause.channels.reached.send_replace(true);
            let mut release = pause.channels.release.subscribe();
            let _ = release.wait_for(|released| *released).await;
        }
    }

    /// Whether commits check that the base revision is still active (the
    /// real server checks it only when the draft is created, M3.1).
    pub fn set_commit_checks(&self, enforced: bool) {
        self.state.lock().commit_checks_revision = enforced;
    }

    /// Whether renames check the name hash (the real server does, M3.1).
    pub fn set_name_hash_enforced(&self, enforced: bool) {
        self.state.lock().name_hash_enforced = enforced;
    }

    /// SHA-1 of every kept revision of every node, trashed ones included:
    /// what is still reachable on the server.
    pub fn all_revision_sha1s(&self) -> HashSet<[u8; 20]> {
        self.with_state(|s| {
            Ok(s.nodes
                .values()
                .flat_map(|n| &n.revisions)
                .map(|r| r.sha1)
                .collect())
        })
        .unwrap_or_default()
    }

    /// The network profile of an in-memory fake (a persisted one reads
    /// `profile.json`, which replaces this when it changes).
    pub fn set_profile(&self, profile: NetProfile) {
        self.state.lock().profile = profile;
    }

    /// Delays every read call (root, listings, blocks) by `latency`.
    pub fn set_latency(&self, latency: Duration) {
        self.state.lock().latency = latency;
    }

    /// The most block downloads in flight at once over this process's
    /// handles since the last call (or the start); then starts over.
    pub fn take_peak_block_fetches(&self) -> usize {
        self.links.fetches.take_peak()
    }

    /// The pages of block listings answered so far (D135).
    pub fn block_pages_listed(&self) -> usize {
        self.links.pages_listed.load(Ordering::SeqCst)
    }

    /// [`FakeBackend::take_peak_block_fetches`] for file uploads.
    pub fn take_peak_uploads(&self) -> usize {
        self.links.uploads.take_peak()
    }

    async fn delay(&self) {
        let latency = self.state.lock().latency;
        if !latency.is_zero() {
            tokio::time::sleep(latency).await;
        }
    }

    pub fn set_event_page_size(&self, page_size: usize) {
        assert!(page_size > 0, "event page size must be positive");
        self.state.lock().event_page_size = page_size;
    }

    /// Content of the active revision of a file.
    pub fn content(&self, file: &LinkId) -> Option<Bytes> {
        self.with_state(|s| {
            let Some(revision) = s.nodes.get(file).and_then(Node::active) else {
                return Ok(None);
            };
            s.content(revision).map(Some)
        })
        .ok()
        .flatten()
    }

    /// Revisions a file still keeps.
    pub fn revision_count(&self, file: &LinkId) -> usize {
        self.with_state(|s| Ok(s.nodes.get(file).map_or(0, |n| n.revisions.len())))
            .unwrap_or(0)
    }

    /// The changes still kept, in order.
    pub fn changes(&self) -> Vec<FakeChange> {
        self.with_state(|s| Ok(s.changes.clone()))
            .unwrap_or_default()
    }

    /// Kept changes with sequence numbers above `after`. Numbers start at 1
    /// and survive trimming, so callers can remember where they were.
    pub fn changes_since(&self, after: u64) -> Vec<(u64, FakeChange)> {
        self.with_state(|s| {
            Ok(s.changes
                .iter()
                .enumerate()
                .map(|(i, change)| (s.changes_base + i as u64 + 1, change.clone()))
                .filter(|(seq, _)| *seq > after)
                .collect())
        })
        .unwrap_or_default()
    }

    /// Uploads a local directory tree into `parent`, keeping file mtimes and
    /// permission bits (test setup).
    pub async fn import_dir(&self, local: &Path, parent: &LinkId) -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let mut entries: Vec<_> = std::fs::read_dir(local)
            .map_err(|e| io_error("read source", e))?
            .collect::<std::io::Result<_>>()
            .map_err(|e| io_error("read source", e))?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let meta = entry.metadata().map_err(|e| io_error("stat source", e))?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|name| BackendError::Other(format!("not UTF-8: {name:?}")))?;
            let mtime = meta.modified().map_err(|e| io_error("source mtime", e))?;
            if meta.is_dir() {
                let link = self.create_folder(parent, &name, mtime).await?;
                Box::pin(self.import_dir(&entry.path(), &link)).await?;
            } else if meta.is_file() {
                let file_meta = FileMeta {
                    mtime,
                    mode: Some(meta.permissions().mode() & 0o7777),
                    media_type: "application/octet-stream".into(),
                    sha1: None,
                };
                self.upload_new(parent, &name, UploadSource::File(entry.path()), file_meta)
                    .await?;
            }
        }
        Ok(())
    }

    /// Runs `f` on the locked, current state and journals what it changed.
    fn with_state<T>(&self, f: impl FnOnce(&mut State) -> Result<T>) -> Result<T> {
        let mut state = self.state.lock();
        let _lock = state.dir.as_deref().map(lock_dir).transpose()?;
        state.refresh()?;
        let result = f(&mut state);
        state.finish()?;
        result
    }

    /// The start of a call of `op`: its failures (`faults.json`, then an
    /// injected one), then `rtts` round trips of the network profile, slept
    /// without the lock. Returns the profile for the call's other costs.
    async fn enter(&self, op: FakeOp, rtts: u32) -> Result<NetProfile> {
        let profile = {
            let mut state = self.state.lock();
            state.check_fault_file(self.client.uid.as_deref(), op)?;
            state.take_fault(op)?;
            state.check_profile_file();
            state.profile
        };
        round_trips(&profile, rtts).await;
        Ok(profile)
    }

    /// The rest of an upload's cost after the draft: the blocks' round trip
    /// and transfer, then the commit's round trip.
    async fn send_blocks(&self, profile: &NetProfile, size: u64) {
        round_trips(profile, 1).await;
        transfer(&self.links.up, size, profile.up_bytes_per_sec).await;
        round_trips(profile, UPLOAD_RTTS - 2).await;
    }

    /// Reads a block located under the lock, after it was released.
    async fn read_block(&self, block: BlockRead, profile: &NetProfile) -> Result<Bytes> {
        transfer(&self.links.down, block.len(), profile.down_bytes_per_sec).await;
        match block {
            BlockRead::Memory(bytes) => Ok(bytes),
            BlockRead::Blob { path, start, len } => {
                tokio::task::spawn_blocking(move || read_blob(&path, start, len))
                    .await
                    .map_err(|e| BackendError::Other(format!("fake backend: read task: {e}")))?
            }
        }
    }

    /// Reads upload content: into memory, or into a temporary blob for a
    /// persisted fake, hashing it on the way.
    async fn stage(&self, source: UploadSource) -> Result<Staged> {
        let blobs = self.state.lock().dir.as_ref().map(|dir| dir.join("blobs"));
        tokio::task::spawn_blocking(move || stage_blocking(source, blobs))
            .await
            .map_err(|e| BackendError::Other(format!("fake backend: staging task: {e}")))?
    }
}

fn stage_blocking(source: UploadSource, blobs: Option<PathBuf>) -> Result<Staged> {
    let Some(blobs) = blobs else {
        let bytes = match source {
            UploadSource::Bytes(bytes) => bytes,
            UploadSource::File(path) => std::fs::read(&path)
                .map(Bytes::from)
                .map_err(|e| BackendError::Other(format!("cannot read {}: {e}", path.display())))?,
        };
        return Ok(Staged {
            size: bytes.len() as u64,
            sha1: sha1::Sha1::digest(&bytes).into(),
            content: Some(StagedContent::Memory(bytes)),
        });
    };
    let tmp = blobs.join(format!(
        "tmp-{}-{}",
        std::process::id(),
        TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    // From here on, dropping `staged` removes the temporary blob.
    let mut staged = Staged {
        size: 0,
        sha1: [0; 20],
        content: Some(StagedContent::Blob(tmp.clone())),
    };
    let mut out = std::fs::File::create(&tmp).map_err(|e| io_error("create blob", e))?;
    let mut hasher = sha1::Sha1::new();
    let mut write = |chunk: &[u8]| -> std::io::Result<()> {
        hasher.update(chunk);
        staged.size += chunk.len() as u64;
        out.write_all(chunk)
    };
    match source {
        UploadSource::Bytes(bytes) => write(&bytes).map_err(|e| io_error("write blob", e))?,
        UploadSource::File(path) => {
            let mut input = std::fs::File::open(&path)
                .map_err(|e| BackendError::Other(format!("cannot read {}: {e}", path.display())))?;
            // On the stack, so the soak's RSS check measures the daemon, not
            // the fake (D049).
            let mut buffer = [0u8; 64 << 10];
            loop {
                let n = input
                    .read(&mut buffer)
                    .map_err(|e| io_error("read source", e))?;
                if n == 0 {
                    break;
                }
                write(&buffer[..n]).map_err(|e| io_error("write blob", e))?;
            }
        }
    }
    staged.sha1 = hasher.finalize().into();
    Ok(staged)
}

impl FakeBackend {
    /// A revision's block list and its pages on this drive.
    fn block_pages<'a>(
        &'a self,
        file: &'a LinkId,
        revision: &'a RevisionId,
    ) -> (Arc<ListedRevision<(), ()>>, FakePages<'a>) {
        let kept = self.links.block_lists.revision(file, revision);
        (
            kept,
            FakePages {
                fake: self,
                file,
                revision,
            },
        )
    }

    /// The blocks of a revision, from its size.
    fn block_count(&self, file: &LinkId, revision: &RevisionId) -> Result<u32> {
        self.with_state(|s| {
            let node = s
                .nodes
                .get(file)
                .filter(|_| self.may_read(s, file))
                .ok_or(BackendError::NotFound)?;
            let size = node.revision(revision)?.size;
            Ok(size.div_ceil(s.block_size as u64) as u32)
        })
    }

    /// One listed block into `buf`: a round trip and its transfer.
    async fn fetch_listed_into(
        &self,
        file: &LinkId,
        revision: &RevisionId,
        index: u32,
        buf: &mut [u8],
    ) -> Result<usize> {
        let _in_flight = self.links.fetches.enter();
        self.delay().await;
        let profile = self.enter(FakeOp::FetchBlock, 1).await?;
        let block = self.with_state(|s| {
            if !self.may_read(s, file) {
                return Err(BackendError::NotFound);
            }
            s.block(file, revision, index)
        })?;
        let (len, capacity) = (block.len(), buf.len());
        let target = buf.get_mut(..len as usize).ok_or_else(|| {
            BackendError::Integrity(format!(
                "block has {len} bytes, more than the {capacity} expected"
            ))
        })?;
        transfer(&self.links.down, len, profile.down_bytes_per_sec).await;
        match block {
            BlockRead::Memory(bytes) => target.copy_from_slice(&bytes),
            BlockRead::Blob { path, start, .. } => {
                // `buf` is borrowed, so not `spawn_blocking`: the read
                // moves this worker's other tasks away instead.
                let mut read = || -> Result<()> {
                    let file = std::fs::File::open(&path).map_err(|e| io_error("open blob", e))?;
                    std::os::unix::fs::FileExt::read_exact_at(&file, target, start)
                        .map_err(|e| io_error("read blob", e))
                };
                match tokio::runtime::Handle::current().runtime_flavor() {
                    tokio::runtime::RuntimeFlavor::MultiThread => {
                        tokio::task::block_in_place(read)?
                    }
                    _ => read()?,
                }
            }
        }
        Ok(len as usize)
    }
}

#[async_trait::async_trait]
impl Backend for FakeBackend {
    fn upload_block_size(&self) -> u64 {
        self.state.lock().block_size as u64
    }

    async fn account(&self) -> Result<AccountInfo> {
        if let Some(known) = &self.client.known_account {
            return Ok(known.clone());
        }
        self.enter(FakeOp::Account, 1).await?;
        self.with_state(|s| {
            let root = self.tree_root(s);
            if !self.may_read(s, &root) {
                return Err(BackendError::NotFound);
            }
            Ok(AccountInfo {
                username: self.user(s),
                root,
            })
        })
    }

    async fn root(&self) -> Result<RemoteNode> {
        self.delay().await;
        self.enter(FakeOp::Root, 1).await?;
        self.with_state(|s| {
            let root = self.tree_root(s);
            if !self.may_read(s, &root) {
                return Err(BackendError::NotFound);
            }
            Ok(s.node(&root)?.to_remote())
        })
    }

    async fn list_children(&self, folder: &LinkId) -> Result<Vec<RemoteNode>> {
        Ok(self.list_children_checked(folder).await?.children)
    }

    /// A degraded child ([`FakeBackend::set_degraded`]) is named in
    /// [`Listing::degraded`] instead of listed, as Proton's (fork P26).
    async fn list_children_checked(&self, folder: &LinkId) -> Result<Listing> {
        self.delay().await;
        self.checkpoint(FakePoint::ListBeforeRead).await;
        let profile = self.enter(FakeOp::ListChildren, 1).await?;
        let listing = self.with_state(|s| {
            s.folder(folder)?;
            if !self.may_read(s, folder) {
                return Err(BackendError::NotFound);
            }
            // By name, as the index keeps them.
            let mut listing = Listing::default();
            for link in s.children.get(folder).into_iter().flat_map(|c| c.values()) {
                if s.degraded.contains(link) {
                    listing.degraded.push(link.clone());
                } else {
                    listing.children.push(s.nodes[link].to_remote());
                }
            }
            Ok(listing)
        })?;
        // The pages after the first.
        let count = listing.children.len() + listing.degraded.len();
        round_trips(&profile, pages(count) - 1).await;
        Ok(listing)
    }

    async fn get_nodes(&self, ids: &[LinkId]) -> Result<Vec<Option<RemoteNode>>> {
        Ok(self
            .get_nodes_checked(ids)
            .await?
            .into_iter()
            .map(NodeLookup::found)
            .collect())
    }

    async fn get_nodes_checked(&self, ids: &[LinkId]) -> Result<Vec<NodeLookup>> {
        self.delay().await;
        self.enter(FakeOp::GetNodes, pages(ids.len())).await?;
        self.with_state(|s| {
            Ok(ids
                .iter()
                .map(
                    |id| match s.nodes.get(id).filter(|_| self.may_read(s, id)) {
                        None => NodeLookup::Absent,
                        Some(_) if s.degraded.contains(id) => NodeLookup::Degraded,
                        Some(node) => NodeLookup::Found(node.to_remote()),
                    },
                )
                .collect())
        })
    }

    /// The layout from the revision's claimed block sizes, as the adapter
    /// takes it from the node (D135): no listing, no round trip.
    async fn blocks(&self, file: &LinkId, revision: &RevisionId) -> Result<Vec<BlockInfo>> {
        self.delay().await;
        self.enter(FakeOp::Blocks, 0).await?;
        let blocks: Vec<BlockInfo> = self.with_state(|s| {
            let node = s
                .nodes
                .get(file)
                .filter(|_| self.may_read(s, file))
                .ok_or(BackendError::NotFound)?;
            let rev = node.revision(revision)?;
            let block = s.block_size as u64;
            Ok((0..rev.size.div_ceil(block))
                .map(|i| BlockInfo {
                    index: i as u32 + 1,
                    plain_size: Some((rev.size - i * block).min(block) as u32),
                })
                .collect())
        })?;
        self.links
            .block_lists
            .revision(file, revision)
            .set_count(blocks.len() as u32);
        Ok(blocks)
    }

    /// The number of blocks as the adapter takes it, from the node, when
    /// `blocks` was not asked.
    async fn locate_block(&self, file: &LinkId, revision: &RevisionId, index: u32) -> Result<()> {
        let (kept, pages) = self.block_pages(file, revision);
        if kept.count().is_none() {
            kept.set_count(self.block_count(file, revision)?);
        }
        self.links.block_lists.locate(&kept, &pages, index).await
    }

    fn block_located(&self, file: &LinkId, revision: &RevisionId, index: u32) -> bool {
        self.links.block_lists.located(file, revision, index)
    }

    async fn fetch_block(&self, file: &LinkId, revision: &RevisionId, index: u32) -> Result<Bytes> {
        let (kept, pages) = self.block_pages(file, revision);
        let download = |_| async move {
            let _in_flight = self.links.fetches.enter();
            self.delay().await;
            let profile = self.enter(FakeOp::FetchBlock, 1).await?;
            let block = self.with_state(|s| {
                if !self.may_read(s, file) {
                    return Err(BackendError::NotFound);
                }
                s.block(file, revision, index)
            })?;
            self.read_block(block, &profile).await
        };
        self.links
            .block_lists
            .fetch(&kept, &pages, index, download)
            .await
    }

    /// Through the block lists, as the adapter (D135): the block's page
    /// when it is not listed, and the rest of the listing beside the first
    /// download of a revision, each page a round trip.
    async fn fetch_block_into(
        &self,
        file: &LinkId,
        revision: &RevisionId,
        index: u32,
        buf: &mut [u8],
    ) -> Result<usize> {
        let (kept, pages) = self.block_pages(file, revision);
        self.links
            .block_lists
            .fetch(&kept, &pages, index, |_| {
                self.fetch_listed_into(file, revision, index, buf)
            })
            .await
    }

    async fn upload_new_with_keys(
        &self,
        parent: &LinkId,
        name: &str,
        source: UploadSource,
        meta: FileMeta,
        keys: &KnownKeys,
    ) -> Result<(LinkId, RevisionId)> {
        let _in_flight = self.links.uploads.enter();
        let staged = self.stage(source).await?;
        let profile = self.enter(FakeOp::UploadNew, 1).await?;
        // Draft: the server checks the name when the draft is created ...
        self.with_state(|s| {
            s.folder(parent)?;
            s.check_write(&self.user(s), parent)?;
            s.check_keys(keys, &[parent])?;
            s.ensure_name_free(parent, name, None)
        })?;
        self.send_blocks(&profile, staged.size).await;
        self.checkpoint(FakePoint::NewBeforeCommit).await;
        // ... and again when the file is committed.
        self.with_state(|s| {
            s.folder(parent)?;
            s.ensure_name_free(parent, name, None)?;
            s.ensure_quota(staged.size)?;
            let link = LinkId::new(s.new_id("link-"));
            let (revision, rev) = s.new_revision(staged, &meta, &self.client)?;
            s.put_node(Node {
                link: link.clone(),
                parent: Some(parent.clone()),
                name: name.to_owned(),
                kind: NodeKind::File,
                trashed: false,
                folder_mtime: None,
                revisions: vec![rev],
                trashed_at: 0,
                volume: None,
                photo: None,
                unverified: BTreeMap::new(),
                keys: 0,
            });
            s.touch(&link);
            s.push_event(EventKind::Create, &link);
            s.push_change(FakeChange::CreatedFile {
                link: link.clone(),
                name: name.to_owned(),
            });
            Ok((link, revision))
        })
    }

    async fn upload_revision_with_keys(
        &self,
        file: &LinkId,
        base: &RevisionId,
        source: UploadSource,
        meta: FileMeta,
        keys: &KnownKeys,
    ) -> Result<RevisionId> {
        let _in_flight = self.links.uploads.enter();
        let staged = self.stage(source).await?;
        let profile = self.enter(FakeOp::UploadRevision, 1).await?;
        // Draft: the base must be the active revision.
        self.with_state(|s| {
            let node = s.node(file)?;
            if node.kind != NodeKind::File {
                return Err(BackendError::Other(format!("{file} is not a file")));
            }
            s.check_write(&self.user(s), file)?;
            s.check_keys(keys, &[file])?;
            let current = node.active().map(|r| r.id.clone());
            if current.as_ref() != Some(base) {
                return Err(BackendError::RevisionConflict { current });
            }
            Ok(())
        })?;
        self.send_blocks(&profile, staged.size).await;
        self.checkpoint(FakePoint::RevisionBeforeCommit).await;
        self.with_state(|s| {
            let current = s.node(file)?.active().map(|r| r.id.clone());
            if s.commit_checks_revision && current.as_ref() != Some(base) {
                return Err(BackendError::RevisionConflict { current });
            }
            s.ensure_quota(staged.size)?;
            let (revision, rev) = s.new_revision(staged, &meta, &self.client)?;
            s.update_node(file, |node| node.revisions.push(rev));
            s.touch(file);
            s.push_event(EventKind::UpdateContent, file);
            s.push_change(FakeChange::NewRevision {
                link: file.clone(),
                revision: revision.clone(),
            });
            Ok(revision)
        })
    }

    async fn create_folder_with_keys(
        &self,
        parent: &LinkId,
        name: &str,
        mtime: SystemTime,
        keys: &KnownKeys,
    ) -> Result<LinkId> {
        self.checkpoint(FakePoint::CreateFolderBeforeCommit).await;
        self.enter(FakeOp::CreateFolder, 1).await?;
        self.with_state(|s| {
            s.folder(parent)?;
            s.check_write(&self.user(s), parent)?;
            s.check_keys(keys, &[parent])?;
            s.ensure_name_free(parent, name, None)?;
            let link = LinkId::new(s.new_id("link-"));
            s.put_node(Node {
                link: link.clone(),
                parent: Some(parent.clone()),
                name: name.to_owned(),
                kind: NodeKind::Folder,
                trashed: false,
                folder_mtime: Some(mtime),
                revisions: Vec::new(),
                trashed_at: 0,
                volume: None,
                photo: None,
                unverified: BTreeMap::new(),
                keys: 0,
            });
            s.touch(&link);
            s.push_event(EventKind::Create, &link);
            s.push_change(FakeChange::CreatedFolder {
                link: link.clone(),
                name: name.to_owned(),
            });
            Ok(link)
        })
    }

    async fn rename_with_keys(
        &self,
        node: &LinkId,
        new_parent: Option<&LinkId>,
        new_name: &str,
        expected: Option<&NameHash>,
        keys: &KnownKeys,
    ) -> Result<()> {
        self.checkpoint(FakePoint::RenameBeforeCommit).await;
        self.enter(FakeOp::Rename, 1).await?;
        self.with_state(|s| {
            if node == &s.root {
                return Err(BackendError::PermissionDenied);
            }
            let current = s.node(node)?;
            if s.name_hash_enforced
                && expected.is_some_and(|hash| *hash != name_hash(&current.name))
            {
                return Err(BackendError::NameConflict);
            }
            let parent = match new_parent {
                Some(parent) => parent.clone(),
                None => current
                    .parent
                    .clone()
                    .ok_or(BackendError::PermissionDenied)?,
            };
            s.folder(&parent)?;
            let user = self.user(s);
            s.check_write(&user, node)?;
            s.check_write(&user, &parent)?;
            s.check_keys(keys, &[node, &parent])?;
            if s.is_descendant(&parent, node) || s.volume_of(&parent) != s.volume_of(node) {
                return Err(BackendError::InvalidMove);
            }
            s.ensure_name_free(&parent, new_name, Some(node))?;
            s.update_node(node, |entry| {
                entry.parent = Some(parent);
                if entry.name != new_name {
                    // The client signs the new name (D132).
                    entry.unverified.remove(SignaturePart::Name.as_str());
                }
                entry.name = new_name.to_owned();
            });
            s.touch(node);
            s.push_event(EventKind::UpdateMetadata, node);
            s.push_change(FakeChange::Renamed {
                link: node.clone(),
                name: new_name.to_owned(),
            });
            Ok(())
        })?;
        match self.state.lock().lost_rename_replies.pop_front() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    async fn trash(&self, nodes: &[LinkId]) -> Result<Vec<Result<()>>> {
        self.checkpoint(FakePoint::TrashBeforeCommit).await;
        self.enter(FakeOp::Trash, 1).await?;
        self.with_state(|s| {
            Ok(nodes
                .iter()
                .map(|link| {
                    if link == &s.root || s.node(link)?.parent.is_none() {
                        return Err(BackendError::PermissionDenied);
                    }
                    s.check_write(&self.user(s), link)?;
                    let at = s.generation + 1;
                    s.update_node(link, |entry| {
                        entry.trashed = true;
                        entry.trashed_at = at;
                    });
                    s.touch(link);
                    s.delta.trashed = true;
                    s.push_event(EventKind::Delete, link);
                    s.push_change(FakeChange::Trashed { link: link.clone() });
                    Ok(())
                })
                .collect())
        })
    }

    async fn revisions(&self, file: &LinkId) -> Result<Vec<RevisionMeta>> {
        self.enter(FakeOp::Revisions, 1).await?;
        self.with_state(|s| {
            let node = s
                .nodes
                .get(file)
                .filter(|_| self.may_read(s, file))
                .ok_or(BackendError::NotFound)?;
            if node.kind != NodeKind::File {
                return Err(BackendError::Other(format!("{file} is not a file")));
            }
            let last = node.revisions.len().saturating_sub(1);
            Ok(node
                .revisions
                .iter()
                .enumerate()
                .map(|(i, r)| RevisionMeta {
                    id: r.id.clone(),
                    created: UNIX_EPOCH + Duration::from_secs(r.seq),
                    size: Some(r.size),
                    sha1: r.sha1_claimed.then_some(r.sha1),
                    client_uid: r.client_uid.clone(),
                    active: i == last,
                })
                .collect())
        })
    }

    async fn latest_event_id(&self) -> Result<EventId> {
        self.enter(FakeOp::LatestEventId, 1).await?;
        self.with_state(|s| Ok(EventId::new(s.latest_event().to_string())))
    }

    async fn poll_events(&self, since: &EventId) -> Result<EventPage> {
        self.enter(FakeOp::PollEvents, 1).await?;
        self.with_state(|s| {
            let latest = s.latest_event();
            let since: u64 = since
                .as_str()
                .parse()
                .ok()
                .filter(|&i| i <= latest)
                .ok_or_else(|| BackendError::Other(format!("unknown event id {since}")))?;
            let volume = self.volume();
            // A cursor older than the kept events: the client must refresh.
            if s.refresh_pending.remove(volume) || since < s.events_base {
                return Ok(EventPage {
                    next: EventId::new(latest.to_string()),
                    more: false,
                    refresh: true,
                    events: Vec::new(),
                });
            }
            // Only this volume's events; the ids count every volume's.
            let mut end = (since - s.events_base) as usize;
            let mut events = Vec::new();
            while end < s.events.len() && events.len() < s.event_page_size {
                if s.events[end].volume() == volume {
                    events.push(s.events[end].event.clone());
                }
                end += 1;
            }
            Ok(EventPage {
                next: EventId::new((s.events_base + end as u64).to_string()),
                more: s.events[end..].iter().any(|event| event.volume() == volume),
                refresh: false,
                events,
            })
        })
    }

    async fn storage_info(&self) -> Result<StorageInfo> {
        self.enter(FakeOp::StorageInfo, 1).await?;
        self.with_state(|s| {
            Ok(StorageInfo {
                used: s.used,
                max: s.quota_max,
            })
        })
    }
}

/// The fake's shared-with-me (M5.12): the shares of other users' volumes
/// with this handle's user as a member, oldest first; the core stream
/// carries one `DriveShareRefresh` per [`FakeBackend::core_signal`].
#[async_trait::async_trait]
impl SharedWithMe for FakeBackend {
    async fn shared_with_me(&self) -> Result<Vec<SharedEntry>> {
        Ok(self.shared_listing().await?.entries)
    }

    /// A share whose root is degraded ([`FakeBackend::set_degraded`]) is
    /// listed as degraded, as Proton's (D119).
    async fn shared_listing(&self) -> Result<SharedListing> {
        self.enter(FakeOp::SharedWithMe, 1).await?;
        self.with_state(|s| {
            let user = self.user(s);
            let mut shares: Vec<(&String, &FakeShare)> = s
                .shares
                .iter()
                .filter(|(_, share)| s.owner_of(&share.volume) != user)
                .collect();
            shares.sort_by_key(|(id, share)| (share.created, (*id).clone()));
            let mut degraded = Vec::new();
            let entries = shares
                .into_iter()
                .filter_map(|(id, share)| {
                    let role = share.members.get(&user)?;
                    let node = s.node(&share.root).ok()?;
                    if s.degraded.contains(&share.root) {
                        degraded.push(DegradedShare {
                            share: id.clone(),
                            volume: share.volume.clone(),
                            root: share.root.clone(),
                        });
                        return None;
                    }
                    Some(SharedEntry {
                        share: id.clone(),
                        volume: share.volume.clone(),
                        root: share.root.clone(),
                        kind: node.kind,
                        name: node.name.clone(),
                        owner: s.owner_of(&share.volume).to_owned(),
                        role: match role {
                            FakeRole::Viewer => ShareRole::Viewer,
                            FakeRole::Editor => ShareRole::Editor,
                            FakeRole::Admin => ShareRole::Admin,
                        },
                        created: Some(UNIX_EPOCH + Duration::from_secs(share.created)),
                    })
                })
                .collect();
            Ok(SharedListing { entries, degraded })
        })
    }

    async fn latest_core_event_id(&self) -> Result<EventId> {
        self.enter(FakeOp::CoreEvents, 1).await?;
        self.with_state(|s| Ok(EventId::new(format!("core-{}", s.core_events))))
    }

    async fn poll_core_events(&self, since: &EventId) -> Result<CorePage> {
        self.enter(FakeOp::CoreEvents, 1).await?;
        self.with_state(|s| {
            let since: u64 = since
                .as_str()
                .strip_prefix("core-")
                .and_then(|n| n.parse().ok())
                .filter(|&n| n <= s.core_events)
                .ok_or_else(|| BackendError::Other(format!("unknown core event id {since}")))?;
            Ok(CorePage {
                next: EventId::new(format!("core-{}", s.core_events)),
                more: false,
                refresh: false,
                shares_changed: since < s.core_events,
            })
        })
    }
}

/// Photos as the server keeps them (M5.13): [`PHOTOS_VOLUME`] and its
/// timeline, a page of [`TIMELINE_PAGE`] per call.
#[async_trait::async_trait]
impl Photos for FakeBackend {
    async fn photos_volume(&self) -> Result<Option<PhotosVolume>> {
        self.enter(FakeOp::Timeline, 1).await?;
        self.with_state(|s| {
            Ok(s.photos_root_if_any().map(|root| PhotosVolume {
                volume: PHOTOS_VOLUME.to_owned(),
                root,
            }))
        })
    }

    async fn timeline_page(
        &self,
        volume: &str,
        after: Option<&LinkId>,
    ) -> Result<Vec<TimelineItem>> {
        self.delay().await;
        self.enter(FakeOp::Timeline, 1).await?;
        if volume != PHOTOS_VOLUME {
            return Err(BackendError::NotFound);
        }
        self.with_state(|s| {
            let items = s.timeline();
            let start = match after {
                None => 0,
                Some(after) => match items.iter().position(|item| &item.link == after) {
                    Some(at) => at + 1,
                    // The anchor is gone: as the server, an empty page.
                    None => return Ok(Vec::new()),
                },
            };
            Ok(items.into_iter().skip(start).take(TIMELINE_PAGE).collect())
        })
    }

    async fn thumbnail_ref(
        &self,
        volume: &str,
        link: &LinkId,
        revision: &RevisionId,
    ) -> Result<Option<ThumbnailRef>> {
        self.delay().await;
        // One request: the first page of the revision (D135).
        self.enter(FakeOp::Thumbnails, 1).await?;
        if volume != PHOTOS_VOLUME {
            return Err(BackendError::NotFound);
        }
        self.with_state(|s| {
            let thumbnail = s.photo_thumbnail(link, revision)?;
            Ok(thumbnail.map(|thumbnail| {
                let signed = thumbnail.signed_bytes(link.as_str());
                ThumbnailRef {
                    link: link.clone(),
                    revision: revision.clone(),
                    id: format!("thumb-{revision}"),
                    digest: sha2::Sha256::digest(&signed).to_vec(),
                    size: signed.len() as u64,
                }
            }))
        })
    }

    async fn locate_thumbnails(
        &self,
        volume: &str,
        thumbnails: &[ThumbnailRef],
    ) -> Result<Vec<LocatedThumbnail>> {
        self.delay().await;
        self.enter(FakeOp::Thumbnails, 1).await?;
        if volume != PHOTOS_VOLUME {
            return Err(BackendError::NotFound);
        }
        if thumbnails.len() > THUMBNAIL_BATCH {
            return Err(BackendError::Other(format!(
                "{} thumbnails in one request, more than {THUMBNAIL_BATCH}",
                thumbnails.len()
            )));
        }
        let now = tokio::time::Instant::now();
        let mut tokens = self.links.thumbnail_tokens.lock();
        let (issued, good) = &mut *tokens;
        good.retain(|_, issued| now.duration_since(*issued) < THUMBNAIL_URL_TTL);
        Ok(thumbnails
            .iter()
            .map(|thumbnail| {
                *issued += 1;
                let token = format!("fake-token-{issued}");
                good.insert(token.clone(), now);
                LocatedThumbnail {
                    thumbnail: thumbnail.clone(),
                    url: Some(ThumbnailUrl {
                        url: format!("fake:{}", thumbnail.id),
                        token,
                    }),
                }
            })
            .collect())
    }

    async fn fetch_thumbnails(
        &self,
        volume: &str,
        thumbnails: &[LocatedThumbnail],
    ) -> Result<Vec<Result<Bytes>>> {
        self.delay().await;
        self.enter(FakeOp::FetchThumbnails, 1).await?;
        if volume != PHOTOS_VOLUME {
            return Err(BackendError::NotFound);
        }
        let now = tokio::time::Instant::now();
        let good = |url: &ThumbnailUrl| {
            let tokens = self.links.thumbnail_tokens.lock();
            let issued = tokens.1.get(&url.token);
            issued.is_some_and(|issued| now.duration_since(*issued) < THUMBNAIL_URL_TTL)
        };
        self.with_state(|s| {
            Ok(thumbnails
                .iter()
                .map(|located| {
                    let wanted = &located.thumbnail;
                    // As `ProtonBackend`: no URL is permanent, a refused
                    // one is not.
                    let url = located.url.as_ref().ok_or(BackendError::NotFound)?;
                    if !good(url) {
                        return Err(BackendError::Transient(
                            "the storage answered 404 for a thumbnail's URL, which may have expired"
                                .into(),
                        ));
                    }
                    let thumbnail = s
                        .photo_thumbnail(&wanted.link, &wanted.revision)?
                        .ok_or(BackendError::NotFound)?;
                    let served = thumbnail.served_bytes(wanted.link.as_str());
                    // As `ProtonBackend`: the size, then the digest that
                    // the verified manifest gave.
                    if served.len() > MAX_THUMBNAIL_BYTES {
                        return Err(BackendError::Integrity(format!(
                            "the thumbnail of {} has {} bytes",
                            wanted.link,
                            served.len()
                        )));
                    }
                    if sha2::Sha256::digest(&served).as_slice() != wanted.digest.as_slice() {
                        return Err(BackendError::Integrity(format!(
                            "the thumbnail of {} is not the one its revision's manifest signs",
                            wanted.link
                        )));
                    }
                    Ok(Bytes::from(served))
                })
                .collect())
        })
    }
}

#[cfg(test)]
mod tests;
