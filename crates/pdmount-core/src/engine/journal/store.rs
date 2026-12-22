//! Journal executor: desired-state reconciliation (docs/design/08-namespace-operations.md §8.2, docs/design/07-write-path.md §7.3–§7.8).
//!
//! The journal is a set of inodes that may need remote work, one entry per
//! inode, not an operation log. For each ready entry the executor derives
//! the next step by comparing the node's local state with its last known
//! remote state: create the folder, upload the file (new or as a revision),
//! move or rename it, or trash it. Sequences coalesce naturally: a file
//! created, written, renamed and deleted before its first upload produces
//! nothing remotely.
//!
//! This module holds the entries and their state; the engine's side, which
//! plans and runs the steps, is the parent module (`engine/journal.rs`).
//! Its public types are re-exported as [`crate::journal`].
//!
//! - **Dependencies** are by inode: a create or move waits for its parent's
//!   link; a node waits for the remote occupant of its target name to move
//!   away or be trashed first. Two nodes swapping names break the cycle
//!   through a temporary `.pdmount-swap-<ino>` name. A folder's trash
//!   waits for the entries of children deleted or moved out (D116).
//! - **Uploads** wait until the file has no writer and has been quiet for
//!   `upload.debounce`, or has been dirty for `upload.max_dirty_age`. They run
//!   concurrently (`upload.concurrency`); namespace steps run one at a time.
//! - **Errors:** retryable ones back off exponentially (1 s to 5 min, with
//!   jitter); permanent ones park the entry with a reason. Quota and size
//!   errors are also deferred to the next `flush`/`fsync` of the inode
//!   (docs/design/07-write-path.md §7.8).
//! - **Crash recovery:** an upload that reached the server before the daemon
//!   died is recognized by its SHA-1 and adopted instead of uploaded again.
//!
//! Parked state lives in RAM; parked entries are retried at the next mount.
//! So does the node that refused an entry's write (D132, D146 amended): an
//! accept of that node retries the entry (M7.0.7c); after a restart the
//! entry's next step finds the refusal again, if it still holds.
//! The time an entry was queued is the exception: it is kept in the store
//! (`queued`, D105) so that `status` counts an entry's age across restarts.
//! A local change retries an automatic park but not one made with
//! `queue park` (D061).

use crate::config::{MetaRevisionPolicy, UploadConfig};
use crate::lock_order::{self, Rank};
use crate::store::Store;
use crate::vfs::Ino;
use pdmount_backend::{BackendError, LinkId};
use rusqlite::params;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// Fallback re-check of an entry blocked on another one.
const BLOCKED_RECHECK: Duration = Duration::from_secs(5);
const BACKOFF_MIN: Duration = Duration::from_secs(1);
const BACKOFF_MAX: Duration = Duration::from_secs(300);
/// Attempts after which a non-retryable error parks an entry.
const PARK_AFTER: u32 = 5;
/// Steps in a row that end in `Replan` before the entry waits a second
/// between plans: the tree and the drive disagree in a way no step settles.
const REPLAN_BURST: u32 = 16;
/// The longest age taken from a stored queue time: a clock that jumped must
/// not give an absurd age (D105).
const MAX_CARRIED_AGE: Duration = Duration::from_secs(365 * 24 * 3600);
const USER_PARK_REASON: &str = "parked by user";
/// How far a `sync` follows what an entry waits for, and the planner a
/// cycle of nodes waiting for each other's places.
pub(super) const MAX_DEPENDENCY_CHAIN: usize = 4096;
/// The start of the temporary name of a node that frees its remote place
/// for a node waiting for it (D117).
pub(crate) const SWAP_PREFIX: &str = ".pdmount-swap-";

#[derive(Debug, Clone)]
pub(super) struct Entry {
    not_before: Instant,
    pub(super) attempts: u32,
    pub(super) parked: Option<String>,
    /// Parked with `queue park`: a local change does not resume it (D061).
    user_parked: bool,
    /// `queue drop` is taking the entry apart: no step may start.
    held: bool,
    pub(super) in_flight: bool,
    /// Last local change, for the debounce.
    pub(super) changed_at: Instant,
    /// When the inode became dirty in this process, for `max_dirty_age`
    /// (monotonic; the age shown adds [`Self::carried`]).
    pub(super) dirty_since: Instant,
    /// How long the entry was queued before this process started: from the
    /// stored queue time, clamped (D105). Display only.
    carried: Duration,
    /// Upload as soon as possible (`sync`, unmount, `fsync` in remote mode).
    forced: bool,
    /// End of the back-off after the last failure; a shutdown flush does not
    /// start the entry before it (D075). Cleared by a change or a success.
    retry_at: Option<Instant>,
    pub(super) blocked_on: Option<Ino>,
    /// The last failure, for `status` and diagnostics.
    pub(super) last_error: Option<String>,
    /// Steps in a row that ended in `Replan`.
    replans: u32,
    /// Waits for another entry in a row ([`Journal::wait_on`]), for their
    /// back-off; not failed attempts (D121).
    waits: u32,
    /// Bumped by every change and force: a plan made from an older
    /// generation must not defer, block or remove the entry.
    pub(super) generation: u64,
    /// [`Self::generation`] when the last step started: a wait found by
    /// that step keeps a change, retry or force made while it ran.
    step_generation: u64,
    /// Made only because another entry waits for it, and neither changed
    /// nor stepped since: when it leaves, nothing moved that the waiting
    /// entry could see, so it is not woken (D121).
    waited_into: bool,
    /// The tree's write access is withdrawn (D114): no step starts, and an
    /// entry that would take one is parked with this reason.
    hold: Option<String>,
    /// Parked because the tree refused its write (D132): the node whose
    /// signatures refused it, so that an accept of it retries the entry
    /// (D146 amended). Set only with that park, and gone with it.
    refused_by: Option<LinkId>,
}

impl Entry {
    fn new(now: Instant) -> Self {
        Self {
            not_before: now,
            attempts: 0,
            parked: None,
            user_parked: false,
            held: false,
            in_flight: false,
            changed_at: now,
            dirty_since: now,
            carried: Duration::ZERO,
            forced: false,
            retry_at: None,
            blocked_on: None,
            last_error: None,
            replans: 0,
            waits: 0,
            generation: 0,
            step_generation: 0,
            waited_into: false,
            hold: None,
            refused_by: None,
        }
    }

    /// How long the entry has been queued, across restarts.
    fn age(&self, now: Instant) -> Duration {
        self.carried + now.saturating_duration_since(self.dirty_since)
    }

    /// A local change retries an automatic park, not a hold (D114).
    fn changed(&mut self) {
        if !self.user_parked {
            self.parked = self.hold.clone();
            self.refused_by = None;
        }
        self.waits = 0;
        self.waited_into = false;
    }

    /// The executor parks the entry; the user's reason stays, and under a
    /// hold the hold's, so that lifting it retries the entry.
    fn park(&mut self, reason: String) {
        if !self.user_parked {
            self.parked = Some(self.hold.clone().unwrap_or(reason));
            self.refused_by = None;
        }
    }

    /// [`Self::park`] for a write the tree refused because of `link`'s
    /// signatures; remembered only when that is the reason it is parked
    /// with (not the user's or a hold's, which have their own way out).
    fn park_refused(&mut self, reason: String, link: LinkId) {
        self.park(reason);
        if !self.user_parked && self.hold.is_none() {
            self.refused_by = Some(link);
        }
    }

    /// Marks a step as running, unless the entry is held or parked. Under a
    /// hold (D114) it is parked with the hold's reason instead.
    fn start_step(&mut self) -> bool {
        if self.held || self.parked.is_some() {
            return false;
        }
        if self.hold.is_some() {
            self.parked = self.hold.clone();
            return false;
        }
        self.in_flight = true;
        self.blocked_on = None;
        self.step_generation = self.generation;
        self.waited_into = false;
        true
    }
}

/// An entry as `queue list` shows it.
#[derive(Debug, Clone)]
pub(crate) struct EntryView {
    pub ino: Ino,
    pub attempts: u32,
    pub parked: Option<String>,
    pub in_flight: bool,
    pub last_error: Option<String>,
    pub blocked_on: Option<Ino>,
    /// How long the inode has been dirty.
    pub age: Duration,
    /// Time left of the back-off after a failure.
    pub backoff: Option<Duration>,
}

/// One look at the entries a `sync` waits for.
#[derive(Debug, Default)]
pub(crate) struct SyncRound {
    /// Entries not parked.
    pub pending: usize,
    /// Of those, the entries that are not held up by a parked one.
    pub moving: usize,
    /// The parked entries among them and those holding them up.
    pub parked: Vec<Ino>,
}

/// The entries a shutdown flush waits for
/// ([`Engine::flush_barrier`](crate::engine::Engine::flush_barrier)).
#[derive(Debug, Clone, Default)]
pub struct FlushBarrier {
    pub(super) inos: Vec<Ino>,
}

impl FlushBarrier {
    pub fn len(&self) -> usize {
        self.inos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inos.is_empty()
    }
}

/// Why a shutdown flush stopped waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlushEnd {
    /// None of the barrier's entries can finish any more: all uploaded, or
    /// the rest parked or held up by a parked entry.
    Reached,
    /// The grace ran out.
    Deadline,
    /// Offline or `needs_login`: no wait (D075).
    NotOnline(crate::health::Connectivity),
}

/// What a shutdown flush did
/// ([`Engine::flush_to`](crate::engine::Engine::flush_to)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlushOutcome {
    /// Entries in the barrier.
    pub barrier: usize,
    /// Of those, the entries still queued (parked ones included).
    pub left: usize,
    pub elapsed: Duration,
    pub ended: FlushEnd,
}

impl FlushOutcome {
    /// Entries of the barrier that were uploaded.
    pub fn flushed(&self) -> usize {
        self.barrier - self.left
    }
}

/// Queue counts for `status`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QueueCounts {
    /// Entries not parked (including those in flight).
    pub pending: usize,
    pub parked: usize,
    pub in_flight: usize,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) entries: BTreeMap<Ino, Entry>,
    /// Every entry is forced (draining before an unmount).
    draining: bool,
    /// Shutting down: no step starts any more (D062).
    stopping: bool,
    /// Tests only: no step starts until resumed, so that changes queue up.
    paused: bool,
    /// Ages of the entries of the last session that have none yet (D105);
    /// an entry made for one of these inodes takes it.
    restored: BTreeMap<Ino, Duration>,
    /// The reason of [`Journal::hold_all`] while it lasts: entries made
    /// meanwhile are held too.
    hold: Option<String>,
}

/// Directories to list again: those the executor has not taken yet, and
/// how many requests for each are not answered by a listing yet. The store
/// keeps the latter until they are, so a stop does not forget them (D069).
#[derive(Default)]
struct Listings {
    queued: Vec<Ino>,
    open: BTreeMap<Ino, u32>,
    /// Background listings started and not ended, failed or aborted yet
    /// (`engine::CountedListing`), those taken from `queued` included.
    running: usize,
}

/// A running upload's place: one of its tree's and one of the session's.
pub(crate) struct UploadPermit {
    _tree: tokio::sync::OwnedSemaphorePermit,
    _session: tokio::sync::OwnedSemaphorePermit,
}

pub(crate) struct Journal {
    pub(super) state: lock_order::Mutex<State>,
    pub(super) wake: tokio::sync::Notify,
    /// Directories to list again (see `Node::clashed`).
    listings: parking_lot::Mutex<Listings>,
    /// Signalled whenever an entry finishes, fails or leaves.
    pub(super) progress: tokio::sync::Notify,
    /// One permit per running upload of this tree (`upload.concurrency`),
    /// which tells when it is idle.
    uploads: Arc<tokio::sync::Semaphore>,
    upload_slots: usize,
    /// The session's: `upload.concurrency` over every tree (D058, D110).
    session_uploads: Arc<tokio::sync::Semaphore>,
    pub(super) debounce: Duration,
    pub(super) max_dirty_age: Duration,
    pub(super) meta_revision: MetaRevisionPolicy,
    /// Where the queue times go (`queued`, D105); none in unit tests.
    store: Option<Arc<Store>>,
}

/// Unix milliseconds of `time` (0 before the epoch).
pub(crate) fn unix_ms(time: SystemTime) -> i64 {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// The age of an entry queued `elapsed_ms` before now: never negative, at
/// most [`MAX_CARRIED_AGE`].
fn carried_age(elapsed_ms: i64) -> Duration {
    Duration::from_millis(elapsed_ms.max(0).unsigned_abs()).min(MAX_CARRIED_AGE)
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Timing {
    pub(super) changed_at: Instant,
    pub(super) dirty_since: Instant,
    pub(super) forced: bool,
    pub(super) generation: u64,
}

impl Journal {
    /// A journal with limits of its own (tests).
    #[cfg(test)]
    pub(crate) fn new(config: &UploadConfig) -> Self {
        let slots = config.concurrency.max(1) as usize;
        Self::sharing(config, Arc::new(tokio::sync::Semaphore::new(slots)))
    }

    /// A journal whose uploads also take one of the session's
    /// `session_uploads` permits.
    fn sharing(config: &UploadConfig, session_uploads: Arc<tokio::sync::Semaphore>) -> Self {
        Self {
            state: lock_order::Mutex::new(Rank::Leaf, State::default()),
            wake: tokio::sync::Notify::new(),
            listings: parking_lot::Mutex::default(),
            progress: tokio::sync::Notify::new(),
            uploads: Arc::new(tokio::sync::Semaphore::new(
                config.concurrency.max(1) as usize
            )),
            upload_slots: config.concurrency.max(1) as usize,
            session_uploads,
            debounce: config.debounce.0,
            max_dirty_age: config.max_dirty_age.0,
            meta_revision: config.meta_revision,
            store: None,
        }
    }

    /// A journal that keeps the time each entry was queued in `store`, its
    /// uploads limited with the session's other trees by `session_uploads`.
    pub(crate) fn with_store(
        config: &UploadConfig,
        store: Arc<Store>,
        session_uploads: Arc<tokio::sync::Semaphore>,
    ) -> Self {
        Self {
            store: Some(store),
            ..Self::sharing(config, session_uploads)
        }
    }

    /// Takes the queue times stored by the last session: `rows` are
    /// `(inode, unix milliseconds)`, `now_ms` is now. Call before any entry
    /// exists; entries made afterwards for these inodes start with their age
    /// (D105). The age is never negative (a clock that went back) nor more
    /// than [`MAX_CARRIED_AGE`].
    pub(crate) fn restore(&self, rows: &[(Ino, i64)], now_ms: i64) {
        let mut state = self.state.lock();
        for &(ino, queued_ms) in rows {
            state
                .restored
                .insert(ino, carried_age(now_ms.saturating_sub(queued_ms)));
        }
    }

    /// Ends [`Self::restore`]: the stored times of inodes that got no entry
    /// (the queue was left empty, or the inode is gone) are deleted.
    pub(crate) fn finish_restore(&self) {
        let left: Vec<Ino> = {
            let mut state = self.state.lock();
            std::mem::take(&mut state.restored).into_keys().collect()
        };
        if left.is_empty() {
            return;
        }
        if let Some(store) = &self.store {
            store.write(move |conn| {
                let mut delete = conn.prepare_cached("DELETE FROM queued WHERE ino = ?1")?;
                for ino in left {
                    delete.execute(params![ino as i64])?;
                }
                Ok(())
            });
        }
    }

    fn entry<'a>(&self, state: &'a mut State, ino: Ino, now: Instant) -> &'a mut Entry {
        let draining = state.draining;
        let entry = self.entry_or_new(state, ino, now);
        entry.forced |= draining;
        entry
    }

    /// The entry of `ino`; a new one takes its age from the last session or
    /// records its queue time, and the tree's hold if there is one.
    fn entry_or_new<'a>(&self, state: &'a mut State, ino: Ino, now: Instant) -> &'a mut Entry {
        if !state.entries.contains_key(&ino) {
            let mut entry = Entry::new(now);
            entry.hold.clone_from(&state.hold);
            match state.restored.remove(&ino) {
                Some(age) => entry.carried = age,
                None => self.record_queued(ino),
            }
            state.entries.insert(ino, entry);
        }
        state.entries.get_mut(&ino).expect("just inserted")
    }

    /// Stores the time a new entry was queued. Called under the state lock,
    /// so the stored rows follow the entries' order.
    fn record_queued(&self, ino: Ino) {
        if let Some(store) = &self.store {
            let ms = unix_ms(SystemTime::now());
            store.write(move |conn| {
                conn.execute(
                    "INSERT OR REPLACE INTO queued(ino, queued_at_ms) VALUES (?1, ?2)",
                    params![ino as i64, ms],
                )
                .map(drop)
            });
        }
    }

    /// Deletes the stored queue time of an entry that left.
    fn record_left(&self, ino: Ino) {
        if let Some(store) = &self.store {
            store.write(move |conn| {
                conn.execute("DELETE FROM queued WHERE ino = ?1", params![ino as i64])
                    .map(drop)
            });
        }
    }

    /// Asks for `dirs` to be listed again; `run_journal` does it. `save`
    /// gets the directories still to list when they change, under the lock,
    /// so the saves keep their order.
    pub(crate) fn list_later(&self, dirs: Vec<Ino>, save: impl FnOnce(Vec<Ino>)) {
        if dirs.is_empty() {
            return;
        }
        let mut listings = self.listings.lock();
        let before = listings.open.len();
        for &dir in &dirs {
            *listings.open.entry(dir).or_default() += 1;
        }
        listings.queued.extend(dirs);
        if listings.open.len() != before {
            save(listings.open.keys().copied().collect());
        }
        drop(listings);
        self.wake.notify_one();
    }

    /// The listings asked for since the last call. They count as running
    /// from here, under the same lock, so no moment shows them neither
    /// queued nor running; each caller ends one with
    /// [`Self::listing_ended`].
    pub(super) fn take_listings(&self) -> Vec<Ino> {
        let mut listings = self.listings.lock();
        let taken = std::mem::take(&mut listings.queued);
        listings.running += taken.len();
        taken
    }

    /// A background listing starts (`engine::CountedListing`).
    pub(crate) fn listing_started(&self) {
        self.listings.lock().running += 1;
    }

    /// A background listing ended, failed or was aborted.
    pub(crate) fn listing_ended(&self) {
        let mut listings = self.listings.lock();
        debug_assert!(listings.running > 0, "a listing ended that never started");
        listings.running = listings.running.saturating_sub(1);
    }

    /// No background listing is queued or running: a drain waits for
    /// the journal's entries only, so a test that waits for quiet waits for this too.
    #[cfg(test)]
    pub(crate) fn listings_idle(&self) -> bool {
        let listings = self.listings.lock();
        listings.queued.is_empty() && listings.running == 0
    }

    /// A listing taken by [`Self::take_listings`] succeeded.
    pub(super) fn listed(&self, dir: Ino, save: impl FnOnce(Vec<Ino>)) {
        let mut listings = self.listings.lock();
        let std::collections::btree_map::Entry::Occupied(mut open) = listings.open.entry(dir)
        else {
            return;
        };
        *open.get_mut() -= 1;
        if *open.get() == 0 {
            open.remove();
            save(listings.open.keys().copied().collect());
        }
    }

    /// A namespace change: re-plan at once.
    pub(crate) fn touch(&self, ino: Ino) {
        let now = Instant::now();
        {
            let mut state = self.state.lock();
            let entry = self.entry(&mut state, ino, now);
            entry.changed();
            entry.attempts = 0;
            entry.retry_at = None;
            entry.not_before = now;
            entry.generation += 1;
        }
        self.wake.notify_one();
    }

    /// A content change: restarts the debounce.
    pub(crate) fn touch_content(&self, ino: Ino) {
        let now = Instant::now();
        {
            let mut state = self.state.lock();
            let entry = self.entry(&mut state, ino, now);
            entry.changed();
            entry.attempts = 0;
            entry.retry_at = None;
            entry.changed_at = now;
            entry.not_before = now;
            entry.generation += 1;
        }
        self.wake.notify_one();
    }

    /// A metadata change; same timing as content, coalesced by the planner.
    pub(crate) fn touch_meta(&self, ino: Ino) {
        self.touch_content(ino);
    }

    /// Inodes with an entry.
    pub(crate) fn inos(&self) -> Vec<Ino> {
        self.state.lock().entries.keys().copied().collect()
    }

    pub(crate) fn in_flight(&self, ino: Ino) -> bool {
        self.state
            .lock()
            .entries
            .get(&ino)
            .is_some_and(|e| e.in_flight)
    }

    /// `(parked, in flight)` of a queued inode; `None` when it is not queued.
    pub(crate) fn entry_state(&self, ino: Ino) -> Option<(bool, bool)> {
        let state = self.state.lock();
        let entry = state.entries.get(&ino)?;
        Some((entry.parked.is_some(), entry.in_flight))
    }

    pub(crate) fn counts(&self) -> QueueCounts {
        let state = self.state.lock();
        let mut counts = QueueCounts::default();
        for entry in state.entries.values() {
            if entry.parked.is_some() {
                counts.parked += 1;
            } else {
                counts.pending += 1;
            }
            if entry.in_flight {
                counts.in_flight += 1;
            }
        }
        counts
    }

    /// How long the oldest entry that is not parked has been dirty.
    pub(crate) fn oldest_age(&self) -> Option<Duration> {
        let now = Instant::now();
        let state = self.state.lock();
        state
            .entries
            .values()
            .filter(|entry| entry.parked.is_none())
            .map(|entry| entry.age(now))
            .max()
    }

    pub(crate) fn parked(&self) -> Vec<(Ino, String)> {
        let state = self.state.lock();
        state
            .entries
            .iter()
            .filter_map(|(ino, e)| e.parked.clone().map(|reason| (*ino, reason)))
            .collect()
    }

    /// Makes every entry eligible now and keeps doing so for new ones.
    pub(crate) fn force_all(&self, draining: bool) {
        let now = Instant::now();
        {
            let mut state = self.state.lock();
            state.draining = draining;
            for entry in state.entries.values_mut() {
                entry.forced = true;
                entry.not_before = entry.not_before.min(now);
                entry.generation += 1;
            }
        }
        self.wake.notify_one();
    }

    /// Forces one entry (`fsync` in remote mode).
    pub(crate) fn force(&self, ino: Ino) {
        let now = Instant::now();
        {
            let mut state = self.state.lock();
            let entry = self.entry(&mut state, ino, now);
            entry.forced = true;
            entry.not_before = now;
            entry.generation += 1;
        }
        self.wake.notify_one();
    }

    /// No step starts from now on; what is pending resumes at the next
    /// mount (D062).
    pub(crate) fn stop_starting(&self) {
        self.state.lock().stopping = true;
    }

    /// Tests: holds back every step (`true`) or lets them go on.
    #[cfg(test)]
    pub(crate) fn pause(&self, paused: bool) {
        self.state.lock().paused = paused;
        self.wake.notify_one();
    }

    /// Whether no upload and no inline step runs.
    pub(crate) fn idle(&self) -> bool {
        let state = self.state.lock();
        self.uploads.available_permits() == self.upload_slots
            && !state.entries.values().any(|entry| entry.in_flight)
    }

    pub(super) fn ready(&self, now: Instant) -> (Vec<(Ino, Timing)>, Option<Instant>) {
        let state = self.state.lock();
        let mut ready = Vec::new();
        let mut next: Option<Instant> = None;
        if state.stopping || state.paused {
            return (ready, next);
        }
        for (&ino, entry) in &state.entries {
            if entry.in_flight || entry.held || entry.parked.is_some() {
                continue;
            }
            if entry.not_before <= now {
                ready.push((
                    ino,
                    Timing {
                        changed_at: entry.changed_at,
                        dirty_since: entry.dirty_since,
                        forced: entry.forced,
                        generation: entry.generation,
                    },
                ));
            } else {
                next = Some(next.map_or(entry.not_before, |n| n.min(entry.not_before)));
            }
        }
        (ready, next)
    }

    /// Nothing left to do as of `generation`; a later change keeps it.
    /// An entry made only by a wait wakes nothing when it leaves so: its
    /// node is as the waiting entry saw it, and a node with nothing to do
    /// now may have nothing to do ever (one in a local-only folder), so the
    /// wake would start a loop of waits (D121).
    pub(super) fn done(&self, ino: Ino, generation: u64) {
        {
            let mut state = self.state.lock();
            let quiet = state.entries.get(&ino).is_some_and(|e| e.waited_into);
            if state
                .entries
                .get(&ino)
                .is_some_and(|e| !e.in_flight && e.generation == generation)
            {
                state.entries.remove(&ino);
                self.record_left(ino);
            }
            if !quiet {
                Self::unblock(&mut state, ino);
            }
        }
        self.progress.notify_waiters();
    }

    pub(super) fn defer(&self, ino: Ino, until: Instant, generation: u64) {
        if let Some(entry) = self.state.lock().entries.get_mut(&ino)
            && entry.generation == generation
        {
            entry.blocked_on = None;
            entry.not_before = until;
        }
    }

    pub(super) fn block(&self, ino: Ino, on: Ino, generation: u64) {
        let now = Instant::now();
        let mut state = self.state.lock();
        let mut new_dependency = false;
        if let Some(entry) = state.entries.get_mut(&ino)
            && entry.generation == generation
        {
            new_dependency = entry.blocked_on != Some(on);
            entry.blocked_on = Some(on);
            entry.not_before = now + BLOCKED_RECHECK;
        }
        // The dependency must be scheduled itself.
        let draining = state.draining;
        let new = !state.entries.contains_key(&on);
        let dep = self.entry_or_new(&mut state, on, now);
        dep.forced |= draining;
        dep.waited_into |= new;
        // A dependency that waits itself (a folder's trash, D116) looks
        // again at once: it may be waiting for this entry (D117).
        if new_dependency && dep.blocked_on.is_some() && !dep.in_flight {
            dep.not_before = dep.not_before.min(now);
        }
    }

    fn unblock(state: &mut State, ino: Ino) {
        let now = Instant::now();
        for entry in state.entries.values_mut() {
            if entry.blocked_on == Some(ino) {
                entry.blocked_on = None;
                entry.not_before = now;
            }
        }
    }

    /// Marks a step as running, unless the entry was parked or held since
    /// `ready` looked at it.
    pub(crate) fn start(&self, ino: Ino) -> bool {
        let mut state = self.state.lock();
        if state.stopping {
            return false;
        }
        match state.entries.get_mut(&ino) {
            Some(entry) => entry.start_step(),
            // Gone since the plan: `queue drop` took it.
            None => false,
        }
    }

    /// Starts an upload if fewer than `upload.concurrency` run, in this
    /// tree and in the session; it runs while the permit is held.
    pub(crate) fn try_start_upload(&self, ino: Ino) -> Option<UploadPermit> {
        let permit = UploadPermit {
            _tree: Arc::clone(&self.uploads).try_acquire_owned().ok()?,
            _session: Arc::clone(&self.session_uploads).try_acquire_owned().ok()?,
        };
        let mut state = self.state.lock();
        if state.stopping {
            return None;
        }
        let entry = state.entries.get_mut(&ino)?;
        entry.start_step().then_some(permit)
    }

    /// A step succeeded: re-plan the entry at once (it may need more).
    pub(super) fn succeeded(&self, ino: Ino) {
        let now = Instant::now();
        {
            let mut state = self.state.lock();
            if let Some(entry) = state.entries.get_mut(&ino) {
                entry.in_flight = false;
                entry.attempts = 0;
                entry.replans = 0;
                entry.waits = 0;
                entry.retry_at = None;
                entry.not_before = now;
            }
            Self::unblock(&mut state, ino);
        }
        self.wake.notify_one();
        self.progress.notify_waiters();
    }

    /// A step ended in `Replan`: the entry is planned again at once, unless
    /// it keeps doing so without a step ever working; then it backs off like
    /// a failing step, so a stuck cycle costs few API calls.
    pub(super) fn replanned(&self, ino: Ino) {
        let now = Instant::now();
        {
            let mut state = self.state.lock();
            if let Some(entry) = state.entries.get_mut(&ino) {
                entry.in_flight = false;
                entry.attempts = 0;
                entry.replans += 1;
                entry.not_before = if entry.replans > REPLAN_BURST {
                    tracing::warn!(ino, "planning the same step again and again");
                    now + backoff(entry.replans - REPLAN_BURST)
                } else {
                    now
                };
                entry.retry_at = (entry.not_before > now).then_some(entry.not_before);
            }
            Self::unblock(&mut state, ino);
        }
        self.wake.notify_one();
        self.progress.notify_waiters();
    }

    /// A step failed: back off, or park after too many attempts.
    pub(super) fn failed(&self, ino: Ino, error: &BackendError) -> bool {
        let now = Instant::now();
        let parked = {
            let mut state = self.state.lock();
            let Some(entry) = state.entries.get_mut(&ino) else {
                return false;
            };
            entry.in_flight = false;
            // Without a connection or a session the entry is not at fault.
            let unreachable = error.is_unreachable();
            if !unreachable {
                entry.attempts += 1;
            }
            entry.last_error = Some(error.to_string());
            if error.is_permanent() && (entry.attempts >= PARK_AFTER || error.needs_the_user()) {
                entry.park(error.to_string());
                true
            } else {
                let mut delay = match error {
                    BackendError::RateLimited {
                        retry_after: Some(after),
                    } => *after,
                    _ if unreachable => BACKOFF_MIN,
                    _ => backoff(entry.attempts),
                };
                delay = delay.min(BACKOFF_MAX);
                entry.not_before = now + delay;
                entry.retry_at = Some(entry.not_before);
                false
            }
        };
        self.wake.notify_one();
        self.progress.notify_waiters();
        parked
    }

    /// A step found that `ino` must wait for the entry of `on` (a folder's
    /// trash for a child folder deleted, or a child moved out, inside it):
    /// the entry depends on `on`, which gets an entry if it has none, and is
    /// planned again as soon as `on`'s entry finishes a step or leaves.
    /// Each recheck asks the server, so without that wake it backs off by
    /// its waits in a row, which are not failed attempts (D121); `reason`
    /// is shown as its last error (D116). A change, retry or force made
    /// while the step ran wins: the entry is planned as that asked.
    pub(super) fn wait_on(&self, ino: Ino, on: Ino, reason: &str) {
        let now = Instant::now();
        {
            let mut state = self.state.lock();
            let draining = state.draining;
            let Some(entry) = state.entries.get_mut(&ino) else {
                return;
            };
            entry.in_flight = false;
            if entry.generation == entry.step_generation {
                entry.waits += 1;
                entry.last_error = Some(reason.to_owned());
                entry.not_before = now + backoff(entry.waits);
                entry.retry_at = Some(entry.not_before);
                entry.blocked_on = Some(on);
                let new = !state.entries.contains_key(&on);
                let dep = self.entry_or_new(&mut state, on, now);
                dep.forced |= draining;
                dep.waited_into |= new;
            }
        }
        self.wake.notify_one();
        self.progress.notify_waiters();
    }

    pub(super) fn park(&self, ino: Ino, reason: String) {
        let mut state = self.state.lock();
        if let Some(entry) = state.entries.get_mut(&ino) {
            entry.in_flight = false;
            entry.park(reason);
        }
        drop(state);
        self.progress.notify_waiters();
    }

    /// Parks an entry whose write the tree refused because of `link`'s
    /// signatures (D132):
    /// [`Engine::retry_refused_by`](crate::engine::Engine::retry_refused_by)
    /// retries it.
    pub(super) fn park_refused(&self, ino: Ino, reason: String, link: LinkId) {
        let mut state = self.state.lock();
        if let Some(entry) = state.entries.get_mut(&ino) {
            entry.in_flight = false;
            entry.park_refused(reason, link);
        }
        drop(state);
        self.progress.notify_waiters();
    }

    /// The entries parked because the tree refused their write for
    /// `link`'s signatures (D146 amended), which an accept of it retries
    /// ([`Engine::retry_refused_by`](crate::engine::Engine::retry_refused_by)).
    pub(crate) fn refused_by(&self, link: &LinkId) -> Vec<Ino> {
        let state = self.state.lock();
        state
            .entries
            .iter()
            .filter(|(_, entry)| entry.parked.is_some() && entry.refused_by.as_ref() == Some(link))
            .map(|(&ino, _)| ino)
            .collect()
    }

    pub(crate) fn wake(&self) {
        self.wake.notify_one();
    }

    pub(crate) fn entries(&self) -> Vec<EntryView> {
        let now = Instant::now();
        let state = self.state.lock();
        state
            .entries
            .iter()
            .map(|(&ino, entry)| EntryView {
                ino,
                attempts: entry.attempts,
                parked: entry.parked.clone(),
                in_flight: entry.in_flight,
                last_error: entry.last_error.clone(),
                blocked_on: entry.blocked_on,
                age: entry.age(now),
                backoff: ((entry.attempts > 0 || entry.waits > 0) && entry.not_before > now)
                    .then(|| entry.not_before - now),
            })
            .collect()
    }

    /// `queue retry`: clears the park and the back-off, and forces.
    pub(crate) fn retry(&self, inos: &[Ino]) {
        let now = Instant::now();
        {
            let mut state = self.state.lock();
            for ino in inos {
                if let Some(entry) = state.entries.get_mut(ino) {
                    entry.parked = None;
                    entry.user_parked = false;
                    entry.refused_by = None;
                    entry.attempts = 0;
                    entry.replans = 0;
                    entry.waits = 0;
                    entry.retry_at = None;
                    entry.forced = true;
                    entry.not_before = now;
                    entry.generation += 1;
                }
            }
        }
        self.wake.notify_one();
    }

    /// `queue park`: holds entries until `retry` or the next mount. A step
    /// that is running finishes.
    pub(crate) fn park_by_user(&self, inos: &[Ino]) {
        {
            let mut state = self.state.lock();
            for ino in inos {
                if let Some(entry) = state.entries.get_mut(ino) {
                    entry.parked = Some(USER_PARK_REASON.to_owned());
                    entry.user_parked = true;
                    entry.refused_by = None;
                    entry.generation += 1;
                }
            }
        }
        self.progress.notify_waiters();
    }

    /// Holds every entry, and every entry made until
    /// [`Self::release_held`], with `reason` (the tree lost write access,
    /// D114): no step starts, and a local change does not lift it, as with
    /// `queue park`. An idle entry is parked with `reason` at once; one
    /// parked already keeps its reason, as does one the user parked; one
    /// whose step runs, or one made meanwhile, is planned as usual and
    /// parked with `reason` instead of a step (D121). Returns how many
    /// entries are held now, those the user parked left out.
    pub(crate) fn hold_all(&self, reason: &str) -> usize {
        let held = {
            let mut state = self.state.lock();
            state.hold = Some(reason.to_owned());
            for entry in state.entries.values_mut() {
                if entry.hold.is_some() {
                    continue;
                }
                entry.hold = Some(reason.to_owned());
                entry.generation += 1;
                if entry.parked.is_none() && !entry.in_flight {
                    entry.parked = Some(reason.to_owned());
                }
            }
            state
                .entries
                .values()
                .filter(|entry| entry.hold.is_some() && !entry.user_parked)
                .count()
        };
        self.progress.notify_waiters();
        held
    }

    /// Lifts the hold of [`Self::hold_all`] with `reason` and forces the
    /// entries it parked; returns how many. Entries parked for another
    /// reason stay parked (D121).
    pub(crate) fn release_held(&self, reason: &str) -> usize {
        let held: Vec<Ino> = {
            let mut state = self.state.lock();
            if state.hold.as_deref() == Some(reason) {
                state.hold = None;
            }
            let mut held = Vec::new();
            for (&ino, entry) in &mut state.entries {
                if entry.hold.as_deref() != Some(reason) {
                    continue;
                }
                entry.hold = None;
                if entry.parked.as_deref() == Some(reason) && !entry.user_parked {
                    held.push(ino);
                }
            }
            held
        };
        if !held.is_empty() {
            self.retry(&held);
        }
        self.wake.notify_one();
        held.len()
    }

    /// Keeps steps from starting for these entries, all of them or, when
    /// one is running (returned), none.
    pub(crate) fn hold(&self, inos: &[Ino]) -> std::result::Result<(), Ino> {
        let mut state = self.state.lock();
        if let Some(&running) = inos
            .iter()
            .find(|ino| state.entries.get(ino).is_some_and(|e| e.in_flight))
        {
            return Err(running);
        }
        for ino in inos {
            if let Some(entry) = state.entries.get_mut(ino) {
                entry.held = true;
                entry.generation += 1;
            }
        }
        Ok(())
    }

    /// Ends a [`Self::hold`] of the entries still there.
    pub(crate) fn release(&self, inos: &[Ino]) {
        {
            let mut state = self.state.lock();
            for ino in inos {
                if let Some(entry) = state.entries.get_mut(ino) {
                    entry.held = false;
                }
            }
        }
        self.wake.notify_one();
    }

    /// The local intent of the entry was discarded; a held entry leaves.
    pub(crate) fn forget(&self, ino: Ino) {
        {
            let mut state = self.state.lock();
            if state.entries.remove(&ino).is_some() {
                self.record_left(ino);
            }
            Self::unblock(&mut state, ino);
        }
        self.wake.notify_one();
        self.progress.notify_waiters();
    }

    /// Forces `selected` and what they wait for (once each: a forced entry
    /// keeps its back-off), and counts what can still finish.
    pub(crate) fn sync_round(&self, selected: &[Ino]) -> SyncRound {
        self.force_round(selected, true)
    }

    /// [`Self::sync_round`] for a shutdown flush (D075): skips the debounce,
    /// but an entry in its back-off after a failure (HTTP 429 included)
    /// waits for its end.
    pub(crate) fn flush_round(&self, selected: &[Ino]) -> SyncRound {
        self.force_round(selected, false)
    }

    /// Entries that are not parked.
    pub(crate) fn unparked(&self) -> Vec<Ino> {
        let state = self.state.lock();
        state
            .entries
            .iter()
            .filter(|(_, entry)| entry.parked.is_none())
            .map(|(&ino, _)| ino)
            .collect()
    }

    /// Of `inos`, how many still have an entry that is not parked, and how
    /// many a parked one.
    pub(crate) fn queued_among(&self, inos: &[Ino]) -> (usize, usize) {
        let state = self.state.lock();
        let (mut pending, mut parked) = (0, 0);
        for entry in inos.iter().filter_map(|ino| state.entries.get(ino)) {
            if entry.parked.is_some() {
                parked += 1;
            } else {
                pending += 1;
            }
        }
        (pending, parked)
    }

    /// How many of `inos` still have an entry.
    pub(crate) fn still_queued(&self, inos: &[Ino]) -> usize {
        let state = self.state.lock();
        inos.iter()
            .filter(|ino| state.entries.contains_key(ino))
            .count()
    }

    /// `hurry`: a forced entry starts now even in its back-off (`sync`).
    fn force_round(&self, selected: &[Ino], hurry: bool) -> SyncRound {
        let now = Instant::now();
        let mut round = SyncRound::default();
        let mut woke = false;
        {
            let mut state = self.state.lock();
            for &ino in selected {
                let Some(entry) = state.entries.get(&ino) else {
                    continue;
                };
                if entry.parked.is_none() {
                    round.pending += 1;
                }
                let mut current = ino;
                let mut steps = 0;
                let held_up_by = loop {
                    let Some(entry) = state.entries.get_mut(&current) else {
                        break None;
                    };
                    if entry.parked.is_some() {
                        break Some(current);
                    }
                    if !entry.forced {
                        entry.forced = true;
                        let start = match entry.retry_at {
                            Some(retry_at) if !hurry => retry_at.max(now),
                            _ => now,
                        };
                        entry.not_before = entry.not_before.min(start);
                        entry.generation += 1;
                        woke = true;
                    }
                    steps += 1;
                    match entry.blocked_on {
                        // A cycle is the planner's to break.
                        Some(next) if steps <= MAX_DEPENDENCY_CHAIN && !entry.in_flight => {
                            current = next;
                        }
                        _ => break None,
                    }
                };
                match held_up_by {
                    Some(parked) if !round.parked.contains(&parked) => round.parked.push(parked),
                    Some(_) => {}
                    None => round.moving += 1,
                }
            }
        }
        if woke {
            self.wake.notify_one();
        }
        round
    }

    /// The connection is back: every entry that is not parked retries now.
    pub(crate) fn wake_all(&self) {
        let now = Instant::now();
        {
            let mut state = self.state.lock();
            for entry in state.entries.values_mut().filter(|e| e.parked.is_none()) {
                entry.not_before = entry.not_before.min(now);
            }
        }
        self.wake.notify_one();
    }
}

pub(crate) fn backoff(attempts: u32) -> Duration {
    let base = BACKOFF_MIN.saturating_mul(1 << attempts.min(9).saturating_sub(1));
    let jitter = rand::random::<f64>() * 0.3 + 0.85;
    base.mul_f64(jitter).min(BACKOFF_MAX)
}

/// The temporary name that frees a node's remote place (D117).
pub(crate) fn swap_name(ino: Ino) -> String {
    format!("{SWAP_PREFIX}{ino}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The session's upload permits of a journal alone.
    fn uploads() -> Arc<tokio::sync::Semaphore> {
        Arc::new(tokio::sync::Semaphore::new(
            UploadConfig::default().concurrency as usize,
        ))
    }

    fn not_before(journal: &Journal, ino: Ino) -> Instant {
        journal.state.lock().entries[&ino].not_before
    }

    fn stored_times(store: &Store) -> Vec<(Ino, i64)> {
        store
            .read(|conn| {
                let mut select =
                    conn.prepare("SELECT ino, queued_at_ms FROM queued ORDER BY ino")?;
                select
                    .query_map([], |row| Ok((row.get::<_, i64>(0)? as Ino, row.get(1)?)))?
                    .collect()
            })
            .expect("read")
    }

    #[test]
    fn a_carried_age_is_never_negative_nor_absurd() {
        assert_eq!(carried_age(300_000), Duration::from_secs(300));
        assert_eq!(carried_age(0), Duration::ZERO);
        assert_eq!(carried_age(-5_000), Duration::ZERO, "the clock went back");
        assert_eq!(carried_age(i64::MAX), MAX_CARRIED_AGE, "the clock jumped");
        assert_eq!(carried_age(i64::MIN), Duration::ZERO);
    }

    /// An entry restored from the last session counts from when it was
    /// queued; a new one counts from now (D105).
    #[tokio::test]
    async fn a_restored_entry_keeps_its_age() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = Arc::new(Store::open(&dir.path().join("state.db")).expect("store"));
        let now_ms = unix_ms(SystemTime::now());
        let journal = Journal::with_store(&UploadConfig::default(), Arc::clone(&store), uploads());
        journal.restore(&[(1, now_ms - 300_000), (3, now_ms + 60_000)], now_ms);
        journal.touch(1);
        journal.touch(2);
        journal.touch(3);
        let views: BTreeMap<Ino, Duration> = journal
            .entries()
            .into_iter()
            .map(|view| (view.ino, view.age))
            .collect();
        assert!(views[&1] >= Duration::from_secs(300), "{:?}", views[&1]);
        assert!(views[&1] < Duration::from_secs(310));
        assert!(views[&2] < Duration::from_secs(5), "queued now");
        assert!(views[&3] < Duration::from_secs(5), "a time in the future");
        let oldest = journal.oldest_age().expect("oldest");
        assert!(oldest >= Duration::from_secs(300), "{oldest:?}");
    }

    /// Entries write their queue time once, at creation, and delete it when
    /// they leave; restored ones keep the stored time; unused rows go.
    #[tokio::test]
    async fn queue_times_follow_the_entries() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = Arc::new(Store::open(&dir.path().join("state.db")).expect("store"));
        let journal = Journal::with_store(&UploadConfig::default(), Arc::clone(&store), uploads());
        journal.touch(7);
        journal.touch_content(7);
        store.flush().await.expect("flush");
        let rows = stored_times(&store);
        assert_eq!(rows.len(), 1, "one row per entry");
        assert_eq!(rows[0].0, 7);
        journal.touch_content(7);
        store.flush().await.expect("flush");
        assert_eq!(stored_times(&store), rows, "a later change keeps it");
        let generation = journal.state.lock().entries[&7].generation;
        journal.done(7, generation);
        store.flush().await.expect("flush");
        assert!(stored_times(&store).is_empty(), "the entry left");

        journal.touch(8);
        journal.touch(9);
        journal.forget(9);
        store.flush().await.expect("flush");
        assert_eq!(stored_times(&store).len(), 1, "forgotten: no row");

        // A restart: 8 gets an entry again, 5 has none.
        store.write(|conn| {
            conn.execute("INSERT INTO queued VALUES (5, 1000)", [])
                .map(drop)
        });
        store.flush().await.expect("flush");
        let before = stored_times(&store);
        let again = Journal::with_store(&UploadConfig::default(), Arc::clone(&store), uploads());
        again.restore(&before, unix_ms(SystemTime::now()));
        again.touch(8);
        again.finish_restore();
        store.flush().await.expect("flush");
        let rows = stored_times(&store);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].0, 8);
        assert_eq!(rows[0].1, before.iter().find(|r| r.0 == 8).expect("8").1);
    }

    /// The shutdown flush (D075) starts an entry that waits for its
    /// debounce at once, but one in its back-off (HTTP 429 here) only when
    /// the back-off ends; `sync` hurries both.
    #[test]
    fn a_flush_round_skips_the_debounce_but_keeps_a_back_off() {
        for hurry in [false, true] {
            let journal = Journal::new(&UploadConfig::default());
            let now = Instant::now();
            journal.touch_content(1);
            journal.defer(1, now + Duration::from_secs(60), 1);
            journal.touch_content(2);
            assert!(journal.start(2));
            journal.failed(
                2,
                &BackendError::RateLimited {
                    retry_after: Some(Duration::from_secs(30)),
                },
            );
            let round = if hurry {
                journal.sync_round(&[1, 2])
            } else {
                journal.flush_round(&[1, 2])
            };
            assert_eq!((round.pending, round.moving), (2, 2));
            assert!(not_before(&journal, 1) <= Instant::now(), "the debounce");
            let ready: Vec<Ino> = journal
                .ready(Instant::now())
                .0
                .iter()
                .map(|r| r.0)
                .collect();
            if hurry {
                assert_eq!(ready, [1, 2]);
            } else {
                assert_eq!(ready, [1]);
                assert!(not_before(&journal, 2) >= now + Duration::from_secs(29));
            }
        }
    }

    /// A change after the failure ends its back-off for the flush too.
    #[test]
    fn a_change_ends_the_back_off_for_a_flush() {
        let journal = Journal::new(&UploadConfig::default());
        journal.touch_content(1);
        assert!(journal.start(1));
        journal.failed(
            1,
            &BackendError::RateLimited {
                retry_after: Some(Duration::from_secs(30)),
            },
        );
        journal.touch_content(1);
        journal.defer(1, Instant::now() + Duration::from_secs(60), 2);
        journal.flush_round(&[1]);
        assert!(not_before(&journal, 1) <= Instant::now());
    }

    /// A folder's trash that waits for a child's entry (D116) is planned
    /// again as soon as that entry finishes a step or leaves, however often
    /// it waited; the child gets an entry if it had none. (One made by the
    /// wait alone that leaves at once wakes nothing:
    /// `a_dependency_that_leaves_at_once_does_not_wake_its_waiter`.)
    #[test]
    fn a_wait_ends_with_the_entry_it_waits_for() {
        for finish in ["succeeded", "done", "forget"] {
            let journal = Journal::new(&UploadConfig::default());
            journal.touch(1);
            if finish == "done" {
                // The child's own change, which it then had done.
                journal.touch(2);
            }
            for _ in 0..10 {
                assert!(journal.start(1));
                journal.wait_on(1, 2, "waiting for the folders deleted inside it");
            }
            assert!(not_before(&journal, 1) > Instant::now() + Duration::from_secs(60));
            let view = journal.entries().into_iter().find(|e| e.ino == 1);
            let view = view.expect("entry");
            assert_eq!(view.blocked_on, Some(2));
            assert_eq!(
                view.last_error.as_deref(),
                Some("waiting for the folders deleted inside it")
            );
            assert!(journal.inos().contains(&2), "the child is scheduled");
            match finish {
                "succeeded" => {
                    assert!(journal.start(2));
                    journal.succeeded(2);
                }
                "done" => journal.done(2, 1),
                _ => journal.forget(2),
            }
            assert!(not_before(&journal, 1) <= Instant::now(), "{finish}");
        }
    }

    /// A dependency that exists only because something waits for it, and
    /// leaves at its first look without a step (a node in a local-only
    /// folder: nothing to do, ever), does not wake what waits for it. Each
    /// such wake made a folder's trash ask the server again, about once a
    /// second, forever (D121).
    #[test]
    fn a_dependency_that_leaves_at_once_does_not_wake_its_waiter() {
        // A folder's trash waits (D116).
        let journal = Journal::new(&UploadConfig::default());
        journal.touch(1);
        assert!(journal.start(1));
        journal.wait_on(1, 2, "waiting for moves out of the folder");
        let after_wait = not_before(&journal, 1);
        assert!(after_wait > Instant::now());
        journal.done(2, 0);
        assert!(!journal.inos().contains(&2), "the dependency left");
        assert_eq!(not_before(&journal, 1), after_wait, "not woken");
        // A node blocked on the remote occupant of its name.
        let journal = Journal::new(&UploadConfig::default());
        journal.touch(1);
        journal.block(1, 2, 1);
        let after_block = not_before(&journal, 1);
        assert!(after_block > Instant::now());
        journal.done(2, 0);
        assert_eq!(not_before(&journal, 1), after_block, "not woken");
    }

    /// Waits are not failed attempts (D121): after many waits the first
    /// permanent error does not park the entry at once, and its first
    /// transient one backs off from the start.
    #[test]
    fn waits_are_not_failed_attempts() {
        let journal = Journal::new(&UploadConfig::default());
        journal.touch(1);
        for _ in 0..=PARK_AFTER {
            assert!(journal.start(1));
            journal.wait_on(1, 2, "waiting for moves out of the folder");
        }
        assert!(journal.start(1));
        assert!(
            !journal.failed(1, &BackendError::Other("refused".into())),
            "the first permanent error does not park"
        );
        assert!(journal.parked().is_empty());
        assert!(journal.start(1));
        journal.failed(1, &BackendError::Transient("timeout".into()));
        assert!(
            not_before(&journal, 1) < Instant::now() + Duration::from_secs(5),
            "the second failure backs off about 2 s"
        );
    }

    /// A change, `retry` or force made while the check ran is not undone by
    /// the wait's back-off (D121).
    #[test]
    fn a_wait_keeps_a_change_made_while_the_check_ran() {
        for meanwhile in ["change", "retry", "force"] {
            let journal = Journal::new(&UploadConfig::default());
            journal.touch(1);
            assert!(journal.start(1));
            match meanwhile {
                "change" => journal.touch(1),
                "retry" => journal.retry(&[1]),
                _ => journal.force(1),
            }
            journal.wait_on(1, 2, "waiting for moves out of the folder");
            assert!(not_before(&journal, 1) <= Instant::now(), "{meanwhile}");
        }
    }

    const HOLD: &str = "no write access";

    /// Entries made after a tree's hold (D114) are held too: a write that
    /// passed the gate just before it closed, and a dependency its plan
    /// finds. A step that ran at the hold and found a wait starts no other
    /// step either. Nothing starts until the hold is lifted (D121).
    #[test]
    fn entries_made_after_a_hold_are_held() {
        let journal = Journal::new(&UploadConfig::default());
        journal.touch(1);
        assert!(journal.start(1));
        journal.hold_all(HOLD);
        journal.wait_on(1, 2, "waiting for the folders deleted inside it");
        journal.touch(3);
        journal.block(3, 4, 1);
        for ino in [1, 2, 3, 4] {
            assert!(!journal.start(ino), "{ino} is held");
        }
        let held: Vec<Ino> = journal
            .parked()
            .into_iter()
            .filter(|(_, reason)| reason == HOLD)
            .map(|(ino, _)| ino)
            .collect();
        assert_eq!(held, [1, 3, 4]);
        assert_eq!(journal.release_held(HOLD), 3);
        for ino in [1, 3, 4] {
            assert!(journal.start(ino), "{ino} is released");
        }
    }

    /// A hold keeps the reason of an entry parked for something else, and
    /// lifting it does not retry that entry (D121).
    #[test]
    fn a_hold_keeps_other_park_reasons() {
        let journal = Journal::new(&UploadConfig::default());
        journal.touch(1);
        assert!(journal.start(1));
        assert!(journal.failed(1, &BackendError::QuotaExceeded));
        journal.touch(2);
        assert_eq!(journal.hold_all(HOLD), 2);
        let quota = BackendError::QuotaExceeded.to_string();
        assert_eq!(journal.parked(), [(1, quota.clone()), (2, HOLD.to_owned())]);
        // A local change lifts the automatic park, not the hold.
        journal.touch_content(1);
        assert_eq!(
            journal.parked(),
            [(1, HOLD.to_owned()), (2, HOLD.to_owned())]
        );
        assert_eq!(journal.release_held(HOLD), 2);
        assert!(journal.parked().is_empty());

        // Without a change in between, the quota park outlives the hold.
        let journal = Journal::new(&UploadConfig::default());
        journal.touch(1);
        assert!(journal.start(1));
        assert!(journal.failed(1, &BackendError::QuotaExceeded));
        journal.hold_all(HOLD);
        assert_eq!(journal.release_held(HOLD), 0);
        assert_eq!(journal.parked(), [(1, quota)]);
    }

    /// An entry whose step was running at the hold is not shown as held
    /// once that step succeeded: it is planned again, and held only if it
    /// needs another step (D121).
    #[test]
    fn an_entry_running_at_a_hold_is_not_held_after_its_step_succeeded() {
        let journal = Journal::new(&UploadConfig::default());
        journal.touch(1);
        assert!(journal.start(1));
        journal.hold_all(HOLD);
        journal.succeeded(1);
        assert!(journal.parked().is_empty(), "{:?}", journal.parked());
        let ready: Vec<Ino> = journal
            .ready(Instant::now())
            .0
            .iter()
            .map(|r| r.0)
            .collect();
        assert_eq!(ready, [1], "planned again");
        assert!(!journal.start(1), "another step waits for the hold");
        assert_eq!(journal.parked(), [(1, HOLD.to_owned())]);
    }

    /// An accept retries the entries its node refused (M7.0.7c): those
    /// parked for that link, not for another link, not one parked again
    /// since for another reason, by the user or under a hold.
    #[test]
    fn an_accept_retries_only_the_entries_its_node_refused() {
        let (a, b) = (LinkId::new("a"), LinkId::new("b"));
        let refused = |journal: &Journal, ino: Ino, link: &LinkId| {
            journal.touch(ino);
            assert!(journal.start(ino));
            journal.park_refused(ino, "refused: a".into(), link.clone());
        };
        let journal = Journal::new(&UploadConfig::default());
        refused(&journal, 1, &a);
        refused(&journal, 2, &b);
        refused(&journal, 3, &a);
        journal.park_by_user(&[3]);
        refused(&journal, 4, &a);
        journal.touch_content(4);
        assert!(journal.start(4), "a change retries it");
        assert!(journal.failed(4, &BackendError::QuotaExceeded));
        assert_eq!(journal.refused_by(&a), [1]);
        journal.retry(&[1]);
        assert!(journal.refused_by(&a).is_empty(), "a retry drops the link");
        assert!(journal.start(1), "retried and forced");
        let parked: Vec<Ino> = journal.parked().into_iter().map(|(ino, _)| ino).collect();
        assert_eq!(parked, [2, 3, 4]);

        // A refusal under a hold is parked with the hold, which lifting
        // retries; the accept does not.
        let journal = Journal::new(&UploadConfig::default());
        journal.touch(1);
        assert!(journal.start(1));
        journal.hold_all(HOLD);
        journal.park_refused(1, "refused: a".into(), a.clone());
        assert!(journal.refused_by(&a).is_empty());
        assert_eq!(journal.parked(), [(1, HOLD.to_owned())]);
    }

    /// Parked entries are not part of a barrier.
    #[test]
    fn parked_entries_are_left_out_of_a_barrier() {
        let journal = Journal::new(&UploadConfig::default());
        journal.touch(1);
        journal.touch(2);
        journal.park_by_user(&[2]);
        assert_eq!(journal.unparked(), [1]);
        assert_eq!(journal.still_queued(&[1, 2, 3]), 2);
    }
}
