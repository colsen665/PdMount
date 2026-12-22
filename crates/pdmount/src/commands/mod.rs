//! The command clients of the control socket, and the commands that read a
//! profile without a daemon (docs/design/14-cli-socket-operations.md §14).
//!
//! # Module map
//!
//! - `access`: `access`: per-path access rules (docs/design/11-access-control.md §11.5).
//! - `cache`: `cache`: usage, gc and wipe of the block cache (docs/design/14-cli-socket-operations.md §14.2.2).
//! - `conflicts`: `conflicts`: list, show and resolve (docs/design/10-multi-device-conflicts.md §10.8).
//! - `pins`: `pin` and `unpin` (docs/design/05-low-latency.md §5.3, D060).
//! - `queue`: `queue` and `sync` (docs/design/08-namespace-operations.md §8.2, D061).
//! - `trash`: `trash empty` (runs without a daemon; D036).
//! - `stats`: `stats` and the metrics textfile (docs/design/05-low-latency.md §5.8).
//! - `status`: `status` (docs/design/14-cli-socket-operations.md §14.2.1).
//! - `doctor`: `doctor`: the local prerequisites (docs/design/14-cli-socket-operations.md §14.2.3).
//! - `signatures`: `signatures`: nodes whose signatures do not verify
//!   (docs/design/06-read-path.md §6.3.4, D132).

pub(crate) mod access;
pub(crate) mod cache;
pub(crate) mod conflicts;
pub(crate) mod doctor;
pub(crate) mod pins;
pub(crate) mod queue;
pub(crate) mod signatures;
pub(crate) mod stats;
pub(crate) mod status;
pub(crate) mod trash;
