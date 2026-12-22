//! The daemon under a service manager or the desktop session, and its stop
//! (docs/design/14-cli-socket-operations.md §14.4).
//!
//! # Module map
//!
//! - `install`: `pdmount service`: a user service under OpenRC or systemd
//!   (docs/design/14-cli-socket-operations.md §14.4.1, D074, D094).
//! - `supervise`: the daemon under a service manager: readiness,
//!   double-start checks (docs/design/14-cli-socket-operations.md §14.4.5, D074, D093).
//! - `autostart`: `pdmount autostart`: the XDG autostart entry (docs/design/14-cli-socket-operations.md §14.4.1,
//!   D059); the service's attach entry (D102).
//! - `logind`: logind's shutdown delay lock (docs/design/14-cli-socket-operations.md §14.4.7, D091).
//! - `logind_stub`: a stand-in for logind on a private bus
//!   (`fake-backend` builds, scenario X11).
//! - `flush`: the flush at a stop (docs/design/14-cli-socket-operations.md §14.4.7, D075).
//! - `resume`: the warning at start when the last session left changes
//!   (docs/design/14-cli-socket-operations.md §14.4.8, D075, D095).

pub(crate) mod autostart;
pub(crate) mod flush;
pub(crate) mod install;
pub(crate) mod logind;
#[cfg(feature = "fake-backend")]
pub(crate) mod logind_stub;
pub(crate) mod resume;
pub(crate) mod supervise;
