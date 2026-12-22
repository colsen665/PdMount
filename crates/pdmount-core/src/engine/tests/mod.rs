//! The engine's tests, one file per topic, mostly named after the engine
//! submodule they exercise.
//!
//! # Module map
//!
//! - `support`: the helpers and the imports every topic file shares.
//! - `access`: the write gate, read-only rules and subtrees, owner bits.
//! - `accessors`: a retired tree acknowledges no later change.
//! - `background`: connectivity (offline, back online, `needs_login`).
//! - `brought_back`: a file removed remotely and written through an open
//!   handle comes back.
//! - `conflicts`: the conflict engine at listing and upload time,
//!   create/create, the conflict registry and copy names.
//! - `events`: event-based sync, the cursor, refresh.
//! - `ignore`: `.pdignore` rules.
//! - `incoming_markers`: reading other devices' pending markers.
//! - `io`: file content, the read pool, `ftruncate`, `fsync`.
//! - `journal`: the journal executor: uploads, crash recovery, the
//!   namespace steps, the shutdown flush.
//! - `lifecycle`: background work that must end or go on.
//! - `listing`: listings, reads through the cache, revalidation.
//! - `marker`: this device's pending marker.
//! - `namespace`: attributes kept locally, links of an unlinked file.
//! - `open`: opening a stored tree.
//! - `orphan`: exporting the queued changes of a tree that goes away.
//! - `pins`: pins.
//! - `prefetch`: prefetch pacing and readahead.
//! - `queue`: queue tooling and `sync` of a path.
//! - `rights`: write access a share's tree can lose.
//! - `scan`: the bulk-read guard.
//! - `shutdown`: the shutdown grace for running uploads.
//! - `signatures`: nodes whose signatures do not verify.
//! - `staging`: staged files, base blocks, quota and size limits.
//! - `surface`: conflict views and resolution, xattrs.
//! - `swap`: a cycle broken through a temporary name.

mod access;
mod accessors;
mod background;
mod brought_back;
mod conflicts;
mod events;
mod ignore;
mod incoming_markers;
mod io;
mod journal;
mod lifecycle;
mod listing;
mod marker;
mod namespace;
mod open;
mod orphan;
mod pins;
mod prefetch;
mod queue;
mod rights;
mod scan;
mod shutdown;
mod signatures;
mod staging;
pub(super) mod support;
mod surface;
mod swap;
