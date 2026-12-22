# D110 — Further trees: one engine per tree with its own state under `trees/<key>/`, one profile-wide disk cap and one set of session limits, a router only for mounts with several trees, a write gate beside the access rules, one poller per volume with per-tree cursors, `[[roots]]` with a test-only kind; roots mount in the background after the readiness report (or a keyring wait), per-mount states so `status` never waits, an outside or forced unmount is noticed, dead mounts cleared; the stop drains and stops all mounts at once, a second signal hurries it; a gone share's engine retired, its cleanup tracked, a removed tree answers ENOENT/EIO, `reset --orphan-trees`; the session's gate queues turns only, the event sync's turns wait for users at most 2 s, turns hold metadata only (pins' blocks and thumbnails on the prefetch slot); the refresh task is a background task that ends when the root is gone
- **Status:** accepted; amended by D136 (`cache wipe`), by D150 (`status` lists the trees opened while a root is mounting), by D152 (the event sync's turns go before waiting guesses), by D153 ("metadata only" holds for small-file prefetch and the pending markers too), by D155 (a pin's block pages in turns, one a turn; once its downloads started, they wait for users at most 2 s)
- **Decided by:** user
- **Date:** 2026-11-14; consolidated 2026-11-17
- **Context:** M5.10 (`docs/plans/m5.md`) fixes the shape (D079, D080, D107) but leaves the details open: where a further
  tree keeps its state, how a router numbers inodes, where the write gate is checked, how one poll per volume reaches
  several engines that each keep a cursor, what the session shares, and which `[[roots]]` kinds exist before M5.11–M5.13.
  The bulk-read guard (D081) is D111. The M5 cross-task review then found faults in the further roots (D112, D114): an
  `unmount <root>` that met the daemon's stop restored its mount after the stop had taken the mounts, leaving it dead; a
  crash left dead root mounts that failed at every start; a second stop signal did not reach the roots, which drained and
  stopped one after the other and could pass the supervisor's kill (D092); a gone share's cleanup ran untracked; a poll
  pass or a write in flight could change a gone share's state after its export; a revoked share answered EIO for as long
  as the kernel held its inodes. In what is made per session it found that the gate of D027 was a FIFO queue whose holder
  waited for the foreground with the queue held, and that a turn held every request of its work (a pin one turn per 16
  blocks, a Photos thumbnail batch one across 30 downloads), so a steady load in one tree stopped every tree's event sync;
  and that the refresh task ran outside the engine's background tasks and, for a revoked share, listed the tree every
  30 s for good, keeping the engine alive.
- **Decision:**
  - A tree is a backend value for (volume, root link) over the one session, with an engine of its own that does not know
    the tree's kind. Its state lives under `trees/<key>/`, the key a hash of volume and root, so no server id becomes a
    path; My Files' paths are unchanged.
  - One disk cap per profile (`cache.max_bytes` over all trees), with shares that only pick who evicts; My Files keeps
    at least half.
  - One set of session limits (download and upload permits, the background gate) for all trees, as D033 meant:
    per-tree limits allowed N trees N times as many, and the SDK's shared client queues capped the real account's
    transfers but not the priorities, the pacing or the fake. One connectivity state for the session.
  - The session's gate queues turns only; the event sync's steps wait for users at most 2 s (`EVENT_PATIENCE`), then
    queue like any turn. Turns hold metadata requests only: a pin's blocks and a thumbnail batch's downloads use the
    prefetch slot. This amends D060's fetching: its new turn every 16 blocks is gone. No rate goes up (`cs/README.md`).
    [Small-file prefetch and the pending markers' reader still downloaded in their turns, until D153.]
  - A write gate per tree beside the access rules, changeable at runtime (it is not a kernel `ro` mount); closed for
    every further tree except the `test` kind's `writable`.
  - A router only for mounts with several trees, so My Files keeps its inode numbers.
  - One poller per volume; each tree keeps its cursor in its own store.
  - The refresh task is one of the engine's background tasks and ends when the tree's root is gone.
  - `[[roots]]` with a test-only `test` kind; `shared` and `photos` are D112 and D113; `computers` is refused (D122).
  - Failures stay local to their tree or mount. Roots mount in the background after the readiness report (or after a
    keyring wait, D106), with a state per mount, so `status` never waits; a mount ended from outside is noticed; dead
    mounts at a root's mountpoint are cleared (D093's rule).
  - The daemon's stop drains and stops all further mounts at once, also those a command holds; a second signal hurries it.
  - A gone share's engine is retired before its export, its cleanup tracked; a removed tree answers ENOENT on names and
    EIO on handles opened before. `reset --keep-login --orphan-trees` keeps changed trees' state.
- **Alternatives:**
  - One cursor per volume in a shared store: needs a store beside the trees' and a migration of My Files' cursor; per-tree
    cursors keep §9.1's crash rule per store.
  - Holding every tree back when one fails a page: one revoked share would stop the volume's other trees.
  - Shared block cache and RAM pool for all trees: the cache's rows live in each tree's store.
  - Router for single-tree further mounts too: changes nothing a user sees and costs a mapping.
  - One async lock over all further mounts, held through a command: `status` and every root command waited for a drain of
    up to 10 min or for a tree's opening over the network.
  - Mounting the roots before the readiness report: one slow root delayed a service's start.
  - Keeping `shutdown`'s single pass and having `unmount` stop its mount when it sees the stop: a mount restored between
    the two checks would still be missed; the loop covers every order.
  - Detaching any pdmount mount at a root's mountpoint when the daemon starts: another profile's live daemon could hold
    the same path; a dead connection is proof without a profile check.
  - Waiting for every request in flight of a removed tree (a count in the FUSE layer): the reply already waits for the
    store commit, so answering it EIO after the retirement covers the same writes with no count across all callbacks.
  - `reset --discard-trees`: would delete staged content (RQ3).
  - `background_within` for the event sync: after its patience it goes ahead without a turn, so under a long queue the
    sync would run unpaced beside other turns.
  - Releasing a pin's turn more often (every block): still one turn per block, and each block's wait for the foreground
    would stop the pin under any load.
  - Keeping the refresh task outside the background tasks with a flag checked between rounds: a task asleep for 30 s or
    in a listing still outlives the engine's stop.
- **Consequences:**
  - The disk caps no longer add up over trees: `cache.max_bytes` bounds the blocks of the open trees; a tree's cache is
    counted from its mount on, and one over the cap at its open makes room as after a write. RAM is still 16 MiB per
    further tree; a Shared mount with many shares may need a shared pool.
  - Path-based commands (`access`, `pin`, `queue`, `conflicts`, `sync`, `cache wipe`) reach My Files only. [Since D136:
    `cache wipe` reaches every mount; without a path it wipes every tree's cache.]
  - The service's readiness says only that My Files answers; a root may still be mounting.
  - After a keyring wait My Files keeps its own event task and the further trees get the pollers of their volumes, so a
    further tree on My Files' volume makes that volume polled twice until the next start.
  - Remote changes arrive under a steady load in any tree within about 2 s per step of a sync (a typical page: a poll, a
    batch, a listing or two, so well within D037's `poll_interval` + 10 s).
  - A pin downloads during user requests, in the prefetch slot (interactive reads keep two of five, one while a scan download runs, D111), and between
    files still waits for the foreground (its block list's turn). [Since D155: a file's metadata requests run in turns,
    one block page a turn; those before its first download (its layout and the manifest's walk) wait for the
    foreground, and once its downloads have started, a page it lists again waits for users at most 2 s, as the event
    sync's steps, and goes before the waiting guesses.] A waiting speculative turn may lose its place in the
    queue to one asked for later; nothing waits for good that did not before.
  - R-9 (`docs/security/2026-10-31-review/verification.md`) suggested a free-space check per pin turn; with no turn per
    16 blocks, such a check goes per block in `fetch_pinned` (still open).
  - A second stop signal may leave a further tree's queued entries for the next mount, as My Files' (D092). A write to a
    share that is revoked while it is in flight fails with EIO although its content may still be in `orphaned/`. `fstat`
    of an open file in a revoked share answers ENOENT (the kernel sends no handle). A gone share's state moved by
    `--orphan-trees` is the raw state only (the files cannot be exported without the share).
- **Refs:** docs/design/03-architecture.md §3.1, docs/design/04-concurrency.md §4.3, App. B; docs/plans/m5.md M5.10;
  D019, D027, D033, D037, D060, D075, D076, D079, D080, D081, D092, D093, D106, D107, D109, D111, D112, D113, D114, D119,
  D122; `crates/pdmount-core/src/{gate,events,poller}.rs`, `crates/pdmount-core/src/engine/{background,pins,shutdown}.rs`,
  `crates/pdmount-core/src/photos/thumbnails.rs`, `crates/pdmount-fuse/src/lib.rs`, `crates/pdmount-fuse/src/trees.rs`,
  `crates/pdmount/src/roots.rs`, `crates/pdmount/src/roots/shared.rs`, `crates/pdmount/src/daemon/launch.rs`,
  `crates/pdmount/src/daemon/reset.rs`; scenario X14; `shares_come_and_go_in_a_live_shared_mount`.
  - Merged from: D110 (user, 2026-11-14, amended by user 2026-11-15: profile-wide cache cap, automatic mount after the
    keyring wait; accepted by user 2026-11-15), D118 (claude, 2026-11-15, accepted by user 2026-11-15), D120 in part:
    the gate, pins, thumbnails' slot and the refresh task (claude, 2026-11-15, accepted by user 2026-11-15; Q12: a pin
    may download during the user's activity).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.5.1 (trees, disk cap, router, daemon, stop, per mount), §14.5.2 (revocation, names),
  docs/design/03-architecture.md §3.2 (tree backend), docs/design/05-low-latency.md §5.3 (the gate), docs/design/06-read-path.md §6.4 ("Per session"), docs/design/09-sync-engine.md §9.2 (pollers), §9.4 (refresh task), §9.6 (shared
  health), §11.2 (write gate), §13.1 (`trees/<key>/`), §14.2.2 (`reset --orphan-trees`), §15.1.1 (fake volumes and
  roles), §15.3.9 (X14).
