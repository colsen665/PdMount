//! Desktop notifications (docs/design/10-multi-device-conflicts.md §10.8, docs/design/14-cli-socket-operations.md §14.4) and the stand-ins the
//! tests use.
//!
//! # Module map
//!
//! - `client`: the `org.freedesktop.Notifications` client over D-Bus
//!   (docs/design/14-cli-socket-operations.md §14.4.3, D138, M6.1).
//! - `stub`: a stand-in notification server and file manager on a private
//!   bus (test builds and `fake-backend` builds; scenarios X4, X6, X11-X13,
//!   X16, X20).
//! - `watch`: noticing that a notification service appears (M6.3).
//! - `conflicts`: conflict notifications and their actions (docs/design/10-multi-device-conflicts.md §10.8, D077,
//!   M6.2).
//! - `downloads`: the slow-download notification: limits, sums, the close
//!   at the wait's end (docs/design/14-cli-socket-operations.md §14.4.3, D137, M6.4).
//! - `incoming`: pending markers of other devices: one notification per
//!   tree and pass, capped `status` lines (docs/design/14-cli-socket-operations.md §14.4.9, D076, D126).

pub(crate) mod client;
pub(crate) mod conflicts;
pub(crate) mod downloads;
pub(crate) mod incoming;
#[cfg(any(test, feature = "fake-backend"))]
pub(crate) mod stub;
pub(crate) mod watch;
