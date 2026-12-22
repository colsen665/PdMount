//! Conflict notifications (docs/design/10-multi-device-conflicts.md §10.8, D077, M6.2): one desktop
//! notification per conflict the user has to look at (state `open`), with
//! the file's path in its mount, what happened in plain words, and a
//! **Show** action that opens the conflict copy's folder. `notice` conflicts
//! (the engine settled them) stay in the log and `pdmount conflicts list`.
//!
//! One [`Announcer`] per daemon takes the conflicts of every tree it
//! [follows](Announcer::follow), so the limit is the profile's: up to three
//! notifications of their own per 30 s, the rest summed in one ("5 more
//! conflicts", [`crate::notify::client::Burst`]). [`Announcer::conflict`] queues one
//! conflict; a conflict counts as notified when the notification service
//! took the notification that names or sums it ([`notified`]: the row's
//! `notified_at`, so it is shown at most once).
//!
//! Conflicts recorded while no notification service ran (M6.3): when the
//! daemon starts, or `watch.rs` sees the service or its bus appear,
//! the `open` conflicts of every followed tree that were not shown go out,
//! each from its own store: up to three on their own, more in one summary
//! ([`missed_body`]); one resolved meanwhile is not shown. With
//! `notify.conflicts = false` they are marked shown without a notification,
//! so turning the setting on later shows nothing old. A notification the
//! service did not take while it ran (a timeout, an error) is tried again
//! [`RETRY`] later: its conflict stays unshown, held ones stay held.
//!
//! While notifications with **Show** are open, the announcer listens for
//! `ActionInvoked` and `NotificationClosed` ([`crate::notify::client::subscribe`]);
//! a **Show** asks the file manager on the same bus
//! (`org.freedesktop.FileManager1.ShowItems` with the copy's `file://` URI),
//! and when that call fails on a bus that passed the user check, runs
//! `xdg-open` on the copy's folder with the bus and the display of the
//! desktop's session (D102), in a process group of its own.
//!
//! `notify.conflicts = false` turns the notifications off;
//! `notify.conflict_names = false` leaves the file and the tree out of the
//! text (a lock screen). Names come from other devices (D070): control and
//! bidirectional formatting characters are replaced, and `client.rs`
//! escapes the body for a server that reads markup.
//!
//! # Module map
//!
//! - `tests`: unit tests.

use crate::notify::client::{self, Burst, Event, Handle, Notification};
use crate::notify::watch;
use pdmount_core::config::Config;
use pdmount_core::conflicts::{ConflictKind, ConflictState, ConflictView};
use pdmount_core::engine::Engine;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, mpsc};

/// The summary of one conflict's notification.
pub const SUMMARY: &str = "PdMount: conflict";
/// The summary of the notification that sums the conflicts beyond the burst.
pub const SUMMARY_MORE: &str = "PdMount: conflicts";
/// The action key of **Show**.
pub const SHOW: &str = "show";
/// Notifications of their own per [`GAP`].
const BURST: usize = 3;
const GAP: Duration = Duration::from_secs(30);
/// Conflicts held for the summary with their ids; beyond, only counted.
const MAX_HELD: usize = 256;
/// Notifications with **Show** that are remembered; the oldest go first.
const MAX_OPEN: usize = 64;
/// How long `ShowItems` may take: a file manager that D-Bus starts at the
/// call needs more than one call's 2 s.
const SHOW_TIMEOUT: Duration = Duration::from_secs(10);
const FILE_MANAGER: &str = "org.freedesktop.FileManager1";
const FILE_MANAGER_PATH: &str = "/org/freedesktop/FileManager1";

/// The `[notify]` settings for conflicts (Appendix B).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// `notify.conflicts`.
    pub enabled: bool,
    /// `notify.conflict_names`.
    pub names: bool,
}

impl Settings {
    pub fn of(config: &Config) -> Self {
        Self {
            enabled: config.notify.conflicts,
            names: config.notify.conflict_names,
        }
    }
}

/// Where a tree's files are on this machine, and how its conflicts name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// "My Files" or the tree's name, when the profile has several trees.
    pub label: Option<String>,
    /// The local folder the engine's paths (`/a/b`) start at.
    pub root: PathBuf,
    /// A shared single file: where it shows (its tree's paths do not).
    pub file: Option<PathBuf>,
}

impl Place {
    /// My Files at `mountpoint`: named only when the profile has further
    /// roots.
    pub fn my_files(mountpoint: &Path, several: bool) -> Self {
        Self {
            label: several.then(|| "My Files".to_owned()),
            root: mountpoint.to_owned(),
            file: None,
        }
    }

    /// A further tree `name`, a folder of the mount at `mountpoint`.
    pub fn folder(name: &str, mountpoint: &Path) -> Self {
        Self {
            label: Some(name.to_owned()),
            root: mountpoint.join(name),
            file: None,
        }
    }

    /// A further tree `name` that is its mount's only one: the mount shows
    /// it at `mountpoint` itself, without a folder of its name (a `test`
    /// root with one tree, `pdmount_fuse::mount_trees`).
    pub fn alone(name: &str, mountpoint: &Path) -> Self {
        Self {
            label: Some(name.to_owned()),
            root: mountpoint.to_owned(),
            file: None,
        }
    }

    /// A shared single file `name`, shown at `local`.
    pub fn file(name: &str, local: PathBuf) -> Self {
        Self {
            label: Some(name.to_owned()),
            root: local.clone(),
            file: Some(local),
        }
    }

    /// The local path of `path` (an engine path, `/a/b`).
    fn local(&self, path: &str) -> PathBuf {
        match &self.file {
            Some(file) => file.clone(),
            None => self.root.join(path.trim_start_matches('/')),
        }
    }
}

/// Records that conflicts of a tree were shown.
type Marker = Box<dyn Fn(&[i64]) + Send + Sync>;

/// A tree whose conflicts are announced: its place and how to look a
/// conflict up, list the ones not shown yet and mark one as shown (the
/// engine's registry and store, held weakly so that a held conflict does not
/// keep a stopped tree's engine).
pub struct Tree {
    pub place: Place,
    view: Box<dyn Fn(i64) -> Option<ConflictView> + Send + Sync>,
    /// The ids of the `open` conflicts not shown yet, oldest first; `None`
    /// once the engine is gone.
    waiting: Box<dyn Fn() -> Option<Vec<i64>> + Send + Sync>,
    mark: Marker,
}

impl Tree {
    pub fn new(place: Place, engine: &Arc<Engine>) -> Arc<Self> {
        let weak: Weak<Engine> = Arc::downgrade(engine);
        let (for_waiting, for_mark) = (weak.clone(), weak.clone());
        Arc::new(Self {
            place,
            view: Box::new(move |id| weak.upgrade()?.conflict_view(id)),
            waiting: Box::new(move || Some(for_waiting.upgrade()?.unnotified_conflicts())),
            mark: Box::new(move |ids| {
                if let Some(engine) = for_mark.upgrade() {
                    engine.mark_conflicts_notified(ids);
                }
            }),
        })
    }

    fn waiting(&self) -> Option<Vec<i64>> {
        (self.waiting)()
    }

    fn mark(&self, ids: &[i64]) {
        (self.mark)(ids);
    }

    /// The conflict `id` while it is `open` and was not shown.
    fn pending(&self, id: i64) -> Option<ConflictView> {
        let view = (self.view)(id).filter(|view| view.state == ConflictState::Open)?;
        self.waiting()?.contains(&id).then_some(view)
    }
}

// ---- The text ------------------------------------------------------------------

/// What happened, in plain words, for the kinds whose conflicts start
/// `open` (docs/design/10-multi-device-conflicts.md §10.8).
fn what(kind: ConflictKind) -> &'static str {
    match kind {
        ConflictKind::EditEdit => "Changed here and on another device; both copies kept.",
        ConflictKind::CreateCreate => "Created here and on another device; both copies kept.",
        ConflictKind::NameTaken => {
            "Another device created a file of this name while a file here that is not \
             uploaded had it; both copies kept, the one here renamed."
        }
        ConflictKind::LocalDeleteRemoteEdit => {
            "Deleted here but changed on another device; the changed file was brought back."
        }
        _ => "A conflict was recorded; see `pdmount conflicts list`.",
    }
}

/// `orig_name` in the folder of `copy` (both engine paths).
fn beside(copy: &str, orig_name: &str) -> String {
    match copy.rsplit_once('/') {
        Some((parent, _)) if !parent.is_empty() => format!("{parent}/{orig_name}"),
        _ => format!("/{orig_name}"),
    }
}

/// The file the notification names: the original name beside the conflict
/// copy, or the file that came back (`local_delete_remote_edit`).
fn named_path(view: &ConflictView) -> Option<String> {
    match view.kind {
        ConflictKind::LocalDeleteRemoteEdit => view.other_path.clone().or(view.path.clone()),
        _ => view
            .path
            .as_deref()
            .map(|copy| beside(copy, &view.orig_name))
            .or(view.other_path.clone()),
    }
}

/// The body of one conflict's notification.
pub fn body(place: &Place, view: &ConflictView, names: bool) -> String {
    let what = what(view.kind);
    if !names {
        return what.to_owned();
    }
    let path = match place.file {
        Some(_) => None,
        None => Some(named_path(view).unwrap_or_else(|| view.orig_name.clone())),
    };
    let location = match (&place.label, path) {
        (Some(label), Some(path)) => format!("{label}: {path}"),
        (Some(label), None) => label.clone(),
        (None, Some(path)) => path,
        (None, None) => view.orig_name.clone(),
    };
    format!("{}\n{what}", crate::notify::client::clean_name(&location))
}

/// The body of the notification that sums `count` conflicts.
pub fn more_body(count: u32) -> String {
    let noun = if count == 1 { "conflict" } else { "conflicts" };
    format!("{count} more {noun}; see `pdmount conflicts list`")
}

/// The body of the notification that sums `count` conflicts recorded while
/// no notification service ran (M6.3).
pub fn missed_body(count: u32) -> String {
    format!(
        "{count} conflicts were recorded while no desktop was listening; see `pdmount conflicts list`"
    )
}

/// What **Show** shows: the conflict copy, or the file that came back.
pub fn target(place: &Place, view: &ConflictView) -> Option<PathBuf> {
    let path = match view.kind {
        ConflictKind::LocalDeleteRemoteEdit => view.other_path.as_ref().or(view.path.as_ref()),
        _ => view.path.as_ref().or(view.other_path.as_ref()),
    };
    match &place.file {
        Some(file) => Some(file.clone()),
        None => path.map(|path| place.local(path)),
    }
}

/// `path` as a `file://` URI: every byte but the unreserved ones and `/`
/// percent-encoded.
pub fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/') {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

// ---- Sending ---------------------------------------------------------------------

/// Where notifications go: the routed bus (the daemon), or a fixed one
/// (unit tests on a private bus).
#[derive(Clone, Debug)]
enum Bus {
    Routed,
    #[cfg(test)]
    Fixed(String),
}

impl Bus {
    async fn send(&self, notification: &Notification) -> Option<Handle> {
        match self {
            Self::Routed => client::send(notification).await,
            #[cfg(test)]
            Self::Fixed(address) => client::send_to(address, notification).await.ok(),
        }
    }

    async fn has_actions(&self) -> bool {
        let caps = match self {
            Self::Routed => client::capabilities().await,
            #[cfg(test)]
            Self::Fixed(address) => client::capabilities_on(address).await,
        };
        caps.is_some_and(|caps| caps.actions)
    }
}

/// A sent conflict notification: its handle, and what its **Show** shows
/// (`None`: no action offered).
pub struct Sent {
    pub handle: Handle,
    pub show: Option<PathBuf>,
}

/// Sends one conflict's notification: with **Show** when there is something
/// to show and the server has actions. `None` when it did not go out (no
/// bus, no server, no answer in time).
async fn send_one(bus: &Bus, place: &Place, view: &ConflictView, names: bool) -> Option<Sent> {
    let mut notification = Notification::new(SUMMARY, body(place, view, names));
    let show = match target(place, view) {
        Some(target) if bus.has_actions().await => Some(target),
        _ => None,
    };
    if show.is_some() {
        notification = notification.action(SHOW, "Show");
    }
    let handle = bus.send(&notification).await?;
    Some(Sent { handle, show })
}

/// The conflicts `ids` of `tree` were shown: the notification service took
/// the notification that names or sums them. They are marked in the tree's
/// store (`conflicts.notified_at`, M6.3), so they are not shown again.
pub fn notified(tree: &Tree, ids: &[i64]) {
    tracing::debug!(
        tree = tree.place.label.as_deref().unwrap_or(""),
        ?ids,
        "conflict notification sent"
    );
    if !ids.is_empty() {
        tree.mark(ids);
    }
}

// ---- Show ------------------------------------------------------------------------

/// **Show**: the file manager on `bus` shows `target`, or else `opener`
/// (`xdg-open`) opens its folder, with `bus` and the desktop's display. The
/// fallback runs only when the bus, one that passed the user check (D102),
/// answered with an error (no file manager there): a bus that cannot be
/// reached, is another user's, went away during the call or did not answer
/// in time gets nothing, not a program started with its address (M6.5 V-6).
pub(crate) async fn show(target: &Path, bus: &str, opener: &Path) {
    show_within(target, bus, opener, SHOW_TIMEOUT).await;
}

/// [`show`] with `limit` for the call (shorter in tests).
async fn show_within(target: &Path, bus: &str, opener: &Path, limit: Duration) {
    let uri = file_uri(target);
    match show_items(bus, &uri, limit).await {
        Ok(()) => tracing::info!(uri, "conflict: the file manager shows the copy"),
        Err(ShowError::Call(error)) => {
            let folder = target.parent().unwrap_or(target);
            tracing::info!(
                error,
                ?folder,
                "conflict: no file manager answered ShowItems; opening the folder"
            );
            if let Err(error) = open_folder(opener, folder, bus) {
                tracing::warn!(error, "conflict: cannot open the folder");
            }
        }
        Err(ShowError::Lost(error)) => {
            tracing::warn!(error, "conflict: the bus did not answer; nothing opened");
            crate::session::bus::drop_if_gone_async(bus).await;
        }
        Err(ShowError::Bus(error)) => {
            tracing::warn!(error, "conflict: cannot show the copy on that bus");
        }
    }
}

/// Why `ShowItems` did not show the copy.
#[derive(Debug)]
enum ShowError {
    /// No connection: the bus cannot be reached or is not this user's.
    Bus(String),
    /// The bus is this user's and answered the call with an error (no file
    /// manager).
    Call(String),
    /// No answer: the connection failed during the call, or the call ran out
    /// of time (the bus may be gone; a file manager still starting shows the
    /// copy itself).
    Lost(String),
}

/// Whether `error` is the bus's (or a service's) error reply, as opposed to
/// a failure of the connection itself.
fn answered(error: &zbus::Error) -> bool {
    matches!(error, zbus::Error::MethodError(..) | zbus::Error::FDO(_))
}

/// `org.freedesktop.FileManager1.ShowItems([uri], "")` on `bus`, a bus of
/// this user only (`bus::connect`), within `limit`.
async fn show_items(bus: &str, uri: &str, limit: Duration) -> Result<(), ShowError> {
    let connection = crate::session::bus::connect_with(bus, limit)
        .await
        .map_err(ShowError::Bus)?;
    let arguments = (vec![uri], "");
    let call = connection.call_method(
        Some(FILE_MANAGER),
        FILE_MANAGER_PATH,
        Some(FILE_MANAGER),
        "ShowItems",
        &arguments,
    );
    match tokio::time::timeout(limit + Duration::from_millis(500), call).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(error)) if answered(&error) => Err(ShowError::Call(format!("ShowItems: {error}"))),
        Ok(Err(error)) => Err(ShowError::Lost(format!("ShowItems: {error}"))),
        Err(_) => Err(ShowError::Lost(format!(
            "ShowItems: no answer within {} ms",
            limit.as_millis()
        ))),
    }
}

/// `opener` as the program to run: a bare name is looked up in the
/// absolute directories of `PATH` only, so that an empty or relative entry
/// cannot pick a program from the daemon's working directory (M6.5 V-8).
fn resolve_opener(opener: &Path) -> Option<PathBuf> {
    if opener.components().count() > 1 || opener.is_absolute() {
        return Some(opener.to_owned());
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(opener))
        .find(|candidate| candidate.is_file())
}

/// Starts `opener <folder>` with `bus` as its session bus and the display
/// of the last attach (the daemon's own without one); not waited for. In a
/// process group of its own, so that a signal to the daemon's group does not
/// close the file manager it may start (the service's cgroup still holds
/// it under systemd, D139); in `/`, and without the service manager's
/// `NOTIFY_SOCKET`.
fn open_folder(opener: &Path, folder: &Path, bus: &str) -> Result<(), String> {
    let program = resolve_opener(opener)
        .ok_or_else(|| format!("{} is not in an absolute PATH directory", opener.display()))?;
    let mut command = tokio::process::Command::new(&program);
    command
        .arg(folder)
        .current_dir("/")
        .process_group(0)
        .env("DBUS_SESSION_BUS_ADDRESS", bus)
        .env_remove("NOTIFY_SOCKET")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Some(display) = crate::session::bus::desktop_display() {
        for name in crate::session::bus::DISPLAY_VARS {
            match display.get(name) {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("cannot run {}: {error}", opener.display()))?;
    tokio::spawn(async move {
        if let Ok(status) = child.wait().await
            && !status.success()
        {
            tracing::debug!(%status, "the folder opener failed");
        }
    });
    Ok(())
}

// ---- The announcer ---------------------------------------------------------------

enum Item {
    Conflict {
        tree: Arc<Tree>,
        id: i64,
    },
    /// Conflicts that were recorded but not seen (a lagging receiver).
    Missed(u32),
    /// A tree whose conflicts are announced from now on: the ones it still
    /// has unshown are announced when a notification service is there.
    Follow(Arc<Tree>),
    /// A notification service is available (it started, or the bus did,
    /// `watch.rs`): the unshown conflicts of every tree go out.
    Up,
}

/// The daemon's conflict notifications: every followed tree's conflicts go
/// through one task, so the limits hold for the profile.
#[derive(Clone)]
pub struct Announcer {
    items: mpsc::UnboundedSender<Item>,
}

struct Options {
    settings: Settings,
    burst: usize,
    gap: Duration,
    bus: Bus,
    opener: PathBuf,
    /// The bus to watch for the notification service and how often to look
    /// again; `None`: no watching.
    watch: Option<(watch::Target, Duration)>,
    /// How long after a send the service did not take everything unshown is
    /// tried again ([`RETRY`]).
    retry: Duration,
}

/// After a send the service did not take (a timeout, a hiccup), the
/// unshown conflicts and the held ones are tried again this much later,
/// whether or not the service is seen to restart.
const RETRY: Duration = Duration::from_secs(60);

/// Ends the watcher's task with the announcer's.
struct Watcher(tokio::task::JoinHandle<()>);

impl Drop for Watcher {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Announcer {
    /// Starts the task on the current runtime; it ends when every
    /// announcer handle and follower is gone.
    pub fn start(settings: Settings) -> Self {
        Self::start_with(Options {
            settings,
            burst: BURST,
            gap: GAP,
            bus: Bus::Routed,
            opener: PathBuf::from("xdg-open"),
            watch: Some((watch::Target::Routed, watch::RETRY)),
            retry: RETRY,
        })
    }

    fn start_with(options: Options) -> Self {
        let (items, receiver) = mpsc::unbounded_channel();
        // With notifications off nothing is shown, so nothing is waited for.
        let watcher = options
            .watch
            .clone()
            .filter(|_| options.settings.enabled)
            .map(|(target, retry)| {
                let items = items.downgrade();
                Watcher(tokio::spawn(watch::watch(target, retry, move || {
                    if let Some(items) = items.upgrade() {
                        let _ = items.send(Item::Up);
                    }
                })))
            });
        tokio::spawn(run(options, receiver, watcher));
        Self { items }
    }

    /// Announces a conflict of `tree`, if it is still `open` and unshown
    /// when its turn comes.
    pub fn conflict(&self, tree: &Arc<Tree>, id: i64) {
        let _ = self.items.send(Item::Conflict {
            tree: Arc::clone(tree),
            id,
        });
    }

    /// Logs every new conflict of `engine` and announces it, until the
    /// engine is gone (the task's handle); the conflicts it has already
    /// that were never shown (recorded while no desktop ran) are announced
    /// when a notification service is there (M6.3). `further`: the further
    /// tree's name (its log line names the tree); `None` for My Files.
    pub fn follow(
        &self,
        further: Option<&str>,
        place: Place,
        engine: &Arc<Engine>,
    ) -> tokio::task::JoinHandle<()> {
        use tokio::sync::broadcast::error::RecvError;
        let mut notices = engine.subscribe_conflicts();
        let tree = Tree::new(place, engine);
        let _ = self.items.send(Item::Follow(Arc::clone(&tree)));
        let further = further.map(str::to_owned);
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                match notices.recv().await {
                    Ok(notice) => {
                        match &further {
                            None => tracing::info!(
                                id = notice.id,
                                kind = notice.kind.as_str(),
                                path = notice.path.as_deref().unwrap_or(""),
                                "conflict recorded; see `pdmount conflicts show {}`",
                                notice.id
                            ),
                            Some(name) => tracing::info!(
                                tree = name,
                                id = notice.id,
                                kind = notice.kind.as_str(),
                                path = notice.path.as_deref().unwrap_or(""),
                                "conflict recorded in a further tree"
                            ),
                        }
                        // Id 0: a newer remote revision, not yet a conflict.
                        if notice.id != 0 && notice.kind.initial_state() == ConflictState::Open {
                            this.conflict(&tree, notice.id);
                        }
                    }
                    Err(RecvError::Lagged(missed)) => {
                        tracing::info!(missed, "conflicts recorded; see `pdmount conflicts list`");
                        let missed = u32::try_from(missed).unwrap_or(u32::MAX);
                        let _ = this.items.send(Item::Missed(missed));
                    }
                    Err(RecvError::Closed) => return,
                }
            }
        })
    }
}

/// A notification with **Show** that is still on screen.
struct Open {
    handle: Handle,
    target: PathBuf,
}

/// What the announcer's task keeps between items.
struct State {
    burst: Burst,
    /// Conflicts held beyond the burst, for the summary.
    held: Vec<(Arc<Tree>, i64)>,
    /// Conflicts counted for the summary without an id.
    missed: u32,
    open: Vec<Open>,
    /// Subscribed only while notifications with Show are open.
    events: Option<broadcast::Receiver<Event>>,
    /// The followed trees, whose unshown conflicts a service that appears
    /// is told about.
    trees: Vec<Arc<Tree>>,
    /// A notification service was available the last time the watcher
    /// looked.
    up: bool,
    /// When to try again after a send the service did not take; the held
    /// ones wait for it.
    retry: Option<Instant>,
}

impl State {
    fn is_held(&self, tree: &Arc<Tree>, id: i64) -> bool {
        self.held
            .iter()
            .any(|(held, held_id)| Arc::ptr_eq(held, tree) && *held_id == id)
    }

    /// Holds a conflict for the summary (only counted beyond [`MAX_HELD`]).
    fn hold(&mut self, tree: Arc<Tree>, id: i64) {
        if self.held.len() < MAX_HELD {
            self.held.push((tree, id));
        } else {
            self.missed = self.missed.saturating_add(1);
        }
    }

    /// Adds `tree` to the followed ones, once.
    fn remember(&mut self, tree: &Arc<Tree>) {
        if !self.trees.iter().any(|known| Arc::ptr_eq(known, tree)) {
            self.trees.push(Arc::clone(tree));
        }
    }

    /// A send the service did not take: everything unshown is tried again
    /// after [`Options::retry`], unless the service shows up first.
    fn failed(&mut self, options: &Options) {
        if self.retry.is_none() {
            tracing::debug!(
                after_s = options.retry.as_secs(),
                "a conflict notification did not go out; trying again later"
            );
            self.retry = Some(Instant::now() + options.retry);
        }
    }

    /// One conflict: shown now when the burst allows, else held for the
    /// summary. One shown already, resolved, or held is skipped. With
    /// notifications off it is only marked, so turning them on later shows
    /// nothing old.
    async fn conflict(&mut self, options: &Options, tree: Arc<Tree>, id: i64) {
        if tree.pending(id).is_none() {
            return;
        }
        if !options.settings.enabled {
            tree.mark(&[id]);
            return;
        }
        if self.is_held(&tree, id) {
            return;
        }
        if self.burst.admit(Instant::now()) {
            match announce(options, &tree, id, &mut self.open, &mut self.events).await {
                Outcome::Shown => {}
                Outcome::Settled => self.burst.retract(),
                // It leaves the window and stays unshown in its store: the
                // retry's catch-up finds it there.
                Outcome::Failed => {
                    self.burst.retract();
                    self.remember(&tree);
                    self.failed(options);
                }
            }
        } else {
            self.hold(tree, id);
        }
    }

    /// A tree to follow: with notifications off its unshown conflicts are
    /// marked; with a service up they are announced now.
    async fn follow(&mut self, options: &Options, tree: Arc<Tree>) {
        self.remember(&tree);
        if !options.settings.enabled {
            if let Some(ids) = tree.waiting() {
                tree.mark(&ids);
            }
        } else if self.up {
            self.catch_up(options, &[tree]).await;
        }
    }

    /// With notifications off, a lagging receiver's missed conflicts are
    /// marked like the others: every followed tree's unshown ones.
    fn mark_all(&mut self) {
        self.trees.retain(|tree| match tree.waiting() {
            Some(ids) => {
                tree.mark(&ids);
                true
            }
            None => false,
        });
    }

    /// A notification service is available: every followed tree's unshown
    /// conflicts go out. Trees whose engine is gone are forgotten.
    async fn appeared(&mut self, options: &Options) {
        self.up = true;
        self.retry = None;
        self.again(options).await;
    }

    /// Every followed tree's unshown conflicts go out (a service appeared,
    /// or a retry is due); the held ones follow at their deadline.
    async fn again(&mut self, options: &Options) {
        self.trees.retain(|tree| tree.waiting().is_some());
        let trees = self.trees.clone();
        self.catch_up(options, &trees).await;
    }

    /// The held conflicts and the missed count, once the window has room: in
    /// one notification, or the one still open on its own. When the service
    /// does not take it they stay held, and are tried again at the retry.
    async fn flush_held(&mut self, options: &Options) {
        let Some(count) = self.burst.flush(Instant::now()) else {
            return;
        };
        match announce_held(
            options,
            &self.held,
            self.missed,
            &mut self.open,
            &mut self.events,
        )
        .await
        {
            Outcome::Shown => {
                self.held.clear();
                self.missed = 0;
            }
            Outcome::Settled => {
                self.burst.retract();
                self.held.clear();
                self.missed = 0;
            }
            Outcome::Failed => {
                self.burst.retract();
                self.burst.hold(count);
                self.failed(options);
            }
        }
    }

    /// The open, unshown conflicts of `trees`: up to the burst each in its
    /// own notification, more in one that sums them (`missed_body`).
    async fn catch_up(&mut self, options: &Options, trees: &[Arc<Tree>]) {
        let mut pending: Vec<(Arc<Tree>, i64)> = Vec::new();
        for tree in trees {
            for id in tree.waiting().unwrap_or_default() {
                if !self.is_held(tree, id) {
                    pending.push((Arc::clone(tree), id));
                }
            }
        }
        if pending.is_empty() {
            return;
        }
        tracing::info!(
            count = pending.len(),
            "conflicts recorded while no notification service ran are announced"
        );
        let count = u32::try_from(pending.len()).unwrap_or(u32::MAX);
        if pending.len() > options.burst {
            if !self.burst.admit(Instant::now()) {
                // No room: the refused admit counts one held, the others
                // are held with it, so the burst's count is theirs.
                self.burst.hold(count.saturating_sub(1));
                for (tree, id) in pending {
                    self.hold(tree, id);
                }
                return;
            }
            let notification = Notification::new(SUMMARY_MORE, missed_body(count));
            if options.bus.send(&notification).await.is_some() {
                for tree in trees {
                    let ids: Vec<i64> = pending
                        .iter()
                        .filter(|(pending, _)| Arc::ptr_eq(pending, tree))
                        .map(|(_, id)| *id)
                        .collect();
                    notified(tree, &ids);
                }
            } else {
                self.burst.retract();
                self.failed(options);
            }
            return;
        }
        for (tree, id) in pending {
            self.conflict(options, tree, id).await;
        }
    }
}

/// The announcer's task.
async fn run(
    options: Options,
    mut items: mpsc::UnboundedReceiver<Item>,
    _watcher: Option<Watcher>,
) {
    let mut state = State {
        burst: Burst::new(options.burst, options.gap),
        held: Vec::new(),
        missed: 0,
        open: Vec::new(),
        events: None,
        trees: Vec::new(),
        up: false,
        retry: None,
    };
    loop {
        // While a retry is due, the held ones wait for it.
        let due = match state.retry {
            Some(_) => None,
            None => state.burst.deadline(),
        };
        let held_due = sleep_until(due);
        let retry_due = sleep_until(state.retry);
        tokio::select! {
            item = items.recv() => match item {
                None => return,
                Some(Item::Conflict { tree, id }) => state.conflict(&options, tree, id).await,
                Some(Item::Follow(tree)) => state.follow(&options, tree).await,
                Some(Item::Up) => state.appeared(&options).await,
                Some(Item::Missed(_)) if !options.settings.enabled => state.mark_all(),
                Some(Item::Missed(count)) => {
                    state.burst.hold(count);
                    state.missed = state.missed.saturating_add(count);
                }
            },
            () = held_due => state.flush_held(&options).await,
            () = retry_due => {
                state.retry = None;
                state.again(&options).await;
            }
            event = next_event(&mut state.events) => match event {
                // Once per notification: a server shows it once, and a
                // second signal (another process of the session) opens
                // nothing more (M6.5 V-9).
                Ok(Event::Action { handle, key }) if key == SHOW => {
                    if let Some(at) = state.open.iter().position(|open| open.handle == handle) {
                        let shown = state.open.remove(at);
                        if state.open.is_empty() {
                            state.events = None;
                        }
                        let opener = options.opener.clone();
                        tokio::spawn(async move { show(&shown.target, &handle.bus, &opener).await });
                    }
                }
                Ok(Event::Closed { handle, .. }) => {
                    state.open.retain(|open| open.handle != handle);
                    if state.open.is_empty() {
                        state.events = None;
                    }
                }
                Ok(Event::Action { .. }) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => state.events = None,
            },
        }
    }
}

/// Sleeps until `due`; never without one.
async fn sleep_until(due: Option<Instant>) {
    match due {
        Some(due) => tokio::time::sleep_until(tokio::time::Instant::from_std(due)).await,
        None => std::future::pending().await,
    }
}

/// The next signal while subscribed; never without a subscription.
async fn next_event(
    events: &mut Option<broadcast::Receiver<Event>>,
) -> Result<Event, broadcast::error::RecvError> {
    match events.as_mut() {
        Some(events) => events.recv().await,
        None => std::future::pending().await,
    }
}

/// What became of a notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    /// The service took it.
    Shown,
    /// Nothing to send: the conflicts were settled or shown meanwhile.
    Settled,
    /// The service did not take it (none, a timeout, an error).
    Failed,
}

/// Sends conflict `id`'s notification and remembers its **Show**.
async fn announce(
    options: &Options,
    tree: &Arc<Tree>,
    id: i64,
    open: &mut Vec<Open>,
    events: &mut Option<broadcast::Receiver<Event>>,
) -> Outcome {
    let Some(view) = tree.pending(id) else {
        return Outcome::Settled;
    };
    // Subscribed before the send, so an early click is not missed.
    if events.is_none() {
        *events = Some(client::subscribe());
    }
    let went_out = match send_one(&options.bus, &tree.place, &view, options.settings.names).await {
        Some(sent) => {
            notified(tree, &[id]);
            if let Some(target) = sent.show {
                if open.len() >= MAX_OPEN {
                    open.remove(0);
                }
                open.push(Open {
                    handle: sent.handle,
                    target,
                });
            }
            Outcome::Shown
        }
        None => {
            tracing::debug!(id, "the conflict's notification did not go out");
            Outcome::Failed
        }
    };
    if open.is_empty() {
        *events = None;
    }
    went_out
}

/// The conflicts held beyond the burst: the one still open on its own, or
/// a sum of them (with the missed ones, whose state is not known).
async fn announce_held(
    options: &Options,
    held: &[(Arc<Tree>, i64)],
    missed: u32,
    open: &mut Vec<Open>,
    events: &mut Option<broadcast::Receiver<Event>>,
) -> Outcome {
    let still: Vec<&(Arc<Tree>, i64)> = held
        .iter()
        .filter(|(tree, id)| tree.pending(*id).is_some())
        .collect();
    let count = u32::try_from(still.len())
        .unwrap_or(u32::MAX)
        .saturating_add(missed);
    match (count, still.first()) {
        (0, _) => Outcome::Settled,
        (1, Some((tree, id))) => announce(options, tree, *id, open, events).await,
        _ => {
            let notification = Notification::new(SUMMARY_MORE, more_body(count));
            if options.bus.send(&notification).await.is_none() {
                return Outcome::Failed;
            }
            for (tree, id) in still {
                notified(tree, &[*id]);
            }
            Outcome::Shown
        }
    }
}

#[cfg(test)]
mod tests;
