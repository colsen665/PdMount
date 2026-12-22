//! Pacing of speculative API work (docs/design/05-low-latency.md §5.3, D027).
//!
//! Prefetch and revalidation are guesses; they must never delay what a user
//! is waiting for. Proton rate-limits bursts (HTTP 429), and the SDK retries
//! those with back-off longer than the 20 s metadata deadline. So background
//! work takes turns: one at a time, at most one start per `interval`, and
//! only while no foreground request (a listing or read a FUSE request waits
//! on) is in flight. A daemon has one gate for all its trees
//! ([`crate::limits::SessionLimits`]): rate limits are per session.
//!
//! There are two queues (D152). Guesses ([`Gate::background`],
//! [`Gate::background_if`]) wait in their own, and only its front stands in
//! the queue for the next start. The steps of the event sync
//! ([`Gate::background_patient`]; Photos' too, and the block pages of a pin
//! or a local-only file's content whose downloads started,
//! [`Gate::background_patient_if`], D155) stand there directly, and the
//! front guess gives way while one of them waits, keeping its place. So a
//! step waits for no guess but one whose turn is under way, however many
//! wait; a guess can still start in a gap between two steps. In each kind,
//! first come is first served. Only the order differs: the spacing is one for
//! all. Work with a time limit ([`Gate::background_within`]) stands in the
//! queue for the next start too, so that it goes ahead without a turn no more
//! often than in one queue for all.
//!
//! The queues are held only for the spacing and the turn itself: a waiter
//! waits for the foreground to end before it queues, and again, without its
//! place, if a request came meanwhile (D120). So work that may not wait for
//! good gets its turn under a steady stream of user requests, while the
//! guesses wait.
//!
//! A turn of the session's gate covers metadata requests only, never a
//! download from storage nor a wait for a download permit
//! ([`crate::cache::DownloadSlots`]): every tree's event sync waits behind it
//! (D153). Work that downloads ends its turn first. And work that holds a
//! download permit never waits for a turn. The bulk-read guard has a gate of
//! its own ([`crate::scan`], D111), whose turns do cover a scan read's
//! download: only scan reads wait behind them.
//! Small-file prefetch then waits with [`Gate::quiet`], which takes no turn,
//! before it downloads.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::{Mutex, MutexGuard, Notify};
use tokio::time::Instant;

pub struct Gate {
    /// The guesses' queue: its holder is the one guess that contends for
    /// `next_start`. Taken before `next_start`, never while holding it.
    guesses: Mutex<()>,
    /// Earliest start of the next background turn; the guard is the turn.
    next_start: Mutex<Instant>,
    foreground: Count,
    /// Patient turns that wait for `next_start` (not for the foreground).
    patient: Count,
    /// Spacing of turns, in microseconds.
    interval: AtomicU64,
}

/// A number of things under way, and a wait for there to be none.
#[derive(Default)]
struct Count {
    count: AtomicUsize,
    none: Notify,
}

/// One of a [`Count`], until dropped (also by a cancelled future).
struct Counted<'a>(&'a Count);

impl Count {
    fn enter(&self) -> Counted<'_> {
        self.count.fetch_add(1, Ordering::AcqRel);
        Counted(self)
    }

    fn is_none(&self) -> bool {
        self.count.load(Ordering::Acquire) == 0
    }

    async fn wait_none(&self) {
        loop {
            let notified = self.none.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.is_none() {
                return;
            }
            notified.await;
        }
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        if self.0.count.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.0.none.notify_waiters();
        }
    }
}

/// Marks a foreground request in flight.
pub struct Foreground<'a> {
    _counted: Counted<'a>,
}

/// A background turn; the next one starts after this is dropped.
pub struct Turn<'a> {
    _next_start: MutexGuard<'a, Instant>,
}

impl Gate {
    pub fn new(interval: Duration) -> Self {
        Self {
            guesses: Mutex::new(()),
            next_start: Mutex::new(Instant::now()),
            foreground: Count::default(),
            patient: Count::default(),
            interval: AtomicU64::new(micros(interval)),
        }
    }

    /// Spaces turns `interval` apart from now on (tests that use the fake
    /// backend and need no pacing).
    #[cfg(test)]
    pub(crate) fn set_interval(&self, interval: Duration) {
        self.interval.store(micros(interval), Ordering::Relaxed);
    }

    pub fn foreground(&self) -> Foreground<'_> {
        Foreground {
            _counted: self.foreground.enter(),
        }
    }

    /// Waits until no foreground request is in flight, taking no turn and no
    /// place in a queue: for a download that follows its turn and should not
    /// start beside a user's request (small-file prefetch, D153). A request
    /// may start at any time after it.
    pub async fn quiet(&self) {
        self.foreground.wait_none().await;
    }

    /// Waits for a background turn: no foreground request in flight, no
    /// patient turn waiting, the turn before it ended and the spacing
    /// passed. It waits for the foreground without holding a queue, so it
    /// never holds up a turn that waits less ([`Gate::background_patient`]).
    pub async fn background(&self) -> Turn<'_> {
        self.background_if(|| true)
            .await
            .expect("a turn that is always wanted")
    }

    /// [`Gate::background`] for a guess that can become pointless while it
    /// waits: `None`, with nothing spent, when `wanted` says no. It is asked
    /// once before the wait and then only right before the turn would start,
    /// not each time a request sends the guess back to wait. The second time
    /// is under the gate's queues, so it must be short and may not ask for a
    /// turn.
    pub async fn background_if(&self, wanted: impl Fn() -> bool) -> Option<Turn<'_>> {
        if !wanted() {
            return None;
        }
        loop {
            self.foreground.wait_none().await;
            let _front = self.guesses.lock().await;
            // Lets a patient turn that the same end of a request woke queue
            // first.
            tokio::task::yield_now().await;
            while self.foreground.is_none() {
                let next_start = self.next_start.lock().await;
                tokio::time::sleep_until(*next_start).await;
                if !self.foreground.is_none() {
                    break;
                }
                if self.patient.is_none() {
                    return wanted().then(|| self.start(next_start));
                }
                drop(next_start);
                self.patient.wait_none().await;
            }
            // A request came meanwhile: wait again, out of the queues.
        }
    }

    /// A turn for background work that must not wait for good under a
    /// steady stream of user requests or behind a queue of guesses (the
    /// event sync, D120, D152): it waits for foreground requests to end at
    /// most `patience`, then goes before every waiting guess, after the turn
    /// under way and the patient turns asked for earlier. The pacing stays:
    /// one turn at a time, `interval` apart.
    pub async fn background_patient(&self, patience: Duration) -> Turn<'_> {
        self.background_patient_if(patience, || true)
            .await
            .expect("a turn that is always wanted")
    }

    /// [`Gate::background_patient`] for work that can become pointless
    /// while it waits (a block page of a pin or a local-only file's content
    /// that a user's read listed meanwhile, or a local-only file deleted or
    /// replaced, D155): `None`, with nothing spent, when `wanted` says no.
    /// It is asked before the wait and right before the turn would start,
    /// under the gate's queue, so it must be short and may not ask for a
    /// turn. A local-only file's `wanted` takes the staging map's lock,
    /// which `Engine::stage_as` holds across one file create: it may wait
    /// that long.
    pub async fn background_patient_if(
        &self,
        patience: Duration,
        wanted: impl Fn() -> bool,
    ) -> Option<Turn<'_>> {
        if !wanted() {
            return None;
        }
        let _ = tokio::time::timeout(patience, self.foreground.wait_none()).await;
        // Counted only from here on, where it waits for nothing but turns
        // and the spacing: a guess gives way to it holding its place.
        let _waiting = self.patient.enter();
        let next_start = self.next_start.lock().await;
        tokio::time::sleep_until(*next_start).await;
        wanted().then(|| self.start(next_start))
    }

    /// [`Gate::background`] for work a program waits on (a scan read,
    /// D111): after `patience` it stops waiting for foreground requests to
    /// end and takes the turn, or, still waiting for an earlier turn, goes
    /// ahead without one (`None`). So the gate can slow it, never fail it.
    /// It does not queue behind the waiting guesses, nor give way to patient
    /// turns asked for later: either would make it go ahead without a turn
    /// more often, beside the others (D152).
    pub async fn background_within(&self, patience: Duration) -> Option<Turn<'_>> {
        let until = Instant::now() + patience;
        loop {
            let _ = tokio::time::timeout_at(until, self.foreground.wait_none()).await;
            let next_start = tokio::time::timeout_at(until, self.next_start.lock())
                .await
                .ok()?;
            tokio::time::sleep_until((*next_start).min(until)).await;
            if self.foreground.is_none() || Instant::now() >= until {
                return Some(self.start(next_start));
            }
            // A request came during the spacing: wait again, out of the
            // queue, within the patience left.
        }
    }

    /// The turn starts now; the next one `interval` later.
    fn start<'a>(&'a self, mut next_start: MutexGuard<'a, Instant>) -> Turn<'a> {
        *next_start = Instant::now() + Duration::from_micros(self.interval.load(Ordering::Relaxed));
        Turn {
            _next_start: next_start,
        }
    }
}

fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[tokio::test(start_paused = true)]
    async fn turns_are_serial_and_spaced() {
        let gate = Arc::new(Gate::new(Duration::from_millis(500)));
        let start = Instant::now();
        let mut starts = Vec::new();
        for _ in 0..3 {
            let _turn = gate.background().await;
            starts.push(start.elapsed());
        }
        assert_eq!(starts[0], Duration::ZERO);
        assert!(starts[1] >= Duration::from_millis(500));
        assert!(starts[2] >= Duration::from_millis(1000));
    }

    #[tokio::test(start_paused = true)]
    async fn a_patient_turn_waits_for_foreground_no_longer_than_its_patience() {
        let gate = Arc::new(Gate::new(Duration::from_millis(100)));
        let foreground = gate.foreground();
        let start = Instant::now();
        let turn = gate.background_within(Duration::from_secs(2)).await;
        assert!(turn.is_some(), "the turn is taken after the patience");
        assert_eq!(start.elapsed(), Duration::from_secs(2));
        // A second caller waits for the first turn, but gives up without one.
        let second = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                gate.background_within(Duration::from_secs(1))
                    .await
                    .is_some()
            })
        };
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(
            !second.await.expect("join"),
            "no turn while the first is held"
        );
        drop(turn);
        drop(foreground);
        // Quiet and spaced: the next turn comes at once.
        let quick = Instant::now();
        assert!(
            gate.background_within(Duration::from_secs(1))
                .await
                .is_some()
        );
        assert_eq!(quick.elapsed(), Duration::ZERO);
    }

    /// A turn held back by user requests waits out of the queue: a patient
    /// turn asked for later goes after its patience, still spaced (D120).
    #[tokio::test(start_paused = true)]
    async fn a_turn_waiting_for_users_does_not_hold_up_a_patient_one() {
        let gate = Arc::new(Gate::new(Duration::from_millis(500)));
        let foreground = gate.foreground();
        let start = Instant::now();
        let speculative = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                let _turn = gate.background().await;
                Instant::now()
            })
        };
        tokio::time::sleep(Duration::from_secs(1)).await;
        let first = {
            let _turn = gate.background_patient(Duration::from_secs(2)).await;
            start.elapsed()
        };
        assert_eq!(first, Duration::from_secs(3), "after its patience");
        let second = {
            let _turn = gate.background_patient(Duration::from_secs(2)).await;
            start.elapsed()
        };
        assert_eq!(second, Duration::from_secs(5), "patience again");
        // Without a user request, a patient turn still keeps the spacing.
        drop(foreground);
        let third = {
            let _turn = gate.background_patient(Duration::from_secs(2)).await;
            start.elapsed()
        };
        assert!(third >= second + Duration::from_millis(500), "{third:?}");
        let speculative = speculative.await.expect("join");
        assert!(speculative - start >= second, "it waited for the user");
    }

    /// A user's request that comes while a turn of `background_within`
    /// waits for the spacing holds it back, out of the queue, until the
    /// request ends (within the patience).
    #[tokio::test(start_paused = true)]
    async fn a_request_during_the_spacing_holds_back_a_turn_within_patience() {
        let gate = Arc::new(Gate::new(Duration::from_millis(500)));
        let start = Instant::now();
        drop(gate.background().await);
        let user = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(200)).await;
                let _foreground = gate.foreground();
                tokio::time::sleep(Duration::from_millis(1800)).await;
            })
        };
        let turn = gate.background_within(Duration::from_secs(10)).await;
        assert!(turn.is_some());
        assert_eq!(start.elapsed(), Duration::from_secs(2), "after the request");
        user.await.expect("join");
    }

    #[tokio::test(start_paused = true)]
    async fn patient_turns_are_serial_and_spaced() {
        let gate = Arc::new(Gate::new(Duration::from_millis(500)));
        let _foreground = gate.foreground();
        let start = Instant::now();
        let turns: Vec<_> = (0..3)
            .map(|_| {
                let gate = Arc::clone(&gate);
                tokio::spawn(async move {
                    let _turn = gate.background_patient(Duration::from_secs(1)).await;
                    let started = start.elapsed();
                    tokio::time::sleep(Duration::from_millis(700)).await;
                    started
                })
            })
            .collect();
        let mut starts = Vec::new();
        for turn in turns {
            starts.push(turn.await.expect("join"));
        }
        starts.sort();
        // One at a time: each starts when the one before ended.
        assert_eq!(
            starts,
            [
                Duration::from_secs(1),
                Duration::from_millis(1700),
                Duration::from_millis(2400)
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn background_waits_for_foreground_to_finish() {
        let gate = Arc::new(Gate::new(Duration::ZERO));
        let foreground = gate.foreground();
        let waiter = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                let _turn = gate.background().await;
                Instant::now()
            })
        };
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert!(
            !waiter.is_finished(),
            "background ran while foreground was in flight"
        );
        let released = Instant::now();
        drop(foreground);
        let started = waiter.await.expect("join");
        assert!(started >= released);
    }

    /// When a turn started and ended, after the test's start, and whose it
    /// was.
    type Log = Arc<parking_lot::Mutex<Vec<(Duration, Duration, String)>>>;

    /// Takes a plain turn as `name` and holds it for `work`.
    fn guess(gate: &Arc<Gate>, log: &Log, name: String, work: Duration) {
        let (gate, log) = (Arc::clone(gate), Arc::clone(log));
        let asked = Instant::now();
        tokio::spawn(async move {
            let _turn = gate.background().await;
            let started = asked.elapsed();
            tokio::time::sleep(work).await;
            log.lock().push((started, asked.elapsed(), name));
        });
    }

    const SPACING: Duration = Duration::from_millis(500);
    const WORK: Duration = Duration::from_millis(100);

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// A step of the event sync asked for behind many waiting guesses gets
    /// the next turn; the spacing holds over both kinds, and the guesses
    /// keep their order after giving way (D152).
    #[tokio::test(start_paused = true)]
    async fn a_patient_turn_goes_before_the_waiting_guesses() {
        let gate = Arc::new(Gate::new(SPACING));
        let log = Log::default();
        let start = Instant::now();
        for i in 0..10 {
            guess(&gate, &log, format!("g{i}"), WORK);
        }
        // Guesses started at 0, 0.5 and 1.0 s; the next one is spacing.
        tokio::time::sleep(ms(1200)).await;
        for step in 0..3 {
            let turn = gate.background_patient(Duration::from_secs(2)).await;
            let started = start.elapsed();
            assert_eq!(started, ms(1500 + 500 * step), "step {step}");
            tokio::time::sleep(WORK).await;
            drop(turn);
            log.lock()
                .push((started, start.elapsed(), format!("p{step}")));
        }
        tokio::time::sleep(Duration::from_secs(10)).await;
        let log = log.lock();
        let order: Vec<&str> = log.iter().map(|(.., name)| name.as_str()).collect();
        assert_eq!(
            order,
            [
                "g0", "g1", "g2", "p0", "p1", "p2", "g3", "g4", "g5", "g6", "g7", "g8", "g9"
            ]
        );
        for (i, (started, ..)) in log.iter().enumerate() {
            assert_eq!(*started, SPACING * i as u32, "turn {i}");
        }
    }

    /// Both kinds asked for at any time: never two turns at once, starts
    /// never closer than the spacing, each kind in the order asked.
    #[tokio::test(start_paused = true)]
    async fn turns_of_both_kinds_are_serial_spaced_and_in_order() {
        let gate = Arc::new(Gate::new(SPACING));
        let start = Instant::now();
        let turns: Vec<_> = (0..40u64)
            .map(|i| {
                let gate = Arc::clone(&gate);
                tokio::spawn(async move {
                    tokio::time::sleep(ms(i * 130)).await;
                    let patient = i % 3 == 0;
                    let _turn = if patient {
                        gate.background_patient(Duration::from_secs(2)).await
                    } else {
                        gate.background().await
                    };
                    let started = start.elapsed();
                    // Some turns last longer than the spacing.
                    tokio::time::sleep(ms(i * 37 % 700)).await;
                    (started, start.elapsed(), patient, i)
                })
            })
            .collect();
        let mut log = Vec::new();
        for turn in turns {
            log.push(turn.await.expect("join"));
        }
        log.sort();
        for pair in log.windows(2) {
            assert!(pair[1].0 >= pair[0].1, "two turns at once: {pair:?}");
            assert!(pair[1].0 >= pair[0].0 + SPACING, "too close: {pair:?}");
        }
        for kind in [true, false] {
            let asked: Vec<u64> = log
                .iter()
                .filter(|(_, _, patient, _)| *patient == kind)
                .map(|(.., i)| *i)
                .collect();
            assert!(asked.is_sorted(), "patient {kind}: {asked:?}");
        }
    }

    /// A patient turn given up while it waits, for the turn before it or
    /// for the spacing, no longer holds guesses back, and a guess given up
    /// while it gives way leaves its place to the next.
    #[tokio::test(start_paused = true)]
    async fn a_cancelled_waiter_holds_nothing_back() {
        let gate = Arc::new(Gate::new(SPACING));
        let patient = |gate: &Arc<Gate>| {
            let gate = Arc::clone(gate);
            tokio::spawn(async move { drop(gate.background_patient(Duration::MAX).await) })
        };
        // Cancelled behind a turn.
        let turn = gate.background().await;
        let cancelled = patient(&gate);
        tokio::time::sleep(ms(10)).await;
        assert!(!gate.patient.is_none());
        cancelled.abort();
        let _ = cancelled.await;
        assert!(gate.patient.is_none(), "not counted any more");
        tokio::time::sleep(SPACING).await;
        drop(turn);
        let asked = Instant::now();
        drop(gate.background().await);
        assert_eq!(asked.elapsed(), Duration::ZERO);
        // Cancelled during the spacing, holding the queue.
        let cancelled = patient(&gate);
        tokio::time::sleep(ms(10)).await;
        cancelled.abort();
        let _ = cancelled.await;
        drop(gate.background().await);
        assert_eq!(asked.elapsed(), SPACING);
        // The front guess, cancelled while it gives way to a held turn.
        let turn = {
            let front = {
                let gate = Arc::clone(&gate);
                tokio::spawn(async move { drop(gate.background().await) })
            };
            tokio::time::sleep(ms(10)).await;
            let waiting = gate.patient.enter();
            tokio::time::sleep(SPACING).await;
            assert!(gate.guesses.try_lock().is_err(), "it keeps its place");
            let turn = gate.background_patient(Duration::MAX).await;
            front.abort();
            let _ = front.await;
            drop(waiting);
            turn
        };
        drop(turn);
        let asked = Instant::now();
        drop(gate.background().await);
        assert_eq!(asked.elapsed(), SPACING);
    }

    /// A guess that gives way is woken when the last patient turn waiting
    /// is given up, not only when it starts.
    #[tokio::test(start_paused = true)]
    async fn a_guess_giving_way_is_woken_by_a_cancelled_patient_turn() {
        let gate = Arc::new(Gate::new(SPACING));
        let start = Instant::now();
        let p0 = gate.background_patient(Duration::MAX).await;
        let guess = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                drop(gate.background().await);
                start.elapsed()
            })
        };
        tokio::time::sleep(ms(10)).await;
        let p1 = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                let _turn = gate.background_patient(Duration::MAX).await;
                tokio::time::sleep(ms(700)).await;
            })
        };
        tokio::time::sleep(ms(10)).await;
        let p2 = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move { drop(gate.background_patient(Duration::MAX).await) })
        };
        tokio::time::sleep(ms(10)).await;
        drop(p0);
        // The guess gave way at 0.5 s; `p1` has the turn until 1.2 s.
        tokio::time::sleep(ms(970)).await;
        assert!(!p1.is_finished() && !gate.patient.is_none());
        p2.abort();
        let _ = p2.await;
        let started = tokio::time::timeout(Duration::from_secs(60), guess).await;
        assert_eq!(started.expect("woken").expect("join"), ms(1200));
    }

    /// The wait for quiet ends with the last user's request and holds
    /// neither queue meanwhile; it needs no turn, so one under way does not
    /// hold it up (D153).
    #[tokio::test(start_paused = true)]
    async fn the_wait_for_quiet_takes_no_turn() {
        let gate = Arc::new(Gate::new(SPACING));
        let start = Instant::now();
        let turn = gate.background().await;
        gate.quiet().await;
        assert_eq!(start.elapsed(), Duration::ZERO, "quiet, beside a turn");
        drop(turn);
        let (first, second) = (gate.foreground(), gate.foreground());
        let quiet = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                gate.quiet().await;
                start.elapsed()
            })
        };
        tokio::time::sleep(ms(600)).await;
        assert!(
            gate.guesses.try_lock().is_ok(),
            "the guesses' queue is free"
        );
        assert!(gate.next_start.try_lock().is_ok(), "the turn is free");
        assert!(gate.patient.is_none());
        drop(first);
        tokio::time::sleep(ms(400)).await;
        assert!(!quiet.is_finished(), "one request is still in flight");
        drop(second);
        assert_eq!(quiet.await.expect("join"), Duration::from_secs(1));
    }

    /// `background_within` keeps its limit while patient turns wait, and
    /// gets its turn, spaced, where the steps of a sync follow each other
    /// without a pause and guesses queue: it must not go ahead beside them
    /// (D152).
    #[tokio::test(start_paused = true)]
    async fn a_turn_within_patience_keeps_its_limit_while_patient_turns_wait() {
        // Steps shorter than the spacing, and steps of which two outlast
        // the patience.
        for (work, has_turn) in [(ms(100), true), (ms(1500), false)] {
            let gate = Arc::new(Gate::new(SPACING));
            let log = Log::default();
            let steps: Vec<_> = (0..2)
                .map(|_| {
                    let gate = Arc::clone(&gate);
                    tokio::spawn(async move {
                        loop {
                            let _turn = gate.background_patient(Duration::from_secs(2)).await;
                            tokio::time::sleep(work).await;
                        }
                    })
                })
                .collect();
            for i in 0..20 {
                guess(&gate, &log, format!("g{i}"), WORK);
            }
            tokio::time::sleep(ms(10)).await;
            let mut without = 0;
            for round in 0..5 {
                let asked = Instant::now();
                let turn = gate.background_within(Duration::from_secs(2)).await;
                let waited = asked.elapsed();
                assert!(waited <= Duration::from_secs(2), "{waited:?}");
                assert!(!has_turn || turn.is_some(), "round {round}");
                without += usize::from(turn.is_none());
                drop(turn);
            }
            assert_eq!(without > 0, !has_turn, "{without} without a turn");
            assert!(log.lock().is_empty(), "the guesses wait");
            for step in steps {
                step.abort();
            }
            tokio::time::sleep(Duration::from_secs(20)).await;
            assert_eq!(log.lock().len(), 20, "then each has its turn");
        }
    }

    /// With both queues, work that waits for a user's request holds neither
    /// (D120): not the guess at the front, also when the request came while
    /// it gave way, so turns that wait less pass it.
    #[tokio::test(start_paused = true)]
    async fn a_guess_waiting_for_users_holds_neither_queue() {
        let gate = Arc::new(Gate::new(SPACING));
        let start = Instant::now();
        let step = gate.background_patient(Duration::from_secs(2)).await;
        let log = Log::default();
        for i in 0..3 {
            guess(&gate, &log, format!("g{i}"), WORK);
        }
        tokio::time::sleep(ms(100)).await;
        let next = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                drop(gate.background_patient(Duration::from_secs(2)).await);
                start.elapsed()
            })
        };
        tokio::time::sleep(ms(500)).await;
        // The guess at the front gives way to `next` when `step` ends.
        let foreground = gate.foreground();
        drop(step);
        assert_eq!(next.await.expect("join"), ms(600), "no request in its way");
        tokio::time::sleep(ms(600)).await;
        assert!(
            gate.guesses.try_lock().is_ok(),
            "the guesses' queue is free"
        );
        assert!(gate.next_start.try_lock().is_ok(), "the turn is free");
        let asked = Instant::now();
        let turn = gate.background_within(Duration::from_secs(1)).await;
        assert!(turn.is_some(), "its place was free");
        assert_eq!(asked.elapsed(), Duration::from_secs(1));
        drop(turn);
        let turn = gate.background_patient(Duration::from_secs(2)).await;
        assert_eq!(asked.elapsed(), Duration::from_secs(3));
        drop(turn);
        assert!(log.lock().is_empty(), "no guess during the request");
        drop(foreground);
        tokio::time::sleep(Duration::from_secs(5)).await;
        let order: Vec<String> = log.lock().iter().map(|(.., name)| name.clone()).collect();
        assert_eq!(order, ["g0", "g1", "g2"]);
    }

    /// The end of a user's request lets the step that waited for it go
    /// before the guesses that did.
    #[tokio::test(start_paused = true)]
    async fn a_patient_turn_goes_first_after_a_request() {
        let gate = Arc::new(Gate::new(SPACING));
        let foreground = gate.foreground();
        let log = Log::default();
        for i in 0..3 {
            guess(&gate, &log, format!("g{i}"), WORK);
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        let step = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                drop(gate.background_patient(Duration::from_secs(60)).await);
                Instant::now()
            })
        };
        tokio::time::sleep(Duration::from_secs(1)).await;
        let ended = Instant::now();
        drop(foreground);
        assert_eq!(step.await.expect("join"), ended);
    }

    /// Unspaced turns: guesses wait for a step without spinning (a paused
    /// clock moves only when every task sleeps), and all get their turn.
    #[tokio::test(start_paused = true)]
    async fn without_spacing_guesses_give_way_without_spinning() {
        let gate = Arc::new(Gate::new(Duration::ZERO));
        let log = Log::default();
        let start = Instant::now();
        let step = gate.background_patient(Duration::ZERO).await;
        for i in 0..5 {
            guess(&gate, &log, format!("g{i}"), WORK);
        }
        let next = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                tokio::time::sleep(ms(10)).await;
                let _turn = gate.background_patient(Duration::ZERO).await;
                tokio::time::sleep(Duration::from_secs(1)).await;
                start.elapsed()
            })
        };
        tokio::time::sleep(Duration::from_secs(1)).await;
        drop(step);
        assert_eq!(next.await.expect("join"), Duration::from_secs(2));
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(log.lock().len(), 5);
    }

    /// A guess that is not wanted takes no turn: at once when it is not
    /// from the start, also during a user's request, and without the
    /// spacing when it became so while it waited.
    #[tokio::test(start_paused = true)]
    async fn an_unwanted_guess_takes_no_turn() {
        let gate = Arc::new(Gate::new(SPACING));
        let foreground = gate.foreground();
        assert!(gate.background_if(|| false).await.is_none());
        drop(foreground);
        let start = Instant::now();
        drop(gate.background().await);
        assert_eq!(start.elapsed(), Duration::ZERO, "nothing was spent");
        let wanted = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let waiting: Vec<_> = (0..100)
            .map(|_| {
                let (gate, wanted) = (Arc::clone(&gate), Arc::clone(&wanted));
                tokio::spawn(async move {
                    gate.background_if(|| wanted.load(Ordering::Relaxed))
                        .await
                        .is_some()
                })
            })
            .collect();
        tokio::time::sleep(ms(100)).await;
        wanted.store(false, Ordering::Relaxed);
        drop(gate.background().await);
        assert_eq!(start.elapsed(), SPACING, "behind 100 that are not wanted");
        for guess in waiting {
            assert!(!guess.await.expect("join"));
        }
    }

    /// `wanted` may read the store: it is asked once before the wait and
    /// once before the turn, however often a user's request sends the
    /// guesses back to wait.
    #[tokio::test(start_paused = true)]
    async fn a_guess_is_not_asked_again_at_every_request() {
        let gate = Arc::new(Gate::new(SPACING));
        let asked = Arc::new(AtomicUsize::new(0));
        let turn = gate.background().await;
        let guesses: Vec<_> = (0..10)
            .map(|_| {
                let (gate, asked) = (Arc::clone(&gate), Arc::clone(&asked));
                tokio::spawn(async move {
                    let wanted = || {
                        asked.fetch_add(1, Ordering::Relaxed);
                        true
                    };
                    gate.background_if(wanted).await.is_some()
                })
            })
            .collect();
        tokio::time::sleep(ms(10)).await;
        drop(turn);
        // Requests that end and begin within the spacing.
        for _ in 0..20 {
            let foreground = gate.foreground();
            tokio::time::sleep(ms(600)).await;
            drop(foreground);
            tokio::time::sleep(ms(1)).await;
        }
        let during = asked.load(Ordering::Relaxed);
        assert!(during <= 20, "{during} times for 10 guesses");
        for guess in guesses {
            assert!(guess.await.expect("join"));
        }
        assert_eq!(asked.load(Ordering::Relaxed), 20);
    }

    /// A conditional patient turn waits for a user's request at most its
    /// patience, as an unconditional one; not wanted, from the start or by
    /// the time the turn would start, it takes none and spends no spacing.
    #[tokio::test(start_paused = true)]
    async fn an_unwanted_patient_turn_takes_no_turn() {
        let gate = Arc::new(Gate::new(SPACING));
        let foreground = gate.foreground();
        let start = Instant::now();
        assert!(
            gate.background_patient_if(ms(2000), || false)
                .await
                .is_none()
        );
        assert_eq!(start.elapsed(), Duration::ZERO, "not wanted: no wait");
        assert!(
            gate.background_patient_if(ms(2000), || true)
                .await
                .is_some()
        );
        assert_eq!(start.elapsed(), ms(2000), "the patience, then the turn");
        let wanted = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let waiting = {
            let (gate, wanted) = (Arc::clone(&gate), Arc::clone(&wanted));
            tokio::spawn(async move {
                gate.background_patient_if(ms(2000), || wanted.load(Ordering::Relaxed))
                    .await
                    .is_some()
            })
        };
        tokio::time::sleep(ms(1000)).await;
        wanted.store(false, Ordering::Relaxed);
        assert!(!waiting.await.expect("join"), "no longer wanted");
        assert_eq!(start.elapsed(), ms(4000));
        // The spacing after the first turn only: the second spent none.
        let next = Instant::now();
        drop(gate.background_patient(Duration::ZERO).await);
        assert_eq!(next.elapsed(), Duration::ZERO);
        drop(foreground);
    }

    /// A guess that gave way to a waiting patient turn which then is no
    /// longer wanted takes the turn as soon as it would have without it:
    /// the skipped turn spends no spacing and holds no slot (D155).
    #[tokio::test(start_paused = true)]
    async fn a_guess_behind_an_unwanted_patient_turn_loses_nothing() {
        let gate = Arc::new(Gate::new(SPACING));
        let start = Instant::now();
        let held = gate.background().await;
        let guess = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                drop(gate.background().await);
                start.elapsed()
            })
        };
        tokio::time::sleep(ms(10)).await;
        let wanted = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let patient = {
            let (gate, wanted) = (Arc::clone(&gate), Arc::clone(&wanted));
            tokio::spawn(async move {
                gate.background_patient_if(Duration::ZERO, || wanted.load(Ordering::Relaxed))
                    .await
                    .is_some()
            })
        };
        tokio::time::sleep(ms(990)).await;
        wanted.store(false, Ordering::Relaxed);
        drop(held);
        assert!(!patient.await.expect("join"), "no longer wanted");
        assert_eq!(
            guess.await.expect("join"),
            ms(1000),
            "the guess at once: the spacing passed long ago"
        );
        // The spacing after the guess's turn, none after the skipped one.
        drop(gate.background_patient(Duration::ZERO).await);
        assert_eq!(start.elapsed(), ms(1500));
    }
}
