//! The Proton session, its secrets and the desktop bus they are reached
//! through (docs/design/12-authentication-session.md §12).
//!
//! # Module map
//!
//! - `proton`: the Proton session: web sign-in, resume from stored
//!   credentials, logout; the clients and the backend built from it
//!   (docs/design/12-authentication-session.md §12.1).
//! - `auth`: the session of a running mount: token rotation, proactive
//!   refresh, the daemon's own web login (docs/design/12-authentication-session.md §12.3, D042).
//! - `credentials`: the session and the cache key in the keyring or in
//!   files (docs/design/12-authentication-session.md §12.4, D029).
//! - `secret_cache`: the SDK's secret cache (D085).
//! - `keywait`: a start before the keyring answers, and `pdmount session
//!   attach`: stand-in backend, retries (docs/design/14-cli-socket-operations.md §14.4.4, D102, D106).
//! - `bus`: the desktop's session bus kept for the notification client
//!   and the keyring helper; the bus chosen per service; the attach saved
//!   across restarts (docs/design/14-cli-socket-operations.md §14.4.2, D102).

pub(crate) mod auth;
pub(crate) mod bus;
pub(crate) mod credentials;
pub(crate) mod keywait;
pub(crate) mod proton;
pub(crate) mod secret_cache;
