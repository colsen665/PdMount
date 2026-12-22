//! The slow-download notification (docs/design/14-cli-socket-operations.md §14.4, D137, M6.4): when a
//! read a user waits on has waited 5 s for a file's blocks, in any tree
//! (the engine's report, `pdmount_core::slow`), "PdMount: downloading" names
//! the file (not its path) and its size. At most one per file per
//! [`PER_FILE`], and [`BURST`] per [`WINDOW`] through [`Burst`]; the rest
//! are summed in one ("2 more files downloading"), which counts as one of
//! the [`BURST`]. A notification is closed when its wait ends, and every
//! one still open when the daemon stops. `notify.downloads = false` sends
//! none: the daemon then does not subscribe, and the engine measures
//! nothing.
//!
//! # Module map
//!
//! - `tests`: unit tests.

use crate::notify::client::{Burst, Handle, Notification};
use pdmount_core::slow::{FileKey, SlowRead};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, oneshot};

/// A file is named at most once in this time.
const PER_FILE: Duration = Duration::from_secs(10 * 60);
/// At most this many notifications in [`WINDOW`], a sum included.
const BURST: usize = 3;
const WINDOW: Duration = Duration::from_secs(30);

const SUMMARY: &str = "PdMount: downloading";

/// What to show for a report.
#[derive(Debug, PartialEq, Eq)]
enum Show {
    Nothing,
    /// The file, by name.
    One,
    /// The held files, summed: their waits and files.
    Sum(HashMap<u64, FileKey>),
}

/// The limits, apart from the bus: which reports become which notification.
struct Policy {
    /// Files named or summed, and when.
    shown: HashMap<FileKey, Instant>,
    /// Three of their own per window; once one is held, later ones wait
    /// with it, and their sum counts as one of the three.
    burst: Burst,
    /// Waits over the burst, not shown yet and not ended, with their files.
    held: HashMap<u64, FileKey>,
}

impl Policy {
    fn new(window: Duration) -> Self {
        Self {
            shown: HashMap::new(),
            burst: Burst::new(BURST, window),
            held: HashMap::new(),
        }
    }

    /// Wait `wait` of `file` began at `now`.
    fn began(&mut self, now: Instant, wait: u64, file: FileKey) -> Show {
        self.shown
            .retain(|_, at| now.duration_since(*at) < PER_FILE);
        if self.shown.contains_key(&file) {
            return Show::Nothing;
        }
        self.drop_empty_hold(now);
        self.shown.insert(file, now);
        if self.burst.admit(now) {
            return Show::One;
        }
        self.held.insert(wait, file);
        Show::Nothing
    }

    /// The server did not take `file`'s own notification: the file is not
    /// named, and the send does not use up the window.
    fn not_taken(&mut self, file: FileKey) {
        self.shown.remove(&file);
        self.burst.retract();
    }

    /// The server did not take the sum of `files`, as [`Policy::not_taken`].
    fn sum_not_taken(&mut self, files: impl IntoIterator<Item = FileKey>) {
        for file in files {
            self.shown.remove(&file);
        }
        self.burst.retract();
    }

    /// Wait `wait` ended: a held one is no longer summed.
    fn ended(&mut self, wait: u64) {
        self.held.remove(&wait);
    }

    /// Reports were missed: the held waits may have ended unseen.
    fn lagged(&mut self) {
        self.held.clear();
    }

    /// When held waits may be summed.
    fn deadline(&self) -> Option<Instant> {
        self.burst.deadline()
    }

    /// At the deadline: the sum of the held waits, if any are left.
    fn due(&mut self, now: Instant) -> Show {
        match self.burst.flush(now) {
            None => Show::Nothing,
            Some(_) if self.held.is_empty() => {
                // Every held wait ended: nothing goes out, nothing counts.
                self.burst.retract();
                Show::Nothing
            }
            Some(_) => Show::Sum(std::mem::take(&mut self.held)),
        }
    }

    /// Lets the burst forget a hold whose waits all ended, once the window
    /// has room, so the next file is not held behind nothing.
    fn drop_empty_hold(&mut self, now: Instant) {
        if self.held.is_empty()
            && self.burst.deadline().is_some()
            && self.burst.flush(now).is_some()
        {
            self.burst.retract();
        }
    }
}

/// A size as people read it: "633 MiB", "4.9 GiB".
fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if value < 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

/// One file's notification. The name comes from another device perhaps
/// (D070): it is cleaned ([`crate::notify::client::clean_name`]), and `notify`
/// escapes it for a server that reads markup.
fn one(name: &str, size: u64) -> Notification {
    Notification::new(
        SUMMARY,
        format!(
            "{} ({}) is downloading; it opens as its blocks arrive.",
            crate::notify::client::clean_name(name),
            size_text(size)
        ),
    )
}

/// The sum of `count` files over the burst.
fn sum(count: usize) -> Notification {
    let body = if count == 1 {
        "1 more file downloading; it opens as its blocks arrive.".to_owned()
    } else {
        format!("{count} more files downloading; they open as their blocks arrive.")
    };
    Notification::new(SUMMARY, body)
}

/// Announces the session's slow reads until `stop` fires (or its sender
/// is dropped), then closes the notifications still open; or until the
/// receiver closes.
pub async fn announce(events: broadcast::Receiver<SlowRead>, stop: oneshot::Receiver<()>) {
    announce_on(None, WINDOW, events, stop).await;
}

/// [`announce`] on the bus `address` (a test's), or on the route of every
/// notification, with `window` in place of [`WINDOW`].
async fn announce_on(
    address: Option<String>,
    window: Duration,
    mut events: broadcast::Receiver<SlowRead>,
    mut stop: oneshot::Receiver<()>,
) {
    use broadcast::error::RecvError;
    let target = Target(address);
    let mut policy = Policy::new(window);
    // The notifications open now: one per wait, and the sum with its waits.
    let mut open: HashMap<u64, Handle> = HashMap::new();
    let mut summed: Option<(Handle, HashSet<u64>)> = None;
    loop {
        let deadline = policy.deadline();
        let event = tokio::select! {
            _ = &mut stop => {
                close_all(&mut open, &mut summed).await;
                return;
            }
            event = events.recv() => event,
            () = sleep_until(deadline), if deadline.is_some() => {
                if let Show::Sum(waits) = policy.due(Instant::now()) {
                    show_sum(&target, &mut policy, &mut summed, waits).await;
                }
                continue;
            }
        };
        match event {
            Ok(SlowRead::Began {
                wait,
                file,
                name,
                size,
            }) => match policy.began(Instant::now(), wait, file) {
                Show::Nothing => {}
                Show::One => {
                    tracing::debug!(wait, "a slow download is announced");
                    match target.send(&one(&name, size)).await {
                        Some(handle) => {
                            open.insert(wait, handle);
                        }
                        None => policy.not_taken(file),
                    }
                }
                Show::Sum(waits) => show_sum(&target, &mut policy, &mut summed, waits).await,
            },
            Ok(SlowRead::Ended { wait }) => {
                policy.ended(wait);
                if let Some(handle) = open.remove(&wait) {
                    crate::notify::client::close(&handle).await;
                }
                let all_ended = summed.as_mut().is_some_and(|(_, waits)| {
                    waits.remove(&wait);
                    waits.is_empty()
                });
                if all_ended && let Some((handle, _)) = summed.take() {
                    crate::notify::client::close(&handle).await;
                }
            }
            // The missed reports may have been ends: what is open is
            // closed, rather than left to count finished files.
            Err(RecvError::Lagged(missed)) => {
                tracing::debug!(
                    missed,
                    "slow-read reports were missed; closing what is open"
                );
                policy.lagged();
                close_all(&mut open, &mut summed).await;
            }
            Err(RecvError::Closed) => return,
        }
    }
}

/// Closes every notification still open, the sum included, at once.
async fn close_all(open: &mut HashMap<u64, Handle>, summed: &mut Option<(Handle, HashSet<u64>)>) {
    let handles: Vec<Handle> = open
        .drain()
        .map(|(_, handle)| handle)
        .chain(summed.take().map(|(handle, _)| handle))
        .collect();
    futures::future::join_all(handles.iter().map(crate::notify::client::close)).await;
}

/// Sends the sum of `waits` and of the waits still open in the sum on
/// screen, replacing it (its waits stay counted until they end). A sum the
/// server did not take leaves the one on screen as it was.
async fn show_sum(
    target: &Target,
    policy: &mut Policy,
    summed: &mut Option<(Handle, HashSet<u64>)>,
    waits: HashMap<u64, FileKey>,
) {
    let mut all: HashSet<u64> = summed
        .as_ref()
        .map(|(_, open)| open.clone())
        .unwrap_or_default();
    all.extend(waits.keys().copied());
    let mut notification = sum(all.len());
    if let Some((previous, _)) = summed.as_ref() {
        notification = notification.replacing(previous);
    }
    match target.send(&notification).await {
        Some(handle) => *summed = Some((handle, all)),
        None => policy.sum_not_taken(waits.into_values()),
    }
}

/// Where the notifications go: a test's bus, or the route of every
/// notification.
struct Target(Option<String>);

impl Target {
    async fn send(&self, notification: &Notification) -> Option<Handle> {
        match &self.0 {
            Some(address) => crate::notify::client::send_to(address, notification)
                .await
                .ok(),
            None => crate::notify::client::send(notification).await,
        }
    }
}

async fn sleep_until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline.into()).await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests;
