//! A revision's block list, read by range (docs/design/06-read-path.md §6.1, D135).
//!
//! A read lists only the page of the block it reads: [`BLOCK_PAGE_SIZE`]
//! blocks from the page's first index, with each block's storage target and
//! listed hash. Block offsets come from the claimed block sizes (fork P4),
//! so no listing is needed to find a block. Every listed block keeps its
//! target until [`BLOCK_TARGET_TTL`] after its listing; an expired one is
//! listed again with its page alone, under that page's lock, so the file's
//! other downloads go on.
//!
//! The listed hashes are authenticated by the revision's manifest signature,
//! which covers every block (fork P17): the first read of a revision lists
//! the other pages in order, one at a time, beside its own download, and
//! its bytes are given only once the manifest verified. The verified hashes
//! stay for as long as the revision is kept, so a page listed again after
//! the TTL needs no new verification: its hashes must equal them. Both the
//! Proton adapter and the fake read through this, so the fake measures it.
//!
//! Background work lists a block ahead of its download, in its turns
//! ([`BlockLists::locate`], D153, D155): one page per call, the block's own
//! first, then the pages the manifest still lacks, and the verification
//! once every hash is known. [`BlockLists::located`] tells, without a
//! request, whether a download would ask for anything; then it lists
//! nothing.

use crate::{BackendError, LinkId, Result, RevisionId};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::time::Instant;

/// Blocks per page: the official JS SDK's `BLOCKS_PAGE_SIZE`
/// (`cs/client/js/src/internal/download/apiService.ts:7`); the C# SDK and
/// the fork list 10 (`RevisionReader.DefaultBlockPageSize`), D135.
pub const BLOCK_PAGE_SIZE: u32 = 20;

/// How long a listed block's storage target is used. The storage token
/// expires 30 minutes after it is issued (`docs/sdk-patches.md`, P2); an
/// expired one is also refreshed by the fork's downloader on a 404.
pub const BLOCK_TARGET_TTL: Duration = Duration::from_secs(600);

/// Revisions kept before idle ones are dropped.
const REVISIONS_KEPT: usize = 256;

/// Manifest walks in progress kept beyond [`REVISIONS_KEPT`] whatever their
/// age, those stepped last (D155). A walk's steps are background turns that
/// a user's load can push apart past the TTL; dropped, a walk starts again
/// at its block's own page. Background work walks one file at a time per
/// kind (a pin, a local-only file's content), so the cap is generous; it
/// bounds the walks abandoned halfway (an error, a file deleted or
/// unpinned), which no download ends. They count against the 16, as do a
/// small-file prefetch's walks of several pages whose download was skipped
/// (only with a raised `prefetch_small_files`): more than 16 of them could
/// drop a pin's walk whose steps are more than the TTL apart, which then
/// starts again (accepted as unlikely).
const WALKS_KEPT: usize = 16;

/// The share of [`BLOCK_TARGET_TTL`] (a fifth, 2 min) that a located target
/// still has for the wait of its download for a slot: background work
/// locates a target again once less is left (D155).
const LOCATED_RESERVE: u32 = 5;

/// One listed block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<T> {
    /// 1-based.
    pub index: u32,
    /// The listed hash of the encrypted block.
    pub hash: Vec<u8>,
    /// Where to download it.
    pub target: T,
}

/// One answer of a block listing.
pub struct Page<T, M> {
    /// From the index asked for, sorted, without a gap; none past the end.
    pub blocks: Vec<Listed<T>>,
    /// What every answer carries for the manifest (the revision).
    pub meta: M,
}

/// Lists a revision's blocks and authenticates their hashes.
#[async_trait::async_trait]
pub trait PageSource: Send + Sync {
    type Target: Clone + Send + Sync + 'static;
    type Meta: Send + Sync + 'static;

    /// The blocks from `from` on, at most `size` of them.
    async fn page(&self, from: u32, size: u32) -> Result<Page<Self::Target, Self::Meta>>;

    /// Authenticates every block's hash, block 1 first, with `meta` of any
    /// page of the listing.
    async fn verify(&self, meta: &Self::Meta, hashes: &[&[u8]]) -> Result<()>;
}

struct Entry<T> {
    listed: Instant,
    hash: Vec<u8>,
    target: T,
}

/// What is known of one revision's block list.
pub struct Revision<T, M> {
    /// The number of blocks, when known: the claimed block sizes, or a
    /// whole listing.
    count: parking_lot::Mutex<Option<u32>>,
    /// Without the count: the last block, as an answer shorter than asked
    /// for showed it.
    end: parking_lot::Mutex<Option<u32>>,
    entries: parking_lot::Mutex<HashMap<u32, Entry<T>>>,
    /// One per page, held while the page is listed.
    pages: parking_lot::Mutex<HashMap<u32, Arc<tokio::sync::Mutex<()>>>>,
    meta: parking_lot::Mutex<Option<Arc<M>>>,
    /// Every block's hash, authenticated by the manifest.
    verified: tokio::sync::OnceCell<Arc<Vec<Vec<u8>>>>,
    /// A block was located for a download that has not started yet
    /// ([`BlockLists::locate`]).
    awaited: AtomicBool,
    /// When [`BlockLists::locate`] last made a step.
    stepped: parking_lot::Mutex<Option<Instant>>,
}

impl<T: Clone, M> Revision<T, M> {
    fn new() -> Self {
        Self {
            count: parking_lot::Mutex::new(None),
            end: parking_lot::Mutex::new(None),
            entries: parking_lot::Mutex::default(),
            pages: parking_lot::Mutex::default(),
            meta: parking_lot::Mutex::new(None),
            verified: tokio::sync::OnceCell::new(),
            awaited: AtomicBool::new(false),
            stepped: parking_lot::Mutex::new(None),
        }
    }

    /// When the last step of a manifest walk still in progress came: a
    /// block located for a download to come, the manifest not verified.
    fn walking(&self) -> Option<Instant> {
        let walking = self.awaited.load(Ordering::Relaxed) && self.verified.get().is_none();
        walking.then(|| *self.stepped.lock()).flatten()
    }

    /// Whether a download of a located block is still to come and a target
    /// is fresh.
    fn awaited(&self, ttl: Duration) -> bool {
        self.awaited.load(Ordering::Relaxed)
            && self
                .entries
                .lock()
                .values()
                .any(|entry| entry.listed.elapsed() < ttl)
    }

    /// The last block: the count, or without it the end a short answer
    /// showed.
    fn last(&self) -> Option<u32> {
        self.count().or(*self.end.lock())
    }

    /// The first block whose hash is not known, up to the last block;
    /// `None` when every hash is known, so the manifest can be verified
    /// without a listing.
    fn first_unknown(&self) -> Option<u32> {
        let last = self.last();
        let entries = self.entries.lock();
        let first = (1..).find(|index| !entries.contains_key(index))?;
        last.is_none_or(|last| first <= last).then_some(first)
    }

    /// The number of blocks, from the claimed block sizes.
    pub fn set_count(&self, count: u32) {
        *self.count.lock() = Some(count);
    }

    pub fn count(&self) -> Option<u32> {
        *self.count.lock()
    }

    /// The meta of the last answer, if any page was listed.
    pub fn meta(&self) -> Option<Arc<M>> {
        self.meta.lock().clone()
    }

    fn fresh(&self, index: u32, ttl: Duration) -> Option<Listed<T>> {
        let entries = self.entries.lock();
        let entry = entries.get(&index)?;
        (entry.listed.elapsed() < ttl).then(|| Listed {
            index,
            hash: entry.hash.clone(),
            target: entry.target.clone(),
        })
    }

    fn page_lock(&self, page: u32) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(self.pages.lock().entry(page).or_default())
    }

    /// Lists [`BLOCK_PAGE_SIZE`] blocks from `from` and keeps them; an answer
    /// shorter than that shows the end of the listing.
    async fn list<S>(&self, source: &S, from: u32) -> Result<usize>
    where
        S: PageSource<Target = T, Meta = M> + ?Sized,
    {
        let listed = self.keep(source.page(from, BLOCK_PAGE_SIZE).await?)?;
        if listed < BLOCK_PAGE_SIZE as usize {
            let last = from + listed as u32 - 1;
            let mut end = self.end.lock();
            *end = Some(end.map_or(last, |end| end.min(last)));
        }
        Ok(listed)
    }

    /// Keeps a page's blocks; after the manifest verified, their hashes
    /// must be the verified ones.
    fn keep(&self, page: Page<T, M>) -> Result<usize> {
        if let Some(verified) = self.verified.get() {
            for block in &page.blocks {
                let known = verified.get(block.index as usize - 1);
                if known != Some(&block.hash) {
                    return Err(BackendError::Integrity(format!(
                        "block {} is listed with another hash than the verified listing",
                        block.index
                    )));
                }
            }
        }
        let listed = Instant::now();
        let count = page.blocks.len();
        {
            let mut entries = self.entries.lock();
            for block in page.blocks {
                entries.insert(
                    block.index,
                    Entry {
                        listed,
                        hash: block.hash,
                        target: block.target,
                    },
                );
            }
        }
        *self.meta.lock() = Some(Arc::new(page.meta));
        Ok(count)
    }
}

type RevisionKey = (LinkId, RevisionId);

/// The block lists of the revisions a backend reads.
pub struct BlockLists<T, M> {
    revisions: parking_lot::Mutex<HashMap<RevisionKey, Arc<Revision<T, M>>>>,
    ttl: Duration,
}

impl<T: Clone + Send + Sync + 'static, M: Send + Sync + 'static> Default for BlockLists<T, M> {
    fn default() -> Self {
        Self::new(BLOCK_TARGET_TTL)
    }
}

impl<T: Clone + Send + Sync + 'static, M: Send + Sync + 'static> BlockLists<T, M> {
    pub fn new(ttl: Duration) -> Self {
        Self {
            revisions: parking_lot::Mutex::default(),
            ttl,
        }
    }

    /// The revision's list, kept while in use; idle ones beyond
    /// [`REVISIONS_KEPT`] are dropped, and listed again when read. One whose
    /// located block was not downloaded yet stays until its targets expire:
    /// each took a background turn, so they are few. One whose manifest
    /// walk is in progress stays however old its targets, up to
    /// [`WALKS_KEPT`] of them, those stepped last.
    pub fn revision(&self, file: &LinkId, revision: &RevisionId) -> Arc<Revision<T, M>> {
        let mut revisions = self.revisions.lock();
        if revisions.len() >= REVISIONS_KEPT {
            let mut walks: Vec<(Instant, RevisionKey)> = revisions
                .iter()
                .filter_map(|(key, kept)| Some((kept.walking()?, key.clone())))
                .collect();
            walks.sort_unstable_by_key(|&(stepped, _)| std::cmp::Reverse(stepped));
            walks.truncate(WALKS_KEPT);
            revisions.retain(|key, kept| {
                Arc::strong_count(kept) > 1
                    || kept.awaited(self.ttl)
                    || walks.iter().any(|(_, walk)| walk == key)
            });
        }
        Arc::clone(
            revisions
                .entry((file.clone(), revision.clone()))
                .or_insert_with(|| Arc::new(Revision::new())),
        )
    }

    /// How long a target counts as located for background work: the TTL
    /// less the share its download may still spend waiting for a slot.
    fn located_ttl(&self) -> Duration {
        self.ttl - self.ttl / LOCATED_RESERVE
    }

    /// Whether a download of block `index` of the revision would make no
    /// metadata request, now and after a wait for its slot shorter than
    /// a fifth of the TTL: its target was listed less than the rest of the
    /// TTL ago, and the manifest is verified. Makes no request and creates
    /// nothing; takes no page lock.
    pub fn located(&self, file: &LinkId, revision: &RevisionId, index: u32) -> bool {
        let kept = self
            .revisions
            .lock()
            .get(&(file.clone(), revision.clone()))
            .map(Arc::clone);
        kept.is_some_and(|kept| {
            kept.verified.get().is_some() && kept.fresh(index, self.located_ttl()).is_some()
        })
    }

    /// Block `index`'s target and listed hash: its page is listed when the
    /// block was not, or its target expired. A short page in the middle of
    /// the listing (a server that answers fewer blocks than asked for) is
    /// followed by a listing from the block itself.
    pub async fn target<S>(
        &self,
        revision: &Revision<T, M>,
        source: &S,
        index: u32,
    ) -> Result<Listed<T>>
    where
        S: PageSource<Target = T, Meta = M> + ?Sized,
    {
        self.target_within(revision, source, index, self.ttl).await
    }

    /// [`BlockLists::target`] with a target listed less than `ttl` ago.
    async fn target_within<S>(
        &self,
        revision: &Revision<T, M>,
        source: &S,
        index: u32,
        ttl: Duration,
    ) -> Result<Listed<T>>
    where
        S: PageSource<Target = T, Meta = M> + ?Sized,
    {
        if index == 0 {
            return Err(BackendError::NotFound);
        }
        if let Some(listed) = revision.fresh(index, ttl) {
            return Ok(listed);
        }
        let page = (index - 1) / BLOCK_PAGE_SIZE;
        let lock = revision.page_lock(page);
        let _listing = lock.lock().await;
        if let Some(listed) = revision.fresh(index, ttl) {
            return Ok(listed);
        }
        let from = page * BLOCK_PAGE_SIZE + 1;
        let started = std::time::Instant::now();
        let listed = revision.list(source, from).await?;
        tracing::debug!(from, listed, took = ?started.elapsed(), "block page listed");
        if let Some(found) = revision.fresh(index, ttl) {
            return Ok(found);
        }
        if listed > 0 && index > from {
            revision.list(source, index).await?;
            if let Some(found) = revision.fresh(index, ttl) {
                return Ok(found);
            }
        }
        Err(BackendError::NotFound)
    }

    /// One step of the metadata requests a download of block `index` makes,
    /// ahead of it, for background work that takes a turn per step (D153,
    /// D155): at most one page. The block's own page when it was never
    /// listed, or when its target is older than the located TTL (8 min) and
    /// the manifest lacks no hash (verified, or not yet: a verification that
    /// failed); else, before the manifest verified, the first page whose
    /// hashes it lacks, however old the block's own target. Once every hash
    /// is known, the manifest's verification in the same step (it may ask
    /// for the signer's keys). So a listing of one page takes one step, and
    /// one of `n` pages `n` steps, plus one when the block's own target is
    /// too old by then. A block located already takes none.
    pub async fn locate<S>(&self, revision: &Revision<T, M>, source: &S, index: u32) -> Result<()>
    where
        S: PageSource<Target = T, Meta = M> + ?Sized,
    {
        // While the manifest lacks a page, a target listed once waits for
        // the walk to end: listed again by its age first, it could keep a
        // walk whose steps come more than the located TTL apart from ending.
        // Once nothing lacks, verified or not (a verification that failed),
        // it is listed again by its age as after the verification.
        let listed = revision.entries.lock().contains_key(&index);
        let verified = revision.verified.get().is_some();
        let lacks = !verified && revision.first_unknown().is_some();
        if !listed || (!lacks && revision.fresh(index, self.located_ttl()).is_none()) {
            self.target_within(revision, source, index, self.located_ttl())
                .await?;
        } else if !verified {
            self.list_unknown(revision, source).await?;
        }
        if revision.verified.get().is_none() && revision.first_unknown().is_none() {
            self.verified(revision, source).await?;
        }
        revision.awaited.store(true, Ordering::Relaxed);
        *revision.stepped.lock() = Some(Instant::now());
        Ok(())
    }

    /// Lists the first page whose hashes the manifest lacks, unless another
    /// listing has it meanwhile. An answer without the block asked for
    /// fails, unless it is empty without a count: the end of the listing.
    async fn list_unknown<S>(&self, revision: &Revision<T, M>, source: &S) -> Result<()>
    where
        S: PageSource<Target = T, Meta = M> + ?Sized,
    {
        let Some(next) = revision.first_unknown() else {
            return Ok(());
        };
        let lock = revision.page_lock((next - 1) / BLOCK_PAGE_SIZE);
        let _listing = lock.lock().await;
        if revision.entries.lock().contains_key(&next) {
            return Ok(());
        }
        let listed = revision.list(source, next).await?;
        let known = revision.entries.lock().contains_key(&next);
        if !known && (listed > 0 || revision.count().is_some()) {
            return Err(BackendError::Integrity(format!(
                "the block listing has no block {next}"
            )));
        }
        Ok(())
    }

    /// Every block's hash, authenticated by the manifest: listed the first
    /// time page by page, in order, one at a time, taking the blocks known
    /// already, then verified. A listing that fails is listed again at the
    /// next call. The listing ends at the claimed number of blocks, or
    /// without it at a page shorter than [`BLOCK_PAGE_SIZE`]; a listing cut
    /// short fails the manifest.
    pub async fn verified<S>(
        &self,
        revision: &Revision<T, M>,
        source: &S,
    ) -> Result<Arc<Vec<Vec<u8>>>>
    where
        S: PageSource<Target = T, Meta = M> + ?Sized,
    {
        revision
            .verified
            .get_or_try_init(|| async {
                let count = revision.count();
                let mut hashes: Vec<Vec<u8>> = Vec::new();
                let mut next = 1u32;
                loop {
                    let end = *revision.end.lock();
                    if count.or(end).is_some_and(|last| next > last) {
                        break;
                    }
                    let known = revision.entries.lock().get(&next).map(|e| e.hash.clone());
                    if let Some(hash) = known {
                        hashes.push(hash);
                        next += 1;
                        continue;
                    }
                    // A read may be listing this page: wait for it.
                    let lock = revision.page_lock((next - 1) / BLOCK_PAGE_SIZE);
                    let _listing = lock.lock().await;
                    if revision.entries.lock().contains_key(&next) {
                        continue;
                    }
                    // A short answer sets the end without a count: the rest
                    // of the page is taken above, then the walk stops.
                    let listed = revision.list(source, next).await?;
                    if listed == 0 {
                        break;
                    }
                    let known = revision.entries.lock().contains_key(&next);
                    if !known {
                        return Err(BackendError::Integrity(format!(
                            "the block listing has no block {next}"
                        )));
                    }
                }
                if count.is_some_and(|count| hashes.len() != count as usize) {
                    return Err(BackendError::Integrity(format!(
                        "the block listing has {} blocks, the claimed sizes {}",
                        hashes.len(),
                        count.unwrap_or(0)
                    )));
                }
                let meta = match revision.meta() {
                    Some(meta) => meta,
                    // Every block was known, none listed by this process:
                    // the first page again for the manifest.
                    None => {
                        revision.keep(source.page(1, BLOCK_PAGE_SIZE).await?)?;
                        revision.meta().expect("kept a page")
                    }
                };
                let refs: Vec<&[u8]> = hashes.iter().map(Vec::as_slice).collect();
                source.verify(&meta, &refs).await?;
                revision.set_count(hashes.len() as u32);
                Ok(Arc::new(hashes))
            })
            .await
            .map(Arc::clone)
    }

    /// Downloads block `index` with `download`, beside the manifest's
    /// verification on the revision's first read; the block counts only
    /// when the manifest verified and lists the hash it was checked with.
    pub async fn fetch<S, F, Fut, R>(
        &self,
        revision: &Revision<T, M>,
        source: &S,
        index: u32,
        download: F,
    ) -> Result<R>
    where
        S: PageSource<Target = T, Meta = M> + ?Sized,
        F: FnOnce(Listed<T>) -> Fut,
        Fut: std::future::Future<Output = Result<R>>,
    {
        revision.awaited.store(false, Ordering::Relaxed);
        let listed = self.target(revision, source, index).await?;
        let hash = listed.hash.clone();
        let (read, verified) = tokio::join!(download(listed), self.verified(revision, source));
        let verified = verified?;
        if verified.get(index as usize - 1) != Some(&hash) {
            return Err(BackendError::Integrity(format!(
                "block {index} was read with another hash than the verified listing"
            )));
        }
        read
    }

    /// Puts blocks in a revision's list as listed now; `verified`: their
    /// hashes are the whole, authenticated listing (tests).
    #[cfg(test)]
    pub(crate) fn seed(
        &self,
        file: &LinkId,
        revision: &RevisionId,
        blocks: Vec<Listed<T>>,
        meta: M,
        verified: bool,
    ) {
        let kept = self.revision(file, revision);
        let hashes: Vec<Vec<u8>> = blocks.iter().map(|b| b.hash.clone()).collect();
        kept.keep(Page { blocks, meta }).expect("seed");
        if verified {
            kept.set_count(hashes.len() as u32);
            assert!(
                kept.verified.set(Arc::new(hashes)).is_ok(),
                "not verified yet"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A revision of `count` blocks; `cap` blocks per answer at most.
    struct Source {
        count: u32,
        cap: u32,
        pages: parking_lot::Mutex<Vec<(u32, u32)>>,
        verifies: AtomicUsize,
        bad_manifest: bool,
        hash_of: fn(u32) -> Vec<u8>,
    }

    fn hash(index: u32) -> Vec<u8> {
        vec![index as u8; 4]
    }

    impl Source {
        fn new(count: u32) -> Self {
            Self {
                count,
                cap: BLOCK_PAGE_SIZE,
                pages: parking_lot::Mutex::default(),
                verifies: AtomicUsize::new(0),
                bad_manifest: false,
                hash_of: hash,
            }
        }

        fn pages(&self) -> Vec<(u32, u32)> {
            self.pages.lock().clone()
        }
    }

    #[async_trait::async_trait]
    impl PageSource for Source {
        type Target = String;
        type Meta = u32;

        async fn page(&self, from: u32, size: u32) -> Result<Page<String, u32>> {
            self.pages.lock().push((from, size));
            let end = (from + size.min(self.cap)).min(self.count + 1);
            Ok(Page {
                blocks: (from..end)
                    .map(|index| Listed {
                        index,
                        hash: (self.hash_of)(index),
                        target: format!("url-{index}"),
                    })
                    .collect(),
                meta: self.count,
            })
        }

        async fn verify(&self, meta: &u32, hashes: &[&[u8]]) -> Result<()> {
            self.verifies.fetch_add(1, Ordering::SeqCst);
            let whole = hashes.len() as u32 == *meta
                && hashes
                    .iter()
                    .enumerate()
                    .all(|(i, h)| *h == hash(i as u32 + 1));
            if self.bad_manifest || !whole {
                return Err(BackendError::Integrity("manifest".into()));
            }
            Ok(())
        }
    }

    fn ids() -> (LinkId, RevisionId) {
        (LinkId::new("file"), RevisionId::new("rev"))
    }

    /// A read lists its block's page only; the manifest lists the others in
    /// order, taking the read's page as it is; later reads in a listed page
    /// list nothing.
    #[tokio::test]
    async fn a_read_lists_its_page_and_the_manifest_the_others() {
        let lists = BlockLists::<String, u32>::default();
        let source = Source::new(50);
        let (file, rev) = ids();
        let revision = lists.revision(&file, &rev);
        revision.set_count(50);
        let got = lists
            .fetch(
                &revision,
                &source,
                45,
                |listed| async move { Ok(listed.target) },
            )
            .await
            .expect("read");
        assert_eq!(got, "url-45");
        assert_eq!(source.pages(), [(41, 20), (1, 20), (21, 20)]);
        assert_eq!(source.verifies.load(Ordering::SeqCst), 1);
        lists
            .fetch(&revision, &source, 3, |_| async { Ok(()) })
            .await
            .expect("read");
        assert_eq!(source.pages().len(), 3, "listed and verified already");
    }

    /// Without the claimed count, the listing ends at a short page.
    #[tokio::test]
    async fn without_a_count_the_listing_ends_at_a_short_page() {
        let lists = BlockLists::<String, u32>::default();
        let source = Source::new(25);
        let (file, rev) = ids();
        let revision = lists.revision(&file, &rev);
        let hashes = lists.verified(&revision, &source).await.expect("verified");
        assert_eq!(hashes.len(), 25);
        assert_eq!(source.pages(), [(1, 20), (21, 20)]);
        assert_eq!(revision.count(), Some(25));
    }

    /// An expired target is listed again with its page alone, and checked
    /// against the verified hashes.
    #[tokio::test(start_paused = true)]
    async fn an_expired_page_is_listed_again_alone() {
        let lists = BlockLists::<String, u32>::new(Duration::from_secs(60));
        let source = Source::new(50);
        let (file, rev) = ids();
        let revision = lists.revision(&file, &rev);
        revision.set_count(50);
        lists.verified(&revision, &source).await.expect("verified");
        assert_eq!(source.pages().len(), 3);
        tokio::time::advance(Duration::from_secs(61)).await;
        let listed = lists.target(&revision, &source, 30).await.expect("target");
        assert_eq!(listed.target, "url-30");
        assert_eq!(source.pages()[3..], [(21, 20)]);
        assert_eq!(source.verifies.load(Ordering::SeqCst), 1);
        // Another block of that page: listed already.
        lists.target(&revision, &source, 40).await.expect("target");
        assert_eq!(source.pages().len(), 4);
    }

    /// A download after [`BlockLists::locate`] lists and verifies nothing,
    /// also when the count is not known (the layout came from the store):
    /// the short page shows the end, so no page past it is asked for.
    #[tokio::test]
    async fn a_download_after_its_block_was_located_makes_no_request() {
        for (claimed, pages) in [(Some(3), vec![(1, 20)]), (None, vec![(1, 20)])] {
            let lists = BlockLists::<String, u32>::default();
            let source = Source::new(3);
            let (file, rev) = ids();
            let revision = lists.revision(&file, &rev);
            if let Some(count) = claimed {
                revision.set_count(count);
            }
            for _twice in 0..2 {
                lists.locate(&revision, &source, 2).await.expect("located");
                assert_eq!(source.pages(), pages, "{claimed:?}");
                assert_eq!(source.verifies.load(Ordering::SeqCst), 1);
            }
            let read = lists.fetch(&revision, &source, 2, |listed| async { Ok(listed.target) });
            assert_eq!(read.await.expect("read"), "url-2");
            assert_eq!(source.pages(), pages, "{claimed:?}");
            assert_eq!(source.verifies.load(Ordering::SeqCst), 1);
        }
    }

    /// Of a listing of several pages only the block's own is listed ahead,
    /// also when that is the short last one.
    #[tokio::test]
    async fn locating_a_block_of_a_long_file_lists_one_page() {
        for (claimed, index, page) in [
            (Some(50), 30, 21),
            (None, 30, 21),
            (Some(50), 45, 41),
            (None, 45, 41),
        ] {
            let lists = BlockLists::<String, u32>::default();
            let source = Source::new(50);
            let (file, rev) = ids();
            let revision = lists.revision(&file, &rev);
            if let Some(count) = claimed {
                revision.set_count(count);
            }
            let located = lists.locate(&revision, &source, index).await;
            located.expect("located");
            assert_eq!(source.pages(), [(page, 20)], "{claimed:?}, {index}");
            assert_eq!(source.verifies.load(Ordering::SeqCst), 0);
        }
    }

    /// Located step by step, a listing of several pages takes one page per
    /// step: the block's own first, then those the manifest lacks, in order,
    /// the verification with the last one. Only then is the block located,
    /// and its download lists nothing (D155).
    #[tokio::test]
    async fn locating_a_long_listing_takes_a_step_per_page() {
        for claimed in [Some(50), None] {
            let lists = BlockLists::<String, u32>::default();
            let source = Source::new(50);
            let (file, rev) = ids();
            let revision = lists.revision(&file, &rev);
            if let Some(count) = claimed {
                revision.set_count(count);
            }
            let mut steps = 0;
            while !lists.located(&file, &rev, 30) {
                lists.locate(&revision, &source, 30).await.expect("step");
                steps += 1;
                assert_eq!(source.pages().len(), steps, "{claimed:?}: one page a step");
                assert!(steps <= 3, "{claimed:?}: no progress");
            }
            assert_eq!(source.pages(), [(21, 20), (1, 20), (41, 20)], "{claimed:?}");
            assert_eq!(source.verifies.load(Ordering::SeqCst), 1);
            // The pages listed for the manifest have their targets too.
            assert!(lists.located(&file, &rev, 5) && lists.located(&file, &rev, 45));
            let read = lists.fetch(&revision, &source, 30, |listed| async { Ok(listed.target) });
            assert_eq!(read.await.expect("read"), "url-30");
            assert_eq!(
                source.pages().len(),
                3,
                "{claimed:?}: the download lists nothing"
            );
        }
    }

    /// A located target counts as located only while a fifth of its TTL is
    /// left for the wait for a download slot; then a step lists its page
    /// again, and its hashes need no new verification (D155).
    #[tokio::test(start_paused = true)]
    async fn a_target_near_its_expiry_is_located_again() {
        let lists = BlockLists::<String, u32>::new(Duration::from_secs(60));
        let source = Source::new(3);
        let (file, rev) = ids();
        let revision = lists.revision(&file, &rev);
        revision.set_count(3);
        lists.locate(&revision, &source, 2).await.expect("located");
        assert!(lists.located(&file, &rev, 2));
        tokio::time::advance(Duration::from_secs(47)).await;
        assert!(lists.located(&file, &rev, 2));
        lists.locate(&revision, &source, 2).await.expect("located");
        assert_eq!(source.pages().len(), 1, "still located");
        tokio::time::advance(Duration::from_secs(2)).await;
        assert!(
            !lists.located(&file, &rev, 2),
            "11 s left of 60, less than the 12 s kept for the slot"
        );
        lists.locate(&revision, &source, 2).await.expect("located");
        assert_eq!(source.pages(), [(1, 20), (1, 20)]);
        assert_eq!(source.verifies.load(Ordering::SeqCst), 1);
        assert!(lists.located(&file, &rev, 2));
        // Nothing is created for a revision never listed.
        assert!(!lists.located(&LinkId::new("other"), &rev, 1));
    }

    /// Steps more than the located TTL apart still walk the manifest: the
    /// block's own target, too old at every step, is listed again only once
    /// the manifest verified, so `n` pages take `n + 1` steps (D155).
    #[tokio::test(start_paused = true)]
    async fn steps_further_apart_than_the_located_ttl_end_the_walk() {
        for claimed in [Some(50), None] {
            let lists = BlockLists::<String, u32>::default();
            let source = Source::new(50);
            let (file, rev) = ids();
            let revision = lists.revision(&file, &rev);
            if let Some(count) = claimed {
                revision.set_count(count);
            }
            let mut steps = 0;
            loop {
                lists.locate(&revision, &source, 30).await.expect("step");
                steps += 1;
                if lists.located(&file, &rev, 30) {
                    break;
                }
                assert!(steps < 4, "{claimed:?}: no progress: {:?}", source.pages());
                tokio::time::advance(Duration::from_secs(481)).await;
            }
            assert_eq!(steps, 4, "{claimed:?}: three pages and the block's again");
            assert_eq!(
                source.pages(),
                [(21, 20), (1, 20), (41, 20), (21, 20)],
                "{claimed:?}"
            );
            assert_eq!(source.verifies.load(Ordering::SeqCst), 1);
        }
    }

    /// A located block's list outlives the dropping of idle ones until its
    /// download, or until its target expires.
    #[tokio::test(start_paused = true)]
    async fn a_located_blocks_list_is_kept_for_its_download() {
        let lists = BlockLists::<String, u32>::new(Duration::from_secs(60));
        let source = Source::new(3);
        let (file, rev) = ids();
        let read_others = || {
            for i in 0..=REVISIONS_KEPT {
                lists.revision(&LinkId::new(format!("other-{i}")), &rev);
            }
        };
        let locate = || async {
            let revision = lists.revision(&file, &rev);
            revision.set_count(3);
            lists.locate(&revision, &source, 1).await.expect("located");
        };
        locate().await;
        read_others();
        let revision = lists.revision(&file, &rev);
        lists
            .fetch(&revision, &source, 1, |_| async { Ok(()) })
            .await
            .expect("read");
        assert_eq!(source.pages().len(), 1, "listed once");
        drop(revision);
        // Downloaded, then never downloaded but expired: both are dropped.
        read_others();
        assert_eq!(lists.revision(&file, &rev).count(), None);
        locate().await;
        tokio::time::advance(Duration::from_secs(61)).await;
        read_others();
        assert_eq!(lists.revision(&file, &rev).count(), None);
    }

    /// A manifest walk in progress outlives the dropping of idle lists
    /// whatever the age of its targets: steps further apart than the TTL,
    /// with more than [`REVISIONS_KEPT`] other revisions read between them,
    /// go on where the walk was (D155).
    #[tokio::test(start_paused = true)]
    async fn a_walk_in_progress_is_kept_past_the_ttl() {
        let lists = BlockLists::<String, u32>::new(Duration::from_secs(60));
        let source = Source::new(50);
        let (file, rev) = ids();
        let read_others = || {
            for i in 0..=REVISIONS_KEPT {
                lists.revision(&LinkId::new(format!("other-{i}")), &rev);
            }
        };
        let step = || async {
            let revision = lists.revision(&file, &rev);
            lists.locate(&revision, &source, 30).await.expect("step");
        };
        for _ in 0..2 {
            step().await;
            tokio::time::advance(Duration::from_secs(61)).await;
            read_others();
        }
        step().await;
        assert_eq!(source.pages(), [(21, 20), (1, 20), (41, 20)], "no restart");
        assert_eq!(source.verifies.load(Ordering::SeqCst), 1);
        // Verified, the walk is over: kept as any located list, until its
        // targets expire.
        tokio::time::advance(Duration::from_secs(61)).await;
        read_others();
        assert_eq!(lists.revision(&file, &rev).count(), None);
    }

    /// Walks abandoned halfway are kept up to [`WALKS_KEPT`], those stepped
    /// last: the oldest beyond it is dropped (D155).
    #[tokio::test(start_paused = true)]
    async fn walks_in_progress_are_kept_up_to_their_cap() {
        let lists = BlockLists::<String, u32>::new(Duration::from_secs(60));
        let source = Source::new(50);
        let rev = RevisionId::new("rev");
        let walk = |i: usize| LinkId::new(format!("walk-{i}"));
        for i in 0..=WALKS_KEPT {
            let revision = lists.revision(&walk(i), &rev);
            lists.locate(&revision, &source, 30).await.expect("step");
            tokio::time::advance(Duration::from_secs(1)).await;
        }
        tokio::time::advance(Duration::from_secs(61)).await;
        for i in 0..=REVISIONS_KEPT {
            lists.revision(&LinkId::new(format!("other-{i}")), &rev);
        }
        let kept = |i: usize| lists.revisions.lock().contains_key(&(walk(i), rev.clone()));
        assert!(!kept(0), "the walk stepped first is dropped");
        assert!((1..=WALKS_KEPT).all(kept), "the others are kept");
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_listed_again_with_other_hashes_fails() {
        let lists = BlockLists::<String, u32>::new(Duration::from_secs(60));
        let mut source = Source::new(5);
        let (file, rev) = ids();
        let revision = lists.revision(&file, &rev);
        lists.verified(&revision, &source).await.expect("verified");
        tokio::time::advance(Duration::from_secs(61)).await;
        source.hash_of = |index| vec![index as u8 + 1; 4];
        let error = lists.target(&revision, &source, 2).await.unwrap_err();
        assert!(matches!(error, BackendError::Integrity(_)), "{error:?}");
    }

    /// A manifest that does not verify fails the read, and the next read
    /// tries again.
    #[tokio::test]
    async fn a_failed_manifest_fails_the_read() {
        let lists = BlockLists::<String, u32>::default();
        let mut source = Source::new(3);
        source.bad_manifest = true;
        let (file, rev) = ids();
        let revision = lists.revision(&file, &rev);
        let read = lists
            .fetch(&revision, &source, 1, |_| async { Ok(()) })
            .await;
        assert!(matches!(read, Err(BackendError::Integrity(_))), "{read:?}");
        source.bad_manifest = false;
        lists
            .fetch(&revision, &source, 1, |_| async { Ok(()) })
            .await
            .expect("verified now");
        assert_eq!(source.verifies.load(Ordering::SeqCst), 2);
    }

    /// A page a user's read listed whose manifest then failed to verify (a
    /// transient error) has every hash known: once its target is past the
    /// located TTL, the next step lists it again and verifies in one, as
    /// for a verified manifest, so the download lists nothing (D153's
    /// prefetch and the markers take one step, D155).
    #[tokio::test(start_paused = true)]
    async fn a_listed_page_whose_manifest_failed_is_located_again_by_its_age() {
        let lists = BlockLists::<String, u32>::default();
        let mut source = Source::new(3);
        source.bad_manifest = true;
        let (file, rev) = ids();
        let revision = lists.revision(&file, &rev);
        revision.set_count(3);
        let read = lists
            .fetch(&revision, &source, 1, |_| async { Ok(()) })
            .await;
        assert!(matches!(read, Err(BackendError::Integrity(_))), "{read:?}");
        source.bad_manifest = false;
        // Past the located TTL (8 min), short of the target's 10 min: the
        // download alone would not list the page again; the step must.
        tokio::time::advance(Duration::from_secs(500)).await;
        lists.locate(&revision, &source, 1).await.expect("step");
        assert_eq!(source.pages(), [(1, 20), (1, 20)], "its page again");
        assert_eq!(source.verifies.load(Ordering::SeqCst), 2);
        assert!(lists.located(&file, &rev, 1), "one step");
        let read = lists.fetch(&revision, &source, 1, |listed| async { Ok(listed.target) });
        assert_eq!(read.await.expect("read"), "url-1");
        assert_eq!(source.pages().len(), 2, "the download lists nothing");
    }

    /// A server that answers fewer blocks than asked for: a read past the
    /// short page lists from its block, and the manifest pages on to the
    /// claimed count.
    #[tokio::test]
    async fn a_capped_page_size_still_finds_every_block() {
        let lists = BlockLists::<String, u32>::default();
        let mut source = Source::new(30);
        source.cap = 10;
        let (file, rev) = ids();
        let revision = lists.revision(&file, &rev);
        revision.set_count(30);
        let listed = lists.target(&revision, &source, 15).await.expect("target");
        assert_eq!(listed.target, "url-15");
        assert_eq!(source.pages(), [(1, 20), (15, 20)]);
        lists.verified(&revision, &source).await.expect("verified");
        assert_eq!(source.pages()[2..], [(11, 20), (25, 20)]);
    }

    /// Without the claimed count a capped server cuts the listing short:
    /// the manifest fails, nothing is read wrongly.
    #[tokio::test]
    async fn a_capped_listing_without_a_count_fails_the_manifest() {
        let lists = BlockLists::<String, u32>::default();
        let mut source = Source::new(30);
        source.cap = 10;
        let (file, rev) = ids();
        let revision = lists.revision(&file, &rev);
        let error = lists.verified(&revision, &source).await.unwrap_err();
        assert!(matches!(error, BackendError::Integrity(_)), "{error:?}");
    }

    #[tokio::test]
    async fn a_block_past_the_end_is_not_found() {
        let lists = BlockLists::<String, u32>::default();
        let source = Source::new(3);
        let (file, rev) = ids();
        let revision = lists.revision(&file, &rev);
        for index in [0, 4, 30] {
            let error = lists.target(&revision, &source, index).await.unwrap_err();
            assert_eq!(error, BackendError::NotFound, "block {index}");
        }
    }

    /// A count from the claimed sizes that the listing does not match.
    #[tokio::test]
    async fn a_listing_longer_or_shorter_than_the_sizes_fails() {
        for claimed in [2, 4] {
            let lists = BlockLists::<String, u32>::default();
            let source = Source::new(3);
            let (file, rev) = ids();
            let revision = lists.revision(&file, &rev);
            revision.set_count(claimed);
            let error = lists.verified(&revision, &source).await.unwrap_err();
            assert!(
                matches!(error, BackendError::Integrity(_)),
                "{claimed}: {error:?}"
            );
        }
    }
}
