//! Desktop notifications (docs/design/12-authentication-session.md §12.3, docs/design/10-multi-device-conflicts.md §10.8, docs/design/14-cli-socket-operations.md §14.4, M6.1): the
//! `org.freedesktop.Notifications` interface over D-Bus, on the bus
//! notifications are routed to (the desktop's attached bus or the process's
//! own, D102 amended; `session/bus.rs`). Best effort: nothing here fails the caller,
//! and only [`desktop_sent`] waits, for a bounded time. No bus, or no
//! notification server on it: the call returns, and the first failure is
//! logged once.
//!
//! One connection per bus address lives on a runtime of its own (so it does
//! not depend on the caller's), is reused, and is made again after a call on
//! it got no answer (an I/O error, a timeout), or before a call once zbus
//! knows it is closed; an error answer, or a `Notify` a send does not make,
//! keeps it and its listener.
//! Every call has a 2 s deadline ([`crate::session::bus::BUS_TIMEOUT`]), and
//! one with an effect (`Notify`, `CloseNotification`) that times out is not
//! made again (a `Notify` may have been shown). One send makes two `Notify`
//! calls at most, never two to one server, none after one that may have
//! been shown, and ends at its deadline ([`SENT_TIMEOUT`], [`Tries`]). The
//! server's capabilities (`GetCapabilities`) are asked once per connection and again
//! after the service changes owner (another server, or one restarted with
//! another configuration): actions are only offered to a server that has
//! `actions`, and the body is escaped for a server with `body-markup` (names
//! in it come from other devices). The capabilities belong to the server that
//! answered (its unique name), and the calls that use them go to that name
//! only (D148).
//!
//! For the tasks that act on a notification: [`send`] returns a [`Handle`]
//! (bus, server and id); [`close`] takes it back; [`subscribe`] delivers
//! [`Event::Action`] (`ActionInvoked`) and [`Event::Closed`]
//! (`NotificationClosed`) for the notifications this process sent.
//!
//! # Module map
//!
//! - `tests`: unit tests.

use crate::session::bus::{BUS_TIMEOUT, Route, Service};
use futures::StreamExt;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

/// At most one notification in this time; the others are coalesced.
const MIN_GAP: Duration = Duration::from_secs(30);

/// Spaces notifications [`MIN_GAP`] (or another gap) apart: what arrives
/// in between is counted and announced together when the gap is over.
pub struct Coalescer {
    last: Option<Instant>,
    held: u32,
    gap: Duration,
}

impl Default for Coalescer {
    fn default() -> Self {
        Self::with_gap(MIN_GAP)
    }
}

impl Coalescer {
    pub fn with_gap(gap: Duration) -> Self {
        Self {
            last: None,
            held: 0,
            gap,
        }
    }

    /// `count` more events at `now`: how many to announce now, if a
    /// notification may go out.
    pub fn add_n(&mut self, now: Instant, count: u32) -> Option<u32> {
        self.held = self.held.saturating_add(count);
        self.flush(now)
    }

    /// The held events, when a notification may go out at `now`.
    pub fn flush(&mut self, now: Instant) -> Option<u32> {
        if self.held == 0
            || self
                .last
                .is_some_and(|last| now.duration_since(last) < self.gap)
        {
            return None;
        }
        self.last = Some(now);
        Some(std::mem::take(&mut self.held))
    }

    /// When held events may go out.
    pub fn deadline(&self) -> Option<Instant> {
        (self.held > 0).then(|| self.last.map_or_else(Instant::now, |last| last + self.gap))
    }
}

/// Lets up to `burst` notifications of their own go out in any `gap`
/// (M6.2: three conflicts per 30 s); what comes beyond that is held and
/// announced together in one notification once the window has room, which
/// counts against the limit too. Once something is held, later events wait
/// with it, so they are summed in order.
pub struct Burst {
    /// When the notifications in the last `gap` went out, oldest first.
    sent: VecDeque<Instant>,
    held: u32,
    burst: usize,
    gap: Duration,
}

impl Burst {
    pub fn new(burst: usize, gap: Duration) -> Self {
        Self {
            sent: VecDeque::new(),
            held: 0,
            burst: burst.max(1),
            gap,
        }
    }

    fn prune(&mut self, now: Instant) {
        while self
            .sent
            .front()
            .is_some_and(|first| now.saturating_duration_since(*first) >= self.gap)
        {
            self.sent.pop_front();
        }
    }

    /// One event at `now`: true when it may go out on its own now (it then
    /// counts as sent); false when it is held for the next summary.
    pub fn admit(&mut self, now: Instant) -> bool {
        self.prune(now);
        if self.held == 0 && self.sent.len() < self.burst {
            self.sent.push_back(now);
            true
        } else {
            self.held = self.held.saturating_add(1);
            false
        }
    }

    /// `count` events held without a try of their own (missed ones).
    pub fn hold(&mut self, count: u32) {
        self.held = self.held.saturating_add(count);
    }

    /// The held events, when their summary may go out at `now` (it then
    /// counts as sent).
    pub fn flush(&mut self, now: Instant) -> Option<u32> {
        self.prune(now);
        if self.held == 0 || self.sent.len() >= self.burst {
            return None;
        }
        self.sent.push_back(now);
        Some(std::mem::take(&mut self.held))
    }

    /// Takes back the last send that [`Burst::admit`] or [`Burst::flush`]
    /// counted: the server did not take it (M6.3), so it does not use up
    /// the window.
    pub fn retract(&mut self) {
        self.sent.pop_back();
    }

    /// When held events may go out.
    pub fn deadline(&self) -> Option<Instant> {
        if self.held == 0 {
            return None;
        }
        Some(match self.sent.len() >= self.burst {
            // The window has room again when its oldest send leaves it.
            true => self.sent[self.sent.len() - self.burst] + self.gap,
            false => Instant::now(),
        })
    }
}

// ---- The client -----------------------------------------------------------------

/// The service's well-known name, its object and interface.
const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const INTERFACE: &str = "org.freedesktop.Notifications";

/// The service's signals. Its methods are called with
/// `zbus::Connection::call_method`, as a call is addressed either to the
/// well-known name or to one server's unique name (D148).
#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications",
    gen_blocking = false
)]
trait Notifications {
    #[zbus(signal)]
    fn action_invoked(&self, id: u32, action_key: String) -> zbus::Result<()>;

    #[zbus(signal)]
    fn notification_closed(&self, id: u32, reason: u32) -> zbus::Result<()>;
}

/// What a notification server can do (`GetCapabilities`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    /// `actions`: buttons that send `ActionInvoked`.
    pub actions: bool,
    /// `body-markup`: the body is read as markup, so it is escaped.
    pub markup: bool,
}

/// A notification to show.
#[derive(Clone, Debug)]
pub struct Notification {
    pub summary: String,
    /// Plain text; escaped here when the server reads markup.
    pub body: String,
    /// `(key, label)` pairs, offered when the server has `actions`; the key
    /// comes back in [`Event::Action`].
    pub actions: Vec<(String, String)>,
    /// A notification of this process to replace (a changed text under the
    /// same id); ignored when it was sent on another bus or to another server.
    pub replaces: Option<Handle>,
    /// Milliseconds: -1 the server's default, 0 never expires.
    pub expire_ms: i32,
}

impl Notification {
    pub fn new(summary: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            summary: summary.into(),
            body: body.into(),
            actions: Vec::new(),
            replaces: None,
            expire_ms: -1,
        }
    }

    pub fn action(mut self, key: impl Into<String>, label: impl Into<String>) -> Self {
        self.actions.push((key.into(), label.into()));
        self
    }

    pub fn replacing(mut self, handle: &Handle) -> Self {
        self.replaces = Some(handle.clone());
        self
    }
}

/// A notification that was sent: ids belong to one server, so the bus and
/// the server are part of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handle {
    pub bus: String,
    pub id: u32,
    server: Server,
}

/// One server instance: the GUID of the bus it is on (another bus at the
/// same address, the next login's, has another) and its unique name there,
/// which is never another's while that bus runs.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Server {
    bus_guid: String,
    name: String,
}

/// A signal about a notification this process sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// `ActionInvoked`: the user chose the action with this key.
    Action { handle: Handle, key: String },
    /// `NotificationClosed`: `reason` is the server's (1 expired, 2
    /// dismissed by the user, 3 closed by [`close`], 4 undefined).
    Closed { handle: Handle, reason: u32 },
}

static EVENTS: LazyLock<broadcast::Sender<Event>> = LazyLock::new(|| broadcast::channel(64).0);

/// The signals about the notifications this process sent, from now on. A
/// receiver that falls behind misses the oldest (`RecvError::Lagged`).
pub fn subscribe() -> broadcast::Receiver<Event> {
    EVENTS.subscribe()
}

/// `&`, `<` and `>` escaped, for a body the server reads as markup.
pub fn escape_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

/// `name` (a file's, a share's, a device's: text from other devices or
/// users, D070) with every character that would split, reorder or hide a
/// notification's text, or make a name read as a path, replaced by U+FFFD
/// ([`hides`]). The one rule for every name in a notification (
/// docs/design/10-multi-device-conflicts.md §10.8, docs/design/14-cli-socket-operations.md §14.4); markup is escaped apart, when the notification is sent.
pub fn clean_name(name: &str) -> String {
    name.chars()
        .map(|c| if hides(c) { '\u{fffd}' } else { c })
        .collect()
}

/// The characters [`clean_name`] replaces: control characters (Cc); the
/// line and paragraph separators (U+2028, U+2029); the bidirectional
/// formatting characters (U+061C, U+200E, U+200F, U+202A–U+202E,
/// U+2066–U+2069); the invisible ones (U+00AD, U+034F, U+180B–U+180E,
/// U+200B–U+200D, U+2060–U+206F, U+FEFF, U+FFF9–U+FFFB, the tag characters
/// U+E0000–U+E007F, the variation selectors U+E0100–U+E01EF); the blanks
/// that are letters (U+115F, U+1160, U+3164, U+FFA0, U+2800), which push the
/// rest of a name out of sight; and the slash look-alikes (U+2044, U+2215,
/// U+29F8, U+FF0F), which make a name read as a path (M6.5 V-3). Emoji's
/// variation selectors (U+FE00–U+FE0F) stay: they show nothing apart.
fn hides(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00ad}'
                | '\u{034f}'
                | '\u{061c}'
                | '\u{115f}'
                | '\u{1160}'
                | '\u{180b}'..='\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2044}'
                | '\u{2060}'..='\u{206f}'
                | '\u{2215}'
                | '\u{2800}'
                | '\u{29f8}'
                | '\u{3164}'
                | '\u{feff}'
                | '\u{ff0f}'
                | '\u{ffa0}'
                | '\u{fff9}'..='\u{fffb}'
                | '\u{e0000}'..='\u{e007f}'
                | '\u{e0100}'..='\u{e01ef}'
        )
}

/// The notifications sent on a connection, by the server's unique name and
/// id, to pass on only the signals their servers send about them. Bounded:
/// the oldest go when a daemon runs for months.
#[derive(Default)]
struct Sent(parking_lot::Mutex<(HashSet<SentKey>, VecDeque<SentKey>)>);

/// A server's unique name and the id it gave.
type SentKey = (String, u32);

impl Sent {
    const MAX: usize = 512;

    fn add(&self, server: &str, id: u32) {
        let mut sent = self.0.lock();
        let key = (server.to_owned(), id);
        if sent.0.insert(key.clone()) {
            sent.1.push_back(key);
            if sent.1.len() > Self::MAX
                && let Some(old) = sent.1.pop_front()
            {
                sent.0.remove(&old);
            }
        }
    }

    fn has(&self, server: &str, id: u32) -> bool {
        self.0.lock().0.contains(&(server.to_owned(), id))
    }

    fn forget(&self, server: &str, id: u32) {
        let mut sent = self.0.lock();
        let key = (server.to_owned(), id);
        if sent.0.remove(&key) {
            sent.1.retain(|other| *other != key);
        }
    }
}

/// The server that answered `GetCapabilities` last (its unique name) and
/// its answer; `None`: ask again (a new connection, or the service changed
/// owner since). `owner` is the name's owner as [`listen`] saw it change last
/// (`None` before the first change), so that an answer that overtook an
/// owner change the listener has seen already is not kept after it.
#[derive(Default)]
struct CapsState {
    answered: Option<(String, Caps)>,
    owner: Option<Option<String>>,
}

type CapsCache = Arc<parking_lot::Mutex<CapsState>>;

/// The signals [`listen`] follows, subscribed (`AddMatch`) before the
/// connection's first call (D148): a signal sent after that call, an owner
/// change in particular, cannot be missed.
struct Signals {
    actions: ActionInvokedStream,
    closes: NotificationClosedStream,
    owners: zbus::proxy::OwnerChangedStream<'static>,
}

impl Signals {
    /// Subscribes to the three signals, within one call's deadline (they are
    /// one step of making the connection, as its handshake is).
    async fn subscribe(proxy: &NotificationsProxy<'static>) -> Result<Self, CallError> {
        within("AddMatch", async {
            Ok(Self {
                actions: proxy.receive_action_invoked().await?,
                closes: proxy.receive_notification_closed().await?,
                owners: proxy.inner().receive_owner_changed().await?,
            })
        })
        .await
    }
}

/// A connection to one bus, with the server's capabilities and the listener
/// of its signals; the listener ends with the entry.
struct Entry {
    address: String,
    /// The bus's GUID: a [`Handle`] from another bus at the same address
    /// names a server that is gone.
    bus_guid: String,
    connection: zbus::Connection,
    caps: CapsCache,
    sent: Arc<Sent>,
    listener: tokio::task::JoinHandle<()>,
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.listener.abort();
    }
}

/// A failed call: the text for the log, whether it ran out of time, whether
/// the bus answered that the server has gone (the destination has no owner,
/// or it disconnected without answering), whether an answer came (an error,
/// or one that cannot be read) and whether that answer is a refusal (an
/// error that says the call was not carried out), whether the call has
/// an effect (`Notify`, `CloseNotification`): one that timed out may have
/// acted (a `Notify` may have been shown), so it is never made again; and
/// whether it was not made at all ([`Tries::admit`]).
#[derive(Clone)]
struct CallError {
    message: String,
    timed_out: bool,
    gone: bool,
    answered: bool,
    refused: bool,
    effect: bool,
    not_tried: bool,
}

/// The error answers that say a call was not carried out: the bus did not
/// deliver it, or the server has no such method, object or interface, or
/// did not take its arguments. A `Notify` answered so was not shown.
const REFUSALS: &[&str] = &[
    "org.freedesktop.DBus.Error.AccessDenied",
    "org.freedesktop.DBus.Error.LimitsExceeded",
    "org.freedesktop.DBus.Error.UnknownMethod",
    "org.freedesktop.DBus.Error.UnknownInterface",
    "org.freedesktop.DBus.Error.UnknownObject",
    "org.freedesktop.DBus.Error.InvalidArgs",
    "org.freedesktop.DBus.Error.InvalidSignature",
    "org.freedesktop.DBus.Error.NotSupported",
];

impl CallError {
    fn new(what: &str, error: impl std::fmt::Display) -> Self {
        Self {
            message: format!("{what}: {error}"),
            timed_out: false,
            gone: false,
            answered: false,
            refused: false,
            effect: false,
            not_tried: false,
        }
    }

    fn timeout(what: &str) -> Self {
        Self {
            message: format!("{what}: no answer within {} s", BUS_TIMEOUT.as_secs()),
            timed_out: true,
            ..Self::new(what, "")
        }
    }

    /// An answer that cannot be read: the server acted on the call.
    fn unreadable(what: &str, error: impl std::fmt::Display) -> Self {
        Self {
            answered: true,
            ..Self::new(what, error)
        }
    }

    /// A call that failed with `error`. Every timeout counts as one: the
    /// connection's method timeout ([`BUS_TIMEOUT`], `bus::connect`), which
    /// ends a call that gets no answer before [`within`] does, and the
    /// timeout errors `Timeout` and `TimedOut`. The server has gone when the
    /// bus answers that the name has no owner (`ServiceUnknown`,
    /// `NameHasNoOwner`) or that the server disconnected without answering
    /// (`NoReply`): the method timeout ends every wait long before the bus
    /// would give up on an answer itself, so `NoReply` comes from a server
    /// that left while the call waited (D148). Every error answer is an
    /// answer; one in [`REFUSALS`] is a refusal.
    fn call(what: &str, error: zbus::Error) -> Self {
        if let zbus::Error::InputOutput(io) = &error
            && io.kind() == std::io::ErrorKind::TimedOut
        {
            return Self::timeout(what);
        }
        let name = match &error {
            zbus::Error::MethodError(name, _, _) => Some(name.to_string()),
            zbus::Error::FDO(error) => Some(zbus::DBusError::name(&**error).to_string()),
            _ => None,
        };
        let timed_out = matches!(
            name.as_deref(),
            Some("org.freedesktop.DBus.Error.Timeout" | "org.freedesktop.DBus.Error.TimedOut")
        );
        let gone = matches!(
            name.as_deref(),
            Some(
                "org.freedesktop.DBus.Error.ServiceUnknown"
                    | "org.freedesktop.DBus.Error.NameHasNoOwner"
                    | "org.freedesktop.DBus.Error.NoReply"
            )
        );
        Self {
            timed_out,
            gone,
            answered: name.is_some(),
            refused: name.as_deref().is_some_and(|name| REFUSALS.contains(&name)),
            ..Self::new(what, error)
        }
    }

    /// A `Notify` that [`Tries::admit`] did not let go out: it was not
    /// made, so it says nothing about the connection or the server. The text
    /// is the last `Notify`'s, when there was one.
    fn not_tried(last: Option<&CallError>) -> Self {
        let message = last.map_or_else(
            || "Notify: not started: its wait would end after the send's deadline".to_owned(),
            |last| last.message.clone(),
        );
        Self {
            message,
            not_tried: true,
            ..Self::new("Notify", "")
        }
    }

    /// The error of a call with an effect (`Notify`, `CloseNotification`).
    fn with_effect(self) -> Self {
        Self {
            effect: true,
            ..self
        }
    }

    /// Whether the call may be made again: not when one with an effect timed
    /// out (it may have acted). A timed-out `GetCapabilities` may be.
    fn may_repeat(&self) -> bool {
        !(self.timed_out && self.effect)
    }

    /// Whether a `Notify` that failed so may have been shown: it timed out,
    /// or an answer came that is neither a refusal nor the bus's word that
    /// the server has gone (D148, review round 5).
    fn may_have_shown(&self) -> bool {
        self.timed_out || (self.answered && !self.gone && !self.refused)
    }

    /// Whether the failure may lie in the connection, so that it is dropped
    /// (and the call made on a new one, where allowed): the call was made
    /// and no answer came (an I/O error, a closed socket, a timeout). An
    /// answer, the server's or the bus's (a refusal, `Failed`, the server
    /// has gone, one that cannot be read), comes over a working connection,
    /// and a call not made says nothing about it: the connection, and with
    /// it the listener of the notifications already shown, stays (D148).
    fn broken(&self) -> bool {
        !self.answered && !self.not_tried
    }
}

/// How long one call may take in all ([`within`]).
const CALL_DEADLINE: Duration = BUS_TIMEOUT.saturating_add(Duration::from_millis(500));

/// The `Notify` calls of one send, across its connections and the servers it
/// is handed to (D148, review round 5): two at most, never two to one server
/// (its bus's GUID and unique name), none after one that may have been
/// shown ([`CallError::may_have_shown`]), and none whose wait
/// ([`CALL_DEADLINE`]) could end after the send's deadline, so the last one
/// is answered or given up before the deadline, and none is cut off by it.
struct Tries {
    deadline: Instant,
    servers: Vec<Server>,
    /// The last `Notify`'s error.
    last: Option<CallError>,
    /// Whether a `Notify` may have been shown.
    shown: bool,
}

impl Tries {
    const MAX: usize = 2;

    fn new(deadline: Instant) -> Self {
        Self {
            deadline,
            servers: Vec::new(),
            last: None,
            shown: false,
        }
    }

    /// Whether a `Notify` may still go out, to a server not tried yet.
    fn open(&self) -> bool {
        !self.shown
            && self.servers.len() < Self::MAX
            && Instant::now() + CALL_DEADLINE < self.deadline
    }

    /// Whether a `Notify` may go to `server` now: if so, when its wait ends
    /// ([`within_until`]), before the send's deadline; if not, the error that
    /// ends the send, marked as not tried ([`CallError::not_tried`]).
    fn admit(&self, server: &Server) -> Result<Instant, CallError> {
        let end = Instant::now() + CALL_DEADLINE;
        if !self.shown
            && self.servers.len() < Self::MAX
            && end < self.deadline
            && !self.servers.contains(server)
        {
            return Ok(end);
        }
        Err(CallError::not_tried(self.last.as_ref()))
    }

    /// A `Notify` to `server` failed with `error`.
    fn failed(&mut self, server: Server, error: &CallError) {
        self.servers.push(server);
        self.shown |= error.may_have_shown();
        self.last = Some(error.clone());
    }
}

/// `call`, within the deadline: the connection's method timeout
/// ([`BUS_TIMEOUT`]) bounds the wait for the answer and usually ends a call
/// first; this one, 0.5 s later, also covers a call whose sending stalls.
/// Both count as a timeout ([`CallError::call`]).
async fn within<T>(
    what: &str,
    call: impl std::future::Future<Output = zbus::Result<T>>,
) -> Result<T, CallError> {
    within_until(what, Instant::now() + CALL_DEADLINE, call).await
}

/// [`within`], ending at `end`: a `Notify`'s end is the one [`Tries::admit`]
/// checked against the send's deadline, so that deadline, which ends the
/// send's task, never cuts off a `Notify` already sent (when both fall on
/// one timer tick, this one is polled first).
async fn within_until<T>(
    what: &str,
    end: Instant,
    call: impl std::future::Future<Output = zbus::Result<T>>,
) -> Result<T, CallError> {
    match tokio::time::timeout_at(end.into(), call).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(CallError::call(what, error)),
        Err(_) => Err(CallError::timeout(what)),
    }
}

impl Entry {
    /// The server that owns the name, by its unique name, and its
    /// capabilities: asked once, and again after the service changed owner
    /// ([`listen`] forgets them), so that a server that reads markup never
    /// gets a body escaped for one that did not (M6.5 V-4). Asked of the
    /// well-known name, so D-Bus starts a server that is not running; the
    /// answer's sender is the server the capabilities belong to, and the calls
    /// that use them go to it alone (D148), whenever the owner changes. An
    /// answer that overtook an owner change [`listen`] saw already is used
    /// (for its own server) but not kept.
    async fn server(&self) -> Result<(String, Caps), CallError> {
        if let Some(answered) = self.caps.lock().answered.clone() {
            return Ok(answered);
        }
        let reply = within(
            "GetCapabilities",
            self.connection
                .call_method(Some(NAME), PATH, Some(INTERFACE), "GetCapabilities", &()),
        )
        .await?;
        let name = reply
            .header()
            .sender()
            .map(ToString::to_string)
            .ok_or_else(|| {
                CallError::unreadable("GetCapabilities", "an answer without a sender")
            })?;
        let caps: Vec<String> = reply
            .body()
            .deserialize()
            .map_err(|error| CallError::unreadable("GetCapabilities", error))?;
        let caps = Caps {
            actions: caps.iter().any(|cap| cap == "actions"),
            markup: caps.iter().any(|cap| cap == "body-markup"),
        };
        let mut state = self.caps.lock();
        if state
            .owner
            .as_ref()
            .is_none_or(|owner| owner.as_deref() == Some(name.as_str()))
        {
            state.answered = Some((name.clone(), caps));
        }
        Ok((name, caps))
    }

    /// The server's capabilities ([`Entry::server`]).
    async fn caps(&self) -> Result<Caps, CallError> {
        Ok(self.server().await?.1)
    }

    /// Forgets `server`'s capabilities, if they are still the ones kept.
    fn forget(&self, server: &str) {
        let mut state = self.caps.lock();
        if state
            .answered
            .as_ref()
            .is_some_and(|(name, _)| name == server)
        {
            state.answered = None;
        }
    }

    fn server_id(&self, name: &str) -> Server {
        Server {
            bus_guid: self.bus_guid.clone(),
            name: name.to_owned(),
        }
    }

    /// Sends `notification` to the server that owns the name, by its unique
    /// name: a server that has gone since its capabilities were asked fails
    /// the call, and no other gets it (D148). After a `Notify` that cannot
    /// have been shown (the server has gone, or refused it), the owner is
    /// asked once more and, if it is another server, the send goes to it, as
    /// far as `tries` allows (two `Notify` calls in all, never two to one
    /// server, none after one that may have been shown: it timed out, or the
    /// server answered); if the same server answers, the send fails, not
    /// tried. A `Notify` that failed with the connection ([`CallError::broken`])
    /// ends this connection's part: its error is the send's, and the caller
    /// goes on on a new connection, if at all.
    async fn send(
        &self,
        notification: &Notification,
        tries: &mut Tries,
    ) -> Result<(Server, u32), CallError> {
        loop {
            let (name, caps) = self.server().await?;
            let server = self.server_id(&name);
            let end = tries.admit(&server)?;
            match self.notify(&name, caps, notification, end).await {
                Ok(id) => return Ok((server, id)),
                Err(error) => {
                    tries.failed(server, &error);
                    if !tries.open() || error.broken() {
                        return Err(error);
                    }
                    self.forget(&name);
                }
            }
        }
    }

    /// `Notify` to `server` (a unique name), with `caps`, its capabilities;
    /// its wait ends at `end` ([`Tries::admit`]).
    async fn notify(
        &self,
        server: &str,
        caps: Caps,
        notification: &Notification,
        end: Instant,
    ) -> Result<u32, CallError> {
        let body = if caps.markup {
            escape_markup(&notification.body)
        } else {
            notification.body.clone()
        };
        let actions: Vec<&str> = if caps.actions {
            notification
                .actions
                .iter()
                .flat_map(|(key, label)| [key.as_str(), label.as_str()])
                .collect()
        } else {
            Vec::new()
        };
        // An id is replaced only on the server that gave it.
        let replaces = notification
            .replaces
            .as_ref()
            .filter(|handle| handle.bus == self.address && handle.server == self.server_id(server))
            .map_or(0, |handle| handle.id);
        let hints: HashMap<&str, zbus::zvariant::Value<'_>> = HashMap::new();
        let reply = within_until(
            "Notify",
            end,
            self.connection.call_method(
                Some(server),
                PATH,
                Some(INTERFACE),
                "Notify",
                &(
                    "PdMount",
                    replaces,
                    "",
                    notification.summary.as_str(),
                    body.as_str(),
                    actions,
                    hints,
                    notification.expire_ms,
                ),
            ),
        )
        .await
        .map_err(CallError::with_effect)?;
        let id: u32 = reply
            .body()
            .deserialize()
            .map_err(|error| CallError::unreadable("Notify", error).with_effect())?;
        self.sent.add(server, id);
        Ok(id)
    }
}

/// The connections, by bus address.
static ENTRIES: LazyLock<tokio::sync::Mutex<HashMap<String, Arc<Entry>>>> =
    LazyLock::new(|| tokio::sync::Mutex::new(HashMap::new()));

/// The runtime the connections and their listeners live on: the callers'
/// runtimes come and go (a blocking helper's lasts one call), a connection
/// must not.
fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("pdmount-notify")
            .enable_all()
            .build()
            .expect("the notification runtime")
    })
}

/// Runs `future` on [`runtime`] and waits for it from any runtime.
async fn on_runtime<T: Send + 'static>(
    future: impl std::future::Future<Output = T> + Send + 'static,
) -> Option<T> {
    runtime().spawn(future).await.ok()
}

/// The connection to `address`, made if there is none: with `true` when it
/// is new. A bus that is not this user's is refused (`bus::connect`). The
/// connection is made outside the lock (it may take the 2 s deadline twice),
/// so calls on other buses do not wait behind a bus that does not answer;
/// when two callers make one at once, the first kept wins. A new connection
/// is returned only once its signals are subscribed (D148): a server that
/// replaces this one right after the first call still clears its
/// capabilities. A connection that zbus knows to be closed (the bus
/// disconnected this client, or zbus's reader ended on a message it could
/// not read) is forgotten and made again before a call is made on it:
/// a `Notify` on it would fail unwritten and still count as the server's
/// try (review round 7).
async fn entry_for(address: &str) -> Result<(Arc<Entry>, bool), String> {
    {
        let mut entries = ENTRIES.lock().await;
        match entries.get(address) {
            Some(entry) if entry.connection.is_closed() => {
                entries.remove(address);
            }
            Some(entry) => return Ok((entry.clone(), false)),
            None => {}
        }
    }
    let connection = crate::session::bus::connect(address).await?;
    let proxy = NotificationsProxy::builder(&connection)
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
        .map_err(|error| format!("cannot use the notification interface on {address}: {error}"))?;
    let signals = Signals::subscribe(&proxy).await.map_err(|error| {
        format!(
            "cannot listen for notification signals on {address}: {}",
            error.message
        )
    })?;
    let mut entries = ENTRIES.lock().await;
    if let Some(entry) = entries.get(address)
        && !entry.connection.is_closed()
    {
        // Made by another caller meanwhile, and not closed since: as new as
        // this one.
        return Ok((entry.clone(), true));
    }
    let sent = Arc::new(Sent::default());
    let caps = CapsCache::default();
    let bus_guid = connection.server_guid().to_string();
    let listener = tokio::spawn(listen(
        address.to_owned(),
        bus_guid.clone(),
        signals,
        sent.clone(),
        caps.clone(),
    ));
    let entry = Arc::new(Entry {
        address: address.to_owned(),
        bus_guid,
        connection,
        caps,
        sent,
        listener,
    });
    entries.insert(address.to_owned(), entry.clone());
    Ok((entry, true))
}

/// Forgets `entry`, if it is still the connection to its bus: the next call
/// connects again.
async fn drop_entry(entry: &Arc<Entry>) {
    let mut entries = ENTRIES.lock().await;
    if entries
        .get(&entry.address)
        .is_some_and(|current| Arc::ptr_eq(current, entry))
    {
        entries.remove(&entry.address);
    }
}

/// Passes `ActionInvoked` and `NotificationClosed` of this process's
/// notifications on to [`subscribe`]'s receivers, when the server that sent
/// the signal is the one the notification went to, and forgets the server's
/// capabilities when the service changes owner, until the entry is dropped
/// or the connection ends. `signals` are subscribed by [`entry_for`] before
/// the entry is used.
async fn listen(
    address: String,
    bus_guid: String,
    signals: Signals,
    sent: Arc<Sent>,
    caps: CapsCache,
) {
    let Signals {
        mut actions,
        mut closes,
        mut owners,
    } = signals;
    let handle = |sender: &str, id: u32| Handle {
        bus: address.clone(),
        id,
        server: Server {
            bus_guid: bus_guid.clone(),
            name: sender.to_owned(),
        },
    };
    loop {
        tokio::select! {
            Some(owner) = owners.next() => {
                let mut state = caps.lock();
                state.answered = None;
                state.owner = Some(owner.map(|owner| owner.to_string()));
            }
            Some(signal) = actions.next() => {
                let sender = signal.message().header().sender().map(ToString::to_string);
                if let (Ok(args), Some(sender)) = (signal.args(), sender)
                    && sent.has(&sender, *args.id())
                {
                    let handle = handle(&sender, *args.id());
                    let _ = EVENTS.send(Event::Action { handle, key: args.action_key().clone() });
                }
            }
            Some(signal) = closes.next() => {
                let sender = signal.message().header().sender().map(ToString::to_string);
                if let (Ok(args), Some(sender)) = (signal.args(), sender)
                    && sent.has(&sender, *args.id())
                {
                    let handle = handle(&sender, *args.id());
                    sent.forget(&sender, *args.id());
                    let _ = EVENTS.send(Event::Closed { handle, reason: *args.reason() });
                }
            }
            else => break,
        }
    }
}

/// Whether the last send failed: the first failure after a success is logged
/// at INFO, the following ones at debug level, so a desktop without a
/// notification server does not fill the log.
static FAILING: AtomicBool = AtomicBool::new(false);

fn failed(error: &str) {
    if FAILING.swap(true, Ordering::Relaxed) {
        tracing::debug!(error, "notification not sent");
    } else {
        tracing::info!(
            error,
            "notifications cannot be sent (logged once until one goes out)"
        );
    }
}

fn succeeded() {
    if FAILING.swap(false, Ordering::Relaxed) {
        tracing::info!("notifications are going out again");
    }
}

/// The bus the next notification goes to (D102 amended): the attached one or
/// the process's own; `None` without a bus or a server on either.
async fn target() -> Option<String> {
    match crate::session::bus::route(Service::Notifications).await {
        Route::Attached(address) => Some(address),
        Route::Own | Route::Default => crate::session::bus::own_address(),
        Route::None => None,
    }
}

/// After a failure on `address`: the next call chooses its bus afresh, and a
/// failure on the attached bus checks whether that bus is gone (logout).
async fn after_failure(address: &str) {
    crate::session::bus::invalidate();
    if crate::session::bus::attached().as_deref() == Some(address) {
        crate::session::bus::drop_if_gone_async(address).await;
    }
}

/// [`send_to_until`] on the notification runtime: a connection that has been
/// idle may be stale, so a failure of the connection on an old one
/// ([`CallError::broken`]: no answer came) drops it and is tried once more on
/// a new one (a timed-out `GetCapabilities` too: a server that D-Bus starts
/// may take longer than one call's deadline), within the limits of one send
/// ([`Tries`], one for all its connections): not after a `Notify` that may
/// have been shown, which fails the send. An answer (a refusal, `Failed`, the
/// server has gone) or a `Notify` not tried fails the send and keeps the
/// connection, whose listener passes on the signals about the notifications
/// already shown.
async fn send_to_inner(
    address: String,
    notification: Notification,
    deadline: Instant,
) -> Result<Handle, String> {
    let mut tries = Tries::new(deadline);
    for _ in 0..2 {
        let (entry, fresh) = entry_for(&address).await?;
        match entry.send(&notification, &mut tries).await {
            Ok((server, id)) => {
                return Ok(Handle {
                    bus: address,
                    id,
                    server,
                });
            }
            Err(error) => {
                if !error.broken() {
                    return Err(error.message);
                }
                drop_entry(&entry).await;
                if fresh || !error.may_repeat() || !tries.open() {
                    return Err(error.message);
                }
            }
        }
    }
    Err("the connection failed twice".to_owned())
}

/// Sends `notification` on `address` (a test names its private bus), within
/// [`SENT_TIMEOUT`].
pub(crate) async fn send_to(address: &str, notification: &Notification) -> Result<Handle, String> {
    send_to_until(address, notification, Instant::now() + SENT_TIMEOUT).await
}

/// Sends `notification` on `address`; the send ends at `deadline`, on the
/// notification runtime too, and starts no `Notify` that could still wait
/// then ([`Tries`]): after an `Err`, no `Notify` of this send goes out.
pub(crate) async fn send_to_until(
    address: &str,
    notification: &Notification,
    deadline: Instant,
) -> Result<Handle, String> {
    let (address, notification) = (address.to_owned(), notification.clone());
    let result = on_runtime(async move {
        let sending = send_to_inner(address.clone(), notification, deadline);
        let result = tokio::time::timeout_at(deadline.into(), sending)
            .await
            .unwrap_or_else(|_| Err("not sent before the send's deadline".to_owned()));
        if result.is_err() {
            after_failure(&address).await;
        }
        result
    })
    .await
    .unwrap_or_else(|| Err("the notification task ended".to_owned()));
    match &result {
        Ok(_) => succeeded(),
        Err(error) => failed(error),
    }
    result
}

/// Sends a notification on the bus notifications are routed to, within
/// [`SENT_TIMEOUT`]; its handle, or `None` when there is no bus, no server,
/// or it did not answer in time (the failure is logged once).
pub async fn send(notification: &Notification) -> Option<Handle> {
    send_until(notification, Instant::now() + SENT_TIMEOUT).await
}

/// [`send`], ending at `deadline` ([`send_to_until`]).
async fn send_until(notification: &Notification, deadline: Instant) -> Option<Handle> {
    let notification = notification.clone();
    on_runtime(async move {
        let address = tokio::time::timeout_at(deadline.into(), target())
            .await
            .ok()??;
        send_to_until(&address, &notification, deadline).await.ok()
    })
    .await?
}

/// Closes a notification (`CloseNotification`) on the server it was sent to,
/// by its unique name (D148): ids belong to one server, and another one's
/// id may be another program's notification. False when that bus or its
/// server did not answer. A server that no longer knows the id is not an
/// error, nor one that has gone (from the bus, also while the call waited,
/// or with its bus, when the address is the next login's bus): its
/// notifications went with it. A failure of an old connection (no answer
/// came, [`CallError::broken`]) is tried once more on a new one, as a send
/// is; a timeout is not, and is false; an error answer is false and keeps
/// the connection.
pub async fn close(handle: &Handle) -> bool {
    let handle = handle.clone();
    on_runtime(async move {
        for _ in 0..2 {
            let (entry, fresh) = entry_for(&handle.bus).await.ok()?;
            if entry.bus_guid != handle.server.bus_guid {
                return Some(());
            }
            match within(
                "CloseNotification",
                entry.connection.call_method(
                    Some(handle.server.name.as_str()),
                    PATH,
                    Some(INTERFACE),
                    "CloseNotification",
                    &(handle.id,),
                ),
            )
            .await
            .map_err(CallError::with_effect)
            {
                Ok(_) => return Some(()),
                Err(error) if error.gone => return Some(()),
                Err(error) => {
                    tracing::debug!(error = error.message, "notification not closed");
                    if !error.broken() {
                        return None;
                    }
                    drop_entry(&entry).await;
                    if fresh || !error.may_repeat() {
                        return None;
                    }
                }
            }
        }
        None
    })
    .await
    .flatten()
    .is_some()
}

/// The capabilities of the notification server on `address`, asked once per
/// connection and server. A failure of the connection drops it
/// ([`CallError::broken`]).
pub(crate) async fn capabilities_on(address: &str) -> Option<Caps> {
    let address = address.to_owned();
    on_runtime(async move {
        let (entry, _) = entry_for(&address).await.ok()?;
        match entry.caps().await {
            Ok(caps) => Some(caps),
            Err(error) => {
                tracing::debug!(error = error.message, "cannot ask the notification server");
                if error.broken() {
                    drop_entry(&entry).await;
                }
                None
            }
        }
    })
    .await
    .flatten()
}

/// The capabilities of the server notifications go to now; `None` without a
/// bus or server.
pub async fn capabilities() -> Option<Caps> {
    on_runtime(async move { capabilities_on(&target().await?).await })
        .await
        .flatten()
}

// ---- The callers' entry points -----------------------------------------------------

/// Whether a bus exists to send on, the attached one or the process's own.
fn available() -> bool {
    crate::session::bus::attached().is_some() || crate::session::bus::own_address().is_some()
}

/// Whether a notification would reach a desktop now: a bus with a
/// notification server that owns or can start its name, the attached one or
/// the process's own (D102 amended, D106).
pub async fn deliverable() -> bool {
    match crate::session::bus::route(Service::Notifications).await {
        Route::Attached(_) | Route::Own => true,
        Route::None => false,
        Route::Default => match crate::session::bus::own_address() {
            Some(own) => crate::session::bus::has_notification_server(&own).await,
            None => false,
        },
    }
}

/// Notifications waiting for [`desktop`]'s sender: sent in order, so that
/// "uploading" comes before "uploaded".
fn queue() -> &'static tokio::sync::mpsc::Sender<(String, String)> {
    static QUEUE: OnceLock<tokio::sync::mpsc::Sender<(String, String)>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let (sender, mut receiver) = tokio::sync::mpsc::channel::<(String, String)>(64);
        runtime().spawn(async move {
            while let Some((summary, body)) = receiver.recv().await {
                if let Some(address) = target().await {
                    let _ = send_to(&address, &Notification::new(summary, body)).await;
                }
            }
        });
        sender
    })
}

/// Shows a notification without waiting for it: queued for a task of the
/// notification runtime. Never fails; with no bus, nothing is queued.
pub fn desktop(summary: &str, body: &str) {
    if !available() {
        return;
    }
    // Full: the server is not answering; this one is dropped.
    let _ = queue().try_send((summary.to_owned(), body.to_owned()));
}

/// Like [`desktop`], but waits, at most [`SENT_TIMEOUT`] (and [`SENT_GRACE`]),
/// and says whether the server took the notification: false when there is
/// no bus or server, it failed, or it did not answer in time. False means it
/// is not shown, unless a `Notify` got no answer in time (its server may
/// show it, also later), its server left without answering, or it failed
/// by an I/O error (it may have reached a server that keeps running; D148,
/// review rounds 5 and 6). The send ends at its deadline on the
/// notification runtime too, so nothing else of it goes out after this
/// returned. M5.2: a follow-up is sent only if the first notification went
/// out.
pub async fn desktop_sent(summary: &str, body: &str) -> bool {
    if !available() {
        return false;
    }
    let notification = Notification::new(summary, body);
    let deadline = Instant::now() + SENT_TIMEOUT;
    let sending = send_until(&notification, deadline);
    let sent = tokio::time::timeout_at((deadline + SENT_GRACE).into(), sending).await;
    matches!(sent, Ok(Some(_)))
}

/// How long one send takes at most ([`send`], [`desktop_sent`]): a hung
/// session bus must not hold up the caller, or the daemon's exit. A server
/// that D-Bus starts on the first call may need longer than one call's
/// deadline.
const SENT_TIMEOUT: Duration = Duration::from_secs(10);

/// How much longer than the send [`desktop_sent`] waits for it, so that a
/// send that ended by its deadline is always seen; only a notification
/// runtime that cannot run for that long leaves its result behind.
const SENT_GRACE: Duration = Duration::from_secs(1);

#[cfg(test)]
mod tests;
