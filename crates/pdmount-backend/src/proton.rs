//! [`Backend`] on top of the community Proton Drive SDK (patched fork,
//! docs/sdk-patches.md).
//!
//! Uploads commit with the content's SHA-1 checked by the server. Renames
//! go through `rename_node`, moves with an optional new name through
//! `move_node` (P10), one call each. With an `expected` name hash (the hex
//! digest that `get_nodes` reports, P14) they use the `_with_original_hash`
//! variants, so the server refuses a rename that raced another device's;
//! without one they send no precondition.
//!
//! # Module map
//!
//! - `tests`: unit tests.

use crate::block_lists::{BLOCK_PAGE_SIZE, BlockLists, Listed, Page, PageSource};
use crate::photos::{
    LocatedThumbnail, MAX_THUMBNAIL_BYTES, Photos, PhotosVolume, RelatedPhoto, ThumbnailRef,
    ThumbnailUrl, TimelineItem,
};
use crate::shared::{CorePage, DegradedShare, ShareRole, SharedEntry, SharedListing, SharedWithMe};
use crate::{
    AccountInfo, Backend, BackendError, BlockInfo, EventId, EventKind, EventPage, FileMeta,
    KeyMaterial, KnownKeys, LinkId, Listing, NameHash, NodeKind, NodeLookup, RemoteEvent,
    RemoteNode, Result, RevisionId, SignaturePart, StorageInfo, Unverified, UploadSource,
};
use bytes::Bytes;
use parking_lot::Mutex;
use proton_drive_sdk::account::{AccountClient, AccountClientAdapter};
use proton_drive_sdk::api::revision::RevisionDto;
use proton_drive_sdk::client::{ProtonDriveClient, ProtonDriveDefaults};
use proton_drive_sdk::error::{
    ApiError, HttpTransferError, KeyMaterialChanged, TooManyRequestsException,
};
use proton_drive_sdk::http::retry::DriveApiRetryMiddleware;
use proton_drive_sdk::node::download::{
    CompletedDownloadManifestVerificationException, DataIntegrityException,
};
use proton_drive_sdk::node::draft::{NodeWithSameNameExistsError, RevisionDraftConflictError};
use proton_drive_sdk::node::file::FileOperations;
use proton_drive_sdk::node::file::block_map::verify_block_listing;
use proton_drive_sdk::node::revision::RevisionUid;
use proton_drive_sdk::node::thumbnail::ThumbnailType;
use proton_drive_sdk::node::{
    DegradedNode, ExpectedKeyMaterial, KeyMaterialDigest, Node, NodeMemberRole, NodeUid,
};
use proton_drive_sdk::photo::ProtonPhotosClient;
use proton_drive_sdk::proton_sdk_rs2::auth::{TokenCredential, TokenRefreshError};
use proton_drive_sdk::proton_sdk_rs2::client::ProtonApiDefaults;
use proton_drive_sdk::proton_sdk_rs2::crypto::proton_rpgp::AsPublicKeyRef;
use proton_drive_sdk::proton_sdk_rs2::session::ProtonAPISession;
use proton_drive_sdk::share::ShareId;
use proton_drive_sdk::utils::PotentialObject;
use proton_drive_sdk::volume::VolumeId;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Key of the additional revision metadata holding POSIX permission bits,
/// written as an octal string such as `"644"`.
const MODE_METADATA_KEY: &str = "pdmount.mode";

/// A listed block's storage target, with the key that decrypts it.
#[derive(Clone)]
struct BlockTarget {
    bare_url: String,
    token: String,
    content_key: proton_drive_sdk::pgp::PgpSessionKey,
}

/// The revisions' block lists, read by range (D135): a page of the block a
/// read needs, the rest for the manifest.
type ProtonBlockLists = BlockLists<BlockTarget, RevisionDto>;

/// The authenticated connection, replaced as a whole by a new login (M3.16).
#[derive(Clone)]
struct Live {
    client: ProtonDriveClient,
    credential: TokenCredential,
    /// The Photos clients of the session ([`ProtonBackend::set_photos`]).
    photos: Option<PhotosClients>,
    /// The shared-with-me reader ([`ProtonBackend::set_shared_api`]); it
    /// holds no tokens, so a new login keeps it.
    shared: Option<SharedApi>,
}

/// The clients a Photos mount needs (M5.13, D113): the SDK's Photos client,
/// whose drive client reads photos through the Photos API's link endpoints
/// once it has found the Photos share, and PdMount's own client of the
/// timeline endpoint ([`TimelineClient`]): the SDK's `get_timeline_page`
/// drops `RelatedPhotos`, and its timeline types refuse a whole page for
/// one tag or capture time they do not know (D119).
#[derive(Clone)]
pub struct PhotosClients {
    client: Arc<ProtonPhotosClient>,
    drive: ProtonDriveClient,
    timeline: Arc<TimelineClient>,
    /// The account client of the session, as the drive client's: the keys
    /// that verify a thumbnail's manifest (M5.13b), which the drive client
    /// keeps to itself.
    account: Arc<dyn AccountClient>,
    /// The Photos volume and root, found once per session: finding them
    /// also gives the drive client the Photos share's key.
    ready: Arc<tokio::sync::OnceCell<PhotosVolume>>,
    /// The session's tokens, which every call through these clients uses
    /// and refreshes: a call never mixes two sessions (D119).
    credential: TokenCredential,
}

impl PhotosClients {
    /// The Photos clients of `session`, with this device's client uid;
    /// `limits` sets the transfer limits on the drive client as on My
    /// Files' (D033).
    pub fn new(
        session: &ProtonAPISession,
        uid: Option<String>,
        limits: impl FnOnce(ProtonDriveClient) -> ProtonDriveClient,
    ) -> anyhow::Result<Self> {
        let client = ProtonPhotosClient::new(session, uid)?;
        let drive = limits(client.drive().clone());
        let (http, base) = drive_http(session)?;
        let timeline = TimelineClient {
            http,
            base,
            credential: session.token_credential.clone(),
        };
        Ok(Self {
            client: Arc::new(client),
            drive,
            timeline: Arc::new(timeline),
            account: Arc::new(AccountClientAdapter::new(session)),
            ready: Arc::default(),
            credential: session.token_credential.clone(),
        })
    }

    /// The drive client the Photos client reads photos with (its link
    /// endpoints), once the Photos share is found.
    pub fn drive(&self) -> &ProtonDriveClient {
        &self.drive
    }
}

/// The drive API's HTTP client and base URL for PdMount's own readers
/// ([`TimelineClient`], [`SharedApi`]), as `ProtonPhotosClient::new` builds
/// its own: the session's headers and timeout, the SDK's retry middleware.
/// Neither depends on the session's tokens, which each request adds.
fn drive_http(
    session: &ProtonAPISession,
) -> anyhow::Result<(reqwest_middleware::ClientWithMiddleware, reqwest::Url)> {
    let http = session.get_http_client(
        Some(ProtonDriveDefaults::DRIVE_BASE_ROUTE.to_owned()),
        Some(Duration::from_secs(u64::from(
            ProtonApiDefaults::DEFAULT_TIMEOUT_SECONDS,
        ))),
        None,
    )?;
    let base = reqwest::Url::parse(&session.client_config.base_url.to_string())?
        .join(ProtonDriveDefaults::DRIVE_BASE_ROUTE)?;
    let http = reqwest_middleware::ClientBuilder::new(http)
        .with(DriveApiRetryMiddleware::default())
        .build();
    Ok((http, base))
}

/// PdMount's client of the shared-with-me listing (`v2/sharedwithme`, F1),
/// read into its own types ([`SharedPageDto`]) as the timeline is (D119):
/// the SDK takes `ShareTargetType` as a closed enum, so one link of a type
/// it does not know failed the whole page, and a Shared mount stayed empty.
/// The official clients skip such a link
/// (`cs/client/js/src/internal/sharing/apiService.ts:194-197`).
#[derive(Clone)]
pub struct SharedApi {
    http: reqwest_middleware::ClientWithMiddleware,
    base: reqwest::Url,
}

impl SharedApi {
    /// The client for `session`'s API; any later session's tokens work
    /// with it ([`ProtonBackend::set_shared_api`]).
    pub fn new(session: &ProtonAPISession) -> anyhow::Result<Self> {
        let (http, base) = drive_http(session)?;
        Ok(Self { http, base })
    }

    /// One page: the first with `anchor` `None`, else the page after it.
    async fn page(
        &self,
        credential: &TokenCredential,
        anchor: Option<&str>,
    ) -> anyhow::Result<SharedPageDto> {
        let mut url = self.base.join("v2/sharedwithme")?;
        if let Some(anchor) = anchor {
            url.query_pairs_mut().append_pair("AnchorID", anchor);
        }
        let (access, _) = credential.get_tokens().await?;
        let response = self
            .http
            .get(url)
            .header("Authorization", format!("Bearer {access}"))
            .header("x-pm-uid", credential.session_id().raw())
            .send()
            .await?;
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.text().await?;
        parse_api_page(
            "shared-with-me",
            status,
            &headers,
            &body,
            |page: &SharedPageDto| page.code,
        )
    }
}

/// A shared-with-me page as the server sends it. `Links` has no default:
/// an error object with a 2xx status must not read as an empty listing,
/// which would close every share.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SharedPageDto {
    #[serde(default)]
    code: Option<u64>,
    links: Vec<SharedLinkDto>,
    #[serde(default, rename = "AnchorID")]
    anchor_id: Option<String>,
    #[serde(default)]
    more: bool,
}

#[derive(Debug, serde::Deserialize)]
struct SharedLinkDto {
    #[serde(rename = "VolumeID")]
    volume_id: String,
    #[serde(rename = "ShareID")]
    share_id: String,
    #[serde(rename = "LinkID")]
    link_id: String,
    /// A number, also one PdMount does not know.
    #[serde(default, rename = "ShareTargetType")]
    target_type: serde_json::Value,
}

/// Share target types already warned about, once per type and process.
static UNKNOWN_SHARE_TYPES: SeenNodes = SeenNodes::new();

impl SharedLinkDto {
    /// Share, volume, root and kind of a link PdMount mounts: a folder (1)
    /// or a file (2). Root (0), album (3), photo (4) and Proton documents
    /// (5) are left out quietly, as before; a type the official clients do
    /// not know either is left out with a warning, once per type.
    fn entry(self) -> Option<(String, String, String, NodeKind)> {
        let kind = match self.target_type.as_u64() {
            Some(1) => NodeKind::Folder,
            Some(2) => NodeKind::File,
            Some(0 | 3..=5) => return None,
            _ => {
                let raw = self.target_type.to_string();
                let first = {
                    let mut seen = UNKNOWN_SHARE_TYPES.0.get_or_init(Default::default).lock();
                    if seen.len() >= SeenNodes::MAX {
                        seen.clear();
                    }
                    seen.insert(raw.clone())
                };
                if first {
                    tracing::warn!(
                        share_type = %raw,
                        link = %self.link_id,
                        "a shared item of a type PdMount does not know is left out"
                    );
                }
                return None;
            }
        };
        Some((self.share_id, self.volume_id, self.link_id, kind))
    }
}

/// The links of the shared-with-me listing PdMount mounts, page by page as
/// the official clients read it (`More` and `AnchorID`), at most
/// [`MAX_SHARED_PAGES`]; one refresh of a rejected token per page.
async fn shared_links(
    api: &SharedApi,
    credential: &TokenCredential,
) -> Result<Vec<(String, String, String, NodeKind)>> {
    let mut links = Vec::new();
    let mut anchor: Option<String> = None;
    for _ in 0..MAX_SHARED_PAGES {
        let page = with_reauth(credential, || async {
            api.page(credential, anchor.as_deref())
                .await
                .map_err(map_error)
        })
        .await?;
        links.extend(page.links.into_iter().filter_map(SharedLinkDto::entry));
        match page.anchor_id {
            Some(next) if page.more && !next.is_empty() => anchor = Some(next),
            _ => break,
        }
    }
    Ok(links)
}

/// PdMount's client of the timeline endpoint (`volumes/<id>/photos`), sent
/// as the SDK's `DefaultPhotosApiClient::get_timeline_photos` sends it, read
/// into PdMount's own types ([`TimelineDto`]): the SDK's take tags as a
/// closed enum (0-9) and capture times as what chrono holds, so one photo
/// with a newer tag or a far capture time failed the whole page, and with it
/// the timeline and the Photos events, for good (D119).
struct TimelineClient {
    http: reqwest_middleware::ClientWithMiddleware,
    base: reqwest::Url,
    credential: TokenCredential,
}

impl TimelineClient {
    /// One page: the first with `after` `None`, else the page after the
    /// item `after`.
    async fn page(&self, volume: &str, after: Option<&LinkId>) -> anyhow::Result<TimelineDto> {
        let mut url = self.base.join(&format!("volumes/{volume}/photos"))?;
        if let Some(after) = after {
            url.query_pairs_mut()
                .append_pair("PreviousPageLastLinkID", after.as_str());
        }
        let (access, _) = self.credential.get_tokens().await?;
        let response = self
            .http
            .get(url)
            .header("Authorization", format!("Bearer {access}"))
            .header("x-pm-uid", self.credential.session_id().raw())
            .send()
            .await?;
        let status = response.status();
        let headers = response.headers().clone();
        // A body cut off is the connection's failure, not an empty page.
        let body = response.text().await?;
        parse_timeline(status, &headers, &body)
    }
}

/// A timeline page as the server sends it, with the fields PdMount uses.
/// `Photos` has no default: an error object with a 2xx status must not read
/// as an empty page, which ends the timeline.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct TimelineDto {
    #[serde(default)]
    code: Option<u64>,
    photos: Vec<TimelinePhotoDto>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct TimelinePhotoDto {
    #[serde(rename = "LinkID")]
    link_id: String,
    /// Seconds, as claimed: any number (or none) is read.
    #[serde(default)]
    capture_time: serde_json::Value,
    #[serde(default)]
    related_photos: Vec<RelatedPhotoDto>,
    /// Numbers, also the ones PdMount does not know.
    #[serde(default)]
    tags: Vec<serde_json::Value>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RelatedPhotoDto {
    #[serde(rename = "LinkID")]
    link_id: String,
    #[serde(default)]
    capture_time: serde_json::Value,
}

impl TimelinePhotoDto {
    fn item(self) -> TimelineItem {
        TimelineItem {
            link: LinkId::new(self.link_id),
            capture_time: seconds(&self.capture_time),
            // A tag over 255 means nothing to PdMount: left out.
            tags: self
                .tags
                .iter()
                .filter_map(serde_json::Value::as_u64)
                .filter_map(|tag| u8::try_from(tag).ok())
                .collect(),
            related: self
                .related_photos
                .into_iter()
                .map(|related| RelatedPhoto {
                    link: LinkId::new(related.link_id),
                    capture_time: seconds(&related.capture_time),
                })
                .collect(),
        }
    }
}

/// A claimed capture time in seconds: an integer as it is (beyond `i64`
/// saturated), a fraction cut, anything else the epoch, as the SDK reads a
/// missing one. The tree places what no four-digit year holds at the epoch.
fn seconds(value: &serde_json::Value) -> i64 {
    if let Some(seconds) = value.as_i64() {
        return seconds;
    }
    if value.as_u64().is_some() {
        return i64::MAX;
    }
    // `as` saturates, and NaN becomes 0.
    value.as_f64().map_or(0, |seconds| seconds as i64)
}

/// A timeline response: a non-2xx status or a `Code` other than 1000 is the
/// API's error, classified as any SDK error ([`map_error`]).
fn parse_timeline(
    status: reqwest::StatusCode,
    headers: &reqwest::header::HeaderMap,
    body: &str,
) -> anyhow::Result<TimelineDto> {
    parse_api_page("timeline", status, headers, body, |page: &TimelineDto| {
        page.code
    })
}

/// A page of PdMount's own readers: a non-2xx status or a `Code` other than
/// 1000 (`code` reads it from the page) is the API's error, classified as
/// any SDK error ([`map_error`]); a body that does not parse is an error
/// with its start, `what` naming the endpoint.
fn parse_api_page<T: serde::de::DeserializeOwned>(
    what: &str,
    status: reqwest::StatusCode,
    headers: &reqwest::header::HeaderMap,
    body: &str,
    code: impl Fn(&T) -> Option<u64>,
) -> anyhow::Result<T> {
    if !status.is_success() {
        return Err(ApiError::from_http(status, headers, body).into());
    }
    let refused = || {
        ApiError::from_body(body)
            .filter(|api| api.code != Some(1000))
            .map(anyhow::Error::from)
    };
    match serde_json::from_str::<T>(body) {
        Ok(page) if code(&page).is_none_or(|code| code == 1000) => Ok(page),
        Ok(_) => Err(refused().unwrap_or_else(|| anyhow::anyhow!("the {what} answered an error"))),
        Err(error) => Err(refused().unwrap_or_else(|| {
            let cut = body
                .char_indices()
                .nth(512)
                .map_or(body.len(), |(at, _)| at);
            anyhow::anyhow!("{what}: JSON parse error: {error}. Body: {}", &body[..cut])
        })),
    }
}

pub struct ProtonBackend {
    /// Shared by the backends of every tree of the session
    /// ([`ProtonBackend::tree`]), so a new login reaches all of them.
    live: Arc<parking_lot::RwLock<Live>>,
    username: String,
    volume: VolumeId,
    root: LinkId,
    /// Whether `root` is My Files' root (`get_my_files_folder`); a further
    /// tree's root is fetched by its id.
    my_files: bool,
    /// A tree of the Photos volume ([`ProtonBackend::photos_tree`]): its
    /// calls go through the Photos clients' drive client.
    photos_tree: bool,
    block_lists: ProtonBlockLists,
    /// Creator and creation time by share id: they never change, so the
    /// shared-with-me listing asks for each share once (M5.12).
    share_info: Mutex<HashMap<String, ShareInfo>>,
}

/// What `get_share` says about a share that the listing uses.
#[derive(Debug, Clone)]
struct ShareInfo {
    creator: String,
    created: Option<SystemTime>,
}

/// Pages of the shared-with-me listing read at most (each holds up to
/// 150 links): a bound on what the server can make PdMount hold.
const MAX_SHARED_PAGES: usize = 64;

/// Access tokens for [`with_reauth`].
#[async_trait::async_trait]
trait Reauth {
    /// The access token a call is about to use.
    async fn access_token(&self) -> anyhow::Result<String>;
    /// A token that replaces `rejected`; one refresh serves every caller that
    /// was rejected with the same token.
    async fn refreshed(&self, rejected: String) -> anyhow::Result<String>;
}

#[async_trait::async_trait]
impl Reauth for TokenCredential {
    async fn access_token(&self) -> anyhow::Result<String> {
        self.get_tokens().await.map(|(access, _)| access)
    }

    async fn refreshed(&self, rejected: String) -> anyhow::Result<String> {
        self.get_refreshed_access_token(rejected).await
    }
}

/// Runs `call`; when the server rejects the access token, refreshes it and
/// runs `call` once more. The drive API client sends the token but does not
/// refresh it, so this is the only place an expired token is renewed between
/// the daemon's proactive checks. A failed refresh is classified as any SDK
/// error: an expired refresh token is `Unauthorized`, anything else transient.
async fn with_reauth<T, F, Fut>(reauth: &impl Reauth, call: F) -> Result<T>
where
    F: Fn() -> Fut,
    Fut: std::future::Future<Output = Result<T>>,
{
    let token = reauth.access_token().await.map_err(map_error)?;
    match call().await {
        Err(BackendError::Unauthorized) => {
            reauth.refreshed(token).await.map_err(map_error)?;
            call().await
        }
        other => other,
    }
}

impl ProtonBackend {
    /// Resolves the My Files root; fails if the drive is not reachable.
    pub async fn new(
        client: ProtonDriveClient,
        credential: TokenCredential,
        username: String,
    ) -> Result<Self> {
        let root = with_reauth(&credential, || async {
            client.get_my_files_folder().await.map_err(map_error)
        })
        .await?;
        Ok(Self {
            volume: root.base.uid.volume_id.clone(),
            root: LinkId::new(root.base.uid.link_id.raw()),
            my_files: true,
            photos_tree: false,
            live: Arc::new(parking_lot::RwLock::new(Live {
                client,
                credential,
                photos: None,
                shared: None,
            })),
            username,
            block_lists: ProtonBlockLists::default(),
            share_info: Mutex::new(HashMap::new()),
        })
    }

    /// A backend for a drive whose volume and root are known from an
    /// earlier run, so nothing is asked of the server: mounting without a
    /// connection (docs/design/09-sync-engine.md §9.6). Calls fail with `Offline` until it is reachable.
    pub fn with_root(
        client: ProtonDriveClient,
        credential: TokenCredential,
        username: String,
        volume: impl Into<String>,
        root: LinkId,
    ) -> Self {
        Self {
            live: Arc::new(parking_lot::RwLock::new(Live {
                client,
                credential,
                photos: None,
                shared: None,
            })),
            username,
            volume: VolumeId::new(volume.into()),
            root,
            my_files: true,
            photos_tree: false,
            block_lists: ProtonBlockLists::default(),
            share_info: Mutex::new(HashMap::new()),
        }
    }

    /// The backend of a further tree (M5.10, D080): the folder `root` on
    /// `volume`, over this backend's session, client and transfer limits.
    /// Every node id it builds is on that volume; `root` and `account`
    /// name the tree's root, and `poll_events` follows that volume.
    pub fn tree(&self, volume: impl Into<String>, root: LinkId) -> Self {
        Self {
            live: Arc::clone(&self.live),
            username: self.username.clone(),
            volume: VolumeId::new(volume.into()),
            root,
            my_files: false,
            photos_tree: false,
            block_lists: ProtonBlockLists::default(),
            share_info: Mutex::new(HashMap::new()),
        }
    }

    /// The backend of the Photos tree (M5.13, D113): [`ProtonBackend::tree`]
    /// for the Photos volume and root, whose calls go through the Photos
    /// clients ([`ProtonBackend::set_photos`]), as the official Photos
    /// client reads photos.
    pub fn photos_tree(&self, volume: impl Into<String>, root: LinkId) -> Self {
        Self {
            photos_tree: true,
            ..self.tree(volume, root)
        }
    }

    /// Continues with a new login's connection (the same account), the
    /// Photos clients of the new session with it in one write, so no call
    /// finds one session's drive client beside another's Photos clients
    /// (D119). Calls already running finish on the old session.
    pub fn replace_session(
        &self,
        client: ProtonDriveClient,
        credential: TokenCredential,
        photos: Option<PhotosClients>,
    ) {
        let mut live = self.live.write();
        *live = Live {
            client,
            credential,
            photos,
            shared: live.shared.take(),
        };
    }

    /// The shared-with-me reader for `session`'s API (F1); a Shared mount's
    /// listing fails without it (logged).
    pub fn set_shared_api(&self, session: &ProtonAPISession) {
        match SharedApi::new(session) {
            Ok(api) => self.live.write().shared = Some(api),
            Err(error) => tracing::warn!(
                error = %format!("{error:#}"),
                "cannot make the shared-with-me client"
            ),
        }
    }

    /// The session's Photos clients (M5.13), for a Photos mount.
    pub fn set_photos(&self, photos: Option<PhotosClients>) {
        self.live.write().photos = photos;
    }

    /// The Photos clients, with the Photos volume found: `NotFound` when
    /// the account has no Photos. A call uses the clients this returns,
    /// and their credential, from its start to its end, its retry
    /// included, whatever a new login replaces meanwhile.
    async fn photos_ready(&self) -> Result<(PhotosClients, PhotosVolume)> {
        let photos = self
            .live
            .read()
            .photos
            .clone()
            .ok_or(BackendError::Unsupported("Photos without its clients"))?;
        let volume = photos
            .ready
            .get_or_try_init(|| async {
                let root = with_reauth(&photos.credential, || async {
                    photos
                        .client
                        .get_photos_root_folder()
                        .await
                        .map_err(map_error)
                })
                .await?;
                Ok::<_, BackendError>(PhotosVolume {
                    volume: root.base.uid.volume_id.raw().to_owned(),
                    root: link_of(&root.base.uid),
                })
            })
            .await?
            .clone();
        Ok((photos, volume))
    }

    /// The volume id, kept for [`ProtonBackend::with_root`].
    pub fn volume_id(&self) -> &str {
        self.volume.raw()
    }

    /// The drive client of a call and the credential of its session, read
    /// together. A Photos tree's goes through the Photos API: the clients
    /// [`ProtonBackend::photos_ready`] gives, never My Files' client (D119).
    async fn session_for_call(&self) -> Result<(ProtonDriveClient, TokenCredential)> {
        if self.photos_tree {
            let (photos, _) = self.photos_ready().await?;
            return Ok((photos.drive, photos.credential));
        }
        let live = self.live.read();
        Ok((live.client.clone(), live.credential.clone()))
    }

    /// Runs `call` on the session's client, with one token refresh on a
    /// rejected token ([`with_reauth`]); the retry uses the same client and
    /// credential. A Photos tree finds the Photos share first, once per
    /// session.
    async fn authed<T, F, Fut>(&self, call: F) -> Result<T>
    where
        F: Fn(ProtonDriveClient) -> Fut,
        Fut: std::future::Future<Output = Result<T>>,
    {
        let (client, credential) = self.session_for_call().await?;
        with_reauth(&credential, || call(client.clone())).await
    }

    /// Deletes everything in the account's trash for good (`pdmount trash
    /// empty`, D036). Not part of `Backend`: the mount never needs it.
    pub async fn empty_trash(&self) -> Result<()> {
        self.authed(|client| async move { client.empty_trash().await.map_err(map_error) })
            .await
    }

    fn node_uid(&self, link: &LinkId) -> NodeUid {
        NodeUid::from_parts(self.volume.raw(), link.as_str())
    }

    /// The fork's expectation of `keys` (D146 amended): each node's digest
    /// as the core last saw it. A value that is not a digest is left out.
    fn expected_keys(&self, keys: &KnownKeys) -> ExpectedKeyMaterial {
        let mut expected = ExpectedKeyMaterial::new();
        for (link, key_material) in keys.iter() {
            match hex::decode(key_material.as_str())
                .ok()
                .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
            {
                Some(digest) => expected.insert(self.node_uid(link), KeyMaterialDigest(digest)),
                None => tracing::debug!(%link, "ignoring key material that is not a digest"),
            }
        }
        expected
    }

    /// A write whose node had other key material than expected (D146
    /// amended): nothing was sent; the node is decoded again, fresh, so
    /// that the core takes over its digest and signatures, as a listing or
    /// an event would.
    async fn with_fresh<T>(&self, result: Result<T>) -> Result<T> {
        let Err(BackendError::KeyMaterialChanged { node, fresh: None }) = result else {
            return result;
        };
        let fresh = match self.get_nodes_checked(std::slice::from_ref(&node)).await {
            Ok(mut found) => found.pop().and_then(NodeLookup::found).map(Box::new),
            Err(error) => {
                tracing::warn!(link = %node, %error, "a node whose key material changed could not be read again");
                None
            }
        };
        tracing::warn!(
            link = %node,
            "a node's key material changed since it was read; the write was not sent"
        );
        Err(BackendError::KeyMaterialChanged { node, fresh })
    }

    fn revision_uid(&self, file: &LinkId, revision: &RevisionId) -> RevisionUid {
        RevisionUid::new(
            self.node_uid(file),
            proton_drive_sdk::revision::RevisionId::new(revision.as_str().to_owned()),
        )
    }

    /// The block pages of one revision, through the session's client.
    fn pages(&self, file: &LinkId, revision: &RevisionId) -> ProtonPages<'_> {
        ProtonPages {
            backend: self,
            uid: self.revision_uid(file, revision),
        }
    }

    /// The claimed plaintext block sizes of `revision` from its node, when
    /// it is the node's active revision and declares them (fork P4): the
    /// layout without a block listing. The node usually comes from the
    /// SDK's cache.
    async fn node_block_sizes(
        &self,
        file: &LinkId,
        revision: &RevisionId,
    ) -> Result<Option<Vec<u32>>> {
        let uid = self.node_uid(file);
        let node = self
            .authed(|client| {
                let uid = uid.clone();
                async move { client.get_node(uid).await.map_err(map_error) }
            })
            .await?;
        let PotentialObject::Node(Node::File(file) | Node::Photo(file)) = node else {
            return Ok(None);
        };
        let active = file.active_revision;
        if active.uid.revision_id.raw() != revision.as_str() {
            return Ok(None);
        }
        Ok(active
            .claimed_block_sizes
            .filter(|sizes| !sizes.is_empty())
            .and_then(|sizes| sizes.iter().map(|&size| u32::try_from(size).ok()).collect()))
    }
}

/// [`PageSource`] of one revision on the Proton API (fork P30).
struct ProtonPages<'a> {
    backend: &'a ProtonBackend,
    uid: RevisionUid,
}

#[async_trait::async_trait]
impl PageSource for ProtonPages<'_> {
    type Target = BlockTarget;
    type Meta = RevisionDto;

    async fn page(&self, from: u32, size: u32) -> Result<Page<BlockTarget, RevisionDto>> {
        let from = i32::try_from(from).map_err(|_| BackendError::NotFound)?;
        let size = i32::try_from(size).unwrap_or(i32::MAX);
        let (listing, content_key) = self
            .backend
            .authed(|client| {
                let uid = self.uid.clone();
                async move {
                    let listing = client
                        .get_block_page(&uid, from, size)
                        .await
                        .map_err(map_error)?;
                    let secrets = FileOperations::get_secrets(&client, uid.node_uid.clone())
                        .await
                        .map_err(map_error)?;
                    Ok((listing, secrets.content_key))
                }
            })
            .await?;
        let blocks = listing
            .blocks
            .into_iter()
            .map(|block| Listed {
                index: block.index.max(0) as u32,
                hash: block.hash_digest,
                target: BlockTarget {
                    bare_url: block.bare_url,
                    token: block.token,
                    content_key: content_key.clone(),
                },
            })
            .collect();
        Ok(Page {
            blocks,
            meta: listing.revision,
        })
    }

    async fn verify(&self, meta: &RevisionDto, hashes: &[&[u8]]) -> Result<()> {
        self.backend
            .authed(|client| {
                let uid = self.uid.clone();
                async move {
                    client
                        .verify_listed_block_hashes(&uid, meta, hashes)
                        .await
                        .map_err(map_error)
                }
            })
            .await
    }
}

/// A file's size from what its uploader claims. The claimed block sizes win
/// over the claimed size: blocks are what reads and staging use, and a
/// claimed size no block list backs must not size a staging file (S-5).
fn file_size(claimed_size: Option<i64>, block_sizes: Option<&[i32]>) -> Option<u64> {
    let claimed = claimed_size.and_then(|size| u64::try_from(size).ok());
    let Some(sizes) = block_sizes.filter(|sizes| !sizes.is_empty()) else {
        return claimed;
    };
    let sum = sizes.iter().fold(0u64, |sum, &size| {
        sum.saturating_add(u64::try_from(size).unwrap_or(0))
    });
    if claimed.is_some_and(|claimed| claimed != sum) {
        tracing::debug!(
            claimed = claimed_size,
            blocks = sum,
            "claimed size differs from the block sizes; using the block sizes"
        );
    }
    Some(sum)
}

/// The size of a file whose revision claims neither a size nor block
/// sizes (fork P4 leaves it unknown since M6.0.4.11): its encrypted storage
/// size, an upper bound, logged once per node at WARN. Reads of such a file
/// end in EIO at the last block instead of showing it empty; the official
/// clients show its size as unknown (docs/design/06-read-path.md §6.1).
fn estimated_size(uid: &NodeUid, storage_size: i64) -> Option<u64> {
    let size = u64::try_from(storage_size).ok()?;
    if first_for_node(&ESTIMATED_SIZES, uid) {
        tracing::warn!(
            link = %link_of(uid),
            storage_size,
            "a file claims no size; its encrypted size stands in, and its last block will not read"
        );
    }
    Some(size)
}

/// Nodes already logged by [`estimated_size`].
static ESTIMATED_SIZES: SeenNodes = SeenNodes::new();

/// Nodes a warning was logged for, so that it is logged once per node and
/// process; at most [`SeenNodes::MAX`], then it starts again.
struct SeenNodes(std::sync::OnceLock<Mutex<std::collections::HashSet<String>>>);

impl SeenNodes {
    const MAX: usize = 10_000;

    const fn new() -> Self {
        Self(std::sync::OnceLock::new())
    }
}

/// Whether `uid` is new to `seen` (and now in it).
fn first_for_node(seen: &SeenNodes, uid: &NodeUid) -> bool {
    let mut set = seen.0.get_or_init(Default::default).lock();
    if set.len() >= SeenNodes::MAX {
        set.clear();
    }
    set.insert(uid.to_string())
}

fn link_of(uid: &NodeUid) -> LinkId {
    LinkId::new(uid.link_id.raw())
}

fn system_time(time: chrono::DateTime<chrono::Utc>) -> SystemTime {
    SystemTime::from(time)
}

/// Parses the octal permission string stored under [`MODE_METADATA_KEY`].
fn parse_mode(value: &str) -> Option<u32> {
    u32::from_str_radix(value.trim(), 8)
        .ok()
        .filter(|mode| *mode <= 0o7777)
}

/// Which of a node's signatures did not verify (fork P27 amended, D144):
/// its name's; its key's (`author`: the passphrase, a file's content key, a
/// folder's hash key and extended attributes); and a file's content's
/// (`content_author`: the active revision's extended attributes), each with
/// the signer it claims.
fn unverified_signatures(node: &Node) -> Vec<(SignaturePart, Option<String>)> {
    fn claimed(error: &proton_drive_sdk::protobuf::SignatureVerificationError) -> Option<String> {
        error
            .claimed_author
            .as_ref()
            .map(|author| author.email_address.clone())
            .filter(|email| !email.is_empty())
    }
    let base = node.base();
    let mut unverified = Vec::new();
    if let PotentialObject::Degraded(error) = &base.name_author {
        unverified.push((SignaturePart::Name, claimed(error)));
    }
    if let PotentialObject::Degraded(error) = &base.author {
        unverified.push((SignaturePart::Key, claimed(error)));
    }
    if let Node::File(file) | Node::Photo(file) = node
        && let Some(PotentialObject::Degraded(error)) = &file.active_revision.content_author
    {
        unverified.push((SignaturePart::Content, claimed(error)));
    }
    unverified
}

/// Nodes already logged by [`unverified_of`].
static UNVERIFIED: SeenNodes = SeenNodes::new();

/// The node's failed signatures for [`RemoteNode::unverified`] (D132),
/// logged at WARN once per node and process. The `key` part's digest covers
/// the fork's digest of the link's key material (P27, D146). An all-zero one
/// (a node not built from a link: an entity cache entry from before the
/// field, which no conversion here reads) is taken as it is: an accept bound
/// to it covers no other key material, and none bound to real key material
/// covers it.
fn unverified_of(node: &Node) -> Option<Unverified> {
    let failed = unverified_signatures(node);
    if failed.is_empty() {
        return None;
    }
    let parts: Vec<(SignaturePart, Option<&str>)> = failed
        .iter()
        .map(|(part, signer)| (*part, signer.as_deref()))
        .collect();
    let revision = match node {
        Node::File(file) | Node::Photo(file) => {
            Some(RevisionId::new(file.active_revision.uid.revision_id.raw()))
        }
        Node::Folder(_) | Node::Album(_) => None,
    };
    let unverified = Unverified::of(
        &link_of(node.uid()),
        &node.base().name,
        revision.as_ref(),
        &node.base().key_material_digest.to_hex(),
        &parts,
    )?;
    warn_unverified(node.uid(), &unverified);
    Some(unverified)
}

/// Logs a node whose signatures do not verify at WARN, once per node and
/// process. Returns whether it logged.
fn warn_unverified(uid: &NodeUid, unverified: &Unverified) -> bool {
    if !first_for_node(&UNVERIFIED, uid) {
        return false;
    }
    tracing::warn!(
        link = %link_of(uid),
        signatures = ?unverified.parts().iter().map(|part| part.as_str()).collect::<Vec<_>>(),
        "a node's signatures do not verify; the root's `signatures` mode decides whether it opens"
    );
    true
}

/// The node's key-material digest (fork P27, D146) as the core keeps it.
/// All zeros, which the fork gives only a node it did not build from a link
/// or a creation request, is unknown: it would expect nothing real.
fn key_material_of(digest: &KeyMaterialDigest) -> Option<KeyMaterial> {
    (digest.as_bytes() != &[0; 32]).then(|| KeyMaterial::new(digest.to_hex()))
}

fn convert_node(node: Node) -> RemoteNode {
    let unverified = unverified_of(&node);
    let key_material = key_material_of(&node.base().key_material_digest);
    match node {
        Node::Folder(folder) | Node::Album(folder) => RemoteNode {
            link_id: link_of(&folder.base.uid),
            parent_link_id: folder.base.parent_uid.as_ref().map(link_of),
            name: folder.base.name,
            kind: NodeKind::Folder,
            active_revision: None,
            size: None,
            mtime: folder
                .claimed_modification_time
                .or(Some(folder.base.creation_time))
                .map(system_time),
            mode: None,
            sha1: None,
            name_hash: None,
            trashed: folder.base.trash_time.is_some(),
            unverified,
            key_material,
        },
        Node::File(file) | Node::Photo(file) => {
            let base = file.base.base;
            let revision = file.active_revision;
            let mode = revision
                .additional_claimed_metadata
                .iter()
                .flatten()
                .find(|property| property.key == MODE_METADATA_KEY)
                .and_then(|property| parse_mode(&property.value));
            RemoteNode {
                link_id: link_of(&base.uid),
                parent_link_id: base.parent_uid.as_ref().map(link_of),
                name: base.name,
                kind: NodeKind::File,
                active_revision: Some(RevisionId::new(revision.uid.revision_id.raw())),
                size: file_size(
                    revision.claimed_size,
                    revision.claimed_block_sizes.as_deref(),
                )
                .or_else(|| estimated_size(&base.uid, revision.size_on_cloud_storage)),
                // Without a claimed mtime, the revision's commit time.
                mtime: Some(system_time(
                    revision
                        .claimed_modification_time
                        .unwrap_or(revision.creation_time),
                )),
                mode,
                sha1: revision
                    .claimed_digests
                    .sha1
                    .and_then(|digest| <[u8; 20]>::try_from(digest).ok()),
                name_hash: None,
                trashed: base.trash_time.is_some(),
                unverified,
                key_material,
            }
        }
    }
}

/// Lowercase hex of a name hash digest.
fn hash_to_hex(digest: &[u8]) -> NameHash {
    NameHash::new(hex::encode(digest))
}

/// The digest behind a hex name hash; `None` when `text` is not hex.
fn hash_from_hex(text: &str) -> Option<Vec<u8>> {
    hex::decode(text).ok()
}

/// The first cause of type `T` in an SDK error's chain.
fn cause<T: std::error::Error + 'static>(error: &anyhow::Error) -> Option<&T> {
    error.chain().find_map(|cause| cause.downcast_ref::<T>())
}

/// The plaintext did not fit the buffer it was written to: a full
/// `Cursor<&mut [u8]>` refuses the rest with `WriteZero`.
fn overflowed(error: &anyhow::Error) -> bool {
    cause::<std::io::Error>(error).is_some_and(|e| e.kind() == std::io::ErrorKind::WriteZero)
}

/// Classifies an SDK error (docs/design/appendix-a-error-mapping.md).
fn map_error(error: anyhow::Error) -> BackendError {
    classify(&error)
}

/// [`map_error`] for an error the caller keeps: a session check at the
/// start, say, whose rate limit a retry must honour (D106).
pub fn classify(error: &anyhow::Error) -> BackendError {
    // Before anything sent (D146 amended); the adapter reads the node again.
    if let Some(changed) = KeyMaterialChanged::find_in(error) {
        return BackendError::KeyMaterialChanged {
            node: link_of(&changed.node_uid),
            fresh: None,
        };
    }
    if let Some(conflict) = cause::<NodeWithSameNameExistsError>(error) {
        return BackendError::AlreadyExists {
            existing: conflict
                .conflict
                .as_ref()
                .and_then(|c| c.link_id.as_ref())
                .map(|link| LinkId::new(link.raw())),
        };
    }
    if let Some(conflict) = cause::<RevisionDraftConflictError>(error) {
        return BackendError::RevisionConflict {
            current: conflict
                .conflict
                .as_ref()
                .and_then(|c| c.revision_id.as_ref())
                .map(|revision| RevisionId::new(revision.raw())),
        };
    }
    if cause::<DataIntegrityException>(error).is_some()
        || cause::<CompletedDownloadManifestVerificationException>(error).is_some()
        || cause::<proton_drive_sdk::error::ChecksumMismatchIntegrityException>(error).is_some()
        || cause::<proton_drive_sdk::error::ContentSizeMismatchIntegrityException>(error).is_some()
        // A block that fails its check before upload, twice (P20).
        || cause::<proton_drive_sdk::error::IntegrityException>(error).is_some()
    {
        return BackendError::Integrity(format!("{error:#}"));
    }
    if let Some(refresh) = cause::<TokenRefreshError>(error) {
        return if refresh.is_refresh_token_expired() {
            BackendError::Unauthorized
        } else {
            BackendError::Transient(format!("{error:#}"))
        };
    }
    if let Some(api) = ApiError::find(error) {
        return map_api_error(api, error);
    }
    if let Some(too_many) = cause::<TooManyRequestsException>(error) {
        return BackendError::RateLimited {
            retry_after: too_many.retry_after,
        };
    }
    if let Some(transfer) = cause::<HttpTransferError>(error) {
        return map_transfer_error(transfer, error);
    }
    if let Some(http) = transport_error(error) {
        if http.is_connect() {
            return BackendError::Offline(format!("{error:#}"));
        }
        // A connection that broke while the request or the answer was on
        // its way (reset, closed, cut short): the next attempt may succeed,
        // and the next connect tells whether the drive is unreachable.
        if http.is_timeout() || http.is_request() || http.is_body() || http.is_decode() {
            return BackendError::Transient(format!("{error:#}"));
        }
    }
    if error
        .chain()
        .any(|cause| cause.to_string().contains(USER_KEYS_LOCKED))
    {
        tracing::warn!("the account keys cannot be unlocked; a new login is needed");
        return BackendError::Unauthorized;
    }
    BackendError::Other(format!("{error:#}"))
}

/// `ProtonAccountClient::get_user_keys` when no passphrase opens an active
/// key. The SDK has no error type for it; only a new login can help, as with
/// a rejected session (D085). A test runs the SDK's own path.
const USER_KEYS_LOCKED: &str = "none could be unlocked";

/// Whether an SDK error (a session check, say) is a failure to connect, as
/// opposed to an answer from the server.
pub fn is_connection_error(error: &anyhow::Error) -> bool {
    transport_error(error).is_some_and(reqwest::Error::is_connect)
}

/// The SDK's adopted server time offset in this process (server time minus
/// device time, in seconds), which dates keys and signatures and the time they
/// are verified at; `None` while no Drive API answer has been adopted and the
/// device clock is used (fork P19 amended, P29).
pub fn server_time_offset() -> Option<i64> {
    proton_drive_sdk::server_time::offset_seconds()
}

/// Passes a Drive API answer's server time (Unix seconds) through the SDK's
/// offset rules, as the answers of a mount's clients are.
pub fn observe_server_time(server_unix_seconds: i64) {
    proton_drive_sdk::server_time::update(server_unix_seconds);
}

/// The `reqwest::Error` behind an SDK error. Drive API calls go through
/// `reqwest_middleware`, whose `Error::Reqwest` is `#[error(transparent)]`: the
/// `reqwest::Error` is then not part of `anyhow::Error::chain()` and has to be
/// taken out of the middleware error.
fn transport_error(error: &anyhow::Error) -> Option<&reqwest::Error> {
    error.chain().find_map(|cause| {
        cause.downcast_ref::<reqwest::Error>().or_else(|| {
            match cause.downcast_ref::<reqwest_middleware::Error>() {
                Some(reqwest_middleware::Error::Reqwest(http)) => Some(http),
                _ => None,
            }
        })
    })
}

/// Runs a block download, and once more when its body was cut off on the
/// way (parity R6): the fork retries a failed connect, a timeout and a
/// retryable status itself, refreshes an expired target and fetches a block
/// whose hash does not match once more (P2), but fails at once when the
/// connection breaks while the block is read. The JS SDK retries any failed
/// block once. A second cut is the error (`Transient`).
async fn once_more_if_cut<T, F, Fut>(index: i32, download: F) -> anyhow::Result<T>
where
    F: Fn() -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<T>>,
{
    match download().await {
        Err(error) if cut_off(&error) => {
            tracing::warn!(
                block = index,
                error = %format!("{error:#}"),
                "a block's transfer was cut off; fetching it once more"
            );
            download().await
        }
        other => other,
    }
}

/// The connection broke while an answer's body was on its way.
fn cut_off(error: &anyhow::Error) -> bool {
    transport_error(error).is_some_and(|http| http.is_body() || http.is_decode())
}

/// A failed block transfer (download, or upload to the storage endpoint).
fn map_transfer_error(transfer: &HttpTransferError, error: &anyhow::Error) -> BackendError {
    match transfer.status {
        401 => BackendError::Unauthorized,
        429 => BackendError::RateLimited {
            retry_after: transfer.retry_after,
        },
        _ if transfer.is_retryable() => BackendError::Transient(format!("{error:#}")),
        _ => BackendError::Other(format!("{error:#}")),
    }
}

/// Code of a refused rename or move (M3.1, S6–S8); the node's state tells
/// the cases apart ([`refused_move`]), the message only as a last resort.
const CODE_REFUSED: u32 = 2000;
/// Code of a commit whose draft was removed meanwhile (M3.1, S3).
const CODE_NOT_IN_DRAFT: u32 = 2511;
/// Folders read at most, from a move's target up, to find a cycle.
const MAX_ANCESTORS: usize = 128;

/// Whether an SDK error is the server's refusal of a rename or move.
fn is_refused(error: &anyhow::Error) -> bool {
    ApiError::find(error)
        .is_some_and(|api| api.code == Some(CODE_REFUSED) && !api.is_unauthorized())
}

/// What a rename or move that the server refused with code 2000 ran into,
/// read from the node's state as C#'s `NodeMoveOperation` reads the node
/// again (`Nodes/Move/NodeMoveOperation.cs:252-253`, `:313-344`), not from
/// the English message, which the server may reword (parity N2):
/// - the node is gone or trashed, or the move's target folder is: `NotFound`
///   (the journal tells them apart);
/// - its name hash is no longer `expected`: renamed or moved meanwhile, also
///   by this device's earlier attempt whose answer was lost: `NameConflict`;
/// - a move into the node itself or one of its descendants: `InvalidMove`;
/// - another node has `new_name` in the target folder: `AlreadyExists`;
/// - none of these (an unchanged node whose hash was refused): `NameConflict`,
///   which the journal parks after reading the node again (docs/design/08-namespace-operations.md §8.3).
///
/// When a read fails, or a node on the way cannot be decrypted, the
/// message's reading (`by_message`) decides.
async fn refused_move(
    backend: &dyn Backend,
    node: &LinkId,
    new_parent: Option<&LinkId>,
    new_name: &str,
    expected: Option<&NameHash>,
    by_message: BackendError,
) -> BackendError {
    match refusal_by_state(backend, node, new_parent, new_name, expected).await {
        Ok(decided) => decided,
        Err(error) => {
            tracing::debug!(%node, %error, "a refused rename could not be checked; its message decides");
            by_message
        }
    }
}

async fn refusal_by_state(
    backend: &dyn Backend,
    node: &LinkId,
    new_parent: Option<&LinkId>,
    new_name: &str,
    expected: Option<&NameHash>,
) -> Result<BackendError> {
    let Some(current) = live_node(backend, node).await? else {
        return Ok(BackendError::NotFound);
    };
    if expected.is_some() && current.name_hash.as_ref() != expected {
        return Ok(BackendError::NameConflict);
    }
    let target = match new_parent {
        Some(parent) => {
            let mut at = parent.clone();
            let mut levels = 0;
            loop {
                if at == *node {
                    return Ok(BackendError::InvalidMove);
                }
                let Some(folder) = live_node(backend, &at).await? else {
                    return Ok(BackendError::NotFound);
                };
                match folder.parent_link_id {
                    Some(up) if levels < MAX_ANCESTORS => at = up,
                    Some(_) => return Err(BackendError::Other("too many ancestors".into())),
                    None => break,
                }
                levels += 1;
            }
            parent.clone()
        }
        None => match current.parent_link_id {
            Some(parent) => parent,
            None => return Ok(BackendError::NameConflict),
        },
    };
    let taken = backend
        .list_children(&target)
        .await?
        .into_iter()
        .find(|child| child.name == new_name && child.link_id != *node);
    Ok(match taken {
        Some(child) => BackendError::AlreadyExists {
            existing: Some(child.link_id),
        },
        None => BackendError::NameConflict,
    })
}

/// The node `link`, fresh; `None` when it is gone or trashed. One that
/// cannot be decrypted is an error: its state cannot be read.
async fn live_node(backend: &dyn Backend, link: &LinkId) -> Result<Option<RemoteNode>> {
    match backend
        .get_nodes_checked(std::slice::from_ref(link))
        .await?
        .pop()
    {
        Some(NodeLookup::Found(node)) => Ok((!node.trashed).then_some(node)),
        Some(NodeLookup::Absent) | None => Ok(None),
        Some(NodeLookup::Degraded) => {
            Err(BackendError::Other(format!("{link} cannot be decrypted")))
        }
    }
}

fn map_api_error(api: &ApiError, error: &anyhow::Error) -> BackendError {
    // An expired token can also arrive as HTTP 200 with `Code` 401 in the body
    // (`proton-sdk-rs2` `session.rs` `ensure_authenticated`).
    if api.is_unauthorized() || api.code == Some(401) {
        BackendError::Unauthorized
    } else if api.code == Some(CODE_REFUSED) && api.message.contains("out of date") {
        // Rename answers HTTP 422, move a 2xx body: the status is no signal.
        BackendError::NameConflict
    } else if api.code == Some(CODE_REFUSED) && api.message.contains("sub-folder") {
        BackendError::InvalidMove
    } else if api.code == Some(CODE_NOT_IN_DRAFT) {
        BackendError::Transient(format!("{error:#}"))
    } else if api.is_not_found() {
        BackendError::NotFound
    } else if api.is_already_exists() {
        BackendError::AlreadyExists { existing: None }
    } else if api.is_permission_denied() {
        BackendError::PermissionDenied
    } else if api.is_quota_exceeded() {
        BackendError::QuotaExceeded
    } else if api.is_file_too_large() {
        BackendError::FileTooLarge
    } else if api.is_too_many_children() {
        BackendError::TooManyChildren
    } else if api.is_nesting_too_deep() {
        BackendError::NestingTooDeep
    } else if api.is_rate_limited() {
        BackendError::RateLimited {
            retry_after: api.retry_after,
        }
    } else if api.is_retryable() {
        BackendError::Transient(format!("{error:#}"))
    } else {
        BackendError::Other(format!("{error:#}"))
    }
}

fn convert_event_kind(raw: i32) -> Option<EventKind> {
    use proton_drive_sdk::api::events::VolumeEventType;
    Some(match VolumeEventType::from_raw(raw)? {
        VolumeEventType::Delete => EventKind::Delete,
        VolumeEventType::Create => EventKind::Create,
        VolumeEventType::UpdateMetadata => EventKind::UpdateMetadata,
        VolumeEventType::UpdateContent => EventKind::UpdateContent,
    })
}

/// Content and size of an upload.
async fn open_source(
    source: UploadSource,
) -> Result<(u64, Box<dyn tokio::io::AsyncRead + Unpin + Send>)> {
    match source {
        UploadSource::Bytes(bytes) => {
            Ok((bytes.len() as u64, Box::new(std::io::Cursor::new(bytes))))
        }
        UploadSource::File(path) => {
            let file = tokio::fs::File::open(&path).await.map_err(|e| {
                BackendError::local_io(format_args!("cannot read {}", path.display()), e)
            })?;
            let size = file
                .metadata()
                .await
                .map_err(|e| {
                    BackendError::local_io(format_args!("cannot stat {}", path.display()), e)
                })?
                .len();
            Ok((size, Box::new(file)))
        }
    }
}

/// Additional revision metadata: the permission bits (F10).
fn mode_metadata(
    mode: Option<u32>,
) -> Option<Vec<proton_drive_sdk::meta::AdditionalMetadataProperty>> {
    mode.map(|mode| {
        vec![proton_drive_sdk::meta::AdditionalMetadataProperty {
            key: MODE_METADATA_KEY.into(),
            value: format!("{:o}", mode & 0o7777),
        }]
    })
}

impl ProtonBackend {
    async fn upload(
        uploader: proton_drive_sdk::node::file::upload::FileUploader,
        reader: Box<dyn tokio::io::AsyncRead + Unpin + Send>,
    ) -> Result<proton_drive_sdk::node::file::upload::UploadResult> {
        uploader
            .upload_from_stream_with_revision(reader, Vec::new(), Box::new(|_, _| {}))
            .await
            .map_err(map_error)
    }

    /// One verified, decrypted block, straight into `buf`; returns its
    /// length. Its page is listed when needed and, on the revision's first
    /// read, the rest of the listing for the manifest beside the download
    /// (D135); the block counts once the manifest verified. A block that
    /// decrypts to more than `buf` holds is an integrity failure; the cache
    /// checks the length against the layout.
    async fn download_block_into(
        &self,
        file: &LinkId,
        revision: &RevisionId,
        index: u32,
        buf: &mut [u8],
    ) -> Result<usize> {
        let kept = self.block_lists.revision(file, revision);
        let pages = self.pages(file, revision);
        let uid = pages.uid.clone();
        self.block_lists
            .fetch(&kept, &pages, index, |listed| {
                self.download_listed(uid, listed, buf)
            })
            .await
    }

    /// Downloads one listed block into `buf` (the fork's downloader checks
    /// its hash and refreshes an expired target, P2).
    async fn download_listed(
        &self,
        uid: RevisionUid,
        listed: Listed<BlockTarget>,
        buf: &mut [u8],
    ) -> Result<usize> {
        let index = i32::try_from(listed.index).map_err(|_| BackendError::NotFound)?;
        let capacity = buf.len();
        let too_long = || {
            BackendError::Integrity(format!(
                "block {index} of revision {uid} has more bytes than the {capacity} expected"
            ))
        };
        // `authed` runs the call again after a token refresh, so its
        // closure is `Fn`: it borrows the buffer through a lock.
        let buf = tokio::sync::Mutex::new(buf);
        let (uid, listed) = (&uid, &listed);
        self.authed(|client| {
            let buf = &buf;
            async move {
                let client = &client;
                let download = move || async move {
                    let mut buf = buf.lock().await;
                    let mut out = std::io::Cursor::new(&mut **buf);
                    client
                        .block_downloader()
                        .download_verified(
                            client,
                            uid.clone(),
                            index,
                            listed.target.bare_url.clone(),
                            listed.target.token.clone(),
                            &listed.hash,
                            listed.target.content_key.clone(),
                            &mut out,
                        )
                        .await?;
                    Ok(out.position())
                };
                let len = once_more_if_cut(index, download).await.map_err(|error| {
                    if overflowed(&error) {
                        too_long()
                    } else {
                        map_error(error)
                    }
                })?;
                Ok(len as usize)
            }
        })
        .await
    }
}

#[async_trait::async_trait]
impl Backend for ProtonBackend {
    /// The SDK's revision writer reads this many plaintext bytes per block
    /// (`sdk/node/revision.rs:458`), whatever its doc says about encrypted
    /// sizes; the cache seeds its layout from it.
    fn upload_block_size(&self) -> u64 {
        // The SDK's constant, the same for every client of the session.
        self.live.read().client.target_block_size() as u64
    }

    async fn account(&self) -> Result<AccountInfo> {
        Ok(AccountInfo {
            username: self.username.clone(),
            root: self.root.clone(),
        })
    }

    async fn root(&self) -> Result<RemoteNode> {
        if !self.my_files {
            // A further tree: its root by id, as any node of the volume. A
            // root that cannot be decrypted is not gone (D119).
            return match self
                .get_nodes_checked(std::slice::from_ref(&self.root))
                .await?
                .pop()
            {
                Some(NodeLookup::Found(root)) => Ok(root),
                Some(NodeLookup::Degraded) => Err(BackendError::Transient(
                    "the tree's root cannot be decrypted".into(),
                )),
                Some(NodeLookup::Absent) | None => Err(BackendError::NotFound),
            };
        }
        let root = self
            .authed(|client| async move { client.get_my_files_folder().await.map_err(map_error) })
            .await?;
        Ok(convert_node(Node::Folder(root)))
    }

    async fn list_children(&self, folder: &LinkId) -> Result<Vec<RemoteNode>> {
        Ok(self.list_children_checked(folder).await?.children)
    }

    /// A child that does not decrypt comes back degraded (fork P26) and is
    /// named in [`Listing::degraded`], not left out as if it were gone.
    async fn list_children_checked(&self, folder: &LinkId) -> Result<Listing> {
        let children = self
            .authed(|client| async move {
                client
                    .list_children(
                        self.volume.clone(),
                        Some(proton_drive_sdk::links::LinkId::new(
                            folder.as_str().to_owned(),
                        )),
                    )
                    .await
                    .map_err(map_error)
            })
            .await?;
        let mut listing = Listing::default();
        for child in children {
            match child {
                PotentialObject::Node(node) => {
                    let node = convert_node(node);
                    if !node.trashed {
                        listing.children.push(node);
                    }
                }
                PotentialObject::Degraded(degraded) => {
                    let trashed = match &degraded {
                        DegradedNode::Folder(n) | DegradedNode::Album(n) => n.base.trash_time,
                        DegradedNode::File(n) | DegradedNode::Photo(n) => n.base.trash_time,
                    }
                    .is_some();
                    if !trashed {
                        let link = link_of(degraded.uid());
                        tracing::warn!(
                            %link,
                            folder = %folder,
                            "a child's metadata cannot be decrypted; what is known of it stays"
                        );
                        listing.degraded.push(link);
                    }
                }
            }
        }
        Ok(listing)
    }

    /// Fresh from the API, 50 links per request (P13): `enumerate_nodes`
    /// answers from the SDK's entity cache, which neither our own revisions
    /// nor other devices' changes update, so events would look like echoes
    /// (D035). `get_nodes_uncached` refreshes those cache entries on the way.
    /// Each node carries its name hash (P14), the precondition of `rename`.
    /// The API leaves out links that no longer exist; a node whose
    /// metadata cannot be decrypted is `None` here too
    /// ([`Backend::get_nodes_checked`] tells them apart).
    async fn get_nodes(&self, ids: &[LinkId]) -> Result<Vec<Option<RemoteNode>>> {
        Ok(self
            .get_nodes_checked(ids)
            .await?
            .into_iter()
            .map(NodeLookup::found)
            .collect())
    }

    /// [`Backend::get_nodes`], with a node the API returns but whose
    /// metadata cannot be decrypted `Degraded`, not absent (D119).
    async fn get_nodes_checked(&self, ids: &[LinkId]) -> Result<Vec<NodeLookup>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let fetched = self
            .authed(|client| async move {
                let links = ids
                    .iter()
                    .map(|id| proton_drive_sdk::links::LinkId::new(id.as_str().to_owned()))
                    .collect();
                client
                    .get_nodes_uncached_with_name_hashes(self.volume.clone(), links)
                    .await
                    .map_err(map_error)
            })
            .await?;
        let mut found: HashMap<LinkId, NodeLookup> = fetched
            .into_iter()
            .map(|(object, digest)| match object {
                PotentialObject::Node(node) => {
                    let node = RemoteNode {
                        name_hash: Some(hash_to_hex(&digest)),
                        ..convert_node(node)
                    };
                    (node.link_id.clone(), NodeLookup::Found(node))
                }
                PotentialObject::Degraded(degraded) => {
                    let link = link_of(degraded.uid());
                    tracing::warn!(
                        %link,
                        "a node's metadata cannot be decrypted; what is known of it stays"
                    );
                    (link, NodeLookup::Degraded)
                }
            })
            .collect();
        Ok(ids
            .iter()
            .map(|id| found.remove(id).unwrap_or(NodeLookup::Absent))
            .collect())
    }

    /// From the node's claimed block sizes when it has them for this
    /// revision, without a listing; otherwise the whole listing, verified,
    /// with the sizes of the listed revision (D135).
    async fn blocks(&self, file: &LinkId, revision: &RevisionId) -> Result<Vec<BlockInfo>> {
        let kept = self.block_lists.revision(file, revision);
        if let Some(sizes) = self.node_block_sizes(file, revision).await? {
            kept.set_count(sizes.len() as u32);
            return Ok(sizes
                .into_iter()
                .zip(1..)
                .map(|(size, index)| BlockInfo {
                    index,
                    plain_size: Some(size),
                })
                .collect());
        }
        let pages = self.pages(file, revision);
        let count = self.block_lists.verified(&kept, &pages).await?.len();
        let meta = kept.meta().ok_or(BackendError::NotFound)?;
        let uid = pages.uid.clone();
        let sizes = self
            .authed(|client| {
                let (uid, meta) = (uid.clone(), Arc::clone(&meta));
                async move {
                    client
                        .listed_block_sizes(&uid, &meta)
                        .await
                        .map_err(map_error)
                }
            })
            .await?
            .and_then(|sizes| {
                sizes
                    .iter()
                    .map(|&size| u32::try_from(size).ok())
                    .collect::<Option<Vec<u32>>>()
            })
            .filter(|sizes| {
                let matches = sizes.len() == count;
                if !matches {
                    tracing::warn!(
                        %file, %revision, sizes = sizes.len(), blocks = count,
                        "ignoring claimed block sizes that do not match the listing"
                    );
                }
                matches
            });
        Ok((1..=count as u32)
            .map(|index| BlockInfo {
                index,
                plain_size: sizes.as_ref().map(|sizes| sizes[index as usize - 1]),
            })
            .collect())
    }

    /// The number of blocks comes from the node when `blocks` was not asked
    /// (a layout from the store): without it the verification would list
    /// past the end. The node's secrets are needed for the page anyway.
    async fn locate_block(&self, file: &LinkId, revision: &RevisionId, index: u32) -> Result<()> {
        let kept = self.block_lists.revision(file, revision);
        if kept.count().is_none()
            && let Some(sizes) = self.node_block_sizes(file, revision).await?
        {
            kept.set_count(sizes.len() as u32);
        }
        let pages = self.pages(file, revision);
        self.block_lists.locate(&kept, &pages, index).await
    }

    fn block_located(&self, file: &LinkId, revision: &RevisionId, index: u32) -> bool {
        self.block_lists.located(file, revision, index)
    }

    async fn fetch_block_into(
        &self,
        file: &LinkId,
        revision: &RevisionId,
        index: u32,
        buf: &mut [u8],
    ) -> Result<usize> {
        self.download_block_into(file, revision, index, buf).await
    }

    /// Into a buffer sized once, from the claimed size when there is one.
    async fn fetch_block(&self, file: &LinkId, revision: &RevisionId, index: u32) -> Result<Bytes> {
        let size = self
            .blocks(file, revision)
            .await?
            .iter()
            .find(|block| block.index == index)
            .ok_or(BackendError::NotFound)?
            .plain_size
            .map_or(crate::MAX_BLOCK_BYTES, |size| {
                (size as usize).min(crate::MAX_BLOCK_BYTES)
            });
        let mut buf = vec![0; size];
        let len = self
            .download_block_into(file, revision, index, &mut buf)
            .await?;
        buf.truncate(len);
        Ok(Bytes::from(buf))
    }

    async fn upload_new_with_keys(
        &self,
        parent: &LinkId,
        name: &str,
        source: UploadSource,
        meta: FileMeta,
        keys: &KnownKeys,
    ) -> Result<(LinkId, RevisionId)> {
        let key_material = self.expected_keys(keys);
        let result = self
            .authed(|client| {
                let source = source.clone();
                let meta = meta.clone();
                let client = client.with_expected_key_material(key_material.clone());
                async move {
                    let (size, reader) = open_source(source).await?;
                    let mut uploader = client
                        .get_file_uploader(
                            self.node_uid(parent),
                            name.to_owned(),
                            meta.media_type,
                            size as i64,
                            Some(meta.mtime),
                            mode_metadata(meta.mode),
                            None,
                            false,
                        )
                        .await
                        .map_err(map_error)?;
                    if let Some(sha1) = meta.sha1 {
                        uploader.set_expected_sha1(sha1.to_vec());
                    }
                    Self::upload(uploader, reader).await
                }
            })
            .await;
        let result = self.with_fresh(result).await?;
        Ok((
            link_of(&result.node_uid),
            RevisionId::new(result.revision_uid.revision_id.raw()),
        ))
    }

    async fn upload_revision_with_keys(
        &self,
        file: &LinkId,
        base: &RevisionId,
        source: UploadSource,
        meta: FileMeta,
        keys: &KnownKeys,
    ) -> Result<RevisionId> {
        let key_material = self.expected_keys(keys);
        let result = self
            .authed(|client| {
                let source = source.clone();
                let meta = meta.clone();
                let client = client.with_expected_key_material(key_material.clone());
                async move {
                    let (size, reader) = open_source(source).await?;
                    let mut uploader = client
                        .get_file_revision_uploader(
                            self.revision_uid(file, base),
                            size as i64,
                            Some(meta.mtime),
                            mode_metadata(meta.mode),
                            None,
                        )
                        .await
                        .map_err(map_error)?;
                    if let Some(sha1) = meta.sha1 {
                        uploader.set_expected_sha1(sha1.to_vec());
                    }
                    Self::upload(uploader, reader).await
                }
            })
            .await;
        let result = self.with_fresh(result).await?;
        Ok(RevisionId::new(result.revision_uid.revision_id.raw()))
    }

    async fn create_folder_with_keys(
        &self,
        parent: &LinkId,
        name: &str,
        mtime: SystemTime,
        keys: &KnownKeys,
    ) -> Result<LinkId> {
        let key_material = self.expected_keys(keys);
        let folder = self
            .authed(|client| {
                let client = client.with_expected_key_material(key_material.clone());
                async move {
                    client
                        .create_folder(self.node_uid(parent), name.to_owned(), Some(mtime))
                        .await
                        .map_err(map_error)
                }
            })
            .await;
        let folder = self.with_fresh(folder).await?;
        Ok(link_of(&folder.base.uid))
    }

    async fn rename_with_keys(
        &self,
        node: &LinkId,
        new_parent: Option<&LinkId>,
        new_name: &str,
        expected: Option<&NameHash>,
        keys: &KnownKeys,
    ) -> Result<()> {
        let original = match expected {
            Some(hash) => Some(hash_from_hex(hash.as_str()).ok_or_else(|| {
                BackendError::Other(format!("malformed name hash {:?}", hash.as_str()))
            })?),
            None => None,
        };
        // A refusal (code 2000) comes back as its message's reading, the
        // last resort of `refused_move`.
        let key_material = self.expected_keys(keys);
        let refused = self
            .authed(|client| {
                let uid = self.node_uid(node);
                let new_name = new_name.to_owned();
                let original = original.clone();
                let client = client.with_expected_key_material(key_material.clone());
                async move {
                    match (new_parent, original) {
                        (Some(parent), None) => {
                            client
                                .move_node(uid, self.node_uid(parent), Some(new_name))
                                .await
                        }
                        (Some(parent), Some(hash)) => {
                            client
                                .move_node_with_original_hash(
                                    uid,
                                    self.node_uid(parent),
                                    Some(new_name),
                                    hash,
                                )
                                .await
                        }
                        (None, None) => client.rename_node(uid, new_name, None).await,
                        (None, Some(hash)) => {
                            client
                                .rename_node_with_original_hash(uid, new_name, None, hash)
                                .await
                        }
                    }
                    .map_or_else(
                        |error| {
                            if is_refused(&error) {
                                Ok(Some(map_error(error)))
                            } else {
                                Err(map_error(error))
                            }
                        },
                        |()| Ok(None),
                    )
                }
            })
            .await;
        let refused = self.with_fresh(refused).await?;
        match refused {
            None => Ok(()),
            Some(by_message) => {
                Err(refused_move(self, node, new_parent, new_name, expected, by_message).await)
            }
        }
    }

    async fn trash(&self, nodes: &[LinkId]) -> Result<Vec<Result<()>>> {
        let uids: Vec<NodeUid> = nodes.iter().map(|link| self.node_uid(link)).collect();
        let mut results = self
            .authed(|client| {
                let uids = uids.clone();
                async move { client.trash_nodes(uids).await.map_err(map_error) }
            })
            .await?;
        Ok(uids
            .iter()
            .map(|uid| match results.remove(uid) {
                Some(Ok(())) => Ok(()),
                Some(Err(error)) => Err(map_error(error)),
                None => Err(BackendError::Other(format!(
                    "the server did not report on trashing {}",
                    uid.link_id.raw()
                ))),
            })
            .collect())
    }

    async fn latest_event_id(&self) -> Result<EventId> {
        self.authed(|client| async move {
            client
                .get_volume_latest_event_id(self.volume.clone())
                .await
                .map(EventId::new)
                .map_err(map_error)
        })
        .await
    }

    async fn poll_events(&self, since: &EventId) -> Result<EventPage> {
        let response = self
            .authed(|client| async move {
                client
                    .poll_volume_events(self.volume.clone(), since.as_str())
                    .await
                    .map_err(map_error)
            })
            .await?;
        let events = response
            .events
            .into_iter()
            .filter_map(|event| {
                let Some(kind) = convert_event_kind(event.event_type) else {
                    tracing::warn!(event_type = event.event_type, "ignoring unknown event type");
                    return None;
                };
                Some(RemoteEvent {
                    kind,
                    link_id: LinkId::new(event.link.link_id.raw()),
                    parent_link_id: event.link.parent_link_id.map(|p| LinkId::new(p.raw())),
                    trashed: event.link.is_trashed,
                })
            })
            .collect();
        Ok(EventPage {
            next: EventId::new(response.event_id),
            more: response.more,
            refresh: response.refresh,
            events,
        })
    }

    async fn storage_info(&self) -> Result<StorageInfo> {
        let (used, max) = self
            .authed(|client| async move { client.get_user_storage_info().await.map_err(map_error) })
            .await?;
        Ok(StorageInfo {
            used: u64::try_from(used).unwrap_or(0),
            max: u64::try_from(max).unwrap_or(0),
        })
    }
}

/// A share root's name, kind and the user's role; `None` for a trashed
/// root or one that is not a file or folder (Photos).
fn share_root(node: &Node) -> Option<(LinkId, String, NodeKind, ShareRole)> {
    let (base, kind) = match node {
        Node::Folder(folder) => (&folder.base, NodeKind::Folder),
        Node::File(file) => (&file.base.base, NodeKind::File),
        Node::Album(_) | Node::Photo(_) => return None,
    };
    if base.trash_time.is_some() {
        return None;
    }
    let role = match base.direct_role {
        NodeMemberRole::Admin => ShareRole::Admin,
        NodeMemberRole::Editor => ShareRole::Editor,
        // `Inherited` on a share's root would be the server's error: the
        // least role.
        NodeMemberRole::Viewer | NodeMemberRole::Inherited => ShareRole::Viewer,
    };
    Some((link_of(&base.uid), base.name.clone(), kind, role))
}

/// Shared-with-me as the official clients read it (M5.9): the listing's
/// pages, then each share's creator once (`get_share`), then the roots
/// fresh, one batch per volume, for their names and the user's role. A
/// share whose root is not returned (revoked meanwhile) is left out; one
/// whose root's metadata cannot be decrypted is listed as degraded (D119).
#[async_trait::async_trait]
impl SharedWithMe for ProtonBackend {
    async fn shared_with_me(&self) -> Result<Vec<SharedEntry>> {
        Ok(self.shared_listing().await?.entries)
    }

    async fn shared_listing(&self) -> Result<SharedListing> {
        let api = self
            .live
            .read()
            .shared
            .clone()
            .ok_or(BackendError::Unsupported(
                "shared-with-me without its client",
            ))?;
        let (_, credential) = self.session_for_call().await?;
        let links = shared_links(&api, &credential).await?;
        for (share, ..) in &links {
            if self.share_info.lock().contains_key(share) {
                continue;
            }
            let id = ShareId::new(share.clone());
            let fetched = self
                .authed(|client| {
                    let id = id.clone();
                    async move { client.api().shares().get_share(id).await.map_err(map_error) }
                })
                .await;
            match fetched {
                Ok(response) => {
                    self.share_info.lock().insert(
                        share.clone(),
                        ShareInfo {
                            creator: response.creator_email_address,
                            created: response.creation_time.map(system_time),
                        },
                    );
                }
                // Gone since the listing: left out below.
                Err(BackendError::NotFound | BackendError::PermissionDenied) => {}
                Err(error) => return Err(error),
            }
        }
        let mut by_volume: HashMap<String, Vec<String>> = HashMap::new();
        for (_, volume, link, _) in &links {
            by_volume
                .entry(volume.clone())
                .or_default()
                .push(link.clone());
        }
        let mut roots = HashMap::new();
        let mut unreadable = HashSet::new();
        for (volume, ids) in by_volume {
            let fetched = self
                .authed(|client| {
                    let volume = VolumeId::new(volume.clone());
                    let ids = ids
                        .iter()
                        .map(|id| proton_drive_sdk::links::LinkId::new(id.clone()))
                        .collect();
                    async move {
                        client
                            .get_nodes_uncached(volume, ids)
                            .await
                            .map_err(map_error)
                    }
                })
                .await?;
            for object in fetched {
                match object {
                    PotentialObject::Node(node) => {
                        if let Some((link, name, kind, role)) = share_root(&node) {
                            roots.insert((volume.clone(), link), (name, kind, role));
                        }
                    }
                    PotentialObject::Degraded(degraded) => {
                        let link = link_of(degraded.uid());
                        tracing::warn!(
                            %link,
                            "a shared root's metadata cannot be decrypted; listed as degraded"
                        );
                        unreadable.insert((volume.clone(), link));
                    }
                }
            }
        }
        let infos = self.share_info.lock().clone();
        let mut degraded = Vec::new();
        let entries = links
            .into_iter()
            .filter_map(|(share, volume, link, listed_kind)| {
                let link = LinkId::new(link);
                if unreadable.contains(&(volume.clone(), link.clone())) {
                    degraded.push(DegradedShare {
                        share,
                        volume,
                        root: link,
                    });
                    return None;
                }
                let (name, kind, role) = roots.remove(&(volume.clone(), link.clone()))?;
                let info = infos.get(&share)?;
                (kind == listed_kind).then(|| SharedEntry {
                    share,
                    volume,
                    root: link,
                    kind,
                    name,
                    owner: info.creator.clone(),
                    role,
                    created: info.created,
                })
            })
            .collect();
        Ok(SharedListing { entries, degraded })
    }

    async fn latest_core_event_id(&self) -> Result<EventId> {
        self.authed(|client| async move {
            client
                .get_core_latest_event_id()
                .await
                .map(EventId::new)
                .map_err(map_error)
        })
        .await
    }

    async fn poll_core_events(&self, since: &EventId) -> Result<CorePage> {
        let response = self
            .authed(|client| async move {
                client
                    .poll_core_events(since.as_str())
                    .await
                    .map_err(map_error)
            })
            .await?;
        Ok(CorePage {
            next: EventId::new(response.event_id),
            more: response.more != 0,
            refresh: response.refresh != 0,
            // Action 2 is the only one seen (M5.9); any action means the
            // listing changed.
            shares_changed: response.drive_share_refresh.is_some(),
        })
    }
}

/// Photos as the official Photos client reads them (M5.9, D113): the
/// Photos share's volume and root, and the timeline with each item's
/// related photos.
#[async_trait::async_trait]
impl Photos for ProtonBackend {
    async fn photos_volume(&self) -> Result<Option<PhotosVolume>> {
        match self.photos_ready().await {
            Ok((_, volume)) => Ok(Some(volume)),
            Err(BackendError::NotFound) => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn timeline_page(
        &self,
        volume: &str,
        after: Option<&LinkId>,
    ) -> Result<Vec<TimelineItem>> {
        let (photos, _) = self.photos_ready().await?;
        let page = with_reauth(&photos.credential, || async {
            photos.timeline.page(volume, after).await.map_err(map_error)
        })
        .await?;
        Ok(page
            .photos
            .into_iter()
            .map(TimelinePhotoDto::item)
            .collect())
    }

    /// One request (docs/design/14-cli-socket-operations.md §14.5, D135): the revision's first page of
    /// blocks, without their storage URLs. When that page is the whole
    /// listing (fewer than [`BLOCK_PAGE_SIZE`] blocks, a photo), its
    /// manifest is verified as `get_block_map` verifies it: the
    /// thumbnails' digests, then the blocks', signed by the node key or by
    /// the signer's address keys. A larger revision (a video) is not listed
    /// further for its thumbnail: its thumbnail is checked as the official
    /// clients check every thumbnail, by decrypting with the file's content
    /// key (the JS SDK's `thumbnailDownloader.ts` checks no digest; D115).
    async fn thumbnail_ref(
        &self,
        volume: &str,
        link: &LinkId,
        revision: &RevisionId,
    ) -> Result<Option<ThumbnailRef>> {
        let (photos, _) = self.photos_ready().await?;
        let credential = photos.credential.clone();
        let uid = RevisionUid::new(
            NodeUid::from_parts(volume, link.as_str()),
            proton_drive_sdk::revision::RevisionId::new(revision.as_str().to_owned()),
        );
        let (drive, account) = (photos.drive(), &photos.account);
        let listed = with_reauth(&credential, || async {
            let secrets = FileOperations::get_secrets(drive, uid.node_uid.clone())
                .await
                .map_err(map_error)?;
            let listing = drive
                .api()
                .files()
                .get_revision(
                    uid.node_uid.volume_id.clone(),
                    uid.node_uid.link_id.clone(),
                    uid.revision_id.clone(),
                    Some(1),
                    Some(BLOCK_PAGE_SIZE as i32),
                    true,
                )
                .await
                .map_err(map_error)?
                .revision;
            if listing.blocks.len() >= BLOCK_PAGE_SIZE as usize {
                tracing::debug!(%link, "a large revision's thumbnail: its manifest is not listed");
                return Ok(listing
                    .revision
                    .thumbnails
                    .into_iter()
                    .flatten()
                    .find(|thumbnail| thumbnail.r#type == ThumbnailType::Thumbnail));
            }
            // The keys of the SDK's `manifest_verification_keys`.
            let keys = match listing.revision.signature_email_address.as_deref() {
                None | Some("") => vec![secrets.base.key.0.as_public_key().clone()],
                Some(email) => account
                    .get_address_public_keys(email)
                    .await
                    .map_err(map_error)?,
            };
            verify_block_listing(&listing, &keys)
                .map_err(|error| map_error(error.context("the thumbnail's revision manifest")))?;
            Ok(listing
                .revision
                .thumbnails
                .into_iter()
                .flatten()
                .find(|thumbnail| thumbnail.r#type == ThumbnailType::Thumbnail))
        })
        .await?;
        Ok(listed.map(|thumbnail| ThumbnailRef {
            link: link.clone(),
            revision: revision.clone(),
            id: thumbnail.id,
            digest: thumbnail.hash_digest,
            size: u64::try_from(thumbnail.size_on_cloud_storage).unwrap_or(u64::MAX),
        }))
    }

    async fn locate_thumbnails(
        &self,
        volume: &str,
        thumbnails: &[ThumbnailRef],
    ) -> Result<Vec<LocatedThumbnail>> {
        if thumbnails.is_empty() {
            return Ok(Vec::new());
        }
        let (photos, _) = self.photos_ready().await?;
        let credential = photos.credential.clone();
        let drive = photos.drive();
        let ids: Vec<String> = thumbnails.iter().map(|t| t.id.clone()).collect();
        let listed = with_reauth(&credential, || async {
            drive
                .api()
                .files()
                .get_thumbnail_blocks(VolumeId::new(volume.to_owned()), ids.clone())
                .await
                .map_err(map_error)
        })
        .await?;
        let urls: HashMap<String, ThumbnailUrl> = listed
            .blocks
            .into_iter()
            .map(|block| {
                let url = ThumbnailUrl {
                    url: block.bare_url,
                    token: block.token,
                };
                (block.thumbnail_id, url)
            })
            .collect();
        Ok(thumbnails
            .iter()
            .map(|thumbnail| LocatedThumbnail {
                thumbnail: thumbnail.clone(),
                url: urls.get(&thumbnail.id).cloned(),
            })
            .collect())
    }

    async fn fetch_thumbnails(
        &self,
        volume: &str,
        thumbnails: &[LocatedThumbnail],
    ) -> Result<Vec<Result<Bytes>>> {
        use futures::StreamExt;
        if thumbnails.is_empty() {
            return Ok(Vec::new());
        }
        let (photos, _) = self.photos_ready().await?;
        let drive = photos.drive();
        let downloads = thumbnails.iter().cloned().map(|located| async move {
            let url = located.url.ok_or(BackendError::NotFound)?;
            download_thumbnail(drive, volume, &located.thumbnail, &url).await
        });
        Ok(futures::stream::iter(downloads)
            .buffered(THUMBNAIL_DOWNLOADS)
            .collect()
            .await)
    }
}

/// Thumbnails downloaded at once: the SDK's `enumerate_thumbnails` (8),
/// below the official web client's 10.
const THUMBNAIL_DOWNLOADS: usize = 8;

/// One thumbnail: at most [`MAX_THUMBNAIL_BYTES`] from storage, whose
/// SHA-256 must be the one the revision's verified manifest lists, then
/// decrypted with the file's content key.
async fn download_thumbnail(
    drive: &ProtonDriveClient,
    volume: &str,
    thumbnail: &ThumbnailRef,
    url: &ThumbnailUrl,
) -> Result<Bytes> {
    use sha2::Digest;
    let too_large = |size: u64| {
        BackendError::Integrity(format!(
            "the thumbnail of {} has {size} bytes, more than a thumbnail's {MAX_THUMBNAIL_BYTES}",
            thumbnail.link
        ))
    };
    if thumbnail.size > MAX_THUMBNAIL_BYTES as u64 {
        return Err(too_large(thumbnail.size));
    }
    let mut response = drive
        .api()
        .storage()
        .get_blob_stream(&url.url, &url.token)
        .await
        .map_err(map_thumbnail_refusal)?;
    let mut blob = Vec::with_capacity(thumbnail.size as usize);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| map_error(anyhow::Error::from(error).context("thumbnail download")))?
    {
        if blob.len() + chunk.len() > MAX_THUMBNAIL_BYTES {
            return Err(too_large((blob.len() + chunk.len()) as u64));
        }
        blob.extend_from_slice(&chunk);
    }
    if sha2::Sha256::digest(&blob).as_slice() != thumbnail.digest.as_slice() {
        return Err(BackendError::Integrity(format!(
            "the thumbnail of {} is not the one its revision's manifest signs",
            thumbnail.link
        )));
    }
    let secrets =
        FileOperations::get_secrets(drive, NodeUid::from_parts(volume, thumbnail.link.as_str()))
            .await
            .map_err(map_error)?;
    let plain = secrets.content_key.decrypt(&blob).map_err(|error| {
        BackendError::Integrity(format!(
            "the thumbnail of {} does not decrypt: {error:#}",
            thumbnail.link
        ))
    })?;
    if plain.len() > MAX_THUMBNAIL_BYTES {
        return Err(too_large(plain.len() as u64));
    }
    Ok(Bytes::from(plain))
}

/// [`map_error`] for the storage's answer to a thumbnail's URL. A refusal
/// (404, say) says nothing of the thumbnail: the URL is used after a wait
/// for a download slot, and its token expires 30 minutes after it was
/// issued. So it is not permanent, and the photo is tried again with a new
/// URL (D153). Which status an expired token gets is not known from a run
/// (docs/sdk-patches.md, P2), so this holds for every one.
fn map_thumbnail_refusal(error: anyhow::Error) -> BackendError {
    let status = cause::<HttpTransferError>(&error).map(|refused| refused.status);
    match (map_error(error), status) {
        (BackendError::Other(_), Some(status)) => BackendError::Transient(format!(
            "the storage answered {status} for a thumbnail's URL, which may have expired"
        )),
        (error, _) => error,
    }
}

#[cfg(test)]
mod tests;
