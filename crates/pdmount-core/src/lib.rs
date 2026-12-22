//! PdMount core library.
//!
//! Configuration, profile paths, device identity and the filesystem engine
//! (docs/design/03-architecture.md §3.1): store, inode table, block cache, staging, the journal
//! executor and the event-driven sync engine ([`events`]). No fuser
//! dependency; unit and property tests.
//!
//! # Module map
//!
//! - `engine`: the filesystem engine behind the FUSE adapter: hot and slow
//!   operations, prefetch, the refresh walk (docs/design/04-concurrency.md §4.2; the lock order and the
//!   map of `engine/` in its module doc).
//! - `events`: the sync engine: applying event pages, the echo filter,
//!   refresh (docs/design/09-sync-engine.md §9, D034).
//! - `poller`: one event poller per volume for the trees on it; intervals,
//!   the volume in use (docs/design/09-sync-engine.md §9.2, docs/design/14-cli-socket-operations.md §14.5.1, D110).
//! - `vfs`: the inode tree: dentries, attributes, name rules; derives the
//!   kernel invalidations (`Effects::finish`, docs/design/04-concurrency.md §4.3, docs/design/08-namespace-operations.md §8, docs/design/09-sync-engine.md §9.5).
//! - `access`: access rules, effective-mode resolution (docs/design/11-access-control.md §11).
//! - `store`: the SQLite store: schema (`000n.sql` migrations), single
//!   writer, group commit (docs/design/04-concurrency.md §4.3, docs/design/13-storage.md §13.2).
//! - `rows`: inode rows in the store (`inodes`, `remote`, `signatures`;
//!   docs/design/13-storage.md §13.2).
//! - `cache`: the block cache: layout, RAM, encrypted disk, the
//!   profile-wide disk cap (docs/design/06-read-path.md §6.2, D110; its map in its module doc).
//! - `pool`: block memory reserved at startup (docs/design/06-read-path.md §6.2, D049).
//! - `staging`: per-inode staging files, materialization bitmap, snapshots
//!   (docs/design/07-write-path.md §7.1, §7.2).
//! - `journal`: the journal executor's public types (flush barrier and
//!   outcome, queue counts) and the store items the crate uses, re-exported
//!   from the journal store in `engine/journal/store.rs` (docs/design/08-namespace-operations.md §8.2; the steps
//!   are in `engine/journal.rs`).
//! - `conflicts`: conflict naming and the conflict registry (docs/design/10-multi-device-conflicts.md §10.7, §10.8).
//! - `pdignore`: `.pdignore`, local-only rules (docs/design/07-write-path.md §7.7, D018).
//! - `device`: device identity (docs/design/10-multi-device-conflicts.md §10.2).
//! - `gate`: pacing of speculative API work: prefetch, refresh (docs/design/05-low-latency.md §5.3,
//!   D027).
//! - `limits`: the session's limits on API work, shared by every tree
//!   (docs/design/05-low-latency.md §5.3, docs/design/06-read-path.md §6.4; D027, D058, D110).
//! - `readahead`: sequential readahead for the engine's trees and the
//!   Photos tree (docs/design/05-low-latency.md §5.3, D135).
//! - `scan`: the bulk-read guard: scan detection, the scan reads' turns,
//!   their cache share (docs/design/06-read-path.md §6.4, docs/design/14-cli-socket-operations.md §14.5.7, D111).
//! - `slow`: reads a user waits on for 5 s, reported per file for the
//!   slow-download notification (docs/design/06-read-path.md §6.4, D137).
//! - `signatures`: nodes whose signatures do not verify (docs/design/06-read-path.md §6.3.2, D132).
//! - `health`: online / offline / `needs_login`, the `Monitored` backend
//!   wrapper (docs/design/09-sync-engine.md §9.6, D041).
//! - `singleflight`: shared in-flight work: listings, block maps, blocks
//!   (docs/design/06-read-path.md §6.4).
//! - `metrics`: histograms, counters, the hot-path network guard (docs/design/05-low-latency.md §5.1,
//!   §5.8).
//! - `lock_order`: ranked locks, checked in debug builds (the lock order in
//!   `engine`'s module doc).
//! - `photos`: the Photos tree, read-only and not an engine (docs/design/14-cli-socket-operations.md §14.5.4 to
//!   docs/design/14-cli-socket-operations.md §14.5.6, D113; its map in its module doc).
//! - `readonly`: what the FUSE layer calls for a read-only tree that is not
//!   an engine (D113).
//! - `config`: the profile's configuration file (Appendix B).
//! - `paths`: profiles and their on-disk locations (docs/design/13-storage.md §13.1).
//! - `units`: duration and size units of the configuration file.
//! - `errors`: `CoreError` and its errno mapping (Appendix A).
//! - `fake_fs`: test helpers: the fake drive as a map of paths, whole-file
//!   reads (test builds).

pub mod access;
pub mod cache;
pub mod config;
pub mod conflicts;
pub mod device;
pub mod engine;
pub mod errors;
pub mod events;
#[cfg(test)]
pub(crate) mod fake_fs;
pub mod gate;
pub mod health;
pub mod journal {
    //! The journal executor's public types and what the rest of the crate
    //! uses of the journal store (docs/design/08-namespace-operations.md §8.2). The store, its entries and their
    //! state are in `engine/journal/store.rs`; the engine's side, which
    //! plans and runs the steps, in `engine/journal.rs`.

    pub use crate::engine::journal::store::{FlushBarrier, FlushEnd, FlushOutcome, QueueCounts};
    pub(crate) use crate::engine::journal::store::{
        Journal, SWAP_PREFIX, backoff, swap_name, unix_ms,
    };
}
pub mod limits;
pub(crate) mod lock_order;
pub mod metrics;
pub mod paths;
pub mod pdignore;
pub mod photos;
pub mod poller;
pub mod pool;
pub mod readahead;
pub mod readonly;
pub mod rows;
pub mod scan;
pub mod signatures;
pub mod singleflight;
pub mod slow;
pub mod staging;
pub mod store;
pub mod units;
pub mod vfs;

pub use config::Config;
pub use paths::{Profile, ProfilePaths};
