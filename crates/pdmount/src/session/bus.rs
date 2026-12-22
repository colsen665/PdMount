//! The desktop's session bus, handed to the daemon by `pdmount session
//! attach` at each desktop login (docs/design/12-authentication-session.md §12.3, docs/design/14-cli-socket-operations.md §14.4, D102).
//!
//! A service started by OpenRC runs on the user bus at
//! `$XDG_RUNTIME_DIR/bus`, while a desktop started by a display manager may
//! run a bus of its own (`dbus-launch`) with the keyring and the notification
//! server on it. The daemon keeps the address it was given: the notification
//! client (`notify/client.rs`) connects to it, and the keyring helper runs with it in
//! its environment; the daemon's own environment never changes (setting a variable in a threaded process is
//! unsound). A call that fails on the kept bus checks whether the bus is still
//! there and, if not, drops the address: until the next attach, the daemon's
//! own bus is used again.
//!
//! Every connection the daemon makes checks that the bus is run by this user
//! (the socket peer's uid), and the kept address is checked so again just
//! before each child runs with it (`attached_verified`): once the desktop's
//! bus has exited, another local user could listen at its address.
//!
//! With an address kept, the bus is chosen per service ([`route`], D102
//! amended): the keyring and the notification server may run on different
//! buses (a keyring that PAM started on the service's bus, a notification
//! server that the window manager started on the desktop's).
//!
//! Without an attached address, a process chooses the keyring's bus between
//! its own and the service's, `$XDG_RUNTIME_DIR/bus`, when that one is
//! another bus ([`keyring_buses`], D102 amended 2026-11-14): a command run
//! in a desktop terminal whose bus only has a gnome-keyring that never
//! answers still reaches the one PAM started on the service's bus.
//!
//! # Module map
//!
//! - `tests`: unit tests.

use std::time::{Duration, Instant};
use zbus::fdo::DBusProxy;

/// Connecting to a bus and each call on it (D102: 2 s).
pub const BUS_TIMEOUT: Duration = Duration::from_secs(2);
/// Longest address `session attach` sends.
const MAX_ADDRESS: usize = 1024;

/// The attached address, set by the control handler; `None`: the daemon's own
/// bus.
static ATTACHED: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);

/// A generation counter, raised when the attached address changes (an
/// attach, a drop): every watcher of the notification service looks again
/// at once (M6.3), however many there are.
static ATTACH_CHANGES: std::sync::LazyLock<tokio::sync::watch::Sender<u64>> =
    std::sync::LazyLock::new(|| tokio::sync::watch::channel(0).0);

/// A receiver whose `changed()` resolves after the attached address changed
/// since it last looked: kept across waits, so a change between two waits is
/// not lost.
pub fn attach_changes() -> tokio::sync::watch::Receiver<u64> {
    ATTACH_CHANGES.subscribe()
}

fn attach_changed() {
    ATTACH_CHANGES.send_modify(|generation| *generation = generation.wrapping_add(1));
}

/// The kept address of the desktop's bus, if one is attached.
pub fn attached() -> Option<String> {
    ATTACHED.lock().clone()
}

/// Keeps `address` (`None`: back to the daemon's own bus, and the saved
/// attach is removed). The services are looked up again. The saved attach
/// is not written: [`keep`] does that for an attach.
pub fn set_attached(address: Option<String>) {
    let mut attached = ATTACHED.lock();
    if address.is_none() {
        unsave();
    }
    *attached = address;
    drop(attached);
    invalidate();
    attach_changed();
}

/// An attach that keeps `address`: also saved, with the checked `display`,
/// for the next daemon's start (D102 amended). Written under the lock, so a
/// drop of the same address that races with it removes the file after it.
pub fn keep(address: String, display: &Display) {
    let mut attached = ATTACHED.lock();
    if let Some(path) = SAVED_FILE.lock().clone() {
        let saved = Saved {
            address: address.clone(),
            display: display.clone(),
        };
        if let Err(error) = write_saved(&path, &saved) {
            tracing::warn!(
                error = format!("{error:#}"),
                "cannot save the attach for the next start"
            );
        }
    }
    *attached = Some(address);
    drop(attached);
    invalidate();
    attach_changed();
}

/// Drops `address` if it is still the attached one; whether it was. The
/// saved attach goes with it, and so does its display: the session it
/// belonged to has ended, so a program started for the desktop gets the
/// daemon's own until the next attach.
fn detach(address: &str) -> bool {
    let mut attached = ATTACHED.lock();
    if attached.as_deref() == Some(address) {
        *attached = None;
        unsave();
        *DESKTOP_DISPLAY.lock() = None;
        drop(attached);
        invalidate();
        attach_changed();
        true
    } else {
        false
    }
}

/// The process's own session bus, from its environment.
pub fn own_address() -> Option<String> {
    std::env::var("DBUS_SESSION_BUS_ADDRESS")
        .ok()
        .filter(|address| !address.is_empty())
}

/// Accepts only a single `unix:path=` or `unix:abstract=` address (with an
/// optional `guid=`): a bus on this machine. Other transports are refused,
/// `unixexec:` above all, which would make the daemon run a program.
pub fn validate(address: &str) -> Result<(), String> {
    if address.is_empty() {
        return Err("the bus address is empty".into());
    }
    if address.len() > MAX_ADDRESS {
        return Err(format!(
            "the bus address is longer than {MAX_ADDRESS} bytes"
        ));
    }
    if address
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == ';')
    {
        return Err(
            "the bus address holds a control character, a space or more than one address".into(),
        );
    }
    let Some(pairs) = address.strip_prefix("unix:") else {
        return Err(format!(
            "only unix:path= and unix:abstract= addresses are accepted, not {address}"
        ));
    };
    let mut socket = None;
    for pair in pairs.split(',') {
        let Some((key, value)) = pair.split_once('=') else {
            return Err(format!("malformed bus address {address}"));
        };
        match key {
            "path" | "abstract" if socket.is_some() => {
                return Err(format!("the bus address {address} names two sockets"));
            }
            "path" if value.starts_with('/') => socket = Some(key),
            "path" => return Err(format!("the socket path in {address} is not absolute")),
            "abstract" if !value.is_empty() => socket = Some(key),
            "guid" => {}
            _ => {
                return Err(format!(
                    "only unix:path= and unix:abstract= addresses are accepted, not {address}"
                ));
            }
        }
    }
    if socket.is_none() {
        return Err(format!(
            "only unix:path= and unix:abstract= addresses are accepted, not {address}"
        ));
    }
    address
        .parse::<zbus::Address>()
        .map(drop)
        .map_err(|error| format!("malformed bus address {address}: {error}"))
}

/// Connects to the bus at `address`, and only to one this user runs: the
/// socket's peer (`SO_PEERCRED`, the process that listens on it) must have
/// this process's uid. A kept address can outlive its bus: after a logout
/// another local user may listen on the same abstract name or `/tmp` path,
/// and would then get the session JSON of a token save (D102).
pub(crate) async fn connect(address: &str) -> Result<zbus::Connection, String> {
    connect_with(address, BUS_TIMEOUT).await
}

/// [`connect`], with calls on the connection given `method_timeout` (a
/// service that D-Bus starts at the first call may need longer than 2 s).
pub(crate) async fn connect_with(
    address: &str,
    method_timeout: Duration,
) -> Result<zbus::Connection, String> {
    let builder = zbus::connection::Builder::address(address)
        .map_err(|error| format!("malformed bus address {address}: {error}"))?
        .method_timeout(method_timeout);
    let connection = match tokio::time::timeout(BUS_TIMEOUT, builder.build()).await {
        Ok(Ok(connection)) => connection,
        Ok(Err(error)) => return Err(format!("cannot connect to {address}: {error}")),
        Err(_) => {
            return Err(format!(
                "no answer from {address} within {} s",
                BUS_TIMEOUT.as_secs()
            ));
        }
    };
    let peer = match tokio::time::timeout(BUS_TIMEOUT, connection.peer_creds()).await {
        Ok(Ok(credentials)) => credentials.unix_user_id(),
        _ => None,
    };
    owned_by_us(address, peer, nix::unistd::geteuid().as_raw())?;
    Ok(connection)
}

/// Whether a bus whose socket peer has uid `peer` is this user's (`ours`).
fn owned_by_us(address: &str, peer: Option<u32>, ours: u32) -> Result<(), String> {
    match peer {
        Some(uid) if uid == ours => Ok(()),
        Some(uid) => Err(format!(
            "the bus at {address} is run by another user (uid {uid})"
        )),
        None => Err(format!("cannot tell which user runs the bus at {address}")),
    }
}

/// The bus's ID (`org.freedesktop.DBus.GetId`): two addresses name one bus
/// when their IDs are equal.
pub async fn id_of(address: &str) -> Result<String, String> {
    let connection = connect(address).await?;
    let id = async {
        DBusProxy::new(&connection)
            .await?
            .get_id()
            .await
            .map(|id| id.to_string())
    };
    match tokio::time::timeout(BUS_TIMEOUT, id).await {
        Ok(Ok(id)) => Ok(id),
        Ok(Err(error)) => Err(format!("the bus at {address} did not answer: {error}")),
        Err(_) => Err(format!(
            "no answer from {address} within {} s",
            BUS_TIMEOUT.as_secs()
        )),
    }
}

/// Runs `future` from code that is not async: on a thread of its own with
/// its own runtime, so it can be called from a runtime's thread as well.
fn block_on<T: Send + 'static>(
    future: impl std::future::Future<Output = T> + Send + 'static,
) -> Result<T, String> {
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map(|runtime| runtime.block_on(future))
            .map_err(|error| error.to_string())
    })
    .join()
    .map_err(|_| "the bus check panicked".to_owned())?
}

/// [`id_of`] from code that is not async.
fn id_of_blocking(address: &str) -> Result<String, String> {
    let address = address.to_owned();
    block_on(async move { id_of(&address).await })?
}

// ---- The bus of each service (D102 amended) ------------------------------------

/// A desktop service the daemon reaches over a session bus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    /// The Secret Service.
    Keyring,
    /// The notification server (`notify/client.rs`).
    Notifications,
}

impl Service {
    /// The well-known name the service owns on its bus.
    pub fn bus_name(self) -> &'static str {
        match self {
            Self::Keyring => "org.freedesktop.secrets",
            Self::Notifications => "org.freedesktop.Notifications",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Keyring => "the keyring",
            Self::Notifications => "notifications",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Keyring => 0,
            Self::Notifications => 1,
        }
    }
}

/// A service's name on one bus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameState {
    /// A process owns it and answers the calls.
    Owned,
    /// No owner, but D-Bus can start one (an activation file). On the wrong
    /// bus that start may never answer (D101), so an owner elsewhere wins.
    Activatable,
    Absent,
}

/// Which bus a service's calls go to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// The desktop's bus that `session attach` handed over.
    Attached,
    /// The process's own bus (its environment).
    Own,
    /// The service's bus (`$XDG_RUNTIME_DIR/bus`), for a process without an
    /// attached bus whose own bus is another one ([`keyring_buses`]).
    Service,
    /// Neither: the keyring is unavailable, no notification is sent.
    None,
}

impl Choice {
    /// How `status` and `session attach` name it.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Attached => "the desktop's bus",
            Self::Own => "the daemon's own bus",
            Self::Service => "the service's bus",
            Self::None => "none found",
        }
    }
}

/// The rule (D102 amended): the attached bus if the name is owned there,
/// else the own bus if owned there, else the attached bus if the name is
/// activatable there, else the own bus if activatable, else none. Owned
/// beats activatable, since an activatable service on the wrong bus may
/// never answer (D101). `None`: no such bus, or it could not be asked.
pub fn choose(attached: Option<NameState>, own: Option<NameState>) -> Choice {
    match prefer(attached, own) {
        Pick::First => Choice::Attached,
        Pick::Second => Choice::Own,
        Pick::Neither => Choice::None,
    }
}

/// The keyring's bus of a process without an attached bus (D102 amended
/// 2026-11-14): its own bus if the name is owned there, else the service's
/// bus if owned there, else the own bus if activatable, else the service's
/// bus if activatable, else none. `None`: no such bus (no second bus, or the
/// same bus as the own), or it could not be asked.
pub fn choose_without_attach(own: Option<NameState>, service: Option<NameState>) -> Choice {
    match prefer(own, service) {
        Pick::First => Choice::Own,
        Pick::Second => Choice::Service,
        Pick::Neither => Choice::None,
    }
}

/// Which of two buses: [`choose`] and [`choose_without_attach`] differ only
/// in which bus comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    First,
    Second,
    Neither,
}

/// Owned beats activatable; between equals, the first bus wins.
fn prefer(first: Option<NameState>, second: Option<NameState>) -> Pick {
    use NameState::{Activatable, Owned};
    match (first, second) {
        (Some(Owned), _) => Pick::First,
        (_, Some(Owned)) => Pick::Second,
        (Some(Activatable), _) => Pick::First,
        (_, Some(Activatable)) => Pick::Second,
        _ => Pick::Neither,
    }
}

/// Where a service's next call goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    /// No address attached: the process's own bus. The keyring's calls
    /// there are gated by [`state_on`] (D101, M5.16).
    Default,
    /// The attached bus, checked just now (`attached_verified`).
    Attached(String),
    /// The own bus, chosen over the attached one.
    Own,
    /// Neither bus has the service.
    None,
}

impl Route {
    /// The choice it stands for ([`Route::Default`] is the own bus).
    pub fn choice(&self) -> Choice {
        match self {
            Self::Default | Self::Own => Choice::Own,
            Self::Attached(_) => Choice::Attached,
            Self::None => Choice::None,
        }
    }
}

/// How long a name's state on a bus is kept: it saves the round trips of
/// each call, and a service that starts or stops is seen within this time.
const NAME_CACHE: Duration = Duration::from_secs(30);

/// `(address, name, state, when asked)`: a handful of entries at most.
type NameEntry = (String, &'static str, NameState, Instant);
static NAMES: parking_lot::Mutex<Vec<NameEntry>> = parking_lot::Mutex::new(Vec::new());

/// `(address, bus ID, when asked)`: the IDs that tell whether the service's
/// bus is another bus than the own ([`keyring_buses`]).
static IDS: parking_lot::Mutex<Vec<(String, String, Instant)>> =
    parking_lot::Mutex::new(Vec::new());

/// Forgets every cached name state and bus ID: after an attach, a drop, or
/// a call that failed on the bus it was routed to.
pub fn invalidate() {
    NAMES.lock().clear();
    IDS.lock().clear();
}

/// [`id_of`], cached for [`NAME_CACHE`] (only to compare buses: a check
/// before a child runs asks [`id_of`] itself).
async fn cached_id(address: &str) -> Result<String, String> {
    let cached = IDS
        .lock()
        .iter()
        .find(|(a, _, at)| a == address && at.elapsed() < NAME_CACHE)
        .map(|(_, id, _)| id.clone());
    if let Some(id) = cached {
        return Ok(id);
    }
    let id = id_of(address).await?;
    let mut ids = IDS.lock();
    ids.retain(|(a, _, _)| a != address);
    ids.push((address.to_owned(), id.clone(), Instant::now()));
    Ok(id)
}

/// Whether `name` is owned or activatable on the bus at `address`
/// (`NameHasOwner`, then `ListActivatableNames`), asked on a connection
/// that passed the user check ([`connect`]); cached for [`NAME_CACHE`]. An
/// error is a bus that is gone, silent or not this user's.
async fn name_state(address: &str, name: &'static str) -> Result<NameState, String> {
    let cached = NAMES
        .lock()
        .iter()
        .find(|(a, n, _, at)| a == address && *n == name && at.elapsed() < NAME_CACHE)
        .map(|(_, _, state, _)| *state);
    if let Some(state) = cached {
        return Ok(state);
    }
    let connection = connect(address).await?;
    let check = async {
        let proxy = DBusProxy::new(&connection).await?;
        let bus_name = zbus::names::BusName::try_from(name)?;
        if proxy.name_has_owner(bus_name).await? {
            return Ok::<_, zbus::Error>(NameState::Owned);
        }
        let activatable = proxy
            .list_activatable_names()
            .await?
            .iter()
            .any(|activatable| activatable.as_str() == name);
        Ok(if activatable {
            NameState::Activatable
        } else {
            NameState::Absent
        })
    };
    let state = match tokio::time::timeout(BUS_TIMEOUT, check).await {
        Ok(Ok(state)) => state,
        Ok(Err(error)) => return Err(format!("the bus at {address} did not answer: {error}")),
        Err(_) => {
            return Err(format!(
                "no answer from {address} within {} s",
                BUS_TIMEOUT.as_secs()
            ));
        }
    };
    let mut names = NAMES.lock();
    names.retain(|(a, n, _, _)| !(a == address && *n == name));
    names.push((address.to_owned(), name, state, Instant::now()));
    Ok(state)
}

/// The bus a process without an attached address reaches: its environment's
/// `DBUS_SESSION_BUS_ADDRESS`, else `$XDG_RUNTIME_DIR/bus` when that socket
/// exists (libdbus's own fallback on systems built for user sessions).
pub fn session_address() -> Option<String> {
    own_address().or_else(|| {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
        let socket = std::path::Path::new(&runtime).join("bus");
        let address = format!("unix:path={}", socket.display());
        (socket.exists() && validate(&address).is_ok()).then_some(address)
    })
}

/// The service's bus on OpenRC and systemd (D100, D102):
/// `unix:path=$XDG_RUNTIME_DIR/bus`, whether or not it exists; `None`
/// without a runtime directory or with a path the address check refuses.
pub fn service_address() -> Option<String> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|dir| !dir.is_empty())?;
    service_address_in(std::path::Path::new(&runtime))
}

/// [`service_address`] for the runtime directory `runtime`.
pub fn service_address_in(runtime: &std::path::Path) -> Option<String> {
    let address = format!("unix:path={}", runtime.join("bus").display());
    validate(&address).is_ok().then_some(address)
}

/// What a process's own session bus says about a service's name (D101).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnState {
    /// No address in the environment and no `$XDG_RUNTIME_DIR/bus`.
    NoBus,
    /// The bus did not answer within the limit, or is not this user's.
    Unreachable(String),
    State {
        address: String,
        state: NameState,
    },
}

/// [`OwnState`] of `service` on `address` (`None`: [`session_address`]),
/// within `limit` in all.
pub async fn state_on(address: Option<String>, service: Service, limit: Duration) -> OwnState {
    let Some(address) = address.or_else(session_address) else {
        return OwnState::NoBus;
    };
    match tokio::time::timeout(limit, name_state(&address, service.bus_name())).await {
        Ok(Ok(state)) => OwnState::State { address, state },
        Ok(Err(error)) => OwnState::Unreachable(error),
        Err(_) => OwnState::Unreachable(format!(
            "no answer from {address} within {} s",
            limit.as_secs()
        )),
    }
}

/// [`state_on`] the process's own bus, from code that is not async.
pub fn own_state_blocking(service: Service, limit: Duration) -> OwnState {
    block_on(state_on(None, service, limit)).unwrap_or_else(OwnState::Unreachable)
}

/// The service's bus as the second candidate for the keyring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecondBus {
    pub address: String,
    /// The Secret Service's name there, or why it could not be asked.
    pub state: Result<NameState, String>,
}

/// The keyring's buses of a process without an attached bus (D102 amended
/// 2026-11-14).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyringBuses {
    /// The process's own bus.
    pub own: OwnState,
    /// The service's bus, asked only when the own bus does not own the name
    /// and it is another bus (by bus ID, or the own bus cannot be asked).
    pub service: Option<SecondBus>,
    /// [`choose_without_attach`] over the two: `Own`, `Service` or `None`.
    pub choice: Choice,
}

/// The Secret Service's name on the own bus (`own`, `None`:
/// [`session_address`]) and, unless the own bus owns it, on the service's
/// bus at `service` when that is another bus; each bus within `limit`. The
/// answers are cached like [`name_state`]'s, so the next call chooses the
/// same bus without a round trip.
pub async fn keyring_buses(
    own: Option<String>,
    service: Option<String>,
    limit: Duration,
) -> KeyringBuses {
    let own_address = own.or_else(session_address);
    let own = state_on(own_address.clone(), Service::Keyring, limit).await;
    let own_name = match &own {
        OwnState::State { state, .. } => Some(*state),
        _ => None,
    };
    let second = match service {
        Some(service) if own_name != Some(NameState::Owned) => {
            let asked = second_bus(own_address.as_deref(), &service);
            match tokio::time::timeout(limit, asked).await {
                Ok(second) => second,
                Err(_) => Some(SecondBus {
                    state: Err(format!(
                        "no answer from {service} within {} s",
                        limit.as_secs()
                    )),
                    address: service,
                }),
            }
        }
        _ => None,
    };
    let choice = choose_without_attach(
        own_name,
        second.as_ref().and_then(|second| second.state.clone().ok()),
    );
    KeyringBuses {
        own,
        service: second,
        choice,
    }
}

/// The service's bus at `service` with its Secret Service's state, unless it
/// is the own bus at `own` (the same address, or the same bus ID) or its
/// socket file does not exist (no user bus on this system).
async fn second_bus(own: Option<&str>, service: &str) -> Option<SecondBus> {
    if own == Some(service) {
        return None;
    }
    if let Some(path) = service.strip_prefix("unix:path=")
        && !std::path::Path::new(path.split(',').next().unwrap_or(path)).exists()
    {
        return None;
    }
    let theirs = match cached_id(service).await {
        Ok(id) => id,
        Err(error) => {
            return Some(SecondBus {
                address: service.to_owned(),
                state: Err(error),
            });
        }
    };
    if let Some(own) = own
        && cached_id(own).await.ok().as_deref() == Some(theirs.as_str())
    {
        return None;
    }
    Some(SecondBus {
        address: service.to_owned(),
        state: name_state(service, Service::Keyring.bus_name()).await,
    })
}

/// [`keyring_buses`] of this process (its own bus, [`service_address`]),
/// from code that is not async. The choice is logged like [`route`]'s.
pub fn keyring_buses_blocking(limit: Duration) -> KeyringBuses {
    let buses = block_on(keyring_buses(None, service_address(), limit)).unwrap_or_else(|error| {
        KeyringBuses {
            own: OwnState::Unreachable(error),
            service: None,
            choice: Choice::None,
        }
    });
    let address = match buses.choice {
        Choice::Service => buses.service.as_ref().map(|second| second.address.clone()),
        _ => None,
    };
    // "None" is said by the caller's error (D101), not logged here.
    if buses.choice != Choice::None {
        record_choice(Service::Keyring, buses.choice, address);
    }
    buses
}

/// Whether the bus at `address` still answers as a bus of this user, just
/// before a keyring helper runs with it.
pub fn verify_blocking(address: &str) -> Result<(), String> {
    id_of_blocking(address).map(drop)
}

/// Where each service's name stands on the bus at `address`, as `doctor`
/// says it: "the Secret Service owned, notifications activatable".
pub async fn describe_names(address: &str) -> String {
    let mut parts = Vec::new();
    for service in [Service::Keyring, Service::Notifications] {
        let word = match state_on(Some(address.to_owned()), service, BUS_TIMEOUT * 2).await {
            OwnState::State { state, .. } => match state {
                NameState::Owned => "owned",
                NameState::Activatable => "activatable only",
                NameState::Absent => "absent",
            },
            _ => "not answered",
        };
        let title = match service {
            Service::Keyring => "the Secret Service",
            Service::Notifications => "notifications",
        };
        parts.push(format!("{title} {word}"));
    }
    parts.join(", ")
}

/// The `Exec` line of the D-Bus activation file for `name` in the first of
/// `dirs` that has one (`*.service` files with `Name=<name>`).
pub fn activation_command_in(name: &str, dirs: &[std::path::PathBuf]) -> Option<String> {
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<_> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == "service"))
            .collect();
        files.sort();
        for file in files {
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            let value = |key: &str| {
                text.lines()
                    .find_map(|line| {
                        line.trim()
                            .strip_prefix(key)?
                            .trim_start()
                            .strip_prefix('=')
                    })
                    .map(|value| value.trim().to_owned())
            };
            if value("Name").as_deref() == Some(name) {
                return value("Exec");
            }
        }
    }
    None
}

/// [`activation_command_in`] the standard service directories of the
/// session bus (`$XDG_DATA_HOME`, `$XDG_DATA_DIRS`, with `dbus-1/services`).
/// A bus with other directories (a private test bus) is not known here.
pub fn activation_command(name: &str) -> Option<String> {
    let home = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".local/share"))
        });
    let system = std::env::var_os("XDG_DATA_DIRS")
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let dirs: Vec<_> = home
        .into_iter()
        .chain(std::env::split_paths(&system))
        .map(|dir| dir.join("dbus-1/services"))
        .collect();
    activation_command_in(name, &dirs)
}

/// Whether a notification server owns its name on the bus, or can be
/// started there.
pub async fn has_notification_server(address: &str) -> bool {
    matches!(
        name_state(address, Service::Notifications.bus_name()).await,
        Ok(NameState::Owned | NameState::Activatable)
    )
}

/// The bus for `service`'s next call. Without an attached address, the
/// process's own bus ([`Route::Default`]). With one, [`choose`] over the
/// name's state on the attached bus and on the own bus (asked only when the
/// attached bus does not own it); an attached bus that cannot be asked is
/// dropped, and one that is chosen is checked again just before it is
/// returned. A change of the choice is logged at INFO.
pub async fn route(service: Service) -> Route {
    let route = choose_route(service).await;
    record(service, &route);
    route
}

async fn choose_route(service: Service) -> Route {
    let name = service.bus_name();
    let Some(address) = attached() else {
        return Route::Default;
    };
    let theirs = match name_state(&address, name).await {
        Ok(state) => state,
        Err(error) => {
            forget(&address, &error);
            return Route::Default;
        }
    };
    let own = if theirs == NameState::Owned {
        None
    } else {
        match own_address() {
            Some(own) => name_state(&own, name).await.ok(),
            None => None,
        }
    };
    match choose(Some(theirs), own) {
        // `choose` never names the service's bus.
        Choice::Own | Choice::Service => Route::Own,
        Choice::None => Route::None,
        Choice::Attached => match attached_verified().await {
            Some(address) => Route::Attached(address),
            // Dropped just now: the own bus, as without an attach.
            None => Route::Default,
        },
    }
}

/// [`route`] from code that is not async (on a thread of its own; a few
/// seconds at most).
pub fn route_blocking(service: Service) -> Route {
    block_on(route(service)).unwrap_or(Route::Default)
}

/// The last choice per service, as logged; the own bus at the start.
static CHOSEN: parking_lot::Mutex<[(Choice, Option<String>); 2]> =
    parking_lot::Mutex::new([(Choice::Own, None), (Choice::Own, None)]);

/// The last choice for `service`, without a D-Bus call (for `status`).
pub fn chosen(service: Service) -> Choice {
    CHOSEN.lock()[service.index()].0
}

/// `status`'s line while a desktop's bus is attached: where the keyring and
/// notifications went last. No D-Bus call.
pub fn status_text() -> Option<String> {
    attached()?;
    Some(format!(
        "desktop's bus attached; keyring: {}, notifications: {}",
        chosen(Service::Keyring).describe(),
        chosen(Service::Notifications).describe()
    ))
}

/// Logs a change of `service`'s bus at INFO.
fn record(service: Service, route: &Route) {
    let address = match route {
        Route::Attached(address) => Some(address.clone()),
        _ => None,
    };
    record_choice(service, route.choice(), address);
}

/// [`record`] of a choice, with the address of a bus other than the own.
fn record_choice(service: Service, choice: Choice, address: Option<String>) {
    let now = (choice, address);
    {
        let mut chosen = CHOSEN.lock();
        if chosen[service.index()] == now {
            return;
        }
        chosen[service.index()] = now.clone();
    }
    let title = service.title();
    match (choice, now.1.as_deref()) {
        (Choice::Attached, address) => {
            tracing::info!(address, "{title}: using the desktop's session bus");
        }
        (Choice::Service, address) => {
            tracing::info!(address, "{title}: using the service's session bus");
        }
        (Choice::Own, _) => {
            tracing::info!("{title}: using the daemon's own session bus");
        }
        (Choice::None, _) => tracing::info!(
            "{title}: {} is neither owned nor activatable on the desktop's session bus or the \
             daemon's own; {}",
            service.bus_name(),
            match service {
                Service::Keyring => "the keyring is unavailable",
                Service::Notifications => "no notification is sent",
            }
        ),
    }
}

/// After a call on the attached bus failed: drops the address when the bus
/// is gone or does not answer (the desktop session ended). A bus that answers
/// stays: the call failed for another reason.
pub fn drop_if_gone(address: &str) {
    if let Err(error) = id_of_blocking(address) {
        forget(address, &error);
    }
}

/// [`drop_if_gone`] for async callers.
pub async fn drop_if_gone_async(address: &str) {
    if let Err(error) = id_of(address).await {
        forget(address, &error);
    }
}

/// The attached address, checked just before a child (the keyring helper) is
/// run with it: it must still lead to a bus of this user
/// that answers ([`connect`]). One that does not is dropped, and `None`
/// sends the caller to the process's own bus. [`route`] makes this check
/// whenever it chooses the attached bus.
async fn attached_verified() -> Option<String> {
    let address = attached()?;
    match id_of(&address).await {
        Ok(_) => Some(address),
        Err(error) => {
            forget(&address, &error);
            None
        }
    }
}

fn forget(address: &str, error: &str) {
    if detach(address) {
        tracing::info!(
            address,
            error,
            "the desktop's session bus is gone or not this user's; using the daemon's own bus until \
             the next attach"
        );
    }
}

// ---- The desktop's display for the own bus (D102 amended) -----------------------

/// The variables `session attach` passes, so that the daemon's own bus
/// starts programs (a keyring's unlock dialog, a notification server) on the
/// desktop's display.
pub const DISPLAY_VARS: [&str; 3] = ["DISPLAY", "XAUTHORITY", "WAYLAND_DISPLAY"];
/// Longest value of one of [`DISPLAY_VARS`].
const MAX_DISPLAY_VALUE: usize = 4096;

/// The desktop's display variables: name to value.
pub type Display = std::collections::BTreeMap<String, String>;

/// Why a display variable's value is refused: empty, too long, or with a
/// control character (NUL and newline among them).
fn check_display_value(value: &str) -> Result<(), &'static str> {
    if value.is_empty() {
        Err("empty")
    } else if value.len() > MAX_DISPLAY_VALUE {
        Err("longer than 4096 bytes")
    } else if value.chars().any(char::is_control) {
        Err("holds a control character")
    } else {
        Ok(())
    }
}

/// Those of [`DISPLAY_VARS`] that `lookup` has with a value that passes the
/// check (the client's side of `session attach`).
pub fn display_from(lookup: impl Fn(&str) -> Option<String>) -> Display {
    DISPLAY_VARS
        .iter()
        .filter_map(|name| {
            let value = lookup(name)?;
            check_display_value(&value).ok()?;
            Some(((*name).to_owned(), value))
        })
        .collect()
}

/// [`display_from`] this process's environment (values that are not UTF-8
/// are left out).
pub fn display_from_env() -> Display {
    display_from(|name| std::env::var(name).ok())
}

/// The daemon's side: keeps the entries of `given` with a known name and a
/// value that passes the check, and names each refused one with the reason.
/// A refused entry is left out, not the attach.
pub fn checked_display(given: Display) -> (Display, Vec<String>) {
    let mut kept = Display::new();
    let mut refused = Vec::new();
    for (name, value) in given {
        if !DISPLAY_VARS.contains(&name.as_str()) {
            refused.push(format!("{name:?}: not a display variable"));
        } else if let Err(reason) = check_display_value(&value) {
            refused.push(format!("{name}: {reason}"));
        } else {
            kept.insert(name, value);
        }
    }
    (kept, refused)
}

/// Whether an attach passes the display to the daemon's own bus: only when
/// it kept the desktop's bus (`same` false) and the keyring or the
/// notifications go to the own bus. [`Route::Default`] counts as the own bus
/// (its [`Route::choice`]): after an attach it means that the attached bus
/// was dropped while the route was chosen, so the calls go to the own bus.
pub fn display_for_own_bus(same: bool, keyring: Choice, notifications: Choice) -> bool {
    !same && (keyring == Choice::Own || notifications == Choice::Own)
}

/// The display variables of the last attach (empty before one, and after
/// the attached bus was dropped): programs the daemon starts for the desktop
/// (`xdg-open` for a conflict's **Show**, M6.2) get them, with the
/// notification's bus, instead of the daemon's own.
static DESKTOP_DISPLAY: parking_lot::Mutex<Option<Display>> = parking_lot::Mutex::new(None);

/// Keeps the checked display of an attach, or of the attach saved by the
/// last daemon (D102 amended).
pub fn remember_display(display: &Display) {
    *DESKTOP_DISPLAY.lock() = Some(display.clone());
}

/// The display of the last attach; `None` before one or after its bus was
/// dropped.
pub fn desktop_display() -> Option<Display> {
    DESKTOP_DISPLAY.lock().clone()
}

/// Sets `display` in the activation environment of the bus at `address`
/// (`org.freedesktop.DBus.UpdateActivationEnvironment`): the programs that
/// bus starts from then on get it. Variables not in `display` stay as they
/// are, and this process's own environment does not change.
pub async fn update_activation_environment(address: &str, display: &Display) -> Result<(), String> {
    let connection = connect(address).await?;
    let update = async {
        let environment = display
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        DBusProxy::new(&connection)
            .await?
            .update_activation_environment(environment)
            .await
    };
    match tokio::time::timeout(BUS_TIMEOUT, update).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(format!(
            "the bus at {address} did not take the display: {error}"
        )),
        Err(_) => Err(format!(
            "no answer from {address} within {} s",
            BUS_TIMEOUT.as_secs()
        )),
    }
}

// ---- The attach saved across restarts (D102 amended) ----------------------------

/// Largest saved attach that is read: an address and three display values.
const MAX_SAVED: u64 = 16 * 1024;

/// Where the daemon saves an attach (`ProfilePaths::attach_file`); `None`
/// (other processes, a session without a runtime directory): nothing is
/// saved or removed.
static SAVED_FILE: parking_lot::Mutex<Option<std::path::PathBuf>> = parking_lot::Mutex::new(None);

/// Sets where attaches are saved, at the daemon's start.
pub fn save_attaches_in(path: Option<std::path::PathBuf>) {
    *SAVED_FILE.lock() = path;
}

/// The saved attach: the kept address and the checked display variables.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Saved {
    pub address: String,
    #[serde(default)]
    pub display: Display,
}

/// Writes `saved` to `path`, mode 0600, through a temporary file and a
/// rename.
pub fn write_saved(path: &std::path::Path, saved: &Saved) -> anyhow::Result<()> {
    let json = serde_json::to_vec(saved)?;
    crate::session::credentials::write_private_file(path, &json)
}

/// Reads a saved attach: `Ok(None)` when there is none. Only a regular file
/// of this user, not a symlink (`O_NOFOLLOW`, checked on the open file), of
/// at most [`MAX_SAVED`] bytes and holding a [`Saved`] is accepted; the
/// error says why one is not. The address and display are not checked here.
pub fn read_saved(path: &std::path::Path) -> Result<Option<Saved>, String> {
    use std::io::Read;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let file = match std::fs::OpenOptions::new()
        .read(true)
        // No symlink is followed, and a FIFO does not block the open.
        .custom_flags(nix::libc::O_NOFOLLOW | nix::libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) if error.raw_os_error() == Some(nix::libc::ELOOP) => {
            return Err("it is a symlink".into());
        }
        Err(error) => return Err(format!("cannot open it: {error}")),
    };
    let meta = file
        .metadata()
        .map_err(|error| format!("cannot stat it: {error}"))?;
    if !meta.file_type().is_file() {
        return Err("it is not a regular file".into());
    }
    let ours = nix::unistd::geteuid().as_raw();
    if meta.uid() != ours {
        return Err(format!("it belongs to uid {}, not this user", meta.uid()));
    }
    if meta.len() > MAX_SAVED {
        return Err(format!("it is larger than {MAX_SAVED} bytes"));
    }
    let mut data = Vec::new();
    file.take(MAX_SAVED + 1)
        .read_to_end(&mut data)
        .map_err(|error| format!("cannot read it: {error}"))?;
    if data.len() as u64 > MAX_SAVED {
        return Err(format!("it is larger than {MAX_SAVED} bytes"));
    }
    serde_json::from_slice(&data)
        .map(Some)
        .map_err(|error| format!("it is not a saved attach: {error}"))
}

/// Removes the saved attach at `path`; a symlink itself, never its target.
pub fn remove_saved(path: &std::path::Path) {
    match std::fs::remove_file(path) {
        Ok(()) => tracing::debug!(path = %path.display(), "removed the saved attach"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(path = %path.display(), %error, "cannot remove the saved attach");
        }
    }
}

/// Removes the daemon's saved attach, if it saves one.
fn unsave() {
    if let Some(path) = SAVED_FILE.lock().clone() {
        remove_saved(&path);
    }
}

/// The daemon's saved attach, if it saves one and the file can be used
/// (see [`read_saved`]). One that cannot is removed and logged at INFO.
pub fn take_saved() -> Option<Saved> {
    let path = SAVED_FILE.lock().clone()?;
    match read_saved(&path) {
        Ok(saved) => saved,
        Err(error) => {
            discard_saved(&error);
            None
        }
    }
}

/// Removes the daemon's saved attach after it failed a check, logged at
/// INFO with the reason.
pub fn discard_saved(error: &str) {
    if let Some(path) = SAVED_FILE.lock().clone() {
        tracing::info!(
            path = %path.display(),
            error,
            "the desktop's session bus saved by the last attach is not used; removed the file"
        );
        remove_saved(&path);
    }
}

#[cfg(test)]
pub(crate) mod tests;
