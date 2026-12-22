# Decisions

Rules for this log:

- It is append-only, and IDs are never reused.
- To change a decision, add a new entry and set the old entry's status to `superseded by Dnnn`. Don't edit the old decision text.
- Exception (D129): when a milestone is published, its decisions are consolidated. Amendments are folded into their entries,
  related entries are merged into one surviving entry, and each merged ID keeps a stub with status `merged into Dnnn`, so
  every citation still resolves. Earlier milestones' entries are not touched.
- **Decided by:**
  - `user`: fixed; only the user changes it.
  - `claude`: a proposal until the user accepts or rejects it. On acceptance, set `Status: accepted` and add `Accepted by user <date>`
    to Refs.
- **Template** (copy for new entries):

  ```markdown
  ## Dnnn — <title>
  - **Status:** proposed | accepted | rejected | superseded by Dnnn | merged into Dnnn
  - **Decided by:** user | claude
  - **Date:** YYYY-MM-DD
  - **Context:** why a decision was needed.
  - **Decision:** what was decided.
  - **Alternatives:** options not chosen, one line each with the reason.
  - **Consequences:** what follows, including costs and limits.
  - **Refs:** DESIGN.md §…, TODO.md Q…, commits.
  ```

  The log fits in a single file while it stays under about 50 entries. Beyond that, split it into `docs/adr/NNNN-title.md`
  files using the same template.

## Index

| ID | Title | Status | Decided by | Date |
|---|---|---|---|---|
| D001 | Standalone crate, not a pdcli fork | accepted | user | 2026-10-19 |
| D002 | Community SDK via patched fork + upstream PRs | accepted | user | 2026-10-19 |
| D003 | Scope: My Files only | accepted (v1 scope; extended by D078) | user | 2026-10-19 |
| D004 | Rust with fuser | accepted | user | 2026-10-19 |
| D005 | rsync and git scenarios are the milestone functional tests | accepted | user | 2026-10-19 |
| D006 | Low latency is a hard requirement | accepted | user | 2026-10-19 |
| D007 | Multi-device use, conflicts expected, zero data loss | accepted | user | 2026-10-19 |
| D008 | Per-path ro/rw access control, changeable and listable at runtime | accepted | user | 2026-10-19 |
| D009 | CLI convention: path is the last argument | accepted | user | 2026-10-19 |
| D010 | Web auth both opens the browser and prints the link | accepted | user | 2026-10-19 |
| D011 | Access rules bound to the node, not the path string | accepted | claude | 2026-10-19 |
| D012 | fsync default `local` (durable locally, upload later) | accepted | claude | 2026-10-19 |
| D013 | Directory mtime local-only until a folder update API exists | accepted | claude | 2026-10-19 |
| D014 | Sync fuser trait with tokio dispatch, not the async trait | accepted | claude | 2026-10-19 |
| D015 | Conflict policy: keep both, first committer keeps the name | accepted | claude | 2026-10-19 |
| D016 | Identical content (SHA-1) is never a conflict | accepted | claude | 2026-10-19 |
| D017 | Kernel writeback cache off in v1 | accepted | claude | 2026-10-19 |
| D018 | `.pdignore` default empty; ignored means local-only | accepted | claude | 2026-10-19 |
| D019 | Denied writes return EROFS | accepted | claude | 2026-10-19 |
| D020 | No AutoUnmount without `user_allow_other` | accepted (systemd part superseded by D059) | claude | 2026-10-19 |
| D021 | Handoff docs: AGENTS.md (CLAUDE.md refers to it), TODO.md, this log | accepted | user | 2026-10-19 |
| D022 | SDK fork hosted in a local bare repo | superseded by D089 | user | 2026-10-19 |
| D023 | GitHub use postponed until further notice | superseded by D089 | user | 2026-10-19 |
| D024 | Keyring calls time out after 20 s and fall back to 0600 files | superseded by D029 | claude | 2026-10-19 |
| D025 | Startup revalidation of listed directories until the event engine exists | superseded by D034 | claude | 2026-10-19 |
| D026 | The mount daemon re-executes itself instead of forking | accepted (SIGHUP part superseded by D075, D092) | claude | 2026-10-19 |
| D027 | Speculative API work is paced and yields to user requests | accepted | claude | 2026-10-19 |
| D028 | Real-account tests write only under `pdmount-test/` (and under `pdmount-test/` in the editor test share for M5.14a) | accepted (amended 2026-11-15) | user | 2026-10-19, 2026-11-15 |
| D029 | Secrets in files only with `--allow-file-secrets` or `--force-file-secrets` | accepted | user | 2026-10-20 |
| D030 | Stress and conformance tests only on the fake; a load budget for real-account runs | accepted | user | 2026-10-20 |
| D031 | Permission checks in the daemon, not `default_permissions` | accepted | claude | 2026-10-20 |
| D032 | Replies wait for the store commit, so a daemon crash loses nothing acknowledged | accepted | user | 2026-10-20 |
| D033 | Follow the official SDK's operational requirements: 5 block downloads, event-based sync before real-account runs | accepted | user | 2026-10-20 |
| D034 | Events are applied by listing the affected listed directories again | accepted | claude | 2026-10-20 |
| D035 | The Proton adapter fetches event nodes fresh, bypassing the SDK's entity cache | accepted | claude | 2026-10-20 |
| D036 | Agents may empty the real account's trash when storage runs low during real-account tests | accepted | user | 2026-10-21 |
| D037 | Visibility SLO for remote changes: `sync.poll_interval` + 10 s | accepted | user | 2026-10-22 |
| D038 | Fork patch P14: rename/move with a caller-supplied original name hash | accepted | user | 2026-10-22 |
| D039 | M3 is implemented task by task from `docs/plans/m3.md`, one commit per task | accepted | user | 2026-10-22 |
| D040 | Conflict engine rules: layers, lazy name clashes, minimal-chain resurrection, listing-time rename/rename | accepted | claude | 2026-10-22 |
| D041 | Connectivity state machine: one shared failure count, a probe, fast-failing reads, offline mount | accepted | claude | 2026-10-22 |
| D042 | `needs_login` keeps the daemon up; the daemon runs the web login; `notify-send` notifications | accepted (link-in-log part superseded by D071) | claude | 2026-10-22 |
| D043 | No revision post-check: a version restore that lands during our upload is overwritten | accepted | user | 2026-10-22 |
| D044 | Fork patch P15: read the trash time of v2 link details | accepted | user | 2026-10-22 |
| D045 | Conflicts are resolved through the namespace operations; xattrs come from RAM | accepted | claude | 2026-10-22 |
| D046 | Fixes from the two-device property test: trashed folders, freed clash names, renames into deleted folders | accepted | claude | 2026-10-22 |
| D047 | Two-device scenarios: the marker SLO scales with the number of change pages; catch-up barriers; the fake daemon ends `needs_login` | accepted | claude | 2026-10-22 |
| D048 | The M3 soak runs 3 h instead of 24 h; the risk is accepted | accepted | user | 2026-10-23 |
| D049 | RAM cache at working-set size; block memory reserved at startup in a pool, used by the RAM cache, `seed` and reads | accepted | user | 2026-10-24 |
| D050 | The visibility SLO (D037) is timed from the writer's commit, not its local write | accepted | user | 2026-10-25 |
| D051 | M3 exit: the M scenarios run on the real account only where no fault injection is needed | accepted | user | 2026-10-25 |
| D052 | A folder that loses its name to a remote rename keeps only its pending items | accepted | claude | 2026-10-25 |
| D053 | keep-remote is refused for a local-only conflict copy | accepted | user | 2026-10-26 |
| D054 | A listing request is answered by a listing that started after it | accepted | user | 2026-10-26 |
| D055 | A yielded name is recorded before the listing; open conflicts with a missing other copy relist their folder at start | accepted | user | 2026-10-26 |
| D056 | M4 is implemented from `docs/plans/m4.md`, one commit per task, several tasks per session allowed | accepted | user | 2026-10-27 |
| D057 | How the M4 exit criteria are measured: fake network profile, benchmark definitions, SLOs in the daemon | accepted | claude | 2026-10-28 |
| D058 | Upload parallelism with P7: 4 files, 5 blocks over all of them; fork patch P18 | accepted | claude | 2026-10-28 |
| D059 | An XDG autostart entry instead of a systemd user unit | accepted (no-services part superseded by D074) | user | 2026-10-27 |
| D060 | Pins: model, fetching, eviction and the cap | accepted | claude | 2026-10-30 |
| D061 | Queue tooling: inode ids, user parks in RAM, `drop` = back to the remote state | accepted | claude | 2026-10-30 |
| D062 | Shutdown waits for running steps only; opens are not refused | accepted | claude | 2026-10-31 |
| D063 | Staging files are opened on demand through a descriptor LRU | accepted | claude | 2026-10-28 |
| D064 | The kernel writeback cache stays off by default, behind `kernel.writeback_cache` | accepted (option part superseded by D083) | user | 2026-10-30 |
| D065 | The untar exit criterion is ≤ 15× local (was 3×; amends §16 and D057) | accepted | user | 2026-10-29 |
| D066 | The `local` fsync SLO is p99 < 30 ms (was 10 ms; amends §5.7 and D057) | accepted | user | 2026-10-29 |
| D067 | A staging file without a base has no sidecar; `local` fsync keeps flushing data and store in turn | accepted | claude | 2026-10-29 |
| D068 | `FUSE_HANDLE_KILLPRIV_V2` is not requested; the kernel keeps asking for `security.capability` | accepted | claude | 2026-10-30 |
| D069 | The relist queue is kept in the store until each listing succeeds | accepted | claude | 2026-10-29 |
| D070 | Security threat model and review method (first review, M4.0.1) | accepted | claude | 2026-10-27 |
| D071 | The sign-in link is never logged or put in a notification (supersedes part of D042); amended (M6.0.3 V-2): nor is the session-fork selector, failed polls are retried and an abandoned selector is invalidated | accepted (amended 2026-11-18) | claude | 2026-10-27, 2026-11-18 |
| D072 | Directory pages stay in the kernel cache while the entries are unchanged | accepted | claude | 2026-10-30 |
| D073 | Milestones: M5 user services and flush, M6 conflict notifications, M7 upstream and crypto (was M5) | accepted | user | 2026-10-30 |
| D074 | OpenRC and systemd user services, next to the autostart entry (supersedes part of D059) | accepted | user | 2026-10-30 |
| D075 | SIGTERM flushes the queue for up to `shutdown_grace`, 90 s by default; warning at the next start (widens D062) | accepted (start of the flush amended by D091) | user | 2026-10-30 |
| D076 | A pending marker in `.pdmount/` tells other devices that changes are on their way | accepted | user | 2026-10-30 |
| D077 | Conflict notifications name the file, offer actions, survive a missing desktop, and use D-Bus directly | accepted | user | 2026-10-30 |
| D078 | M5 also maps Proton Drive roots other than My Files (extends D003) | accepted (Computers out of M5's scope, D122) | user | 2026-10-30 |
| D079 | Further roots: one mountpoint per root in one daemon, read-only at first | accepted (engine unit and read-only part amended by D080) | user | 2026-10-30 |
| D080 | Computers and writable shares are read-write through the My Files engine, one engine per tree; Photos stays read-only | accepted (polling interval amended by D107; Computers out of M5's scope, D122) | user | 2026-10-30 |
| D081 | Browsing many images: folders in stages, Proton's thumbnails in the local cache, and a bulk-read guard on all trees | accepted (thumbnail format amended by D107) | user | 2026-10-30 |
| D082 | `kernel.writeback_cache` applies to the My Files mount only | rejected | claude | 2026-10-30 |
| D083 | The writeback cache is never requested; `kernel.writeback_cache` is removed (supersedes part of D064) | accepted | user | 2026-10-30 |
| D084 | `scripts/ci.sh --quick` is the default before a commit; named tasks and every push need the full run (amends D056) | accepted | user | 2026-10-31 |
| D085 | Account key passphrases live in their own uncapped store; keys that cannot be unlocked mean `needs_login` | accepted (migration part superseded by D088) | claude | 2026-10-31 |
| D086 | The §5.7 SLO row is the median of 5 rounds on a quiet disk; `fsync` p99 < 40 ms (amends D057, D066) | accepted | user | 2026-10-31 |
| D087 | A WAL fsync and a staging fsync take turns, so commits do not stall behind them | accepted | claude | 2026-11-01 |
| D088 | No migration of passphrases stored before D085; such a profile logs in once (amends D085) | accepted | user | 2026-11-01 |
| D089 | On GitHub: a real fork of the SDK and a public MIT repo, with rewritten history; upstream PRs once stable (supersedes D022, D023; history part superseded by D090) | accepted | user | 2026-11-01 |
| D090 | PdMount's history is one commit per milestone; no references to local files or machine details in the repository | accepted | user | 2026-11-01 |
| D091 | The stop flush: from logind's PrepareForShutdown under a delay lock or the stop signal, one `shutdown_grace` for flush and running steps, back-offs kept, the daemon stays mounted after PrepareForShutdown, a second signal stops at once, SIGHUP flushes, notification, zbus 5 (amends D075) | accepted | user | 2026-11-12 |
| D092 | How the stop flush runs: one grace for flush and running steps, back-offs kept, the daemon stays after PrepareForShutdown, zbus 5 | merged into D091 | claude | 2026-11-12 |
| D093 | Under a service a plain `unmount` is refused; readiness; a mount is stale only when dead (`statfs` ENOTCONN) and another profile's live mount is never detached; `fsname=pdmount:<profile>`; profiles sharing a mountpoint refused by `service install`; double-start checks (M5.3, V-6) | accepted | user | 2026-11-12 |
| D094 | `pdmount service`: shared script or template, per-profile settings beside it, install starts the service; a start that fails before readiness is final (OpenRC stops its supervisor, systemd exit 78), a crash after readiness is restarted (M5.4, M5.5, finding 5) | accepted | user | 2026-11-12 |
| D095 | The warning at the next mount counts what the last session left; parked entries are warned about in the log only (M5.2) | merged into D096 | claude | 2026-11-12 |
| D096 | What a stop leaves: the next mount's warning and notifications count unparked leftovers; the pending marker written 10 s before the deadline, trashed at any empty queue, JSON v1 with bounds; other devices' markers read only in writable trees, at most 16 per pass, one notification per tree and pass; `.pdmount` reserved (M5.2, M5.7, V-4, V-8) | accepted | user | 2026-11-12 |
| D097 | Release archives with cargo-dist, built by GitHub Actions; a quick CI workflow on GitHub; a tag per milestone push (supersedes D089's "no Actions") | accepted | user | 2026-11-12 |
| D098 | `scripts/ci.sh` runs every step and reports all failures, with one locked scenario root per checkout; multi-task requests follow `docs/multi-task-runs.md` | accepted | user | 2026-11-12 |
| D099 | Before M6: rebase the SDK fork onto upstream 0.5.1, check PdMount and the fork against the newest official SDK, and a Fable security review (M6.0.1–M6.0.4) | accepted | user | 2026-11-12 |
| D100 | `doctor` warns when an installed service's session bus is not the desktop's, so the keyring and notifications do not reach the service (M5.16); amended: as built in M5.16 | merged into D102 | claude | 2026-11-12 |
| D101 | Keyring calls first ask whether a Secret Service owns its name, and say "none running" or "starting" instead of pointing at an unlock dialog (M5.16); amended: as built in M5.16 | merged into D106 | claude | 2026-11-12 |
| D102 | The desktop hands its session bus to the service (`session attach` at each login, saved across restarts and before the daemon starts); the bus chosen per service, owned before activatable; the desktop's display for the daemon's own bus; `doctor` warns when the buses differ (M5.16, M5.17) | accepted | user | 2026-11-12 |
| D104 | A read-only command does not open a keyring unlock dialog: `status` without a daemon checks the collection's lock state first and reports the session as unknown (M5.6 finding 7) | merged into D106 | claude | 2026-11-13 |
| D105 | `status` counts the oldest entry's age from when it was queued, kept in the store (`queued`, migration 4) (M5.6 finding 3) | accepted | claude | 2026-11-13 |
| D106 | The keyring at start and in queries: a Secret Service's ownership is checked before calls ("none running", "starting"); read-only commands never open an unlock dialog; a daemon whose keyring does not answer mounts at once in `needs_login` with the disk cache closed and finishes its start later; a failed token write after a verified session fails nothing (M5.6 findings 6–8, M5.16, M5.17) | accepted | user | 2026-11-12 |
| D107 | After the M5.9 probe: other users' volumes poll every 10 min (30 s for the share in use), same-name shares get the owner as suffix, the cache uses Proton's 512 px WebP thumbnail as PNG (amends D080, D081) | merged into D112 (polling, names) and D115 (thumbnails) | user | 2026-11-13 |
| D108 | `pdmount login` with a working session says so and changes nothing; `login --force` signs in anew; a sign-in the user asked for is announced as "sign-in link ready" (amends D042) | accepted | user | 2026-11-14 |
| D109 | A service start that fails before readiness is final: the OpenRC script stops its supervisor, the systemd unit does not restart on the start-failure exit code; a crash after readiness is still restarted (finding 5; amends D094) | merged into D094 | user | 2026-11-14 |
| D110 | Further trees: one engine per tree with its own state under `trees/<key>/`, one profile-wide disk cap and one set of session limits, a router only for mounts with several trees, a write gate beside the access rules, one poller per volume with per-tree cursors, `[[roots]]` with a test-only kind; roots mount in the background after the readiness report (or a keyring wait), per-mount states so `status` never waits, an outside or forced unmount is noticed, dead mounts cleared; the stop drains and stops all mounts at once, a second signal hurries it; a gone share's engine retired, its cleanup tracked, a removed tree answers ENOENT/EIO, `reset --orphan-trees`; the session's gate queues turns only, the event sync's turns wait for users at most 2 s, turns hold metadata only (pins' blocks and thumbnails on the prefetch slot); the refresh task is a background task that ends when the root is gone | accepted | user | 2026-11-14 |
| D111 | Bulk-read guard: one per session over all trees; 10 different files opened within 5 s begin a scan, an open after which at most one was opened within the window ends it; the first 8 MiB read through a handle opened during a scan are scan reads: one download at a time over the session, starts 100 ms apart, none while a user's request is in flight, at most 20 s of waiting, no readahead; a user's read of the same block raises it to interactive; scan blocks fill at most 10 % of the disk cap, the oldest evicted first, and are forgotten when they leave the disk or another read downloads them; `[scan]` keys | accepted | user | 2026-11-15 |
| D112 | Shared-with-me: one tree per share from the listing, read at the mount and on the core stream's `DriveShareRefresh`; other users' volumes polled every 10 min, 30 s for the share in use until 5 min without a use (amends D080); a shown name stays with its share, later or renamed shares get `<name> (<owner>)`, kept in `shared-names.json`; shared files in `Shared files`; trees in never-reused slots; a share goes on the listing or its root's first "not found" (degraded is not absent); at most 32 shares | accepted (amended 2026-11-19) | user | 2026-11-13, 2026-11-19 |
| D113 | Photos: a read-only tree that is not an engine (`ReadOnlyTree`, `RoFs`) on the session's gate and bulk-read guard; folders in stages (timeline in PdMount's own types, read to its real end; names when a month is opened, in batches of 50, a user's request fetching its batch; events with a cursor that always moves and `pending`); its own `photos` table; Live Photos' videos beside their photo. Backends: degraded is not absent (`get_nodes_checked`, `shared_listing`), one session per Photos call, tasks restarted after a panic | accepted | user | 2026-11-15 |
| D114 | Writes in shares: the gate follows the listing's role; a lost right or a refusal holds the queue; a share takes only the profile's `.pdignore`, never its own `/.pdignore`; a gone share's queued changes and staged content not uploaded (local-only files, edits in a local-only folder) go to `orphaned/`, its state purged only when all were exported; the marker per root, nameless in shares; `TARGET=share` for the scenarios | accepted (amended 2026-11-18) | user | 2026-11-15, 2026-11-18 |
| D115 | Photos' stored thumbnails: only Proton's 512 px WebP, as PNG, never the 1920 px preview (amends D081); PdMount checks each against its revision's signed manifest (the SDK's `enumerate_thumbnails` checks nothing), a listing per photo on the session's gate, `normal`/`large`/`x-large` scaled down, GLib's URI escaping, files kept while their URI and mtime match, notes per session; every WebP frame's size read from its own header and checked before decoding | accepted | user | 2026-11-13 |
| D116 | Journal waits: a folder's trash that waits for a child depends on the child's entry instead of a doubling back-off; a dependency made only by a wait that leaves at once wakes nothing; waits are counted apart from failed attempts and keep a change made meanwhile; a deleted folder whose child went into a local-only folder is kept; cycles of nodes waiting for each other's places are broken through `.pdmount-swap-<ino>`, a node found at its own swap name is its own move aside whose reply was lost (V-7); a moved-aside tombstone keeps its name in `queue`; a hold covers entries made while it lasts and keeps other park reasons | accepted | user | 2026-11-15 |
| D117 | Cycles of nodes waiting for each other's places are broken through `.pdmount-swap-<ino>`: a node with a remote place whose dependencies lead back to it moves there first (any length, not only a swap of two); a folder whose trash waits while a local node is placed at its remote name moves there first and is trashed under it. Amended (M5.8, V-7): a node found at its own `.pdmount-swap-<ino>` in its known folder is its own move aside whose reply was lost; only its remote state takes that name, never its local one | merged into D116 | user | 2026-11-15, 2026-11-16 |
| D118 | Further roots at the stop, after a crash and when a share goes: the stop drains and stops the mounts all at once and takes an unmount's mount, a second signal hurries them, dead root mounts are cleared, a gone share's engine is retired and its cleanup tracked, a removed tree answers ENOENT on names and EIO on handles, `reset --orphan-trees` | merged into D110 | user | 2026-11-15 |
| D119 | Photos and backends after the M5 review: PdMount's own timeline types (tags and capture times as numbers); a read ends only at its end (an empty page after a link is not the end) and goes on after an error; the cursor always moves on, unread links wait in `pending`; new photos searched beyond the first page at most every 5 min, strangers looked at again at their next event; a user's month request fetches its batch itself; degraded is not absent (`get_nodes_checked`, `shared_listing`); one session per Photos call; tasks restarted after a panic | merged into D113 | user | 2026-11-15 |
| D120 | Gate, scan and lifecycle after the M5 review: a turn waits for users out of the gate's queue; the event sync's turns wait for users at most 2 s, still paced; turns hold metadata requests only (a pin's blocks and Photos' thumbnails ride the prefetch download slot; amends D060's fetching); the refresh task is a background task and ends when the tree's root is gone or refused; an interactive read raises a waiting scan download; scan blocks forgotten when they leave the disk or are downloaded again by another read | merged into D110 (session gate, refresh task) and D111 (scan downloads and blocks) | user | 2026-11-15 |
| D121 | Journal fixes after the M5 review: a deleted folder whose child went into a local-only folder is kept (its trash looped once a second); a dependency made only by a wait that leaves at once wakes nothing; waits are counted apart from failed attempts and keep a change made meanwhile; a hold covers entries made while it lasts and keeps other park reasons; a moved-aside tombstone keeps its name in `queue` | merged into D116 | user | 2026-11-15 |
| D122 | M5's scope and exit: Computers (M5.11 read-only, M5.14b read-write) are out of M5's scope, no device on the test account, their specification kept for later; X10 gets no scenario of its own, x17's thumbnail checks and the bulk-read guard's mounted and unit tests count for M5's exit | accepted | user | 2026-11-15 |
| D123 | X10 (a file manager over 2,000 images) gets no scenario of its own: x17's thumbnail checks and the bulk-read guard's mounted and unit tests count for M5's exit | merged into D122 | user | 2026-11-15 |
| D124 | Security review V-1, V-2: a tree on another user's volume takes no rules from its root's `/.pdignore`, only the profile's own; a gone share's local-only files are exported to `orphaned/` like its queued changes, its state purged only when all were exported (amends D114) | merged into D114 | user | 2026-11-17 |
| D125 | Security review V-3: a share keeps the name it is shown under while it is listed; a share that arrives later or is renamed never takes a shown name, it gets the suffix; names kept in `shared-names.json` across remounts (amends D107's naming rule as built in D112) | merged into D112 | user | 2026-11-17 |
| D126 | Security review V-4, V-8: other devices' pending markers are read only in trees whose write gate is open (none in a viewer's share), at most 16 per pass, one notification per tree and pass, `+N more` in `status`; a marker `time` out of range is refused, not a panic; an adopted own marker is trashed only while it keeps its name and folder (amends D076, D096, D114) | merged into D096 | user | 2026-11-17 |
| D127 | A pdmount mount is stale only when dead (`statfs` answers ENOTCONN); another profile's live mount is never detached and refuses `--clear-stale`, `--if-stale`, `mount` and `unmount`; mounts are `fsname=pdmount:<profile>`; `service install` refuses and `doctor` warns when profiles share a mountpoint (V-6) | merged into D093 | user | 2026-11-17 |
| D128 | A clean file removed remotely (trash, a move it cannot follow) and then written or truncated through a handle opened before comes back as a new local node with its removed folders still in memory, under its old name or a conflict name, into the root if its folder is no longer known; `RemoteDeleteLocalEdit` recorded; a locally unlinked file stays gone | accepted | user | 2026-11-17 |
| D129 | At a milestone's publication its commits become one commit (D090) and its decisions are consolidated: amendments folded in, related entries merged under one ID, `merged into Dnnn` stubs for the rest | accepted | user | 2026-11-17 |
| D130 | Security review V-3 (M6.0.3): an event page that every tree fails with a non-transient error is given up at its third failure, every tree of the volume refreshing from a fresh cursor; in the fork's P13 batch a node under an undecryptable parent is degraded, not a failure of the batch | accepted | user | 2026-11-19 |
| D132 | Nodes that do not decrypt or verify (fork P26, P27, M6.0.6): a listing names its degraded children apart; a known one keeps its entry, an unknown one is not shown, and a folder deleted locally whose remote copy holds one is kept; a node whose signatures do not verify is found when decoded, kept in a `signatures` table (schema 5) with a digest per failed part, and refused (EACCES for opening, changing, renaming, moving, deleting; nothing created or moved into a folder whose key failed) in My Files, Photos and own test roots until `pdmount signatures accept <id>`, only reported in shares (`signatures = "refuse" \| "warn"` per root); `signatures list`, `signatures check`, a notification per tree at most every 10 min, a `status` line | accepted | user | 2026-11-19 |
| D133 | Crypto time (M6.0.7, V-8, V-9): every signature is verified at server time, as keys and signatures are made (fork P29); the offset comes from the Drive API host only, the first within a day, a change of more than a minute after a second answer (P19 amended); `doctor`'s clock line shows the mount's offset | accepted | user | 2026-11-19 |
| D134 | Choices D132 left open for unverified signatures (M6.0.6): the digest per failed part over its claimed signer and the name or the link; an accept covers the same failures or fewer; found nodes in a `signatures` table beside the `remote` rows; ids from the link's hash; a folder's open, chmod, truncate and utimes refused too, and a rename within a folder whose key failed; test roots by volume; `check` through the tree, path in My Files only | merged into D132 | claude | 2026-11-19 |
| D135 | Large-file reads (M6.0.11): block lists read by range, in pages of 20 (the JS SDK's), the layout from the claimed block sizes, a listed target kept 10 min and listed again with its page alone; the manifest still verified before a block is given, its other pages listed beside the first download; a video's thumbnail checked as the official clients check one; readahead only once reads in order cross into the next block, and for Photos too, on the session's readahead permits | accepted | user | 2026-11-19 |
| D136 | `cache wipe` reaches every mount (M6.0.10): no path wipes every tree's cache; a relative path is My Files', an absolute one is resolved by the mount it is in (My Files, Photos, a share); the reply names what each tree freed. Amends D110's "path commands reach My Files only" for this command | accepted | user | 2026-11-20 |
| D137 | A slow-download notification (M6.4): after a user's read has waited 5 s for a file's blocks, a notification names the file and its size; one per file per 10 min, summed beyond three per 30 s, closed when the wait ends; `notify.downloads` (default `true`) turns it off | accepted | user | 2026-11-20 |
| D138 | The notification client (M6.1): zbus on a runtime of its own, one connection per bus, capabilities per connection and again when the service changes owner (M6.5 V-4), handles of bus and id, `notify-send` removed, stub server `pdmount fake notifications` for the scenarios | accepted | user | 2026-11-20 |
| D139 | Conflict notifications (M6.2): one announcer per daemon (three per 30 s for the profile, `notify::Burst`), conflicts looked up when sent and only while `open`, path and plain words per kind; one rule for names in notifications (`clean_name`: control, bidirectional and invisible characters, blanks that are letters, slash look-alikes); **Show** by `FileManager1.ShowItems`, `xdg-open` on the folder only on the bus's error reply (absolute `PATH` directories, in `/`, without `NOTIFY_SOCKET`), once per notification; notified when the server took it (M6.5 V-2, V-3, V-6, V-8, V-9) | accepted | user | 2026-11-20 |
| D140 | Conflicts missed while no desktop ran (M6.3): `conflicts.notified_at` (store schema 6, old rows migrate as notified), set when the service took the notification; unshown `open` conflicts of every tree go out when the daemon starts or the notification service or its bus appears (`NameOwnerChanged`, a bus tried again every 60 s), up to three on their own, more in one summary; with `notify.conflicts = false` they are marked without a notification | accepted | user | 2026-11-20 |
| D141 | The M6 notifications after their security review (M6.5): **Show** opens the folder through `xdg-open` only on the bus's error reply, never after a lost connection or a timeout, and once per notification; capabilities asked again when the service changes owner; `clean_name` also replaces invisible characters, blanks that are letters and slash look-alikes; `xdg-open` from an absolute `PATH` directory, in `/`, without `NOTIFY_SOCKET`; the desktop checks by hand as X21 | merged into D138 (capabilities), D139 (**Show**, `clean_name`, `xdg-open`) and D142 (X21) | claude | 2026-11-20 |
| D142 | M6's checks by hand on GNOME and KDE (X21, `scripts/repro/m6-desktop.sh` on a fake drive, its steps tested by `m6desktop.sh`) not run: the user accepts the risk (no machine to install on); the stubs on private buses (X6, X20) are M6's evidence, the script kept for a later check | accepted | user | 2026-11-20 |
| D143 | Orchestration profile `docs/orchestration.md` for multi-task runs (pointing to `docs/multi-task-runs.md`, D098 unchanged); every new or changed plan task meets the task specification T1–T9, with a Fields block (Acceptance, Areas, Size, Decision, Marks) in its plan section; **user-run** marks tasks the user runs or gates | accepted | user | 2026-12-05 |
| D144 | Extended-attribute signatures count (M7.0.4, parity U8): fork P27 amended as the official SDKs (a file's revision extended attributes in `content_author`, a folder's and the content key in `author`); PdMount's part `content-key` becomes `content`, the active revision's extended attributes, with a digest over the link and the revision; `key` also covers the content key and a folder's extended attributes; D132's refusal unchanged in kind, wider in reach | accepted | user | 2026-12-05 |
| D145 | Encrypted block bodies bounded (M7.0.5, security review V-11): a fixed cap of 8 MiB on the encrypted body of a block or thumbnail the fork downloads (P2 amended; PdMount's own Photos thumbnail reader caps at 1 MiB), checked against `Content-Length` before the body is read and while it is read; over it, a `DataIntegrityException` that is not retried; no config key (value chosen by the user, 2026-12-15); a storage error's body bounded at 64 KiB (M7.0.7a) | accepted | user | 2026-12-15 |
| D146 | D132's key-swap gap closed (M7.0.6): the `key` part's digest covers the link, the claimed signer and the hex of the fork's digest of the link's key material (P27 amended again: node key, passphrase signature and signature email, a file's content key and its signature, a folder's hash key and extended attributes; not the encrypted passphrase, which a move rewrites; scope chosen by the user, 2026-12-15), so an accept holds for that key material only; `name` and `content` unchanged; no store migration, an accept of the old `key:` form asks again once; an all-zero digest hashed as it is; the fake swaps key material with `fake unverified --rekey`. Amended (M7.0.7b): every write passes the key material the tree knows of the nodes it encrypts to (kept in the store since schema 7), a changed one is decoded again and the write refused (EACCES, parked) if the node now is, else retried once; a node whose accept stops covering it is logged at WARN and counted in the notification; known gap: the `content` token covers the link and revision id only. Amended (M7.0.7c, user's choice): an accept retries the parked writes its node refused (the link kept with the park, in memory) and lifts the EACCES their refusal left, and the notification counts nodes newly found or no longer covered by their accept | accepted | user | 2026-12-15 |

---

## D001 — Standalone crate, not a pdcli fork
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** pdcli 0.4 already mounts Proton Drive, but its write sync breaks rsync and git (verified by the user). It also has
  structural latency problems.
- **Decision:** Build a new, mount-only workspace. Borrow small pdcli modules (credentials, pdignore matcher, service unit) under
  MIT with attribution.
- **Alternatives:** Fork pdcli's mount: it would inherit the synchronous trait, the global mutex and the journal semantics. Contribute upstream: this would depend on the
  maintainer accepting a redesign.
- **Consequences:** More initial work. Both tools can run side by side (separate config, keyring service and session).
- **Refs:** docs/pdcli-evaluation.md; DESIGN.md §2.1, §3.1.

## D002 — Community SDK via patched fork + upstream PRs
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** The SDK has defects that block a mount. Files over 40 MiB are truncated; the reported size and mtime are wrong; tokens are not refreshed on 401; errors are untyped.
- **Decision:** Pin a fork with `[patch.crates-io]`, put one fix per upstream PR, and drop each patch once it is merged.
- **Alternatives:** Work around the defects inside PdMount: duplicated logic. Write our own API client: the most work.
- **Consequences:** Fork maintenance. PdMount code touches only the `Backend` trait.
- **Refs:** docs/sdk-patches.md; DESIGN.md §2.2, §3.2; TODO.md Q4. PR submission deferred by D023.

## D003 — Scope: My Files only
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** Proton Drive also has Shared-with-me, Computers, Photos and Trash.
- **Decision:** v1 mounts My Files only.
- **Alternatives:** Mount the other trees too; that adds work without serving a requirement.
- **Consequences:** The other trees are non-goals for v1.
- **Refs:** DESIGN.md §1.2.

## D004 — Rust with fuser
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** Language choice.
- **Decision:** Rust (edition 2024) with fuser 0.18 and the pure-Rust mount through fusermount3.
- **Alternatives:** Go with go-fuse and go-proton-api; not chosen.
- **Consequences:** Depends on the community Rust SDK (D002). Building needs Go, clang and protoc for `gopenpgp-sys`.
- **Refs:** DESIGN.md §4.

## D005 — rsync and git scenarios are the milestone functional tests
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** pdcli's failures showed up in rsync and git workflows.
- **Decision:** Every milestone's exit criteria are scripted scenarios (R*, G*, plus N*, A* and M*), run in the `live`, `remount`, `crash`,
  `fresh` and `second` modes. On a fresh client or second device, an empty `rsync -ani` result is the acceptance test that size and mtime
  are read correctly from the API.
- **Alternatives:** Only generic POSIX suites; they miss the patterns rsync and git actually use.
- **Consequences:** The scenario scripts are deliverables in their own right.
- **Refs:** DESIGN.md §15.2, §15.3, §16.

## D006 — Low latency is a hard requirement
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** Earlier attempts took 1–2 s per operation.
- **Decision:** An explicit mechanism, not best effort: local-first metadata, write-back, prefetch and pins, kernel caching with
  invalidation, measured SLOs and a network guard on the hot path.
- **Alternatives:** None considered.
- **Consequences:** The design is local-first, so a durable journal and conflict handling are required (D007).
- **Refs:** DESIGN.md §5.

## D007 — Multi-device use, conflicts expected, zero data loss
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** Several devices, and the official apps, edit the same tree at the same time.
- **Decision:** Conflicts are normal operation. Every version that was acknowledged to an application must remain reachable.
- **Alternatives:** None considered.
- **Consequences:** Base-revision tracking, three-layer detection and conflict copies (D015, D016).
- **Refs:** DESIGN.md §10.

## D008 — Per-path ro/rw access control, changeable and listable at runtime
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** Some subtrees must be protected against local writes.
- **Decision:** A rule sets a path and its sub-entries to Read or Read+Write. It can be set, unset and listed with the CLI while
  the filesystem is mounted.
- **Alternatives:** Only a mount-wide `-o ro`.
- **Consequences:** Rule store, enforcement in handlers, kernel invalidation on change (see D011, D019).
- **Refs:** DESIGN.md §11.

## D009 — CLI convention: path is the last argument
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** The draft had `access set <path> ro|rw`.
- **Decision:** Options first, then the verb or mode, then at most one positional path, which comes last. Example: `access set ro|rw <path>`.
- **Alternatives:** —
- **Consequences:** Applied to every subcommand (DESIGN.md §14.2), e.g. `conflicts resolve keep-both <id|path>`.
- **Refs:** DESIGN.md §14.1.

## D010 — Web auth both opens the browser and prints the link
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** Login is the browser session fork. Headless and SSH sessions cannot open a browser.
- **Decision:** The link is always printed. The browser opens according to `--browser`/`--no-browser` or `auth.browser = auto|always|never`.
  Under systemd, the link is shown in `status` and in a desktop notification.
- **Alternatives:** —
- **Consequences:** The M0 exit criterion tests both paths.
- **Refs:** DESIGN.md §12.2.

## D011 — Access rules bound to the node, not the path string
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** D008 does not say what happens to a rule when its entry is renamed, moved or deleted.
- **Decision:** A rule attaches to the node (`link_id`, or `ino` before upload). It follows renames and moves, including remote ones.
  When the node is deleted, the rule becomes `orphaned` and is never applied to a new entry with the same name.
- **Alternatives:** Path-string rules: they survive delete and recreate, but a remote rename silently unprotects the subtree.
- **Consequences:** `list` shows both the current path and the path recorded when the rule was set.
- **Refs:** DESIGN.md §11.1. Accepted by user 2026-10-20.

## D012 — fsync default `local`
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** git fsyncs refs and packs on every commit. Blocking each fsync on an upload would cost several network RTTs per commit.
- **Decision:** By default, fsync means the data is durable on the local disk and guaranteed to be uploaded later. `fsync.mode = remote`, per glob, makes fsync block until the upload finishes.
  `pdmount sync <path>` is an explicit barrier that waits until everything under the path is uploaded.
- **Alternatives:** Always remote: correct "on server" semantics, but too slow for git.
- **Consequences:** A successful fsync does not mean the data is on the server.
- **Refs:** DESIGN.md §5.6. Accepted by user 2026-10-20.

## D013 — Directory mtime local-only until a folder update API exists
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** The folder XAttr can be set at creation (P5). No update API is known.
- **Decision:** Directory mtime and mode are stored locally. Only the creation-time mtime is sent remotely.
- **Alternatives:** Re-create folders to change their mtime: destructive and expensive.
- **Consequences:** Scenario R1 uses `--omit-dir-times` in `fresh` and `second` modes.
- **Refs:** DESIGN.md §8.6; TODO.md Q2. Accepted by user 2026-10-20.

## D014 — Sync fuser trait with tokio dispatch
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** fuser 0.18's `AsyncFilesystem` covers only lookup, getattr, read and readdir (`fuser/experimental.rs:220-257`).
- **Decision:** Use the synchronous trait. Hot operations are answered in RAM. Slow operations move the `Reply` into a tokio task with a deadline. Every callback runs inside
  `catch_unwind`.
- **Alternatives:** The async trait: it cannot carry a read-write filesystem.
- **Consequences:** Deadlines are mandatory, because FUSE_INTERRUPT is unsupported.
- **Refs:** DESIGN.md §4. Accepted by user 2026-10-20.

## D015 — Conflict policy: keep both, first committer keeps the name
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** D007 requires zero data loss.
- **Decision:** The server version keeps the name. The other version becomes `<stem> (conflict <device> <UTC time>)<.ext>`.
  A remote delete combined with a local edit resurrects the file. A local delete combined with a remote edit does not trash the file.
- **Alternatives:** Last writer wins: loses data. Three-way merge: not generally possible for binary files.
- **Consequences:** Conflict copies need user attention (`conflicts` CLI, notifications).
- **Refs:** DESIGN.md §10.5–§10.8. Accepted by user 2026-10-20.

## D016 — Identical content (SHA-1) is never a conflict
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** git objects and packs are content-addressed, and rsync re-runs write identical bytes.
- **Decision:** If a snapshot's SHA-1 equals the remote active revision's SHA-1, adopt the remote revision and skip the upload.
- **Alternatives:** Always create conflict copies: noisy, and it breaks `.git`.
- **Consequences:** Needs the decrypted SHA-1 from P4.
- **Refs:** DESIGN.md §10.3. Accepted by user 2026-10-20.

## D017 — Kernel writeback cache off in v1
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** With writeback cache the kernel owns mtime and size and holds dirty pages.
- **Decision:** Off in v1. M4 runs an experiment behind `kernel.writeback_cache`, and it becomes the default only if the full scenario suite passes.
- **Alternatives:** On from the start: risks `rsync -t` and invalidation correctness.
- **Consequences:** More write requests reach the daemon; acceptable because throughput is limited by uploads.
- **Refs:** DESIGN.md §5.4.1; outcome of the experiment in D064. Accepted by user 2026-10-20.

## D018 — `.pdignore` default empty; ignored means local-only
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** pdcli's default list includes `.git/` and `*.tmp`, and its ignore handling trashes originals when files are saved atomically.
- **Decision:** The default list is empty. Ignored files persist locally and are never uploaded. A rule only blocks creating new remote nodes.
- **Alternatives:** Ship a default list: it breaks git.
- **Consequences:** Users opt in to ignore rules.
- **Refs:** DESIGN.md §7.7. Accepted by user 2026-10-20.

## D019 — Denied writes return EROFS
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** D008 needs an error code for writes in a `ro` subtree.
- **Decision:** EROFS for all denied writes. Write bits are cleared in the reported mode.
- **Alternatives:** EACCES/EPERM: these read as permission problems, which misleads users.
- **Consequences:** rsync and git report "Read-only file system".
- **Refs:** DESIGN.md §11.2. Accepted by user 2026-10-20.

## D020 — No AutoUnmount without `user_allow_other`
- **Status:** accepted (systemd part superseded by D059)
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** fuser refuses AutoUnmount without `allow_other`/`allow_root` (`fuser/session.rs:163-171`), and this machine's
  `/etc/fuse.conf` lacks `user_allow_other`.
- **Decision:** Don't depend on AutoUnmount. Use systemd `ExecStopPost=fusermount3 -uz` and `unmount --force` instead. `doctor` explains the fuse.conf option.
- **Alternatives:** Require the user to edit `/etc/fuse.conf`.
- **Consequences:** After `kill -9`, the mount must be cleaned up explicitly (tested in M1).
- **Refs:** DESIGN.md §14.4. Accepted by user 2026-10-20.

## D021 — Handoff docs: AGENTS.md, TODO.md, this log
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** Sessions need a reliable entry point and must be able to tell fixed decisions from proposals.
- **Decision:** Agent instructions live in `AGENTS.md`, and `CLAUDE.md` only refers to it. Status and next steps go in `TODO.md`. Decisions go in this log
  (format suggested by Claude).
- **Alternatives:** Everything in CLAUDE.md, or in user-local memory: tool-specific, and not versioned with the repo.
- **Consequences:** These files are updated as part of every session (rules in AGENTS.md).
- **Amendment (2026-10-28, user):** the per-session handoff history moved from TODO.md to `docs/handoff-log.md`, which is
  not read at session start; TODO.md keeps the current state, standing notes and known gaps (it had grown to about
  27k tokens, read in full at every session start).
- **Refs:** AGENTS.md; TODO.md; docs/handoff-log.md.

## D022 — SDK fork hosted in a local bare repo
- **Status:** superseded by D089
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** D002 requires a fork of the SDK. Its hosting was open (TODO.md Q4).
- **Decision:** The fork is the local bare repo `<fork>`. The path follows the existing `<name>.git`
  pattern and was chosen by claude; the user only specified "local bare repo".
  - Remote `upstream` = `https://github.com/tirbofish/proton-sdk-rs2`.
  - The tag `base/0.4.0` = `409ca119` (upstream `main`, the same commit as the published 0.4.0 crates).
  - Integration branch `pdmount`, which PdMount pins.
  - One branch per patch.
- **Alternatives:** A GitHub fork. It would allow opening upstream PRs directly; that is left open as Q8.
- **Consequences:**
  - `[patch.crates-io]` uses `git = "file://<local bare repo>"`. This was verified with `cargo generate-lockfile` on 2026-10-19.
  - CI cannot fetch a local repo. CI needs either a mirror or vendored sources (see M0.7).
  - Submitting patches upstream needs a separate route (Q8).
- **Refs:** docs/sdk-patches.md "Fork repository"; TODO.md Q4, Q8. The CI consequence was revised by D023: CI runs locally and reads the fork through `file://`, so no mirror is needed.

## D023 — GitHub use postponed until further notice
- **Status:** superseded by D089
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** Upstream PRs (D002), hosted CI (DESIGN.md §15.1) and a possible GitHub fork (D022, Q8) all assumed GitHub.
- **Decision:** Until the user lifts this:
  - Not allowed: creating GitHub repos or forks, opening PRs or issues, using GitHub Actions, or pushing to GitHub.
  - Still allowed: read-only `git fetch upstream` from the public `tirbofish/proton-sdk-rs2`, used only when rebasing the fork.
- **Alternatives:** —
- **Consequences:**
  - Fork patches are kept as upstream-ready branches but not submitted (Q8 deferred).
  - CI runs locally (`scripts/ci.sh`, TODO.md M0.7).
  - The fork stays local only (D022).
- **Refs:** docs/sdk-patches.md; TODO.md M0.7, Q8; DESIGN.md §15.1.

## D024 — Keyring calls time out after 20 s and fall back to 0600 files
- **Status:** superseded by D029
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** During the M0 sign-in smoke test, `set_password` on the Secret Service never returned (probably a locked
  collection waiting for an unlock prompt), so `pdmount login` hung before showing the link. A daemon under systemd would
  hang the same way.
- **Decision:** Run each keyring call on a helper thread with a 20 s timeout. On timeout, use the mode-0600 files in the
  profile data directory (the existing no-keyring fallback) for the rest of the process, and log a warning. A later
  process tries the keyring again and moves the secrets into it once it answers.
- **Alternatives:** Block until the user unlocks: hangs forever without a desktop. Files only: weaker at rest than an
  unlocked keyring.
- **Consequences:** With a locked keyring, secrets sit in 0600 files (full-disk encryption recommended, §17). If
  the keyring keeps not answering, each command waits up to 20 s once.
- **Refs:** DESIGN.md §12.1; crates/pdmount/src/credentials.rs. Cause confirmed by the user (2026-10-19): the keyring opened an
  unlock dialog while the terminal window was out of focus, and it went unnoticed. The user is setting up a sandbox user for
  agent work.
  Reproduced 2026-10-20 as the sandbox user with `scripts/repro/keyring-d024.sh`, against gnome-keyring in a private D-Bus session:
  - Locked collection, with a prompter that never answers (the unnoticed dialog): the bare `keyring` call
    (`dbus-secret-service` 4.1.0 waits up to a year for `Prompt.Completed`) was still blocked when killed after 90 s.
    PdMount fell back to the 0600 file after 20 s and logged the warning.
  - A later process with the keyring unlocked moved the session from the file into the keyring.
  - Locked, with no display (the real `gcr-prompter` cannot start): the prompt is dismissed at once and the fallback is
    immediate, so there is no hang. The hang needs a session where a dialog can appear.
  - `doctor` reports a locked keyring as OK, because its probe reads an entry that does not exist and so needs no unlock.

## D025 — Startup revalidation of listed directories until the event engine exists
- **Status:** superseded by D034 (2026-10-20): mounts resume the event stream; the listed tree is walked only for a refresh
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** M1 serves the stored tree immediately after a remount (§5.1), but the event engine that keeps it current is
  M3. Without a catch-up step, files changed by other clients while unmounted would stay invisible, and stale sizes would
  break rsync's quick check.
- **Decision:** After mounting, list every listed directory again in the background (4 at a time, root first), apply the
  differences like any listing and send the resulting kernel invalidations (§9.5). The event cursor is still recorded on
  the first mount (§9.1), so M3 can start polling from it.
- **Alternatives:** Do nothing until M3: stale views after every remount. Poll by re-listing periodically: costs one
  request per listed directory per interval, the problem events solve.
- **Consequences:** One listing request per listed directory per mount; changes made while mounted appear only after the
  next mount until M3. M3's `refresh` handling (§9.4) reuses the same code path.
- **Refs:** DESIGN.md §5.1, §9.4; crates/pdmount-core/src/engine.rs (`revalidate`). Accepted by user 2026-10-20.

## D026 — The mount daemon re-executes itself instead of forking
- **Status:** accepted (SIGHUP part superseded by D075, D092)
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** `pdmount mount` must return while the filesystem keeps running (§14.2). A classic `fork` + `setsid` daemon
  needs unsafe code, which the workspace denies, and forking a process that already started threads (tokio) is unsound.
- **Decision:** `pdmount mount` starts `pdmount mount --foreground` with `Command::process_group(0)`, stdin from
  `/dev/null` and output appended to the log file, then waits until the child's control socket answers `ping`. The
  foreground mode is also what a systemd unit runs.
- **Alternatives:** `fork`/`setsid` via `nix`: unsafe, and unsound after threads exist. Always foreground: unusable
  from an interactive shell without `&` and `nohup`.
- **Consequences:** The daemon is not a session leader; it ignores SIGHUP. Start-up errors are shown by reading the new
  part of the log file.
- **Refs:** DESIGN.md §14.4; crates/pdmount/src/daemon.rs. Accepted by user 2026-10-20.

## D027 — Speculative API work is paced and yields to user requests
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** In the first real-account run of M1, a `find` over 60 freshly mounted folders started listing and
  small-file prefetch for each folder (§5.3) at a concurrency of 4. Proton answered HTTP 429. The SDK retries with back-off
  longer than the 20 s metadata deadline, so four user-visible `opendir` calls returned EIO.
- **Decision:** All speculative API work goes through one gate: listing prefetch, small-file prefetch and startup
  revalidation (D025). It runs one request at a time, at most one start every 500 ms, and only while no foreground request
  is in flight (a listing or read that a FUSE request waits on). Readahead is not gated: it downloads from storage with
  a block map that is already known.
- **Alternatives:** Disable prefetch: loses §5.3's benefit for small files. A token bucket shared with foreground work:
  foreground would still queue behind background bursts.
- **Consequences:**
  - Prefetch finishes later. A folder of 1000 small files takes about 8 minutes to prefetch.
  - Revalidation of N listed folders takes about N/2 seconds.
  - Foreground requests are not paced at all. A cold `rsync` of 1000 small files still costs about 2 API calls per file
    (6 minutes in the M1 run). Q7 tracks the rate limits.
- **Refs:** DESIGN.md §5.3; crates/pdmount-core/src/gate.rs; TODO.md Q7. Accepted by user 2026-10-20.

## D028 — Real-account tests write only under `pdmount-test/`
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** From M2 on, scenario scripts write to the real account (`<test account>`, profile `default`). The account
  holds the M1 dataset `pdmount-m1/`, which later milestones keep reading.
- **Decision:** Agents and scripts create, change and delete only under `My Files/pdmount-test/`. Everything else is
  read-only for them.
- **Alternatives:** Writes anywhere except `pdmount-m1/` (not chosen).
- **Consequences:** Real-account scenario scripts take their target directory under `pdmount-test/` and clean it up
  there only. The persistable fake covers anything that would need to touch other paths.
- **Amended (user, 2026-11-15):** for M5.14a's real-account check, agents and scripts may also create, change and
  delete under `pdmount-test/` inside the folder the user shared with the test account as editor (its name is
  `PDMOUNT_WRITE_SHARE` in `.pdmount-local.env`). Reads of that share need no further asking (D030 still applies to long
  runs). The rest of the share stays read-only.
- **Refs:** AGENTS.md; DESIGN.md §15.3.

## D029 — Secrets in files only with `--allow-file-secrets` or `--force-file-secrets`
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-20
- **Context:** D024 fell back to 0600 files silently, whenever the keyring did not answer. The D024 reproduction
  (D024 Refs) also showed that any keyring error counted as "no entry". After a cancelled unlock dialog, PdMount reported
  "not logged in" and created a new cache key, which made the existing caches unreadable. The user decided that secrets
  may go to files in the user directory only when a command-line flag says so.
- **Decision:**
  - Three modes, from two mutually exclusive global flags:
    - no flag: keyring only;
    - `--allow-file-secrets`: the keyring, and 0600 files only when it is unavailable;
    - `--force-file-secrets`: files only, without touching the keyring.
  - A keyring answer is one of three: found, missing, or unavailable (no Secret Service, prompt dismissed, timed out,
    any other error). Only "missing" counts as no entry. Without a flag, "unavailable" fails the command and names the
    cause and the two flags.
  - A secrets file, if present, is the newest copy: every successful keyring write deletes it. It is read first, in
    every mode. Outside force mode it is then moved into the keyring and deleted, unless another daemon of the profile is
    running, in which case it is left in place.
  - Creating a new cache key deletes the profile's SDK caches and block cache, which the old key encrypted.
  - Keyring calls wait up to 120 s. After 2 s, a note on the terminal says an unlock dialog may be open behind
    other windows. After the keyring is unavailable once, the process stops calling it, except for one last token save
    when the daemon stops.
  - `login` ends the new server session if it cannot store it. `logout` reports keyring entries it could not delete.
    The daemon stores tokens only when they have changed. `mount` reads the stored session before it starts the
    daemon, so an unlock dialog appears while the terminal is waiting. The daemon is started with the same flag.
  - Tests use force mode, except tests that check keyring behaviour.
- **Alternatives:**
  - D024's silent fallback: puts secrets on disk without the user's consent, and hides cancelled dialogs.
  - A single flag: no way to keep agents and tests off a keyring that works.
  - An environment variable or config option: easier to leave on by accident (the user chose flags only).
- **Consequences:**
  - Without a session bus (the agent user, headless machines), every command that reads secrets needs a flag.
    The systemd unit and the scenario scripts pass one.
  - Switching between modes can create a new cache key, which costs a cache rebuild. In force mode, the session and
    the cache key must both be in files; otherwise a new login is needed.
  - After `logout --force-file-secrets`, keyring entries from earlier runs may remain until a `logout` without a flag.
- **Refs:** DESIGN.md §12.1, §12.4, §13.1, §14.1, §14.2; crates/pdmount/src/credentials.rs; scripts/repro/keyring-d024.sh;
  TODO.md M2.0b. Supersedes D024.

## D030 — Stress and conformance tests only on the fake; a load budget for real-account runs
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-20
- **Context:** The M2 exit check includes a 6 h fsx run, and the task did not say which backend it uses. fsx issues
  thousands of small writes and truncates per minute; against the real account that becomes a stream of revision
  uploads that could get the account banned. The M1 run already saw HTTP 429 at a concurrency of 4 (TODO.md Q7).
- **Decision:**
  - fsx, pjdfstest and the soak test run only over the fake backend. Its fault injection supplies latency and 429s.
  - Real-account scenario runs (only under `pdmount-test/`, D028) run one at a time, are not looped or repeated without
    a reason, and stop at the first HTTP 429 instead of retrying.
  - Datasets for many-small-file scenarios (G2, G3) stay modest until Q7 has measured limits.
  - Agents ask the user before starting any long-running test against the real account.
- **Alternatives:** A short fsx run against the real account: still upload-heavy, and it proves nothing the fake cannot.
- **Consequences:** The real API is exercised only by the scenario scripts. Rate-limit behaviour under load is learned
  from short, deliberate runs (Q7), not from stress tools.
- **Refs:** DESIGN.md §15.1, §15.3, §16; TODO.md M2.8, M2.9, Q7; AGENTS.md.

## D031 — Permission checks in the daemon, not `default_permissions`
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-20
- **Context:** §11.2 asked for two things at once: denied writes in `ro` subtrees return EROFS (D019), and `getattr`
  clears the write bits there with `default_permissions` enforcing them in the kernel. With `default_permissions`, the
  kernel checks the cleared bits itself and answers EACCES ("Permission denied") before PdMount sees the request, so
  `rsync` and `git` never report "Read-only file system". Found while writing scenario A1.
- **Decision:** Mount without `default_permissions`. The engine checks permissions itself, from the owner bits of
  the stored (unmasked) mode: read for opening to read and for `opendir`; write for opening to write and for
  truncation; write and search on a directory to change its entries; search for lookups; write on a directory moved
  to another parent. Only the mounting user reaches the mount (no `allow_other`, D020), so the owner bits are the ones
  that apply. EROFS for `ro` subtrees comes first, as on a read-only file system. `access(2)` is answered the same way.
- **Alternatives:**
  - Keep `default_permissions` and give up the cleared write bits: tools no longer see read-only before they try.
  - Keep both and accept EACCES: contradicts D019.
- **Consequences:** The daemon carries POSIX permission semantics for the owner. M2.9's pjdfstest subset checks them.
- **Refs:** DESIGN.md §11.2; crates/pdmount-core/src/engine.rs (`ensure_allowed`); D019. Accepted by user 2026-10-20.

## D032 — Replies wait for the store commit, so a daemon crash loses nothing acknowledged
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-20
- **Context:** Scenario G5 in `crash` mode lost git's last checkout steps (the `index.lock` → `index` rename, the HEAD
  update). The daemon had answered those requests, but their store rows were still queued when `kill -9` came, and git
  does not fsync them. §5.6 promised only fsync'd data across a crash, so this was allowed, but a daemon crash (bug, OOM
  kill) is far more likely than a power loss, and it left repositories half switched. TODO.md Q9 offered (a) fsync in the
  scenarios before the kill, or (b) commit the store before replying. The user chose (b), to be measured against the
  §5.7 SLOs.
- **Decision:**
  - A successful reply to a request that changes state (create, mkdir, unlink, rmdir, rename, setattr, open, write,
    flush, release) is sent once the store batch holding its rows has committed with `synchronous=NORMAL` (written to the
    WAL, no fsync). The fuser thread hands the Reply to the store writer and goes on; requests that queued nothing are
    answered at once. A crash of the daemon then loses nothing the kernel was told. A power loss still loses what was
    not fsync'd.
  - The writer never waits for the disk. A sync thread acknowledges durable writes after fsyncing the WAL (what
    `synchronous=FULL` did at commit), and checkpoints when the store is idle for 1 s or after 20 000 writes.
  - Staging removals are batched for 1 s to share one fsync.
- **Alternatives:**
  - (a) fsync before the kill in the scenarios: no hot-path cost, but real daemon crashes keep losing acknowledged
    renames.
  - Blocking the fuser thread until the commit: same guarantee, but 4 threads would serialize on the writer.
  - `synchronous=FULL` per reply: a fsync per namespace operation, several ms on SSD.
- **Consequences:**
  - Measured 2026-10-20 with `scripts/bench/latency.sh` (Python client timing 8 operations per iteration, fake backend
    on tmpfs, daemon state on the btrfs SATA SSD or on tmpfs; 1 client × 2000 iterations and 4 × 1000), p99 in µs,
    baseline (replies not deferred) → D032: btrfs 1 client create 84 → 214–285, other namespace ops 25 → 141–259, write 21 → 54–58; btrfs 4
    clients create 149 → 300–321, others 49 → 251–317, write 39 → 210–218; tmpfs 4 clients create 119 → 303, others
    76 → 262, write 63 → 210. Every case is within §5.7 (namespace < 2 ms, write < 1 ms); the maximum stayed ≤ 1.7 ms.
  - Getting there exposed three older stalls that hit every case, baseline included, and were fixed with it: the
    descriptor table growing under load (§4.4), staging files closed under the staged-map lock while btrfs flushed them,
    and inode reservations running out (now 16 384 at a time). Before D032's sync thread, a reply could also wait behind
    a `synchronous=FULL` batch: btrfs create p99 was 12 ms.
  - Proptests' `kill()` (store flushed first) now models the mount exactly.
  - RQ6 reworded by the user (2026-10-20) to match: acknowledged writes survive a daemon crash; fsync'd writes also
    survive a power loss.
- **Refs:** DESIGN.md §4.3, §4.4, §5.2, §5.6, §7.1; crates/pdmount-core/src/store/mod.rs (`Store::after`, `Syncer`);
  crates/pdmount-fuse/src/lib.rs (`PdFs::committed`); TODO.md Q9.

## D033 — Follow the official SDK's operational requirements: 5 block downloads, event-based sync before real-account runs
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-20
- **Context:** The official SDK's "Operational requirements" (`cs/README.md`) exist to "protect service availability",
  and PdMount must not put it at risk. They apply to clients that call the API without the official SDK, which PdMount
  does through the community SDK: they must match its caching, event-based sync, parallelism limits and exponential
  backoff. A review found:
  - Honest `x-pm-appversion`, official endpoints, the third-party notice, caching and backoff are met (P12's retry with
    `Retry-After` and a 60 s stop after repeated 429s; the journal's per-item backoff; paced background work, D027).
  - Block downloads could run 14 at a time (interactive 8, readahead 4, prefetch 2). The official SDKs limit transfers at
    two levels. C#: 6 files and 6 block transfers in total per direction (`cs/client/cs/src/Proton.Drive.Sdk/
    ProtonDriveClient.cs:28`, `Nodes/TransferQueue.cs:39-41`). JS: downloads 5 files with up to 10 blocks each
    (`download/queue.ts:17`, `download/fileDownloader.ts:22`); uploads 5 files with up to 5 blocks each and 40 MiB of
    expected size in total (`upload/queue.ts:11,20`, `upload/streamUploader.ts:69`).
  - There is no event-based sync yet (M3). Startup revalidation (D025) walks the listed tree on every mount, which the
    requirements forbid when frequent, and the real-account scenario matrix mounts about 60 times.
  - The planned event loop (§9.2: 5 s after activity, 15 s normal, 30 s idle) would poll more often than the official
    clients: 30 s for the own volume in the foreground, 10 min in the background, retries backing off by the interval
    times 1, 1, 2, 3, 5, 8, 13 (`cs/client/js/src/internal/events/eventScheduler.ts:1-2`, `eventManager.ts:4,132`).
- **Decision:**
  - Transfer limits stay slightly below the official SDKs (the user's choice): at most 5 block downloads in flight over
    all priorities, one below C#'s 6, with readahead 2 and prefetch 1 within them so interactive reads keep at least 2.
    Uploads go one file at a time with up to 6 blocks (the community SDK's fixed default, the same as C#); when P7's
    file limit is used (M4), files stay below 5 and blocks below 6.
  - Event-based sync is brought forward from M3 (TODO.md M2.10) and done before the real-account matrix. Once a stored
    cursor resumes the event stream at mount, startup revalidation (D025) runs only for a `refresh` (§9.4).
  - The event loop polls like the official clients: every 30 s, immediately again while `more` is set, retries at 30 s
    times 1, 1, 2, 3, 5, 8, 13 with jitter.
  - No switches or test-only settings that bypass these rules (proposed and dropped: turning revalidation off and
    lowering upload concurrency for test profiles).
- **Alternatives:** Config switches for test runs (rejected by the user: the product would still walk the tree on
  every mount). Keep 14 downloads and wait for 429s: the rules ask for the SDK's limits.
- **Consequences:**
  - Cold reads of many blocks are capped at 5 in flight; large sequential reads get less readahead.
  - Uploads already go out one file at a time: PdMount never sets P7's `max_concurrent_file_transfers`, so the SDK's
    default of 1 applies whatever `upload.concurrency` (4) says. Its 6 block uploads equal C#'s limit rather than staying
    below it; `ProtonDriveClient::new` cannot change that, so lowering it needs the SDK's lower-level constructor (M4,
    with P7). Done in M4.7 (D058): 4 files and 5 blocks, through fork patch P18.
  - The real-account matrix waits for M2.10. Remote changes become visible while mounted (within about 30 s), which
    M3's exit criterion asks for anyway.
- **Refs:** DESIGN.md §4.4, §5.1, §6.4, §9; crates/pdmount-core/src/cache.rs (`DOWNLOADS`); D025, D027, D030; TODO.md M2.10.

## D034 — Events are applied by listing the affected listed directories again
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-20
- **Context:** D033 brings event-based sync (§9) forward. Events carry only ids. DESIGN §9.3 planned to fetch each node
  with `get_nodes` and apply it to the tree directly, with its own rules per event kind and inode state. The tree already
  has one reconciliation for remote state, `Tree::apply_listing_at`, which handles moves between directories, pending local
  changes (placement, content, mode and mtime), stale data (`remote_stamp`), own trashes, name collisions and resurrection,
  and which the journal property tests have hardened (four bugs found and fixed there). A second rule set for events would
  have to reproduce all of it.
- **Decision:**
  - Resolve the links of a page with batched `get_nodes`, only for links the tree knows or whose parent is listed.
  - Skip echoes: nodes whose parent, name and active revision equal the tree's remote state. The executor records every
    remote change it makes there, so the client's own changes cost no listing.
  - For the rest, list again each listed directory the node is in now and was in before, a directory a node left after the
    one it entered (so moves keep inodes and listed subtrees).
  - Mounts resume from the stored cursor, so startup revalidation (D025) is gone. A `refresh` lists every listed directory
    in the background while events keep flowing from the fresh cursor; the cursor is stored again only after that pass
    succeeds.
- **Alternatives:**
  - Per-node application (§9.3's plan): fewer API calls when a busy directory changes often, but a second set of rules.
  - Refresh in the foreground of the event loop (the first version): simple, but a refresh of a large tree, paced at two
    listings a second, stopped every remote change from showing for minutes (seen in the scenario matrix: 499
    directories, 4.3 min).
- **Consequences:**
  - A real remote change costs one `get_nodes` per page and one listing per touched directory, at most once per poll
    (30 s) and paced (D027). A directory with many children that changes remotely at every poll costs a full listing each
    time; per-node application can replace this later if M4 measures it as a problem.
  - Tested by event tests on the fake (every kind, moves, echoes, local changes, pages, cursor durability, refresh with
    events during it), by the property tests with another device's changes, and by scenario E1.
  - The property tests found two bugs on the way, both fixed: a staging file left over from an upload revived old content
    after a crash once the remote revision had moved on; and that fix at first dropped staging of files written after an
    upload, because stored rows do not say `Content::Staged` (the generations decide).
- **Refs:** DESIGN.md §5.1, §7.5, §9.1–§9.4, §15.1, §15.3 (E1), §16; crates/pdmount-core/src/events.rs; D025, D027, D033.
  Accepted by user 2026-10-20.

## D035 — The Proton adapter fetches event nodes fresh, bypassing the SDK's entity cache
- **Status:** accepted
  Accepted by user 2026-10-21 (as amended: batched, P13).
- **Decided by:** claude
- **Date:** 2026-10-20
- **Context:** The real-account check of M2.10 showed `get_nodes` returning a file's previous revision a few seconds after
  PdMount committed a new one. The adapter used the SDK's `enumerate_nodes`, which answers from the SDK's entity cache;
  revision commits and other devices' changes do not update that cache (DESIGN F14). Own revisions therefore cost a
  listing each (not recognized as echoes), and, worse, another device's change to a node in that cache would match the
  tree's stale remote state and be skipped as an echo. The fake has no such cache, so the tests could not show it.
- **Decision:** `get_nodes` calls the fork's `get_nodes_uncached` (P13, amended 2026-10-21): it evicts the links' cache
  entries and fetches them again from the API with one `get_details` request per 50 links, one batch after the other, as
  the C# SDK's batch loader does (the JS SDK sends up to 100). The fresh nodes also refresh the cache for later SDK calls.
- **Amendment (2026-10-21):** the first version called `get_node_uncached` once per link: one request per node, 437
  during the calibration slice, most of them for our own creations. A check against the official SDK's operational
  requirements (`cs/README.md:38-47`: caching, event-based sync, parallelism limits, backoff) found no rule broken (the
  calls follow events, run one at a time and go through P12's backoff; evicting an entry an event names is what the JS
  SDK does, which marks it stale, `cs/client/js/src/internal/nodes/events.ts:31-46`), but the requirement to match the
  SDK's safety guarantees covers request volume, and both official SDKs batch these requests. The user asked for the
  batched patch before the real-account matrix.
- **Alternatives:**
  - `get_node_uncached` per link (the first version): correct, but one request per node.
  - `NodeBatchLoader` (50 links per call): it decrypts with the parent folder key from the secret cache (degraded when
    that is missing) and leaves the stale cache entries in place for later SDK calls.
  - Fetch lazily, when a node is next read, as the JS SDK does: a mount must know at once whether a change touches its
    tree.
  - Keep `enumerate_nodes`: misses other devices' changes.
- **Consequences:**
  - One API request per 50 changed nodes that the tree knows or that are in a listed directory, per page (30 s).
  - Not yet measured on the real account: the batched requests have only offline tests in the fork; the real-account
    matrix exercises them.
  - Verified on the real account: an overwrite's event is an echo again (no listing). Event kinds seen there: Create for
    new nodes, UpdateMetadata for a new revision, UpdateContent for a rename and for a trash (DESIGN §9.3).
  - The journal's conflict check (`same_content`) reads fresh state as well.
- **Refs:** DESIGN.md F14, §9.3; docs/sdk-patches.md P13; crates/pdmount-backend/src/proton.rs (`get_nodes`); D033, D034.

## D036 — Agents may empty the real account's trash when storage runs low during real-account tests
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-21
- **Context:** Every real-account scenario run deletes the previous run's area under `pdmount-test/`, and deleted nodes
  go to the trash, which presumably counts against the quota (the dataset about
  2.3 GiB). The full real-account matrix (60 runs) may fill it. Emptying the trash is account-wide, outside what D028
  allows.
- **Decision:** An exception to D028: during real-account tests, agents may empty the account's whole trash when storage
  is low: less than 1 GiB free before a run, or a run failed because the quota was full. Nothing else changes: writes
  stay under `pdmount-test/`, `pdmount-m1/` stays read-only.
- **Alternatives:** Delete from the trash only nodes that came from `pdmount-test/` (safer for other trashed items, but
  needs their origin; not asked for). Stop the matrix and ask the user each time.
- **Consequences:**
  - Anything else in the account's trash is deleted for good as well.
  - `pdmount trash empty --yes` (DESIGN.md §14.2) calls the SDK's `empty_trash`; it is refused while the profile is
    mounted. `tests/scenarios/run-all.sh` checks `pdmount status` before each real-account run and, below
    `TRASH_MIN_FREE` (1 GiB), unmounts and empties the trash. A run that fails on the quota stops the matrix
    (`STOP_ON=fail`); the agent empties the trash by hand then.
  - Each emptying is printed in the matrix output, with the storage before and after.
- **Refs:** D028, D030; TODO.md (M2.8 real-account matrix).

## D037 — Visibility SLO for remote changes: `sync.poll_interval` + 10 s
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-22
- **Context:** DESIGN.md §16 asked for remote changes to be visible within 30 s for M3. D033 fixes the event poll
  interval at a minimum of 30 s, as the official clients do, so the worst case is 30 s plus the `get_nodes` fetch, the
  listings and the D027 pacing: a hard 30 s bound cannot be met without polling faster than the official clients.
- **Decision:** The M3 exit criterion becomes "remote changes visible within `sync.poll_interval` + 10 s" (40 s at the
  default). D033 stays unchanged.
- **Alternatives:** A median of 30 s with a maximum of 45 s (needs many samples per run). A hard 30 s (needs polling
  below 30 s, against D033).
- **Consequences:** Every `second`-mode scenario run measures the delay with a marker file and fails above the bound
  (docs/plans/m3.md M3.18). E1's limit (75 s) is tightened to 40 s in M3.18. A conflicting file that stays open for
  writing surfaces only at close or at `upload.max_dirty_age`; the SLO covers visibility, not that case.
- **Refs:** DESIGN.md §9.2, §16; D033; docs/plans/m3.md M3.18.

## D038 — Fork patch P14: rename/move with a caller-supplied original name hash
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-22
- **Context:** Rename/rename detection (DESIGN.md §10.5) relies on the server's `OriginalHash` precondition. The SDK's
  `rename_node`/`move_node` compute that hash from the SDK's entity cache, which is often stale (F14, D035), and the
  Proton adapter cannot pass the hash it knows: `convert_node` leaves `name_hash` empty and `rename` ignores `expected`.
  So the precondition protects nothing on the real account, and a stale cache can even reject our own renames.
- **Decision:** A new fork patch P14 lets the caller supply the original name hash to `rename_node`/`move_node` and
  exposes a decoded node's name hash. The adapter fills `RemoteState.name_hash` from fresh node fetches and passes it.
  Each rename also gets a fresh pre-check (`get_nodes`) before it is sent.
- **Alternatives:** A pre-check only, without an SDK change: leaves a race window, as with trash, and keeps the stale
  cache hash in the request.
- **Consequences:** One more fork patch to carry and upstream later (D023). One extra `get_nodes` per rename or move.
  Whether the server enforces `OriginalHash` at all is verified in M3.1 (TODO.md Q1, Q6); if it does not, only the
  pre-check remains and DESIGN.md §17 gets a "rename race" risk.
- **Refs:** DESIGN.md §10.4, §10.5; docs/sdk-patches.md (P14, added in M3.1); TODO.md Q1, Q6; docs/plans/m3.md M3.1,
  M3.11, M3.12.

## D039 — M3 is implemented task by task from `docs/plans/m3.md`, one commit per task
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-22
- **Context:** The user plans M3 with Opus, has Sonnet implement it over several sessions, and reviews the result with
  Opus. The plan must therefore be detailed and self-contained, and the review needs small, separable changes.
- **Decision:**
  - The M3 task specifications live in `docs/plans/m3.md`; status and checkboxes stay in TODO.md.
  - Each implementing session does one task. It commits after `scripts/ci.sh` passes, one commit per task, message
    `M3.n: <title>`, never pushes. This is an exception to AGENTS.md's "commit only when the user asks" for M3.
  - Deviations from the plan are recorded in the commit body and in TODO.md Handoff notes.
  - M3.1 (the P14 patch and the Q1/Q6 check on the real API) and M3.21 (exit check) are done by Opus; real-account
    runs stay user-gated (D030).
  - The M3.0 commit is tagged `m3-start`, so the final review can diff `m3-start..HEAD`.
- **Alternatives:** Leave changes uncommitted until the user reviews them (one large diff to review).
- **Consequences:** The plan's decisions D040–D043 are created as `proposed` by the tasks that implement them, for the
  user's review.
- **Refs:** docs/plans/m3.md; AGENTS.md (Git); TODO.md (M3 tasks).

## D040 — Conflict engine rules: layers, lazy name clashes, minimal-chain resurrection, listing-time rename/rename
- **Status:** accepted
  Accepted by user 2026-10-26.
- **Decided by:** claude
- **Date:** 2026-10-22
- **Context:** M3 replaces the M2 stopgaps (a remote delete resurrected the whole subtree, rename conflicts retried until
  local intent won, a remote node on a locally used name was hidden for good) with the policy of DESIGN.md §10.5. The
  plan (docs/plans/m3.md) fixes the rules; M3.8 implements the listing side, M3.9–M3.11 the upload and namespace side
  (this entry is extended by them).
- **Decision (listing side, M3.8):**
  - **Detection compares revisions and placements, never event kinds.** The listing is the one place remote changes
    meet local state (`Tree::apply_listing_at`), so events, refreshes and plain listings behave alike.
  - **Layer 1:** a listing that shows another revision for a file with unuploaded content sets `remote_newer`
    (persisted) and sends a notice with id 0 (not registered yet; the upload registers the conflict).
  - **Remote delete, local change:** the listing only reports the node as `vanished`. The engine asks the server
    (`get_nodes` for the node and its remote parents up to the root: a child of a trashed folder is not reported trashed
    itself) and resurrects the *minimal chain* (pending items plus the folders that lead to them) below the highest removed
    ancestor that holds the node locally. A node that only moved follows at the listing of its new folder. A clean local
    rename loses against the remote delete (`RemoteDeleteLocalRename`).
  - **Local delete, remote edit:** a tombstone whose remote file shows another revision is unbound; the link returns as a
    new inode (`LocalDeleteRemoteEdit`, state open). The tombstone is not trashed.
  - **Rename/rename:** the first committer wins. A node with a pending local rename whose remote placement changed too
    follows the remote (`RenameRename`); the executor never gets to retry the local name.
  - **Name clashes are lazy.** A remote node whose name a local node holds is not shown, and the local node is reported as
    a clash, so identical content never yields (D016). The exception is a `.pdignore`d (`local_only`) occupant, which
    gives way at once (`NameTaken`). A remote rename onto a used name detaches a clean node (it returns when the name is
    free) and turns a node with local changes into a new local node.
  - Conflict kinds and their initial states are those of `conflicts.rs` (`ConflictKind::initial_state`).
- **Decision (upload side, M3.9):**
  - **The pre-check runs before the snapshot** (one `get_nodes`, no materialization in the common case). The base is the
    staging's `base_rev`, else the node's remote revision, because a listing may have advanced the node's remote state
    while the staging still builds on the old revision.
  - **A metadata-only race is not a conflict:** a node whose only pending changes are mode or mtime adopts another
    client's new content (`readopt_remote_content`) and uploads its metadata revision on top. This is what makes official-app
    edits (M7) safe: they carry no mode and often no SHA-1.
  - **Identical content never conflicts** (D016), also when the remote revision claims no SHA-1: files of at most 16 MiB
    (`IDENTICAL_PROBE_MAX`) with the same size are compared by reading the remote revision. Above that limit without a
    claimed SHA-1 a conflict copy is made.
  - **Edit/edit** (`split_edit_conflict`): the dirty inode keeps its inode number, open descriptors and content under the
    conflict name and uploads as a new file; the server's version becomes a new inode at the original name. The staging's
    `base_rev` is cleared.
  - **A known conflict is settled promptly:** `remote_newer` bypasses the upload debounce (not an open writer).
  - **Layer 3:** `RevisionConflict` with the node still at the base revision is another client's open draft (retry); any
    other fresh revision takes the same decision as the pre-check. `NotFound` means the file is gone.
  - **Commit guard:** an upload whose node is unbound meanwhile is not recorded and plans again (`UploadError::Replan`),
    so the content survives as a new file.
  - **Emptied trash:** content that exists only in a trashed revision that is gone parks with "content only in the emptied
    trash" instead of retrying.
- **Decision (create/create, M3.10):**
  - **One resolver for files and folders** (`name_clash` in `journal.rs`), called when `upload_new` or `create_folder`
    answers `AlreadyExists`. It replaces the crash-adoption check (same SHA-1 only), which is the "identical file" row
    now and therefore also covers a holder that claims no SHA-1.
  - **Identical files bind, they do not yield** (D016): the node takes the remote file's link and the staging builds on its
    revision; the next plan finds nothing to upload except a differing mode or mtime. Folders always merge.
  - **Everything else yields at the executor:** the local node takes its conflict name before the remote node is shown, so
    the first committer keeps the name (§10.5). The parent is listed in the same step; a failing listing is retried, the
    conflict is recorded either way.
  - **A parent that vanished** during the create (`NotFound`) goes through `resolve_vanished`, like a vanished file.
- **Decision (namespace executor, M3.11):**
  - **Every rename or move looks at the node first** (`get_nodes`, fresh) and carries the hash just read as its
    precondition; a stale hash plan (`expected` of the plan) is only a fallback when the backend reports no hash. Local
    intent no longer wins: a node the remote moved or renamed meanwhile follows the remote placement (`RenameRename`);
    when it cannot follow, the local placement is kept and pushed. Only the placement and hash of the remote state are
    refreshed, never its content fields, so a newer revision is still found by the upload pre-check (same reason as
    `with_content_of`, M3.9).
  - **`InvalidMove`** keeps the server's placement (`MoveCycle`) and parks when the inode cannot follow. **`AlreadyExists`**
    on a rename makes our node yield (`NameTaken`), the same helper as create/create (`yield_to_remote`).
  - **Trash looks first, per batch** (one `get_nodes`): a file with another active revision, or marked `remote_newer`,
    is kept (`LocalDeleteRemoteEdit`); a folder is listed uncached and kept when it holds a child unknown to the tree or
    a child file that changed (`LocalDeleteRemoteChildren`, detail = the count); a child that is attached elsewhere
    (moved out locally, not yet remotely) makes the folder wait with a transient error. Child folders that are
    tombstones count as unchanged (their own entries look at them): a remote child added below a deleted grandchild folder
    can still go to the trash with it, recoverably.
  - **Kept nodes come back through a listing** the executor awaits (not spawned) so the conflict record can name the new
    inode (`other_ino`).
- **Alternatives:** Resurrect whole subtrees (M2): uploads clean files again and may recreate folders the user deleted
  elsewhere. Resolve at upload time only: leaves the tree showing a state the server no longer has until the upload.
- **Consequences:** A listing may now start a `get_nodes` round (`resolve_vanished`) after applying. Nodes flagged
  `vanished` keep their old remote state until it is resolved, so a failed resolution is retried by the next listing.
- **Refs:** DESIGN.md §9.3, §10.5; docs/plans/m3.md M3.8; `vfs.rs` `apply_listing_at`, `engine.rs` `resolve_vanished`.

## D043 — No revision post-check: a version restore that lands during our upload is overwritten
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-22
- **Context:** The M3.1 probe (docs/plans/m3.md, "M3.1 outcomes") found that the server checks `CurrentRevisionID` only
  when a revision draft is created, not at commit. Revision drafts are exclusive per file: while one client's draft is
  open, another client's draft creation is refused (HTTP 409, code 2500, `Details.ConflictDraftClientUID`), so two
  clients' uploads cannot interleave. A version restore by another client (an asynchronous operation, answered with code
  1002) did land while our draft was open, and our commit then replaced it; the restored revision stayed in the history.
  The plan's branch B for this case was a post-check (M3.13): list the file's revisions after each commit and keep any
  foreign revision between the base and ours as a conflict copy.
- **Decision:** No post-check; M3.13 is skipped. The restore race is recorded as a DESIGN.md §17 risk.
- **Alternatives:** M3.13 as planned: one more API call (the revision list) per upload, to catch a race that needs a
  restore of the same file during the seconds of an upload.
- **Consequences:** A restore made on another device during our upload of the same file is silently superseded by our
  revision; it can be restored again from the history. Layer 3 of §10.4 is the draft refusal (`RevisionConflict`).
- **Refs:** DESIGN.md §10.4, §17; TODO.md Q1, Q6; docs/plans/m3.md (M3.1 outcomes, M3.13).

## D044 — Fork patch P15: read the trash time of v2 link details
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-22
- **Context:** The M3.1 probe found that `get_nodes` reports a just-trashed node as not trashed, also a minute later.
  The SDK fills its link DTO from `POST v2/volumes/{id}/links`, whose `LinkDto` names the trash timestamp `TrashTime`
  (`cs/client/js/src/internal/apiService/driveTypes.ts`); the SDK reads `Trashed`, the v1 name, so `trash_time` is always
  empty. Consequence in PdMount: an event for a node trashed on another device looked like an echo of a known node
  (`Tree::knows_remote`) and was ignored.
- **Decision:** Fork patch P15 reads `TrashTime` and keeps `Trashed` as an alias. Pinned in PdMount.
- **Alternatives:** Work around it in the adapter (e.g. treat `State == 2` as trashed): the SDK does not expose the
  state, and the fix belongs in the DTO.
- **Consequences:** Behaviour change for SDK callers: trashed nodes now report their trash time (docs/sdk-patches.md,
  Behaviour changes). Remote trashes reach PdMount through events as designed (§9.3). Children of a trashed folder are
  still reported as not trashed, with the trashed folder as parent; detecting them needs the parent chain (M3.8
  `resolve_vanished`).
- **Refs:** DESIGN.md F16, §9.3; docs/sdk-patches.md P15; docs/plans/m3.md (M3.1 outcomes).

## D045 — Conflicts are resolved through the namespace operations; xattrs come from RAM
- **Status:** accepted
  Accepted by user 2026-10-26.
- **Decided by:** claude
- **Date:** 2026-10-22
- **Context:** M3.14 lets the user settle the conflicts of §10.5 (`conflicts resolve`) and see sync state in the file
  manager (`user.pdmount.*`). Resolving could edit the registry and the tree directly, or reuse what the kernel's own
  operations do.
- **Decision:**
  - `resolve keep-local` renames the conflict copy over the other copy, `keep-remote` removes the conflict copy once it
    is uploaded, and the "local delete, remote edit" kind removes the file that came back. They are `Engine::rename`,
    `unlink` and `rmdir` with current paths, so access rules, the journal, the trash and the atomic-save adoption
    (§7.6) apply as for any user action. Only the registry state is set by the resolver (durably).
  - Notices (`rename_rename`, `move_cycle`, …) are dismissed with `keep-both`; `keep-local` and `keep-remote` are
    refused for them, because there is nothing to choose.
  - The xattrs are computed from the tree, the journal and the registry in RAM (hot path): no network, no store read.
    `state` is the first match of `local-only`, `conflict`, `remote-newer`, `parked`, `uploading`, `pending`, `clean`.
  - `status` counts only conflicts in state `open`; notices show in `conflicts list`.
- **Alternatives:** A resolver that edits the tree and the remote state itself (a second path to the same results, with its
  own races); xattrs read from the store (a disk read on the hot path).
- **Consequences:** `keep-remote` waits up to 120 s for the upload of the copy, so the content is in the trash and not
  lost; it fails with a timeout when the upload cannot finish (offline), and nothing has changed then. A notice stays in
  `conflicts list` until it is dismissed.
- **Refs:** DESIGN.md §8.7, §10.8, §14.2; docs/plans/m3.md M3.14; `crates/pdmount-core/src/engine/surface.rs`.

## D041 — Connectivity state machine: one shared failure count, a probe, fast-failing reads, offline mount
- **Status:** accepted
  Accepted by user 2026-10-26.
- **Decided by:** claude
- **Date:** 2026-10-22
- **Context:** §9.6 said the daemon goes offline after 3 connection failures "of the sync engine or the executor", but each
  component saw only its own failures, nothing probed, and a mount without a connection failed. M3.2 made connection
  errors `Offline`, so a state can be built on them.
- **Decision:**
  - One `Health` per engine (`Online`, `Offline`, `NeedsLogin`), fed by a `Monitored` decorator around the backend: every
    call's result is observed, so reads, the journal, the event task and the probe share one count. 3 `Offline` results in
    a row mean `Offline`; any other answer from the server (errors included) means `Online`; `Unauthorized` means
    `NeedsLogin`, which only a login ends (M3.16). While `NeedsLogin`, the decorator answers `Unauthorized` without a request.
  - While not `Online`, a task probes `storage_info` every `sync.probe_interval` (30 s, at least 10 s), in a background
    turn; a rejected session is not probed, except by `Health::kick` after a login (M3.16), whose first answer ends `NeedsLogin`.
  - The journal and the event task wait for `Online`. On the transition the journal retries every entry that is not parked
    at once and the event task polls at once. `Offline` and `Unauthorized` failures do not count as attempts of an entry.
  - FUSE slow-path deadlines drop to `timeouts.offline_read` (2 s) when the state is not `Online`, so uncached reads and the
    first listing of a directory fail with EIO instead of waiting 20 to 60 s. Local `fsync` keeps its deadline.
  - A mount without a connection works when the profile was mounted online before: the volume and root are kept in
    `proton-root.json`, the session is built from the stored tokens, and the daemon starts `Offline`.
- **Alternatives:** A failure count per component (disagree, slow to notice); probing with a Drive listing (heavier than the
  quota request); failing reads only by timeout (a user waits 20 s per `ls`).
- **Consequences:** Reads of cached data and all writes work offline; the queue is bounded only by disk. A slow link that
  times out is `Transient`, not `Offline`, so it never switches the state. A session mounted offline has not been checked:
  if its access token has expired by the time the connection returns, the first request answers 401, which M3.16's
  reactive refresh handles; until then it would show as `NeedsLogin`.
- **Refs:** DESIGN.md §9.2, §9.6, §13.1, Appendix B; docs/plans/m3.md M3.15; `crates/pdmount-core/src/health.rs`.

## D042 — `needs_login` keeps the daemon up; the daemon runs the web login; `notify-send` notifications
- **Status:** accepted (link-in-log part superseded by D071)
  Accepted by user 2026-10-26.
- **Decided by:** claude
- **Date:** 2026-10-22
- **Context:** A rejected session (expired refresh token, revoked session) used to end the daemon or, at mount, refuse to
  start, and an expired access token was never refreshed: the drive client sends the token but does not renew it. Work
  queued offline (D041) must not be lost to a login prompt, and a service has no terminal to run `pdmount login` in.
- **Decision:**
  - **Reactive refresh in the adapter.** Every `Backend` call runs through `with_reauth`: on `Unauthorized` (HTTP 401, the
    body `Code` 401 of M3.2, a block transfer's 401) it asks the credential for a new token once (single-flight, keyed by the
    rejected token) and repeats the call. A second rejection is `Unauthorized`; a failed refresh is classified like any SDK
    error (refresh token expired: `Unauthorized`, anything else `Transient`). Uploads reopen their source on the repeat.
  - **Rotation stored at once.** The daemon subscribes to the credential's token and expiry channels: each rotation is
    stored in a task of its own (a keyring prompt can take 120 s); an expired refresh token sets `NeedsLogin`. Every 30
    minutes while online it also checks the session. The 60 s timer stays as a fallback.
  - **`needs_login` keeps the mount.** A mount whose profile has local state and a known root starts with the stored
    (rejected) credentials in `NeedsLogin`; local reads of cached data and all writes work, the queue waits (D041). Without
    local state it fails as before.
  - **The daemon runs the login.** When the state becomes `NeedsLogin`, and on `pdmount login` while a daemon answers, it
    starts the web login once at a time: link and code go to the log (WARN), `pdmount status` and a desktop notification.
    The link lasts 10 minutes; `pdmount login` starts a new one. The new session replaces the backend's connection
    (`replace_session`) only for the account that is mounted; another account is ended again and reported. `pdmount login`
    with a daemon prints the link and polls `status` until the daemon's login is over.
  - **`mount` without a session** runs the foreground login first; `--no-login` fails instead.
  - **Notifications** are `notify-send --app-name=PdMount`, spawned without waiting, only with a session bus and the tool on
    `PATH`; at most one per 30 s, conflict notices in between are announced together ("N new conflicts").
- **Alternatives:** Exiting the daemon on a rejected session (loses the offline queue's context, forces a restart);
  the login only through the CLI (useless for services); a notification library over D-Bus (a dependency for one message).
- **Consequences:** A session is stored under the same D029 modes as `pdmount login`. A second 401 right after a refresh is
  taken as a rejected session, so a server that revokes tokens without a refresh token error ends in `needs_login` too. A
  login that is never completed leaves the mount in `needs_login` with no further notifications until `pdmount login`.
- **Refs:** DESIGN.md §12.2, §12.3, §13.1, §14.2; docs/plans/m3.md M3.16; `crates/pdmount-backend/src/proton.rs`
  (`with_reauth`), `crates/pdmount/src/{auth,notify,daemon,session}.rs`.

## D046 — Fixes from the two-device property test: trashed folders, freed clash names, renames into deleted folders
- **Status:** accepted
  Accepted by user 2026-10-26. Superseded in part by D054 (the second bullet and the generation alternative).
- **Decided by:** claude
- **Date:** 2026-10-22
- **Context:** `two_devices_and_an_app_converge` (M3.17, DESIGN.md §15.1) found five faults of the M3 engine within 2000
  cases. All five are in paths the scenario tests do not reach because they need a second device and a particular order.
- **Decision:**
  - **A trashed folder is not a failed event page.** The fake (and the server) answer a listing of a trashed folder with
    NotFound. `apply_events` treated `Backend(NotFound)` as an error, so the page failed, the cursor stayed, and the same
    page failed again for good. It now skips that directory; the pass after the listings (§10.5) settles what it held.
  - **A shared listing is not fresh.** `yield_to_remote` frees a name and lists the folder to show the remote node. The
    listing that found the clash wakes this upload while it is still in flight, so the new request joined it and got a
    result fetched before the name was free. It now lists again (at most three times) until the remote node shows.
  - **A hidden remote node comes back when its occupant leaves.** A local node that holds the name of a remote one keeps it
    out of the tree (D040). When that node is unlinked or renamed away before it uploads, nothing listed the folder again.
    `Node::clashed` (memory only; after a restart it is set for every created, not yet uploaded node) makes
    `remove_entry` and `rename` queue a listing of the folder (`Tree::take_relist`, `Journal::list_later`, run by
    `run_journal`).
  - **A rename into a deleted folder loses, not the node.** `resurrect_minimal` removed every clean node below the deleted
    folder, including a node that was only renamed into it and still lives at its old place on the drive; the local tree
    then lacked a node the drive had. Such nodes (remote parent outside the removed folder, placement pending) first go
    back to their remote placement. A `move_node` step whose call answers NotFound settles the destination folder when the
    moved node is still live, instead of the node.
  - **No hot replan loop.** The step above looped without delay: `vanished` returned `Replan`, the same step was planned
    again at once, with no state change. After 16 `Replan`s in a row an entry backs off like a failing step
    (1 s doubling up to 300 s; `Journal::replanned`; a flat second until the M3.21 review).
- **Alternatives:** Persisting hidden clashes (a table for a rare case; a listing after a restart finds them anyway);
  listing the folder after every unlink of a created file (an API call per temp file of rsync or git, too many); making the
  single-flight listing take a generation (every caller would need one; only this caller needs a fresh result).
- **Consequences:** An unlink of a clashed node costs one extra listing, in the background. After a restart, unlinking a
  created, not yet uploaded node in a listed folder also costs one listing. The replan guard only slows a wrong state down;
  it does not make a wrong state right.
- **Refs:** `crates/pdmount-core/src/{events,journal,vfs,engine}.rs`; `engine/proptests.rs` (`concurrent_regression_cases`).

## D047 — Two-device scenarios: the marker SLO scales with the number of change pages; catch-up barriers; the fake daemon ends `needs_login`
- **Status:** accepted
  Accepted by user 2026-10-26.
- **Decided by:** claude
- **Date:** 2026-10-22
- **Context:** M3.18 runs the existing scenarios with a second device (`second` mode) and adds the M scenarios. D037 sets
  the visibility SLO at `poll_interval` + 10 s (40 s) for a remote change. Measured on the fake with two daemons: a single
  change shows within 26–36 s, but a scenario that makes hundreds of changes (a git repository, 200 rsync'd files) needs more
  than one event page of 50, and the daemon applies a page in about 12 s because listings and lookups are paced (D027); the
  fake's trash purges (events in pages of 50) and the previous scenario's backlog add to it. Separately, nothing ended
  `needs_login` on the fake: no sign-in exists, and `fault clear` did not kick the probe (M3.16 left the kick to the login).
- **Decision:**
  - The marker check keeps D037's 40 s for the first page of changes and adds 15 s per further page of 50 changes the
    scenario made (counted in the fake's change log; the real account gets no allowance until M3.20 has data).
  - Before a `second` run (and before E1) the devices wait for each other's earlier events with a marker each way, so the
    check times the scenario's own changes and A has applied what checks on B wrote (`git status` refreshes the index; A then
    deleting that file would revive it, M4).
  - A fake-backend daemon in `needs_login` kicks the probe every 2 s (`watch_fake_session`), standing in for the user
    signing in again; the first answer after `fake fault clear` ends the state.
  - E1's limit goes from 75 s to D037's 40 s.
- **Alternatives:** A flat 40 s (fails on big scenarios for reasons of pacing, not of the sync); a flat 120 s (hides a
  regression of the poll loop); no check outside the dedicated visibility tests (the plan wants it in every `second` run).
- **Consequences:** `second` runs take as long as the daemons need to digest the changes: the CI set (r1, r3, g3 with 30
  commits, a1) takes about 5 minutes. On the real account the check may need an allowance too; M3.20 decides.
- **Refs:** DESIGN.md §15.1, §15.3; `tests/scenarios/lib.sh` (`second_marker`, `send_marker`, `event_barrier`),
  `crates/pdmount/src/daemon.rs` (`watch_fake_session`).

## D048 — The M3 soak runs 3 h instead of 24 h; the risk is accepted
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-23
- **Context:** The M3 exit criteria (DESIGN.md §16) and task M3.19 asked for a 24 h soak on the fake. The user cut it to
  3 h and accepted the risk.
- **Decision:**
  - The soak runs 3 h (`SOAK_DURATION=10800`), still on the fake only (D030).
  - Its loops are rescheduled so that each fault recurs within 3 h: network flaps every 40 ± 10 min (was 2 h ± 20 min),
    token expiry every 60 min from minute 30 (was every 6 h, which a 3 h run would never reach).
  - The RSS check compares the last third of the run with the window from 1/6 to 1/3 of the run (at 3 h: the last hour
    against minutes 30–60), instead of fixed hours.
- **Alternatives:** The 24 h run as planned: not wanted by the user.
- **Consequences:** Faults that take many hours to show can pass the M3 exit unseen: slow memory or disk growth (an RSS
  increase below 25 % over the run, store or cache growth), rare races that need more loop iterations, and timers longer
  than the run. A longer run needs only a larger `SOAK_DURATION`.
- **Refs:** DESIGN.md §15.1, §16, §17; docs/plans/m3.md (M3.19); TODO.md M3.19.

## D049 — RAM cache at working-set size; block memory reserved at startup in a pool, used by the RAM cache, `seed` and reads
- **Status:** accepted
- **Decided by:** user (the three points); the sizes, classes and fallback rules are Claude's (docs/plans/m3.md M3.19.1–M3.19.3)
- **Date:** 2026-10-24
- **Context:** The M3.19 soak failed its RSS check (c). heaptrack found no leak and little live-heap growth. The growth
  is freed memory that glibc malloc keeps: with `glibc.malloc.mmap_threshold=1048576:glibc.malloc.arena_max=4`, RSS
  halved and device B stayed flat.
  - The churn comes from 4 MiB block buffers: one per `BlockCache::seed` (even for tiny files), two per disk-cache hit,
    and one per assembled reply.
  - The 256 MiB RAM cache also duplicated what the kernel page cache already holds.
- **Decision:**
  1. The RAM cache is sized to the working set of blocks being read (default 32 MiB, was 256 MiB). Long-term caching
     is left to the kernel page cache. This is also gentler on workstations with less memory.
  2. RAM-cache block memory is reserved at startup in a pool of fixed size classes and stays resident. The RAM cache and
     the `seed` buffer use it, and after startup no block-sized allocation is made for them. How many allocations happen
     at startup does not matter; that they all happen there, deterministically, does.
  3. Reads use the pool too, where possible: disk hits are read and decrypted in place in a slot, downloads are copied
     into a slot, and replies are sent from the slot without assembling.
- **Alternatives:**
  - Tune glibc malloc only (`mallopt` at startup): it halves RSS, but the allocations stay, and every reused block
    costs page faults.
  - jemalloc or mimalloc: a new dependency, and it does not bound the cache's memory.
  - Change check (c) to measure live heap: it would hide the problem instead of fixing it.
  - Keep 256 MiB: duplicates the page cache and costs fixed memory.
- **Consequences:**
  - The daemon's RSS includes `ram_bytes` from the start, and a smaller default lowers it.
  - A hot-path read whose class has no free slot falls back to a heap allocation, counted in `cache_pool_fallbacks`.
  - Proton downloads still allocate inside the SDK; avoiding that needs a fork patch (M4 option).
  - Reads of dirty inodes from staging are unchanged.
- **Refs:** DESIGN.md §3.4, §6.2, App. B (updated by the tasks); docs/plans/m3.md (M3.19 outcome, M3.19.1–M3.19.3);
  TODO.md M3.19.

## D050 — The visibility SLO (D037) is timed from the writer's commit, not its local write
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-25
- **Context:** M3.20's first real-account run (m1, live) failed the 40 s marker check: B's marker showed on A after about
  39 s. The time splits into B's upload debounce and upload (about 6 s), A's wait for the next poll (30 s after the end of
  the previous poll, as the official event manager does, `cs/client/js/src/internal/events/eventManager.ts:114-123`) and
  A's paced poll, `get_nodes` and listing (about 9 s). D037 budgeted only the receiving side; `send_marker` started the
  clock at the local write, although docs/plans/m3.md M3.18 already said to wait for the writer's queue first.
- **Decision:** The marker clock starts when the writer's queue is empty (`Queue: 0 pending`; debounced files count as
  pending), i.e. when the change is committed on the server. The bound stays `sync.poll_interval` + 10 s.
- **Alternatives:** Raise the bound to `poll_interval` + 20 s, timed from the local write. Both (+15 s, from the commit).
  Poll at a fixed rate instead of a fixed delay (more often than the official clients; against D033).
- **Consequences:** The upload debounce is outside the SLO. A slow poll on the receiver (listings paced by D027) can still
  exceed it; that would show in the M3.20 runs.
- **Refs:** D037, D033, D027; DESIGN.md §15.3; `tests/scenarios/lib.sh` `send_marker`.

## D051 — M3 exit: the M scenarios run on the real account only where no fault injection is needed
- **Status:** accepted
- **Decided by:** user (confirmed at M3.20)
- **Date:** 2026-10-25
- **Context:** DESIGN.md §16 asked for "M1–M7 … on two real profiles", while §15.3 marks only some M cases as real. M2
  needs a pause at the commit, M4 and M5 an offline device, and the folder and app parts of M7 an offline device and an
  official-app writer; a daemon on the real account cannot be given those.
- **Decision:** The M3 exit runs M1–M7 on the fake (M2 as the engine test `m2_edit_edit_interleaved_at_commit`) and M1,
  M3, M6 and the file part of M7 on two real profiles of one account.
- **Alternatives:** Fault injection against the real account (a proxy that drops connections): more machinery and load on
  the service for cases the fake already models.
- **Consequences:** The real-account evidence for M2, M4, M5 and the M7 folder and app parts is indirect: the server
  behaviour they depend on was verified in M3.1 (§10.4).
- **Refs:** DESIGN.md §15.3, §16; docs/plans/m3.md M3.20; TODO.md M3.20.

## D052 — A folder that loses its name to a remote rename keeps only its pending items
- **Status:** accepted
  Accepted by user 2026-10-26.
- **Decided by:** claude
- **Date:** 2026-10-25
- **Context:** The M3.21 run of `two_devices_and_an_app_converge` at 10 000 cases found a divergence: device B had a
  pending file in folder `d` and a pending file `a`; device A renamed `d` to `a`. B's listing applied the rename onto its
  used name (`Tree::lose_name`, D040): `d` has pending items, so it became a new local folder, and its whole subtree went
  with it, clean child `b` included. `b` stayed bound to its link, whose remote parent is the renamed folder, and nothing
  moved it back, so B showed `/d/b` while the drive had `/a/b`. Replay: `concurrent_regression_cases`.
- **Decision:** Such a folder goes through the same minimal re-creation as a folder trashed remotely
  (`Tree::keep_pending`, shared with `resurrect_minimal`): pending items and the folders that lead to them become nodes to
  create again, and the clean rest is removed locally; it is still in the remote folder and returns with it once the name
  is free. Unlike the trash case, a node moved into the folder from outside keeps its link and its pending move, which
  now goes to the new folder; its subtree stays as it is (still bound, in the moved node's remote folder). Renames inside
  the folder that are the only pending change lose, as for a clean folder, and each is recorded as `RenameRename`.
- **Alternatives:** Keep the whole subtree and move the clean children on the drive into the new folder (takes the other
  device's files out of the folder it renamed); move the clean children back under the remote folder's later inode (the
  folder is not in the tree until the name is free).
- **Consequences:** Clean files of such a folder disappear locally until the name is free (B's own pending `a` yields when
  it uploads, §10.6), then return under the folder's new name. A pending content edit of a clean-bound file is uploaded as
  a new file in the new folder, as before.
- **Refs:** DESIGN.md §9.3; `crates/pdmount-core/src/vfs.rs` (`lose_name`, `keep_pending`); D040, D046.

## D053 — keep-remote is refused for a local-only conflict copy
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-26
- **Context:** The pre-M4 review (B9) found that `conflicts resolve keep-remote` on a `name_taken` conflict whose copy is
  local-only (`.pdignore`, §7.7) waited for an upload that never happens, and timed out after 120 s every time.
  keep-remote removes the copy only once it is uploaded, so the removed content stays recoverable from the trash; a
  local-only copy never gets there.
- **Decision:** keep-remote is refused at once for a local-only copy, with a message that names the cause and the two ways
  out: delete the copy by hand, or use keep-both.
- **Alternatives:** Remove the copy directly: the user asked to drop it, but its content would be gone for good, with no
  copy in the trash.
- **Consequences:** Dropping a local-only copy is the user's own `rm`; keep-remote keeps its guarantee that nothing it
  removes is lost.
- **Refs:** DESIGN.md §10.8; `crates/pdmount-core/src/engine/surface.rs` (`resolve_keep_remote`);
  `target/pre-m4-review/report.md` B9.

## D054 — A listing request is answered by a listing that started after it
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-26
- **Context:** Concurrent listings of a folder share one request (`SingleFlight`, §6.4). Joining a listing that is
  already in flight returns data fetched before the call. D046 worked around this for `yield_to_remote` alone, with up
  to three listings. The pre-M4 review (B2) found the same problem in the event stream: `apply_events` can join a
  listing started before the event, apply it, and store the cursor past the event, so the change stays invisible until
  the folder is listed again. `revalidate`, `keep_remote`, the relist after a freed clash name, the merged-folder relist
  and the relist in `resolve_vanished` all need a listing that started after they asked, too.
- **Decision:**
  - Each listing takes a number when it starts (`listing_epoch`, an engine counter). `Engine::list(dir)` notes the
    counter before it joins. If the listing it joined started earlier, it waits for that listing and lists again. At most
    two rounds: the second listing has started after the call.
  - `ensure_listed` keeps joining any listing (it only needs the folder listed once). It is the only caller that does.
  - `yield_to_remote` lists once.
  - Unchanged: concurrent fresh requests still share one listing; a request costs one extra listing only when it joined
    one that started before it.
- **Alternatives:**
  - A fresh/any flag per caller: every caller has to choose, and all but one choose fresh.
  - A generation argument: callers would have to know which generation they need.
  - No sharing for event and refresh listings: each event page of a busy folder would list it again even when a fresh
    listing is already running (D027 pacing, 429 risk).
- **Consequences:**
  - An event for a folder whose listing is in flight costs one more listing of that folder (the joined one, then its
    own).
  - The cursor moves past an event only after a listing that started after the event was applied.
  - Supersedes D046's second bullet and its rejected alternative about a generation.
- **Refs:** DESIGN.md §9.3; `crates/pdmount-core/src/{engine,events,journal,singleflight}.rs`; D046;
  `target/pre-m4-review/report.md` B2.

## D055 — A yielded name is recorded before the listing; open conflicts with a missing other copy relist their folder at start
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-26
- **Context:** The 10 000-case run of `two_devices_and_an_app_converge` during fix group G3 failed: device B did not
  show the app's `/b` although the drive had it. It reproduces on the code before G3 (the M3.21 run's lost failure was
  probably this). B's own `/b` yielded its name (`yield_to_remote`, §10.6); the rename was persisted, then the listing
  that shows the remote node ran. A restart aborted the step during that listing, before the conflict was recorded.
  The event that announced the app's `/b` had been applied while the name was taken, and a mount with a cursor does not
  list folders again at start, so nothing showed `/b` until a refresh. A failed listing after a yield was not retried
  either.
- **Decision:**
  - `yield_to_remote` records the conflict right after the rename and before the listing; once the listing shows the
    remote node, the record names it as the other copy (`Conflicts::set_other_ino`).
  - At start (`Engine::start_background`), every open `CreateCreate` or `NameTaken` conflict whose other copy is not in
    the tree (`other_copy_in` finds neither `other_ino` nor the link) has its folder listed again, if that folder is
    listed (`Journal::list_later`).
  - A listing after a yield that fails goes to the relist queue.
- **Alternatives:**
  - Persisting the pending relists in a table: a second durable trace of what the open conflict already says.
  - Listing every listed folder at start: the D027 budget for one rare case.
- **Consequences:**
  - A start costs one listing per folder holding such a conflict; once a listing has shown the other copy, the record
    names it and the folder is not listed again.
  - A crash before the group commit still loses the record (§17), and with it this trace.
  - Regression case in `concurrent_regression_cases`.
- **Refs:** DESIGN.md §10.6; `crates/pdmount-core/src/{journal,engine,engine/surface,conflicts}.rs`;
  `target/g3/proptests.out` (the failing run).

## D056 — M4 is implemented from `docs/plans/m4.md`, one commit per task, several tasks per session allowed
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-27
- **Context:** M4 is planned like M3 (D039): Opus plans and triages, Sonnet implements, Opus reviews. D039 covered M3
  only. The user asked to allow several tasks in one session where the context suits, with the batches recommended up
  front.
- **Decision:**
  - The M4 task specifications live in `docs/plans/m4.md`; status and checkboxes stay in TODO.md.
  - A session does one task or a batch from the plan's "Sessions" table. Each task gets its own commit once
    `scripts/ci.sh` passes, message `M4.n: <title>`; nothing is pushed. This is an exception to AGENTS.md's "commit
    only when the user asks" for M4, as D039 was for M3.
  - Deviations from the plan are recorded in the commit body and in TODO.md Handoff notes.
  - The efficiency items of the pre-M4 review (E1–E19) are measured first: benchmarks and the fake's network profile
    come first, then an Opus triage (M4.5) chooses the fixes. One real-account task (M4.15) checks P7 and Q7, gated
    by the user (D030). git.git for the benchmark comes from kernel.org (D023).
  - The M4.0 commit is tagged `m4-start`, so the final review can diff `m4-start..HEAD`.
  - The plan's decision numbers D057, D058 and D060–D070 are reserved for its tasks.
- **Alternatives:** One task per session (D039's rule): more sessions for small tasks. No commits until review: one
  large diff.
- **Consequences:** Commits stay per task, so the review can still take them one at a time.
- **Refs:** docs/plans/m4.md; AGENTS.md (Git); TODO.md (M4 tasks); D039.

## D057 — How the M4 exit criteria are measured: fake network profile, benchmark definitions, SLOs in the daemon
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-28
- **Context:** DESIGN.md §16 states the M4 exit criteria in one line each ("`git status` on warm git.git ≤ 2× local
  btrfs", "untar of 5k small files ≤ 3× local", "cached sequential read ≥ 500 MB/s", "`cache gc` holds the cap ±5 %",
  "§5.7 SLOs met", all "over the fake backend with an 80 ms RTT / 20 MB/s profile"). Each needs a dataset, a
  procedure and a number, fixed before the baseline (M4.5), so that later fixes are measured the same way.
- **Decision:**
  - **Network:** the fake's network profile (DESIGN.md §15.1, M4.2) with rtt 80 ms and 20 000 000 B/s each way: one
    RTT per call, one per 150 children or ids, three per upload, transfers on one shared pipe per direction per
    process.
  - **Harness:** `scripts/bench/m4.sh [git|untar|read|slo|gc|all]`: release build with `--features fake-backend`,
    profile `bench`, state and cache in `BENCH_ROOT` (default `~/.cache/pdmount-bench`, the disk: §5.7 is defined
    on SSD), the fake drive in tmpfs (a real backend writes nothing locally), local comparisons in
    `$BENCH_ROOT/local` on the same filesystem. The profile has the default config except `cache.max_bytes = 4GiB`.
    Results go to `target/bench/m4-<date>/report.md` (row, mount, local, ratio or value, limit, PASS/FAIL/SKIP) with
    raw logs; the exit status is 1 if a row fails. Not part of `scripts/ci.sh`.
  - **git:** a mirror of `https://git.kernel.org/pub/scm/git/git.git` (cloned once, its HEAD recorded); local and
    mount each `git clone --no-hardlinks --branch v2.50.0`; the mount's queue drains; `sync -f` after the local clone
    (its writeback slowed the local side's first runs); `git status` twice untimed per side, then 11 timed pairs, local then mount, so a slow spell of the disk hits both sides (M4.6.3; was 5 runs per
    side, one side after the other). `git.log` notes whether the first timed run rewrote the mount's `.git/index`
    (its mtime and `queue_pending` before and after); `git-stats.json` holds the daemon's stats over the timed runs.
    Pass: median(mount) / median(local) ≤ 2.0.
  - **untar:** `scripts/testdata/make-untar-dataset.sh`, a deterministic tar of 5000 files of 0–16 KiB in 100
    directories on 2 levels, mode 0644, fixed mtimes. Three `tar -xf` per side into fresh directories, timed until
    `tar` exits (time to acknowledgement); the mount's queue drains between runs. Pass: median ratio ≤ 15.0 (3.0
    until M4.5, D065).
  - **read:** a deterministic 1 GiB file, read once through the mount (download), then a remount (daemon RAM cold,
    disk cache warm), the page cache dropped (`POSIX_FADV_DONTNEED`), and a sequential read in 1 MiB reads. Pass:
    ≥ 500 MB/s (10^6 bytes).
  - **gc:** `cache.max_bytes = 512MiB`, 6 files of 256 MiB read through the mount while `du -sb` of the block cache
    is sampled every second, then `pdmount cache gc` and one more sample. Pass: every sample ≤ 1.05 × the cap, the
    last ≤ the cap. SKIP while `cache gc` does not exist (M4.9); the samples are still taken.
  - **slo:** `pdmount stats --reset`; latency.sh's workload (4 clients × 1000 iterations of create, write 4 KiB,
    every tenth an fsync, close, chmod, rename, mkdir, rmdir, every second an unlink), the read row's sequential
    read and 5 runs of the git row's `git status`; then `pdmount stats --json | scripts/bench/slo.py`. Pass: p99 per
    histogram key below the §5.7 limit (`getattr`, `lookup`, `readdir`, `readdirplus` 1 ms; `create`, `mkdir`,
    `unlink`, `rmdir`, `rename`, `setattr` 2 ms; `write` 1 ms; `read_ram` 1 ms; `read_disk` 5 ms; `fsync` 30 ms, 10 ms until M4.5, D066) and
    `hot_path_network_calls == 0`. A key without samples fails, except `readdir`/`readdirplus` (the kernel chooses)
    and `read_ram`. Latencies are the daemon's own (§5.8: callback entry to reply, commit waits included).
  - **Network counts:** the "first byte" and "first listing" rows of §5.7 are counts of backend calls, not times;
    engine tests check them with the per-method backend counts
    (`first_bytes_and_listings_cost_the_slo_round_trips`).
- **Alternatives:**
  - Client-side timing (`latency.sh`, `read.sh`): includes the kernel and the client, and §5.7 is defined in the
    daemon.
  - A git.git tree as files instead of a clone: `git status` would not see a repository written the way git writes
    one.
  - A real network shaper (`tc netem`): needs root, and would shape the whole machine.
- **Consequences:** M4.5 takes its baseline with this harness, and the M4.16 exit check reruns it. The git and untar
  rows, and so the slo row, need M4.4: pending files hold a descriptor each until then, and the first run (2026-10-28)
  hit EMFILE during the checkout of git.git (about 4700 files). The gc row passes only after M4.9.
- **Refs:** DESIGN.md §5.7, §5.8, §15.1, §16; docs/plans/m4.md M4.2, M4.3; D056. Limits amended in M4.5 by D065
  (untar) and D066 (fsync); M4.6.3 changes the git row's method (its ratio ranged 0.42–2.68 over the three M4.5
  runs). Accepted by user 2026-11-01.

## D058 — Upload parallelism with P7: 4 files, 5 blocks over all of them; fork patch P18
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-28
- **Context:** D033 keeps transfers slightly below the official SDKs. Uploads went one file at a time, since PdMount never
  set P7's `max_concurrent_file_transfers`, with the community SDK's fixed 6 blocks: equal to C#'s limit (6 files, 6
  blocks in total), not below it. `upload.concurrency` (4) prepared 4 jobs, but only one reached the network.
- **Decision:**
  - Fork patch P18 adds `ProtonDriveClient::with_block_transfer_parallelism(n)` (docs/sdk-patches.md).
  - Every drive client PdMount builds (`session::TransferLimits`: daemon, re-login, `status`, `trash`, the probe) gets
    `with_max_concurrent_file_transfers(upload.concurrency)` and `with_block_transfer_parallelism(5)`.
  - `upload.concurrency` must be 1–4; above 4 is a config error naming D033. The default stays 4.
- **Alternatives:**
  - Build the client with `from_components`: duplicates the SDK's construction of its API clients and cache.
  - 5 files: equal to JS's limit, not below it.
  - Keep one file at a time: small-file workloads (git, untar) wait on one round trip chain per file.
- **Consequences:** up to 4 uploads in flight, sharing 5 block transfers; the JS SDK's 40 MiB total of expected upload
  size has no counterpart yet. The client's download queue gets the same limits: block downloads now wait for one of 5
  SDK permits, the same number as PdMount's own `DOWNLOADS`. The real-account rate (Q7) is measured in M4.15.
- **Refs:** DESIGN.md §6.4, App. B; docs/sdk-patches.md P7, P18; docs/plans/m4.md M4.7; D033. Accepted by user 2026-10-29.

## D059 — An XDG autostart entry instead of a systemd user unit
- **Status:** accepted (no-services part superseded by D074)
- **Decided by:** user
- **Date:** 2026-10-27
- **Context:** DESIGN.md §14 planned `pdmount service install|uninstall` as a systemd user unit (`ExecStopPost=fusermount3
  -uz`, `Restart=on-failure`; D020). The machine PdMount runs on has no systemd (PID 1 is `init`, no `systemctl`).
- **Decision:**
  - `pdmount autostart enable|disable` writes or removes `$XDG_CONFIG_HOME/autostart/pdmount-<profile>.desktop`, which
    runs `pdmount --profile <p> [<secret-storage flag>] mount` at desktop login. `pdmount autostart` shows the state.
  - No systemd unit. This supersedes the systemd part of D020; its AutoUnmount part stands.
- **Alternatives:**
  - The systemd unit as designed: cannot run or be tested here.
  - An OpenRC user service: supervision and restart, but tied to OpenRC's user services.
  - A systemd unit where systemd runs plus the autostart entry: two integrations to keep.
- **Consequences:**
  - No supervision: a crashed daemon is not restarted, and a stale mount after a crash is still cleared with
    `pdmount unmount --force` (§14.4).
  - At logout the daemon ends with the session's SIGTERM if the session manager sends one; otherwise it keeps running
    until `unmount`.
  - A daemon in `needs_login` shows the sign-in link through its desktop notification (D042).
- **Refs:** DESIGN.md §14.2, §14.4, §16, §17; docs/plans/m4.md M4.13; D020, D042.

## D084 — `scripts/ci.sh --quick` is the default before a commit; named tasks and every push need the full run (amends D056)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-31
- **Context:** D056 and AGENTS.md ask for `scripts/ci.sh` before each task's commit. The run takes about 35 minutes, nearly all of it scenarios that low-risk tasks cannot affect. The user asked to make the quick run the default and to name the tasks that need the full one.
- **Decision:**
  - Before a commit, `scripts/ci.sh --quick` (fmt, clippy, unit and mounted tests, script self-tests) must pass, plus any scenario the task adds or changes.
  - **The full `scripts/ci.sh` is needed** when a task changes the journal, engine, tree, staging, store (migrations too), cache, events, the FUSE layer, the backend adapters, the daemon's start or stop, or the scenario harness; and at each milestone's exit task. Which tasks that makes is marked `[full]` in TODO.md's checklists; the task's real diff decides if it turns out otherwise.
  - **Nothing is pushed to `master` until a full run has passed on the commit being pushed.** Commits tested only with the quick run stay local until then.
  - A failure in a later full run is pinned down with `git bisect` over the unpushed commits, rerunning only what failed, a few times per step where timing may be involved. The fix is a new commit on top; history is not rewritten.
- **Alternatives:** Full CI per task (D056; safest, 35 minutes each); quick CI everywhere and a full run only at the milestone's end (a failure in lock-ordered code would be far from its cause).
- **Consequences:** failures in low-risk tasks show up later, and every commit still builds and passes the unit and mounted tests, so bisect works. `master` only ever gets commits that passed a full run. Noise makes bisect less reliable for timing failures, hence the reruns.
- **Refs:** D056; AGENTS.md (Git, Commands); TODO.md (task checklists); `scripts/ci.sh`.

## D062 — Shutdown waits for running steps only; opens are not refused
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-31
- **Context:** §14.4 listed "stop accepting new opens" and a wait for uploads, and neither existed: `Engine::shutdown` aborted its tasks at once, and a running upload died with the process. M4.12 adds the wait. D075 (M5.1) widens it to a flush of what is queued.
- **Decision:**
  - At SIGTERM, SIGINT or `unmount` the journal stops starting steps. `Engine::shutdown` then waits up to `timeouts.shutdown_grace` until no upload holds a permit and no entry has a step running, and goes on as before.
  - New opens are not refused: anything accepted stays pending and resumes at the next mount, so refusing would only turn a harmless write into an error.
  - The wait comes after the unmount and the session's end (at most 10 s), so a stop takes at most 10 s + grace + the commit. `unmount --force` sends SIGKILL after `shutdown_grace` + 30 s instead of 30 s, and `unmount` waits for the larger of that and 60 s for the daemon to go.
- **Alternatives:** Waiting for everything pending (that is D075's flush, M5); aborting at once (works, since the journal retries, but repeats the whole upload).
- **Consequences:** a stop can take as long as the grace longer than before. An upload cut off by the grace is uploaded again at the next mount, and a commit that reached the server is adopted by its SHA-1, as after a crash.
- **Refs:** DESIGN.md §14.4, App. B; docs/plans/m4.md M4.12; D075. Accepted by user 2026-11-01.

## D061 — Queue tooling: inode ids, user parks in RAM, `drop` = back to the remote state
- **Status:** accepted
  Accepted by user 2026-10-31.
- **Decided by:** claude
- **Date:** 2026-10-30
- **Context:** M4.11 adds `pdmount queue` and `pdmount sync` (DESIGN.md §8.2, §5.6). The journal is one entry per inode, not an
  operation log, so an entry has no id of its own, and it stays in RAM. The plan sends `drop` of a node with a remote counterpart
  through `resolve_keep_remote`, but that function uploads the local copy and then trashes the node (D045), the opposite of a drop.
- **Decision:**
  - Entries are named by inode number; exactly one of `--id`, `--all` or a path is given. A deleted file's entry counts at the place
    of its remote file, so `queue list <dir>` and `sync <dir>` include deletes under it and `drop <path>` can undo one.
  - `queue park` lives in RAM like an automatic park: `retry` or a remount resumes it. **Unlike an automatic park, a local change
    does not resume it:** a file that is being edited would otherwise never stay parked.
  - `queue drop --yes` has its own path, following the plan's description and not the function it names. A node with a remote
    counterpart goes back to its known revision, attributes and place (`adopt_remote_placement`, `revert_to_remote`), a tombstone
    is unbound, and the remote folder is listed again. A node never uploaded is removed with its subtree, `.pdignore`d files
    included; `drop` without `--yes` prints all of them. It does not go through `unlink`, so an `ro` rule does not refuse it: content
    accepted before the rule (§11.4) can still be discarded. Conflict records stay; `keep-both` dismisses them.
  - A running step refuses the whole `drop`. Selected entries are held under the journal lock first, and the executor rechecks at
    start, so a step planned before the hold cannot start. A node that cannot go back is reported and stays queued; undos repeat until
    none succeeds, since one can free the name another needs.
  - `sync` selects its entries again each round (50 ms), so new ones count, and forces each once, along with what it waits for: a file
    can wait for a folder or a name holder outside the path. It stops at once when all that is left is parked or held up by a parked entry. `unmount`'s
    drain stays as it was.
- **Alternatives:** Stored parks (a restart that resumes everything is the rule for parks, and a stale park would hide changes);
  ending a user park at the next local change (the plan is silent; see above); refusing `drop` for moved files (leaves no way out when
  a move can never succeed); `drop` through `unlink`/`rmdir` (D045; bottom-up, no invalidations from a CLI request, and refused
  under `ro`).
- **Consequences:** an open writer is not protected from `drop`: its next write stages the remote version again and queues that. The
  drop of a never-uploaded folder that holds `.pdignore`d files loses them, which is why the preview lists them. A folder made
  a moment ago usually has its remote node already (folders do not wait for the debounce), and then `drop` of it only drops
  what is pending inside. A delete dropped alone inside a deleted folder is refused, since the folder's trash would take the file along.
- **Refs:** DESIGN.md §5.6, §7.8, §8.2, §14.2; docs/plans/m4.md M4.11; `crates/pdmount-core/src/engine/queue.rs`.

## D060 — Pins: model, fetching, eviction and the cap
- **Status:** accepted
  Accepted by user 2026-10-30.
- **Decided by:** claude
- **Date:** 2026-10-30
- **Context:** M4.10 adds `pdmount pin` (DESIGN.md §5.3). The plan gives each node a `pinned` flag recomputed on every
  rename and move, and has the event path, the upload path and the unpin path each change the pin state of blocks.
  The tree changes in many places (local renames, listings, conflict splits, resurrection, name yields), and each
  place missed would leave a block wrongly pinned or evictable.
- **Decision:**
  - **Model:** a row in `pins` holds a file, or a folder's whole subtree, by inode. A pin follows its inode through
    renames. A file that replaces a pinned one takes the pin over, so an atomic save keeps it. Deleting the node
    deletes the row.
  - **Reconciling, no `Node.pinned`:** one background task walks the pinned subtrees, and from that alone decides
    which revisions are pinned (the current revision of each clean remote file) and what is missing. Changes only wake
    it. A staged file fetches nothing: its content is local, or in a base the cache protects (§6.2).
  - **Cache:** the disk cache keeps the set of pinned revisions; rows of those revisions, present or arriving, have
    `pin = 1`, are never evicted and do not count against `cache.max_bytes`. A revision let go keeps its `last_access`,
    so an old one goes soon.
  - **Fetching:** paced (D027): one background turn per file or per listing, and a new turn every 16 blocks so a large
    file does not hold up event polling. Prefetch priority inside the download limits (D033). Failures back off like the
    journal without parking; it waits while offline or needing a login.
  - **Space:** `pin` is refused when the known missing bytes exceed free disk space less 1 GiB. The fetcher stops
    below 1 GiB free with a WARN (`waiting-space` in `pin list`, a state the plan did not list).
- **Alternatives:** `Node.pinned` kept up to date in every tree path: faster to read, but nothing needs it on the hot
  path, and every path is a chance to miss one. Fetching only on events: a change missed by a trigger would stay wrong
  until the next mount.
- **Consequences:** Between a change and the walk (0.5 s after a wake, to share one walk) a block has its old state: a
  `cache gc` in that window can evict a just-uploaded pinned block, which is then fetched again. A walk reads the store
  per file whose layout is not in memory, on a blocking thread, only when pins exist.
- **Refs:** DESIGN.md §5.3, §6.2, §13.2, §14.2; docs/plans/m4.md M4.10; `crates/pdmount-core/src/engine/pins.rs`; D027, D033.

## D063 — Staging files are opened on demand through a descriptor LRU
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-28
- **Context:** every staged file held an open descriptor from its first write until its staging was removed, so the
  number of pending files was bounded by the open-file limit (4096 in the sandbox). The M4.3 benchmark checked out
  git.git (about 4700 files) on the fake mount and hit EMFILE: creates failed, and the fake backend's own file I/O
  failed with an `Other` error that parked 29 entries for good; the 3834 entries behind them never ran.
- **Decision:**
  - `staging.rs` has an `FdCache`: an LRU of `Arc<File>` by inode under a mutex, capacity 1024, or a quarter of the soft
    open-file limit when that is lower (at least 16). Each staging operation takes the descriptor from it and drops
    it at the end; a miss opens the file read-write. Opens and the close of an evicted descriptor run outside the
    mutex.
  - Creating a staging file puts its new descriptor into the LRU; reopening at startup only reads the length; removal
    closes the descriptor before deleting the files. `fsync` uses whichever descriptor is current: it flushes the inode.
  - `staged_open_files` is the LRU's length.
  - A backend's local EMFILE/ENFILE (`BackendError::local_io`) is `Transient`, so it is retried instead of parking.
- **Alternatives:**
  - Raise the limit further: the hard limit bounds it, and the next large tree hits it again.
  - Open and close on every operation: an `open` per 4 KiB write on the hot path, and on btrfs a close after a
    truncation flushes the file.
  - A fixed capacity of 1024 as first planned: under a soft limit of 512 (the M4.4 test) it would run out itself.
- **Consequences:** files beyond the capacity cost an `open` when they are used again; a close of an evicted file can
  run on a FUSE thread, outside every lock. Pending files are bounded by disk space and the queue, not descriptors.
- **Refs:** DESIGN.md §5.8, §7.1; docs/plans/m4.md M4.4; D057. Accepted by user 2026-10-29.

## D064 — The kernel writeback cache stays off by default, behind `kernel.writeback_cache`
- **Status:** accepted (option part superseded by D083)
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** D017 left the writeback cache off until an M4 experiment; it becomes the default only if everything passes
  and it helps measurably (docs/plans/m4.md M4.8). Measured on the fake, Linux 6.18, frozen binary, on against off:
  - Scenario matrix (4 modes, R/G/N/A/E/M/sha): 120 of 124 against 124 of 124. A6 fails in `live`: a write on a handle
    opened before a switch to `ro` returns success, EROFS arrives at fsync and close, and until a remount the file
    has the kernel's size and reads as zeros past the daemon's end (`first` plus 6 zero bytes; `first` after the remount).
    The other three modes fail on the `ro` rule the aborted `live` run leaves behind.
  - pjdfstest passes with both, with the same counts; `FSX_DURATION=3600 tests/fsx.sh` passes with it on (62 million operations).
  - `m4.sh`: untar 12.52× against 11.09× (12 alternating runs without the network profile: 0.848 against 0.777 s, 5000
    writes instead of 11 433 but 10 101 `setattr` instead of 5101); read 1079 against 1078 MB/s; `git status` 2.72
    against 2.53× in alternating runs; fsync p99 30.2–39.0 against 30.4–52.6 ms, with one default run at 112 ms.
  - A remote edit that changes a file's size stays unseen: the file still had the old size after 60 s, closed or open.
- **Decision:** off by default. The code stays behind `kernel.writeback_cache`, with a WARN at mount, for a mount whose
  files no other device or app changes.
- **Alternatives:**
  - On by default: fails both conditions, and needs an answer to A6 and to remote size changes.
  - Remove the option: the plan keeps the code behind it either way.
- **Consequences:** the M4 exit needs no 6 h fsx with it on. The hazard that dirty pages the daemon has not seen lose the
  conflict check (§5.4.1) comes from reading the kernel; no test demonstrates it.
- **Refs:** DESIGN.md §5.4, §5.4.1; D017; D068; docs/plans/m4.md M4.8.

## D065 — The untar exit criterion is ≤ 15× local
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-29
- **Context:** §16 asked for an untar of 5000 small files at most 3× local btrfs (time to acknowledgement, D057). The
  M4.5 baseline measured 14× on the SSD (median 1.00 s against 0.072 s, three runs: 14.04, 14.01, 15.10). A/B builds
  (`docs/plans/m4.md`, "M4.5 outcomes") showed where it goes: about 0.5–0.6 s is the wait for the store commit before
  each reply (D032), and the daemon's own work per file is about 120 µs (create 55, setattr 28, release 27 µs p50 on
  tmpfs). Replying before the commit and skipping the staging sidecar still took 0.32 s on the SSD (4.5×) and
  0.23 s on tmpfs (3.1×): each file costs about 9 FUSE requests (lookup, create, 2–3 writes, 2 `getxattr` of
  `security.capability`, flush, release, setattr), against about 14 µs per file for local btrfs.
- **Decision:** the criterion is **≤ 15× local**, measured as D057 defines; `scripts/bench/m4.sh` checks 15.0.
- **Alternatives:**
  - Keep 3× and accept the gap: the row would fail at every exit check.
  - ≤ 10×: needs more than the planned fixes (M4.6.1, M4.6.2), and disk noise (single runs from 0.87 to 1.76 s) could
    fail it.
  - Reply before the commit (drop D032): gives up the crash guarantee and still misses 3×.
- **Consequences:** M4.6.1 and M4.6.2 are expected to bring it to about 10–12×. The floor numbers stay in the M4.5
  outcomes for a later look (fewer FUSE requests per file, for example with the writeback cache, M4.8).
- **Refs:** DESIGN.md §16; D032; D057; docs/plans/m4.md "M4.5 outcomes".

## D066 — The `local` fsync SLO is p99 < 30 ms
- **Status:** accepted (limit raised to 40 ms by D086)
- **Decided by:** user
- **Date:** 2026-10-29
- **Context:** §5.7 asked for p99 < 10 ms for `fsync` in `local` mode. The benchmark load (4 clients, an fsync every
  tenth iteration, D057) measured p99 48, 35 and 34 ms (p50 23 ms). The disk is a SATA SSD (btrfs):
  under the same 4-writer load one bare `fdatasync` has p50 3.6 ms and p99 8.9 ms; two or three in a row have p99 22–27 ms.
  `local` fsync needs two flushes, the staging data and the store's WAL (§5.6); today it does three in a row
  (data, sidecar, WAL). Flushing data and WAL in parallel and dropping the sidecar of new files (M4.6.2) measured
  p50 10.7 ms, p99 26 ms.
- **Decision:** the SLO is **p99 < 30 ms**; `scripts/bench/slo.py` checks 30 000 µs.
- **Alternatives:**
  - A limit relative to the bare disk, measured by the harness in the same run: portable, but one more harness step.
  - Keep 10 ms and accept the gap: below what two flushes cost on this disk.
- **Consequences:** the limit is tied to this machine's disk; on NVMe it is loose. M4.6.2 carries the fix.
- **Refs:** DESIGN.md §5.6, §5.7; D032; D057; docs/plans/m4.md "M4.5 outcomes".

## D067 — A staging file without a base has no sidecar; `local` fsync keeps flushing data and store in turn
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-29
- **Context:** M4.5 measured `local` fsync at p99 34–48 ms under the benchmark load (D066: limit 30 ms). It flushed
  three files in a row: the staging data, the staging sidecar and the store's WAL, each 2–9 ms on the SATA SSD under
  load. A new file's sidecar holds nothing (no base, no `base_rev`), yet every create wrote it (a temp file and a
  rename, about 35 µs on the SSD) and every fsync flushed it. In the A/B builds (docs/plans/m4.md, "M4.5 outcomes")
  flushing data and WAL in parallel brought fsync to p50 13.6 / p99 32.5 ms, and dropping the new file's sidecar to
  10.7 / 25.9 ms.
- **Decision:**
  - **Sidecar only with a base.** `StagingDir::create` writes the sidecar only when the file has a `base_rev` or a
    `base`, and then before the data file, so a data file without a sidecar never had a base. Staging without a base
    removes a sidecar left from earlier staging of the inode. Saves after that (a new `base_rev`, materialization, a
    truncation) write it whenever it is not the default; once written it stays until the staging is removed.
  - **Startup** lists the data files, not the sidecars. A missing sidecar reads as no base; a sidecar without a data
    file is removed (removal deletes the data file first).
  - **`Staged::sync`** flushes the sidecar first, only if it changed since its last flush, then the data.
  - **`Engine::fsync`** keeps flushing the staging data first and then committing the store durably, not both at once
    (measured, see Alternatives).
- **Alternatives:**
  - Flushing data and store in parallel, as the M4.5 A/B suggested (and M4.6.2 first built): fsync p50 8.6–11.6 ms,
    p99 23.6–32.1 ms, but create, mkdir, unlink, rename and setattr went from p99 0.7–1.2 ms to 4.7–7.0 ms, against
    the 2 ms SLO (§5.7), in 3 alternating `m4.sh slo` runs. On btrfs the WAL's fsync then overlaps the staging file's
    and lasts longer; the store writer's appends to the WAL wait for it, and every FUSE reply waits for the writer.
    With the flushes in turn (and no sidecar for new files): fsync p50 15.2–19.1 ms, p99 28.7–31.5 ms, namespace
    operations p99 0.62–0.83 ms.
  - Keep three flushes in a row: p99 above the D066 limit on this disk.
  - Store the sidecar in the SQLite store: the store commit would order it with the rows, but materialization would
    then queue a store write per block, and a crash between data and row is what the file order guards against now.
  - Delete the sidecar when it is back to the default: a second rule for the same state.
- **Consequences:** fsync p99 is at the D066 limit on this disk (28.7–31.5 ms in three runs), not below it with margin.
  Staging from older versions always has a sidecar and reopens unchanged. A pending new file is found
  at startup by its data file; before this change, startup would have recreated it empty had it lacked a sidecar.
- **Refs:** DESIGN.md §5.6, §7.1; D032; D066; docs/plans/m4.md M4.6.2. Accepted by user 2026-10-29.

## D068 — `FUSE_HANDLE_KILLPRIV_V2` is not requested; the kernel keeps asking for `security.capability`
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-30
- **Context:** M4.5 counted 8819 `getxattr(security.capability)` requests for the 5000 files of the untar row (11 433
  writes). Before a write the kernel checks whether it must drop privileges (`file_remove_privs`,
  `dentry_needs_remove_privs`), which asks the file system for the capability attribute unless the inode is marked
  `S_NOSEC`. Fuse marks inodes `S_NOSEC` only on a super block with `SB_NOSEC`, which it sets only with
  `FUSE_HANDLE_KILLPRIV_V2` (Linux 6.18 `fs/fuse/inode.c` `process_init_reply`); with it, the first write after each
  attribute refresh asks once. The writeback cache does not change this. With V2 the kernel no longer clears
  setuid/setgid on write, truncation and chown: it passes `FUSE_WRITE_KILL_SUIDGID`, `FATTR_KILL_SUIDGID` or
  `FUSE_OPEN_KILL_SUIDGID` and the daemon must clear them (S-12). fuser 0.18 passes the write flag on, but not the
  setattr and open ones.
- **Decision:** not requested. Measured in M4.8 (untar time to acknowledgement, 12 alternating runs each, state on
  the SSD, no network profile): `getxattr` 8819 → 5000 per untar, median 0.777 → 0.774 s (interquartile ranges
  0.748–0.822 and 0.727–0.782 s). The plan kept V2 only if untar improved measurably; it did not.
- **Alternatives:**
  - Request V2 and clear setuid/setgid in the daemon on every write, truncation, `O_TRUNC` open and chown: about
    0.8 round trips less per small file, for code that has to guess the setattr and open flags fuser drops.
  - Answer `getxattr` with ENOSYS, which stops all `getxattr` requests: it would take away PdMount's own `user.pdmount.*`
    attributes (§8.7).
- **Consequences:** none in the code; the kernel keeps clearing setuid/setgid itself (through `setattr`).
- **Refs:** DESIGN.md §5.4; docs/plans/m4.md M4.5, M4.8 step 3a; security review S-12. Accepted by user 2026-11-01.

## D069 — The relist queue is kept in the store until each listing succeeds
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-29
- **Context:** The 10 000-case run of `two_devices_and_an_app_converge` during M4.6.2 found a case that fails on master
  too (16 of 20 replays at `25f8118`): B creates `/a` while the app creates `/a` on the drive; B's event sync hides the
  app's node behind its own (a clash, D040); B unlinks its `/a` before it uploads, which queues a listing of the root
  (D046); B restarts before the executor runs it. The queue was memory only, and the unlinked node's row is gone, so
  nothing listed the root again: the app's `/a` stayed hidden on B for good. D046 had left persistence out because "a
  listing after a restart finds them anyway", which holds only while the occupant still exists.
- **Decision:**
  - `Engine::list_later` queues the listing and keeps the set of folders still to list in `meta` (`relist`), written
    through the same store queue as the change that asked for it, so the reply to that change waits for it too.
  - The journal counts the open requests per folder; a successful listing answers one, and the folder leaves the set
    when none is open (a request made while a listing is in flight needs a later one, D054). A failed listing keeps it.
  - At start, the folders in `relist` that are still listed folders are queued again, with those of D055.
  - `Node::clashed` stays memory only (D046).
- **Alternatives:**
  - A table of hidden remote nodes (D046's rejected alternative): more state for the same effect.
  - Keeping the unlinked node's row until the listing ran: a second kind of tombstone.
  - Marking the folder not listed: lookups in it would wait for the network until it is listed again.
- **Consequences:** one small `meta` write when the set changes: when a clashed node leaves its name, after the
  listing, and at a start that found the set non-empty. A folder whose listing keeps failing is retried at the next start,
  not sooner, as before.
- **Refs:** DESIGN.md §10.6, §13.2; D040; D046; D054; D055; `engine/proptests.rs` (`concurrent_regression_cases`). Accepted by user 2026-10-29.

## D070 — Security threat model and review method (first review, M4.0.1)
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-27
- **Context:** The user asked for a first security review of the whole codebase before the M4 work, and for a second
  review of the M4 changes at the M4 exit (docs/plans/m4.md M4.0.1, M4.16). Reviewers need one shared threat model
  and rating scale, so that findings from different areas can be compared.
- **Decision:**
  - **Assets:**
    - the Proton session (tokens, key passphrase, the SDK secret cache and its key);
    - the cache master key and the encrypted block cache;
    - plaintext local data (staging, the SQLite store, logs);
    - the integrity and confidentiality of the user's files on the drive;
    - the user's local system outside the mount.
  - **Actors:**
    - T1: other local users (sockets, file modes, shared paths, races);
    - T2: untrusted remote content (names, sizes, modes, block lists, events written by other clients, devices or shares);
    - T3: the network (TLS, retry behaviour);
    - T4: same-uid processes, only where the design promises more (secrets never logged, D029 file modes, the sign-in link shown only to the user);
    - T5: the user's own config and CLI input (no panics into undefined states, no writes outside intended places).
  - **Out of scope:** root, a compromised Proton server or Proton's crypto design, upstream crates (the fork's own
    patches are in scope), and dependency advisories (`cargo audit` needs GitHub, D023). Access rules are a safety
    feature, not a security boundary.
  - **Ratings:**
    - Critical: account compromise, or arbitrary file write or exec outside PdMount's directories.
    - High: other-user read or write of secrets or local data, secrets in logs or world-readable files, remote-triggered writes outside the mount, or silent corruption of user data.
    - Medium: DoS from remote input, integrity-check gaps without a shown exploit, weak modes on non-secret data.
    - Low / Info: hardening.
  - **Method:**
    - Five reviewers (Fable), one per area, read-only, given this model.
    - Then one verifier (Fable) checks each finding against the code, merges duplicates and sets the final rating.
    - High and Critical findings must be fixed before the next milestone work; the user may add Mediums (done for M4.0.1).
    - The M4.16 review reuses this model for the M4 diff.
- **Alternatives:** `/security-review` alone (it covers a branch diff only, not a first review); one reviewer for the
  whole codebase (about 40k lines: too much for one pass).
- **Consequences:** M4.0.1 found 1 High (S-1: the SDK fork logs the key passphrase and unlocked keys at debug), 5
  Mediums and 20 Lows/Infos (one more finding rejected) (docs/plans/m4.md "M4.0.1 outcomes"); fixes M4.0.2.1–M4.0.2.4; the rest in TODO Known
  gaps. The full threat model text is `docs/security/threat-model.md`; the reports are in `docs/security/2026-10-27-review/`.
- **Refs:** docs/security/threat-model.md; docs/security/2026-10-27-review/; docs/plans/m4.md M4.0.1, M4.16, "M4.0.1
  outcomes"; DESIGN.md §12, §13; D023, D029, D042. Accepted by user 2026-11-01.

## D071 — The sign-in link is never logged or put in a notification (supersedes part of D042)
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-27
- **Context:** D042 sends the daemon's sign-in link to the log (WARN) and to the desktop notification. The link's fragment
  carries the fork key, half of the secret that completes the sign-in; the log was world-readable (S-3) and
  `notify-send`'s argv is readable by every local user in `/proc/<pid>/cmdline`. The 2026-10-27 review rated this
  Medium (S-2).
- **Decision:**
  - The log names the code only, with a hint: "sign-in needed: run `pdmount login` or `pdmount status` for the link".
  - The notification body is "Sign-in needed for profile <p>: run `pdmount login`", with no link and no code.
  - The link stays available over the 0600 control socket, to `pdmount status` and `pdmount login`, as before.
  - The rest of D042 is unchanged.
- **Alternatives:** Keeping the link in the 0600 log (still in argv for the notification, and logs get copied into bug
  reports); a D-Bus notification library to keep the link out of argv (a dependency, and the log question remains).
- **Consequences:** A user who sees the notification runs one command to get the link; a headless service user reads
  `pdmount status` instead of the log.
- **Amended 2026-11-18 by claude for M6.0.3 V-2, a fix the user chose:** the session-fork selector, which alone collects
  a completed sign-in's tokens, is kept out of logs and error texts as the link is. A failed poll's error named the
  request URL, which ends with the selector, and the daemon logged it, kept it as `sign_in_error` and `login` printed it.
  - The SDK fork (P16) names the path template `auth/v4/sessions/forks/<selector>` in a poll's errors, never the URL.
  - A poll that fails in transport, takes over 30 s, or answers 408, 429 or 5xx is retried at the 5 s interval (after
    `Retry-After` when longer) until the 10 min limit, instead of ending the sign-in.
  - A sign-in that ends without a session (timeout, any other error) invalidates the selector on the server
    (`DELETE auth/v4/sessions/forks/<selector>`), best effort, so no abandoned fork stays collectable.
  - PdMount redacts `/sessions/forks/<segment>` to `/sessions/forks/<redacted>` in the sign-in error before it is
    logged, kept for `status` or printed by `login`.
- **Refs:** DESIGN.md §12.2; docs/security/2026-10-27-review/verification.md S-2; docs/plans/m4.md M4.0.2.1; D042. Accepted by user 2026-11-01.
  Amendment: docs/security/2026-11-18-review/verification.md V-2; docs/sdk-patches.md P16; M6.0.4.2.

## D072 — Directory pages stay in the kernel cache while the entries are unchanged
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-30
- **Context:** After M4.6 the git row failed at 3.10–3.47× (limit 2.0, D057). Per warm `git status` on git.git the
  daemon answered about 233 opendir, 233 releasedir, 467 readdir/readdirplus and 234 getattr requests, each a few µs,
  but each a FUSE round trip. The opendir reply set `FOPEN_CACHE_DIR` without `FOPEN_KEEP_CACHE`, so the kernel dropped
  the directory's cached pages at every open (Linux 6.18 `fs/fuse/dir.c` `fuse_dir_open`) and listed it again; each
  uncached listing also invalidates the directory's atime, so the next `lstat` asks for its attributes.
- **Decision:**
  - `Engine::opendir` hashes the snapshot it takes (inode, kind and name of each entry) and keeps, per directory, the
    hash given to the kernel at its last open. The reply adds `FOPEN_KEEP_CACHE` when the new hash equals it and no other
    handle of the directory is open.
  - The kernel drops its cache itself on local changes through the mount (`fuse_dir_changed`) and on `inval_entry` and
    `inval_inode` (§9.5); the hash catches any change the daemon made without telling the kernel, at the next open.
  - The second condition guards against a handle opened before a change filling the cache from its older snapshot
    after the change. An open next to another handle also forgets the stored hash, since the pages may then come from
    either snapshot; the next open alone fills them again.
- **Alternatives:**
  - `FOPEN_KEEP_CACHE` on every opendir: relies on every change to a directory sending an invalidation; a missed one
    leaves a listing stale with no expiry.
  - An epoch per directory, bumped where the tree changes entries: about ten places in `vfs.rs`, each a chance to miss
    one.
  - No `opendir` at all (ENOSYS, `no_opendir`): saves the opendir and releasedir round trips too, but readdir would
    have no snapshot, so offsets would shift under concurrent changes.
- **Consequences:** measured in M4.8 (22 alternating `git status` runs per variant, no network profile): the mount
  went from 55 to 32 ms, the ratio from 2.53–2.75 to 1.39–1.41; readdir/readdirplus fell from about 5100 to 0 and
  getattr from 2580 to 11 per 11 runs. The `m4.sh` git row with the network profile: 1.48 (limit 2.0). opendir and
  releasedir still reach the daemon. Each opendir hashes its entries, about as much work as the snapshot it already
  copies. The readdir and readdirplus SLO checks now have no samples, so slo counts 13 checks instead of 15.
- **Refs:** DESIGN.md §5.4, §9.5; D057; docs/plans/m4.md M4.8. Accepted by user 2026-11-01.

## D073 — Milestones: M5 user services and flush, M6 conflict notifications, M7 upstream and crypto
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** Two features were added after M4 was planned, ahead of the upstream and crypto work.
- **Decision:** M5 is user services, flush at session end and further roots (D078); M6 is conflict notifications; the former M5 becomes M7,
  unchanged. A conflict resolution UI may follow later and is not decided.
- **Alternatives:** Appending the features after the upstream milestone (not chosen; that work waits on outside events: D023, Q5).
- **Consequences:** The multi-device scenarios M5–M7 of §15.3 share their names with these milestones, as M1–M4 already did.
- **Refs:** DESIGN.md §16; TODO.md; docs/plans/m5.md, m6.md.

## D074 — OpenRC and systemd user services, next to the autostart entry
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** D059 chose an autostart entry because the machine has no systemd, and rejected service units. Flushing at
  logout and shutdown is now required, which needs a reliable stop signal, supervision is wanted, and the user has a Debian
  machine to test systemd by hand. An autostart entry gets SIGTERM only if the session manager sends one.
- **Decision:** `pdmount service [install|uninstall]` installs a user service for the profile: an OpenRC user service or a
  systemd user unit. M4.13's autostart entry stays, for desktops with neither; it has no flush guarantee, and the
  documentation says so. A profile uses one of them; each refuses while the other is set.
- **Alternatives:** Services replacing the autostart entry (two integrations instead of three; the user chose to keep it).
- **Consequences:** Three integrations to keep. systemd is tested by hand on Debian (the sandbox has neither session); units
  are golden-file tested in CI. Supersedes D059's "no systemd unit" and its rejection of an OpenRC service; the rest stands.
  D020's systemd part (`ExecStopPost=fusermount3 -uz`) applies again to the systemd unit.
- **Refs:** DESIGN.md §14.2, §14.4, §16; docs/plans/m5.md; D020, D059.

## D075 — SIGTERM flushes the queue for up to `shutdown_grace`; warning at the next start
- **Status:** accepted (start of the flush amended by D091)
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** D062 (M4.12) has shutdown wait only for running uploads, so a change made just before logout stays on this
  machine until the next mount, and other devices do not see it.
- **Decision:**
  - Every SIGTERM, SIGINT or SIGHUP uploads what was queued at that moment, skipping the debounce, up to
    `timeouts.shutdown_grace`, configurable, default 90 s (was 30 s). This covers service stops and autostart alike.
  - No wait while offline or in `needs_login`; parked entries are not waited for; rate limits and backoff apply as usual.
  - What is left stays in the journal and resumes at the next mount. That mount warns with a desktop notification and a log line.
- **Alternatives:** 10 minutes (logout feels hung, and system stop limits need root changes); no limit (the service manager kills
  the daemon anyway).
- **Consequences:** Logout and shutdown can take up to 90 s when changes are pending, and take no longer when there are none. A 2 GB
  upload at 20 MB/s just misses the default. Unit stop timeouts are grace + 30 s. Whether the network is still up at SIGTERM
  depends on the system: M5.0 measures that before M5.1 is built, and if it is not, the requirement needs another mechanism
  on that system. `unmount --wait` keeps its 10 minutes.
- **Refs:** DESIGN.md §14.4; docs/plans/m5.md M5.0–M5.2; docs/plans/m4.md M4.12 (D062).

## D076 — A pending marker in `.pdmount/` tells other devices that changes are on their way
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** The user asked whether a flush can leave an entry such as `.pdmount/<device_id>.pending` in the mount, so that
  other devices know changes are coming. It can: drafts of other clients are not visible, and folder XAttrs cannot be updated
  (Q2), so a small file is the available signal, and the event engine delivers it with no extra polling.
- **Decision:**
  - Only when the grace ends with entries left, the daemon uploads `<root>/.pdmount/<device.id>.pending` in the last 10 s of the
    grace, directly through the backend (not the journal). JSON: device name, time, entries left, bytes left; no file names.
    A flush that finishes writes nothing, so a normal logout costs no extra API calls.
  - The next mount trashes it once the queue has drained (`Backend` has only `trash`), or the marker gets a new revision if it
    is still there at the next unfinished flush.
  - Other PdMount devices show `Incoming: <device>, N changes, since <time>` in `status` and a notification; a marker older than
    7 days is shown as stale. One file per device, so markers never conflict.
  - Writing is opt-in (`sync.pending_marker`, default off), as it adds a visible folder to the Drive. Reading is always on.
    In the mount, `.pdmount` is read-only (EROFS, D019), so `rsync --delete` on the root cannot remove it.
  - **Per tree (D080, user's correction, 2026-10-30):** a marker goes in the root of each writable tree that has entries left, and
    counts only that tree's entries, because only those who can read the tree are waiting for its changes. A marker in My Files
    means nothing to the other members of a share. `<root>` above is the tree's root, for My Files, a device or a share.
  - Opt-in is per root (`pending_marker` under `[[roots]]`), so writing into shares is its own choice. In a share the marker leaves out the
    device name, since a hostname is no business of the other members.
- **Alternatives:** Writing at the start of every flush, as first asked (covers a kill during the flush, but costs API calls and
  flush time on each logout with pending data, and the daemon already ends itself before the stop timeout). One marker in My
  Files for all trees (reaches only the account's own devices, not a share's other members).
- **Consequences:** Best effort: nothing is written when the machine is offline, loses power or crashes, which is when
  changes are most often left behind, so absence of a marker proves nothing. The official apps show `.pdmount` as a normal
  folder and ignore its meaning. A marker that reaches the trash stays there until it is emptied. D028 forbids writing it on the
  real account outside `pdmount-test/`, so tests stay on the fake unless the user grants an exception. In a share, the folder is
  visible to all members and its owner, a member using only the official apps just sees a file, and a marker can only be written
  while the account still has write access. Several trees with entries left share the last 10 s, so some may get no marker.
- **Refs:** DESIGN.md §14.4; docs/plans/m5.md M5.7, M5.14; D019, D028, D080.
- **Amended by D126 (security review V-4):** "Reading is always on" now means: in every tree whose write gate is open
  (My Files, an editor's or admin's share), at most 16 markers per pass, one notification per tree and pass. A viewer's
  share reads none. In My Files nothing else changes.

## D077 — Conflict notifications name the file, offer actions, survive a missing desktop, and use D-Bus directly
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** §10.8 sends "N new conflicts; see `pdmount conflicts list`" through `notify-send`, for all kinds, and loses it when
  there is no session bus. D042 and D071 declined a D-Bus library because it served one message.
- **Decision:** Conflicts in state `open` get a notification naming the file and what happened, with a **Show** action. Conflicts
  not yet shown go out when a desktop session appears. Notifications go through `org.freedesktop.Notifications` directly (`zbus`).
- **Alternatives:** Keeping `notify-send` (no dependency, but no practical actions from the daemon, and file names in
  `/proc/<pid>/cmdline` for other local users); a tray indicator as well (more work, and overlaps with the undecided resolution UI).
- **Consequences:** A new dependency and a store migration (`notified_at`). File names come from other devices, so the text is
  escaped. A setting removes names from the text for lock screens. A resolution UI can build on the action later; not decided.
- **Refs:** DESIGN.md §10.8, §16; docs/plans/m6.md; D042, D071.

## D078 — M5 also maps Proton Drive roots other than My Files
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** D003 limited v1 to My Files. The user asked to add the mapping of other folders ("shared, photos, etc") to M5.
- **Decision:** M5 maps Shared-with-me, Photos and Computers. Trash stays out ("etc" is read as the trees D003 named; Trash has
  `trash empty` and the web client).
- **Alternatives:** A milestone of its own (not chosen by the user; see Consequences).
- **Consequences:** Extends D003 and RQ8. This is the largest part of M5, and it does not depend on the services and flush tasks,
  so its tasks come after them and could be split off. The engine assumes one root and one volume today.
- **Refs:** DESIGN.md §1, §14.5, §16; docs/plans/m5.md M5.9–M5.13; D003.

## D079 — Further roots: one mountpoint per root in one daemon, read-only at first
- **Status:** accepted (engine unit and read-only part amended by D080)
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** The mount root is My Files itself, so new top-level names could collide with the user's folders, and moving My Files
  under a subfolder would change every path, access rule and `.pdignore`. Photos and shares have rules My Files does not: share
  permissions vary, shares can be revoked, and Photos is a timeline with albums rather than a tree.
- **Decision:**
  - One daemon and session, with one FUSE mount and one engine and store per configured root: `<mnt>` stays My Files, and for example
    `~/ProtonDrive-Shared`, `-Computers`, `-Photos` hold the rest. Only configured roots are mounted, so nothing changes by default.
  - One session, because a second daemon on the session could rotate its tokens, and rate limits are per session and user (`cs/README.md`).
    All roots share one set of transfer limits and backoff.
  - All further roots are read-only at first (EROFS, D019). Writing to shares with editor rights is a later decision.
  - Remote changes come from events only, one cursor per volume (`event_cursor` already has the volume as its key). If a volume
    offers no events to a non-owner, that root needs a design change, not recursive polling (`cs/README.md`).
- **Alternatives:** Virtual top-level folders in one mount (collide with user folders, or need a migration of paths); a daemon per
  root (a session each, or token rotation between them).
- **Consequences:** Several mountpoints to configure; `status` and `unmount` become per root. M5.9 can overturn parts of this.
  Real-account tests are read-only on these roots (D028), and the user has to provide a share, a device and a photo.
- **Refs:** DESIGN.md §14.5; docs/plans/m5.md M5.9; D003, D019, D028.

## D080 — Computers and writable shares are read-write through the My Files engine; Photos stays read-only
- **Status:** accepted (polling interval amended by D107)
- **Decided by:** user (scope); the engine-per-tree shape is claude's, from the code
- **Date:** 2026-10-30
- **Context:** The user asked for read-write on read+write shares before the M5 exit, with the same logic as My Files and without
  rewriting the read-only work of M5.11–M5.13, applicable to Computers too. Photos stays read-only unless it turns out to be the exact
  same logic; the user asked for that impression to be verified. Checked in the SDK sources:
  - **Shares and Computers use the My Files operations.** In the official JS client, a share or a device is reached with the same
    `getFileUploader`, `getFileRevisionUploader`, `createFolder`, `renameNode`, `moveNodes` and `trashNodes`, with only the node's id
    differing. The fork finds the signing address from each node's share (`sdk/node/operations.rs` `get_membership_address`).
  - **Photos is different; the impression holds.** `ProtonDrivePhotosClient` has no `iterateFolderChildren`, `createFolder`, `moveNodes`,
    `getFileRevisionUploader` or `iterateRevisions`. Its `getFileUploader` takes no parent and always uses the volume root; the commit
    goes through a Photos-specific call with a content hash and a capture time (`internal/photos/upload.ts`), and listing is a flat
    timeline. A file edit, a folder and a rename into a folder have no counterpart. Rename and trash exist, and the read path is shared.
    The fork's Photos client does expose folder calls, inherited from its drive client, but the official one does not use them, so
    relying on them would be outside what `cs/README.md` asks of a client.
- **Decision:**
  - The unit is a **tree** (volume, root link, write gate), and each tree has its own engine, store, journal and staging. This refines
    D079, which said one engine per root: a Shared or Computers mount holds several trees under a virtual read-only top level.
  - M5.10–M5.12 build the full engine for every tree with the gate closed; M5.14 opens it. No second write path, and no rewrite of those
    tasks.
  - Open: Computers, and shares where the node's role is `Editor` or `Admin`. Closed: `Viewer` (EROFS, D019), Photos, shared single files.
  - Losing the right with changes pending parks them and closes the gate; staged data is kept and moved to `orphaned/<tree>/` when the
    share is gone (RQ3).
  - Rename between trees returns EXDEV.
- **Alternatives:** One engine over several volumes (the inode tree, journal and event code would all need a volume in every key);
  a separate write path for shares (the rewrite the user ruled out).
- **Consequences:**
  - `ProtonBackend` holds one volume and root already, so the engine stays as it is, but the FUSE layer gets a router and events get one
    poller per volume, because Computers shares My Files' volume.
  - An upload to a share counts against its owner's storage, which `df` does not show; conflict copies are visible to other members.
  - Real-account writes need the user's exception to D028, so they are asked for at M5.14; D028 itself is unchanged.
- **Refs:** DESIGN.md §14.5, §15.3 (X8, X9), §16; docs/plans/m5.md M5.10–M5.14; `cs/client/js/src/protonDrivePhotosClient.ts`; D019, D028, D079.

## D081 — Browsing many images: folders in stages, Proton's thumbnails in the local cache, and a bulk-read guard on all trees
- **Status:** accepted (thumbnail format amended by D107)
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** The user asked what happens when a file manager opens a mapped folder and reads thousands of images. The plan had no answer.
  The timeline gives only ID, capture time and tags, 500 per page, so names and sizes need node lookups. A thumbnailer is expected to read
  each original (not yet measured). Those reads count as interactive, so they get the top download priority and escape the
  pacing of background work (D027), and each fetches whole blocks of about 4 MiB. Roughly, 2,000 photos at 4 MiB each is 8 GB, about 7
  minutes at 20 MB/s, with a risk of HTTP 429 on the session all mounts share and of emptying the block cache.
- **Decision:**
  - **Bulk-read guard (M5.10), every tree:** many different files opened in quick succession become a scan: below interactive
    priority, paced, no readahead, a limited share of the block cache. Opening a single file stays interactive.
  - **Folders in stages (M5.13):** year and month folders from timeline pages; names and sizes when a month is opened, in paced
    batches, kept in the store and updated from events.
  - **Stored thumbnails (M5.13):** Proton's thumbnails are fetched in the background at prefetch priority, and written to
    `~/.cache/thumbnails` under the freedesktop rules, so a file manager need not open the originals. `photos.thumbnail_cache`
    turns this off.
  - M5.9 first measures what a file manager and thumbnailer read, whether they accept the pre-filled cache, and the format and size of
    Proton's thumbnails (assumed JPEG, about 512 px).
- **Alternatives:** Only the guard (safe for the API, but thumbnails come slowly and the originals are still downloaded); asking users to
  turn thumbnails off (the mount looks local to the file manager, so a default desktop would still hit the problem); a shared thumbnail
  repository per folder (unclear file manager support; can be looked at in M5.9).
- **Consequences:**
  - The daemon gains an image decoder, since the cache requires PNG: new attack surface for the M5.8 security review.
  - Decrypted thumbnails sit in `~/.cache/thumbnails`, as they do with any thumbnailer, but for everything browsed in Photos.
  - A file manager that ignores the cache relies on the guard alone: safe, but slow thumbnails.
  - The guard also sees `rsync` and `git`, which open many files, so it is checked against the M4 benchmarks.
- **Refs:** DESIGN.md §14.5, §15.3 (X10), §16; docs/plans/m5.md M5.9, M5.10, M5.13; D027, D080.

## D082 — `kernel.writeback_cache` applies to the My Files mount only
- **Status:** rejected (2026-10-30, by the user: with D083 there is no option to limit)
- **Decided by:** claude
- **Date:** 2026-10-30
- **Context:** M4.8 kept the writeback cache off by default and left the option for "a mount whose files no other device or app
  changes" (D064). D080 adds Computers and writable shares, which other people or devices write to by nature. With the option on, a
  remote size change is not seen, and a write can reach the daemon after the gate has closed (scenario A6).
- **Decision:** Further mounts never request `FUSE_WRITEBACK_CACHE`. D079's one mountpoint per root makes this possible, since each
  mount has its own FUSE session. When the option is set, the mount log and `doctor` say it covers My Files only.
- **Alternatives:** A per-root setting (a way to get wrong results in a share, for no measured gain: untar was 9 % slower with it);
  leaving it global (the option would then silently affect shares).
- **Consequences:** One setting has a narrower effect than its name suggests, so Appendix B must state it.
- **Refs:** DESIGN.md §5.4.1, §14.5; docs/plans/m5.md M5.14; D064, D079, D080.

## D083 — The writeback cache is never requested; `kernel.writeback_cache` is removed
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** D064 kept the option for a mount whose files no other device or app changes. Its measurements (D064) show no
  benchmark gain worth having: untar 9 % slower, reads unchanged, `git status` slightly slower; fsync p99 and the SLO count were
  a little better, within a spread that may be noise. Large-file writes and a real network were not measured. Further roots (D078,
  D080) would each need the option limited (D082). D064 had set removal aside only because the M4 plan kept the code.
- **Decision:** `FUSE_WRITEBACK_CACHE` is not requested on any mount. The key, its WARN and the test switches `KERNEL_WRITEBACK` and
  `PDMOUNT_TEST_WRITEBACK` are gone. Supersedes the option part of D064; "off" and its measurements stand.
- **Alternatives:** Keep it for My Files only (D082, rejected): a setting that can cost correctness, for no measured gain.
- **Consequences:**
  - A6's failure, unseen remote size changes and the conflict hazard of unseen dirty pages cannot occur through this path.
  - A profile that still has the key fails to load, as with any unknown key (the parser rejects them); the line must be removed.
  - Trying it again means restoring about 10 lines and rerunning the M4.8 suite.
- **Refs:** DESIGN.md §5.4, §5.4.1; docs/plans/m5.md M5.1; D017, D064, D082.

## D085 — Account key passphrases live in their own uncapped store; keys that cannot be unlocked mean `needs_login`
- **Status:** accepted (migration part superseded by D088)
- **Decided by:** claude
- **Date:** 2026-10-31
- **Context:** M4.15: `sdk-secrets.db` is capped at 5000 entries and drops the 25 % read least recently when full. Each new file or
  folder adds an entry. `account:passphrase:<key id>` is written at login and read only when the cached user keys are gone, so it
  goes first, and only a new login restores it. On profile `default` this parked 12 trash steps and made `status` fail.
- **Decision:**
  - A wrapper (`crates/pdmount/src/secret_cache.rs`) sends `account:passphrase:*` to `sdk-keys.db`, which has no cap, and the rest to
    the capped cache. Same encryption and cache key. Opening the caches moves passphrases still in `sdk-secrets.db`, as sealed values,
    by SQL on the SDK's `Entries` table: the repository trait cannot list keys, and waiting for a read could lose them first.
  - `clear()` on the wrapper keeps the passphrases. Logout and a new cache key delete the file.
  - `map_error` turns the SDK's "none could be unlocked" into `Unauthorized`: `needs_login`, no parking. `status` reports it, and `mount`
    comes up waiting for the sign-in when the session resumes but the keys do not open (D042).
- **Alternatives:** No cap on the secret cache (it grows by an entry per file for good). A fork patch exempting the prefix from eviction,
  or a typed error for locked keys (one more patch and a rev bump, for what the wrapper and one message check do; a test runs the
  SDK's own path, so a changed message fails there). Keeping passphrases with the credentials (a keyring write and dialogs for what
  already has a sealed store).
- **Consequences:**
  - A passphrase cannot be evicted, on any account. A profile that already lost it still needs one login.
  - The move relies on the SDK's table layout, and the wrapper on its key prefix; a test goes through the SDK's own passphrase cache.
  - One more refresh per concurrent call before `needs_login` stops requests (`with_reauth`), so a handful at most.
- **Refs:** DESIGN.md §12.4, §13, Appendix A; `docs/handoff-log.md` M4.15; D029, D042, D088. Accepted by user 2026-11-01, with the
  migration removed by D088.

## D086 — The §5.7 SLO row is the median of 5 rounds on a quiet disk; `fsync` p99 < 40 ms
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-31
- **Context:** The M4 exit run failed the slo row: `fsync` p99 132, 52, 30 and 60 ms over four runs against 30 ms (D066). Six alternating rounds
  of M4.10 and the final tree gave 33, 28, 27, 33, 104, 78 against 28, 29, 36, 31, 98, 69 ms, so the code did not regress. Both jump
  with the disk: a bare `fdatasync` p99 was 5.2–5.6 ms in rounds 1–4 and 21.4 and 17.0 ms in rounds 5 and 6, with nothing of ours running.
  On a quiet disk 30 ms sits in the middle of the spread, and `setattr` at its 2 ms limit (0.85–4.10 ms).
- **Decision:** `m4.sh slo` runs rounds until 5 are quiet, at most 15; a round with a bare `fdatasync` p99 above 10 ms before or after it
  does not count. Each key is judged on the median of its p99 over those 5. `fsync`'s limit is 40 ms; the other limits stay.
- **Alternatives:** 40 ms on a single run (a slow moment of the disk still fails the row); 30 ms with the median (close to a coin flip);
  lowering `fsync` itself (two flushes, D066, no known fix).
- **Consequences:**
  - A real regression still fails the row; a slow spell of the disk costs rounds instead. A disk that never gets quiet fails it.
  - The row takes about 5 minutes or more instead of one. `hot_path_network_calls` must be 0 in every round.
  - The 10 ms gate and the 40 ms limit are tied to this SATA SSD, as D066's limit was.
- **Refs:** DESIGN.md §5.7, §15.1, §16; `scripts/bench/slo.py`, `scripts/bench/fdatasync.py`; D057, D066.

## D087 — A WAL fsync and a staging fsync take turns, so commits do not stall behind them
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-11-01
- **Context:** the M4.16 exit run failed the §5.7 row on `setattr` alone, median p99 3.00 ms against 2. The tail belonged to the first operation that commits after a `fsync` while other clients' `fsync`s run, not to `setattr`: swapping `chmod` and `rename` in the workload moved it to `rename`, and with one client it was gone. Temporary timing in the daemon showed why: 272 of 275 commits of 2 ms or more ran inside a WAL `fdatasync`, against the claim that a fsync never delays commits. In a stand-alone SQLite test on this btrfs, commits stall only when a WAL `fdatasync` overlaps a `fdatasync` of another file; either alone does not. Why btrfs does this was not established.
- **Decision:** a read-write gate in the store. A WAL fsync holds it exclusively; a staging fsync holds it shared (`Store::outside_wal_sync`), so staging fsyncs may still overlap each other. Checkpoints are outside the gate.
- **Alternatives:** raising the 2 ms namespace limit (accepts stalls that have a small fix); reordering `ops.py` (moves the miss to `rename`); serializing every fsync (costs more fsync latency for no known gain).
- **Consequences:**
  - Measured with the gate off and on in alternating rounds, 9 and 11 quiet rounds of 4 clients, client side: `setattr` p99 2.04 → 1.09 ms, every round under 2 ms; `chmod` right after a `fsync` 4.97 → 2.27 ms.
  - `fsync` p99 got worse, 32.1 → 37.5 ms against the 40 ms limit, p50 17.0 → 15.9 ms. Rounds above 60 ms: 4 of 11 against 1 of 9, too few to tell from disk noise.
  - The `TRUNCATE` checkpoint on the writer still stalls replies by about 40 ms (5 times in 3 rounds). Too rare to move a p99 (13 of about 12 000 `setattr`s at 10 ms or more in that run), so it stays.
  - Measured on this SATA SSD only. Nothing says the gate helps or hurts on another file system or on a spinning disk.
- **Refs:** DESIGN.md §4.3, §5.7; `crates/pdmount-core/src/store/mod.rs`, `engine.rs` (`fsync`); D032, D066, D086. Accepted by user 2026-11-01.

## D088 — No migration of passphrases stored before D085; such a profile logs in once (amends D085)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-01
- **Context:** D085 moved passphrases from `sdk-secrets.db` to `sdk-keys.db` by SQL on the SDK's `Entries` table at every open. PdMount
  has no users beyond this project's own profiles, and one login restores what the move would save.
- **Decision:**
  - The move (`move_passphrases`) is removed, and with it the dependence on the SDK's table layout. The rest of D085 stands.
  - A profile with its passphrase only in `sdk-secrets.db` goes to `needs_login` once its cached keys are gone, and a login stores the
    passphrase in `sdk-keys.db`. Nothing is lost: the state and the queue stay. The old sealed copy is never read again and leaves by
    eviction or at logout.
  - The sandbox profiles `default` and `second` are cleared and start with a clean login.
- **Alternatives:** Keeping the move (code and tests for one login saved, on no one's behalf).
- **Consequences:** No profile is left with a passphrase in the old place: the user unmounted and wiped their own mount's state the same day.
- **Refs:** D085; DESIGN.md §12.4.

## D089 — On GitHub: a real fork of the SDK and a public MIT repo, with rewritten history; upstream PRs once stable
- **Status:** accepted ("Hosted CI and Actions stay off" superseded by D097)
- **Decided by:** user
- **Date:** 2026-11-01
- **Context:** Before M5 the project goes on GitHub. It pinned the SDK through a local `file://` path, so nobody else could build it.
- **Decision:**
  - The SDK fork is a real GitHub fork of `tirbofish/proton-sdk-rs2`, `colsen665/proton-sdk-rs2` (claude's recommendation). PdMount pins it over HTTPS, and every pinned commit has a `pin/<short>` tag.
  - PdMount is public under the MIT licence, at `colsen665/PdMount`.
  - The fork's history was rewritten before its first push: author and committer are `colsen665@proton.me`; upstream's commits keep their hashes. PdMount's history: see D090.
  - Upstream PRs go from the fork once the patches are stable, when the user says so; this answers Q8's route. Hosted CI and Actions stay off.
- **Alternatives:** A separate new repo for the SDK: it would run the SDK's workflows, hide where the code came from, and give no PR route. Keeping the history: every hash in the docs would have stayed valid, but commits would not link to the account.
- **Consequences:**
  - Hashes of fork commits in the docs are the rewritten ones.
  - The fork is published once its commits pass the publishing scan (D090). The scan changed no commit, so the hashes hold.
  - The fork's fixes and `docs/sdk-patches.md` P16 on secrets in upstream 0.4.0's debug logs go public with the fork. The maintainer is told privately before anything is pushed, and P16 keeps its plain wording (user's choices). The fork goes up before PdMount, so PdMount builds from its first public commit.
  - The repository is public from here on: no account names or personal paths (AGENTS.md).
- **Refs:** docs/sdk-patches.md "Fork repository"; AGENTS.md "Git"; TODO.md Q8; D002, D022, D023.

## D090 — PdMount's history is one commit per milestone; no references to local files or machine details in the repository
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-01
- **Context:** PdMount goes public. Local paths in its documents or history would point an attacker at what to steal, so the user asked for a rewrite before publication.
- **Decision:**
  - The repository has one commit per milestone (M0–M4) and one for the GitHub setup, each a cleaned tree.
  - References to local files never go in documents or git history, SSH key paths included. Locations go in the gitignored `.pdmount-local.env` (AGENTS.md, "Local paths"); an agent that cannot find one asks the user and stores it there. `tests/fsx.sh` and `tests/pjdfstest.sh` read theirs from it.
  - PdMount's own paths, standard system paths and test values stay: they describe the software on any machine.
  - Machine details stay limited to the operating system and filesystem, on which design and test choices depend (Gentoo, btrfs); citations of Linux source versions stay. Disk models, device names and usernames stay out.
  - `docs/security/` stays in the repository unless it reveals details of the local system. The repository is public; the user reviews before each publication step of this rewrite.
  - A Betterleaks scan covers the whole history before publication, with rules for credentials and for local references. False positives are exempted by pattern, never by private value, in the tracked `.betterleaks.toml` and `.betterleaksignore`.
- **Alternatives:** One commit for everything (loses the outline). Filtering all 123 commits (keeps log and bisect, but relies on patterns finding everything).
- **Consequences:**
  - Commit-level history before 2026-11-01 is gone from the repository, and so are the tags `m3-start` and `m4-start`. Hashes of PdMount commits in older documents, such as `docs/handoff-log.md`, resolve nowhere; hashes of fork commits still do.
  - A new checkout needs `.pdmount-local.env` before it can push or run fsx or pjdfstest.
  - Only the top commit was built and tested. The M0–M4 commits are snapshots that pin the fork's `pin/*` tags; they may not build.
- **Refs:** AGENTS.md "Git", "Local paths"; D089.

## D091 — The stop flush: logind's PrepareForShutdown under a delay lock, one grace, back-offs kept, second signal, zbus 5
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** M5.0's probe (docs/plans/m5.md, "Results"). On Gentoo (OpenRC, elogind) a shutdown kills user services about
  16 s after their SIGTERM, whatever the unit's stop timeout, so D075's 90 s does not hold there; the network stays up to the
  end, and logout gives the full time. On Debian (systemd) a shutdown allows about 120 s, the stop timeout of `user@.service`,
  and the session bus is gone at SIGTERM. Both logind implementations send PrepareForShutdown before a shutdown they start
  and honour delay locks; with `InhibitDelayMaxSec` raised to 180 s, elogind held a reboot for 120 s with the network, the
  session bus and the desktop up. Root's `poweroff` and `reboot` on OpenRC bypass logind. M5.1, which builds the flush, also
  had to fix how its deadline relates to D062's wait for running steps, what the barrier does with an entry in its back-off,
  what the daemon does after a PrepareForShutdown flush, what a second signal does, and which `zbus` to take. D026 said the
  daemon ignores SIGHUP; D075 (user) lists SIGHUP among the signals that flush.
- **Decision:**
  - **Delay lock.** While mounted, the daemon holds a logind delay lock for `shutdown`. Only a PrepareForShutdown from the
    unique name that owns `org.freedesktop.login1` counts, since any local user may send a signal to the daemon's connection.
  - **Start.** The flush starts at the first of PrepareForShutdown(true) and a stop signal (SIGTERM, SIGINT or SIGHUP): a
    barrier over the queue as it is, without the debounce. Without logind or a system bus, or when the lock is refused, the
    signal alone starts it, as in D075. SIGHUP stops the daemon after a flush (this replaces D026's "it ignores SIGHUP"); the
    background daemon is in its own process group, so a closing terminal does not send it one.
  - **One grace.** The deadline is the first trigger plus `shutdown_grace`, and it covers the flush and D062's wait for
    running steps: a step still running at the deadline is cut off and retried at the next mount. `unmount` and an external
    unmount do not flush; their grace counts from the stop, as in D062.
  - **The barrier keeps back-offs.** The entries that are not parked when the flush starts, after `syncfs`, are forced as
    `sync` forces them, but an entry in its back-off after a failure (HTTP 429, a transient error, a stuck re-plan) starts
    at its end, not at once. A change to the entry ends its back-off, as before. What a barrier entry waits for is forced too.
  - **The lock's release.** The lock is released when the barrier is reached or the deadline has passed, and at once when the
    queue is empty, offline or in `needs_login`. After an `unmount` request or an external unmount during a PrepareForShutdown
    flush, it is held until the stop's wait for running steps ends (within the same grace), since that wait still uploads.
    PrepareForShutdown(false), a cancelled shutdown, ends a running flush's wait (the forced entries stay forced) and takes a
    new lock; logind sends it whenever a delayed shutdown does not go ahead, so the start of the shutdown is not left set.
  - **After PrepareForShutdown the daemon stays mounted.** The flush runs and the lock is released at its end, but nothing is
    unmounted: the desktop is still up, and the shutdown's SIGTERM stops the daemon. A SIGTERM during the flush continues it,
    and the daemon stops when it ends.
  - **A second signal** (SIGTERM, SIGINT or SIGHUP) during the flush ends the wait at once, and the D062 steps follow without
    their waits: the lock is released, the session gets at most 0.3 s instead of 10 s, and running steps are cut off (retried
    at the next mount). A signal during the stop itself (after the flush, an `unmount` request or an external unmount) ends
    its waits the same way. So a second Ctrl-C in the foreground stops at once, and OpenRC's shutdown, which sends TERM again
    about a second before KILL (M5.0), gets a store commit and an unmount instead of a kill.
  - **Notification.** A queue that is not empty at PrepareForShutdown gets a desktop notification, "PdMount: uploading N
    changes before shutdown". Best effort, never waited for; none for an empty queue.
  - **Limits outside the daemon.** The full grace at shutdown on OpenRC needs root to raise `InhibitDelayMaxSec` to at least
    the grace: `pdmount service install` prints the drop-in file, and `doctor` warns when the limit is lower. On systemd,
    `doctor` warns when `shutdown_grace` + 30 s exceeds the stop timeout of `user@.service`. The systemd unit is ordered
    after `dbus.service`, so the session bus stops after the daemon.
  - **`zbus` 5.19** without default features, with `tokio`, for the system bus only. 6.x was four weeks old, with its codec
    rewritten (zvariant merged in) and parser fixes in each point release; 5.19 had been out since August 2026. It adds about
    20 crates to `Cargo.lock` against about 8 for 6.2; M6.1 may move to 6. Review: `docs/security/threat-model.md`,
    "Dependencies".
  - **Tests.** The fake scenarios point `DBUS_SYSTEM_BUS_ADDRESS` at a socket that does not exist, so their daemons never take
    a lock from the machine's logind; `x11.sh` runs `pdmount fake logind` (test builds) on a private bus.
- **Alternatives:**
  - Making the OpenRC shutdown wait for `user.<user>` with a root `/etc/conf.d/user.<user>` (`retry`, `rc_after`): it would
    cover root's `poweroff` too, but it was not verified, and it changes how the system stops for all of the user's services.
  - Accepting about 16 s on OpenRC, with M5.2's warning and D076's marker for the rest.
  - No notification: the desktop would stay up without a word for up to the grace. claude offered it as optional; the user
    chose it.
  - A grace for the flush and another for running steps: a stop could take twice the grace, beyond a unit's stop timeout of
    grace + 30 s.
  - Forcing back-offs as `sync` does: D075 says rate limits and backoff apply.
  - Stopping the daemon at the end of a PrepareForShutdown flush: the desktop and its programs still run during the delay, and
    a cancelled shutdown would leave no mount.
  - Ignoring a second signal, or keeping its stop's waits to the original deadline: the daemon would be killed instead of
    committing and unmounting.
  - Keeping SIGHUP ignored: contradicts D075.
  - zbus 6.2 (fewer crates, but four weeks old) or `dbus` through libdbus (already linked for the keyring; blocking, and its
    async layer would need a dispatch thread).
- **Consequences:**
  - A stop takes at most the grace, the 10 s session wait and the commit, as `unmount --force`'s SIGKILL margin (grace + 30 s)
    assumes; after a second signal, about the commit alone.
  - On OpenRC without the root change, a shutdown through logind gives about 5 + 16 s, and root's `poweroff` and `reboot` about
    16 s. These are documented limits; M5.2's warning and D076's marker cover what is left.
  - A reboot from the desktop with changes pending keeps the desktop up for up to `shutdown_grace`, with the notification; a
    shutdown with nothing pending is not delayed. The lock works however the daemon was started, the autostart entry included.
    Suspend is not covered.
  - An entry rate-limited near a stop may be left for the next mount. A barrier entry that is written again during the flush
    stays in it, so a file written without pause can keep the flush to the deadline.
  - `zbus`, planned for M6.1 (D077), arrived in M5.1 with its review against D070; M6.1 builds the notification client on it.
- **Refs:** DESIGN.md §4.4, §14.4, §15.3 (X1–X3, X11), App. B; docs/plans/m5.md M5.0 results, M5.1;
  docs/security/threat-model.md; `crates/pdmount/src/flush.rs`, `crates/pdmount/src/logind.rs`; D026, D062, D070, D074, D075,
  D077.
  - Merged from: D091 (user, 2026-11-12), D092 (claude, 2026-11-12).

## D092 — How the stop flush runs: one grace for flush and running steps, back-offs kept, the daemon stays after PrepareForShutdown, zbus 5
- **Status:** merged into D091 (2026-11-17, D129)

## D093 — Mounts under a service: plain `unmount` refused, readiness, a stale mount is a dead one, a mount names its profile
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** M5.0's respawn result (docs/plans/m5.md): Gentoo's `supervise-daemon` restarts a daemon 5 to 6 s after exit 0
  as well as after exit 1, while systemd's `Restart=on-failure` does not restart after exit 0, so on OpenRC no exit code
  keeps the daemon stopped after `pdmount unmount`. M5.3 also needs readiness for both managers, a way to clear a stale mount
  at a restart, and no double start between D059's autostart entry and D074's services. The M5.8 security review's V-6
  (C4-1, Medium) found that every profile defaulted to `~/ProtonDrive` with `fsname=pdmount`, and a mount counted as stale
  when only *this profile's* daemon was absent: a second profile's `--clear-stale` or `unmount --if-stale` detached the first
  profile's live mount (stopping it without a flush), and writes by path then went to the other account.
- **Decision:**
  - **`mount --foreground --service openrc|systemd`** tells the daemon that a service manager of that kind runs it; the unit
    files of `pdmount service` (D094) pass it. The daemon writes it as a third line of its pid file (`service openrc`). A
    running daemon with that line makes `pdmount unmount` (the default and `--wait`) refuse: exit 1, and the message names
    the service's stop command, `rc-service --user pdmount.<profile> stop` or `systemctl --user stop pdmount@<profile>`.
  - **`unmount --force`** still detaches the mount and stops the daemon, as the recovery path for a hung or broken daemon,
    then says what the manager does: OpenRC restarts the daemon, so the note names the stop command; the systemd unit stays
    stopped (the daemon exits 0 on SIGTERM and `Restart=on-failure` does not restart after exit 0; a daemon that had to be
    killed is restarted), so the note names `systemctl --user start pdmount@<profile>` and says the unit stays enabled for
    the next login. It refuses a live mount whose source names another profile, and names that profile's `unmount --force`.
  - **Readiness:** after the control socket serves, `READY=1` goes as one datagram to `$NOTIFY_SOCKET` (path or `@abstract`),
    no library; `--notify-fd <n>` (n at least 3) writes a newline to descriptor `n` and closes it, for OpenRC's
    `notify="fd:3"` (only when it is a pipe, D094). Failures are logged only. A background `mount` removes `NOTIFY_SOCKET`
    from its daemon's environment.
  - **Stale means dead.** A pdmount mount (`fuse.pdmount`) is stale only when no daemon of the profile answers on its control
    socket, none runs by its pid file, and its FUSE connection is gone: `statfs` of the mountpoint answers ENOTCONN
    (ECONNABORTED after an abort) within 2 s. `statfs`, not `stat`, because it always reaches the daemon. A mount that
    answers, fails otherwise or hangs is live and is never detached by `--clear-stale`, `unmount --if-stale`, a plain
    `unmount` without a daemon, or a further root's mount; a further root's dead-mount check (D118) uses the same function
    (`mounts::is_dead`). A dead daemon's pid file names no service, so `unmount` still removes a stale mount.
  - **`--clear-stale`** runs `unmount --force`'s lazy unmount before the start, only for a stale mount.
  - **Another profile's live mount is refused.** A live mount is the profile's when its source names it, or, for a mount of an
    earlier version with the plain source, when the profile's daemon answers or runs. Otherwise `--clear-stale`, `preflight`
    (so `mount`, and a service start, which exits 78 before readiness, D094), `unmount --if-stale` and a plain `unmount` fail
    with "another PdMount mount (profile <owner>) is at <path>; give profile <p> its own `mountpoint` in its config (D127)",
    exit 1; `--if-stale` still clears the dead mounts among the profile's other mountpoints. `status` says "not mounted;
    another PdMount mount … is at the mountpoint" instead of "stale".
  - **A mount names its profile.** The daemon mounts with `fsname=pdmount:<profile>` (`pdmount_fuse::set_profile`, once per
    process) and `subtype=pdmount`: `/proc/self/mountinfo`'s type stays `fuse.pdmount`; its source, `df`'s first column and
    `/proc/mounts`' first field are `pdmount:<profile>`. Profile names are `[a-z0-9_-]`, so the option needs no escaping.
  - **Profiles on one mountpoint.** `service install` refuses while another profile's config puts My Files or a further root
    at one of this profile's mountpoints, since a service starts at every login and one of the two would fail every time;
    `doctor` has a `mountpoint` line that warns about the same. Profiles counted: a config file `<p>.toml` or a data
    directory `pdmount/<p>/`; a config that does not load is skipped.
  - **Double start:** `autostart enable` refuses while a service is installed for the profile; `service install` refuses while
    the autostart entry exists, through `supervise::refuse_service_over_autostart`; `doctor` warns when both exist. A service
    counts as installed when the OpenRC link `$XDG_CONFIG_HOME/rc/init.d/pdmount.<profile>` exists, or `pdmount@.service`
    exists in `$XDG_CONFIG_HOME/systemd/user` and is enabled for the profile (a link in a `*.wants` directory there).
- **Alternatives:**
  - Exit codes only (exit 0 after `unmount`): fails on OpenRC, which restarts after exit 0 too.
  - `unmount` runs the stop command itself: it would have to execute `rc-service` or `systemctl` and be sure of the unit's
    name and state; refusing with the command is simple and leaves the decision with the user.
  - `unmount --force` refuses too: it would leave no way out of a hung daemon that holds a mount.
  - No refusal on systemd, where exit 0 is not restarted: one rule for both managers is simpler to document and test,
    `systemctl stop` is the same path as logout and shutdown and keeps the unit's state consistent, and a drop-in with
    `Restart=always` would restart the daemon after a plain unmount.
  - An environment variable instead of `--service`: invisible in `ps` and in the unit's command line. `NOTIFY_SOCKET` is the
    exception, since it is the standard name.
  - Detecting a service by asking the manager (`rc-service status`, `systemctl is-active`): needs the manager's tools and a
    session; the files are enough to see a conflict.
  - Only the profile in `fsname` (the review's fix) with pid-file checks across profiles: still detaches a live mount whose
    daemon runs under another `XDG_RUNTIME_DIR` or of an earlier version, and keeps "no daemon here" as the test for stale.
  - Refusing two profiles with the same default mountpoint at config load: breaks profiles that are never mounted at the
    same time. `service install` warning only: the service would fail its start at every login with a final exit 78.
  - Probing `/sys/fs/fuse/connections/<minor>/`: has no "connected" file; the directory lives until the unmount.
- **Consequences:**
  - A daemon started by hand with `--service` but without a manager behind it refuses `unmount` for no reason; `unmount
    --force` or a signal ends it.
  - An external `fusermount3 -u` makes the daemon exit 0 ("unmounted"), and OpenRC restarts it; documented, not prevented.
  - A systemd unit enabled in a way other than a `*.wants` link (a `systemctl link`, say) is not seen by the double-start
    checks.
  - A mount whose daemon hangs is not cleared by `--clear-stale` or `--if-stale`, also when its process is gone but something
    else holds `/dev/fuse`: `unmount --force` is the recovery path. The check costs one `statfs` (at most 2 s, and a thread
    left behind when it hangs) where a pdmount mount is found without a daemon.
  - A profile without config or data directory (never signed in) is not seen by `install` and `doctor`; the runtime refusal
    still holds. Scripts that match the mount's source `pdmount` exactly must match `pdmount:*`; the type is unchanged.
- **Refs:** DESIGN.md §14.2, §14.4 (*Profiles and mountpoints*), §14.5; docs/plans/m5.md M5.0 results, M5.3;
  `docs/security/2026-11-15-review/verification.md` V-6, `area4.md` C4-1; D059, D062, D074, D091, D094, D110, D118;
  `crates/pdmount/src/mounts.rs` (`is_dead`, `profile`), `crates/pdmount/src/daemon/launch.rs` (`stale_action`,
  `foreign_mount`), `crates/pdmount/src/supervise.rs`; `tests/scenarios/svc.sh`.
  - Merged from: D093 (claude, 2026-11-12), D127 (claude, 2026-11-16, accepted by user 2026-11-17).

## D094 — `pdmount service`: shared file, per-profile settings beside it, install starts it, a failed start is final
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** M5.4 and M5.5 (docs/plans/m5.md) name one shared file per manager, an OpenRC script with a link per profile and
  a systemd template `pdmount@.service`, and put profile-specific things in it (the stop timeout from `shutdown_grace`, the
  mountpoint for `ExecStopPost`, the secret-storage flag), so a second profile's install would rewrite the first's settings.
  The plan also does not say where an OpenRC service's output goes, or whether `install` starts the service. Finding 5 of
  M5.6 (Gentoo, A9 and B2): OpenRC 0.63's `supervise-daemon --start` waits for the readiness newline without a timeout; when
  the daemon exits first, the start fails and the service reads stopped, but the supervisor keeps respawning the daemon
  after any exit (`respawn_max`/`respawn_period` only bound a burst; exit codes are ignored). A respawn that succeeds runs
  while the service reads "stopped" (`rc-service stop` says "already stopped", logout skips its flush, a new start fails with
  "already running"), and it got its log file as descriptor 3, so the readiness newline overwrote the log's first byte. On
  systemd, `Restart=on-failure` with `RestartSec=5` retried a start that fails permanently every 5 s, without end. Start
  failures remain after D106 (a broken config, a profile never signed in or never mounted, preflight refusals, a FUSE mount
  failure, offline on a profile never mounted).
- **Decision:**
  - **Shared and per profile.** The shared file has the binary (absolute, from the running executable, as `autostart` does)
    and the command line, and takes the profile from the service name (`RC_SVCNAME` after `pdmount.`, or `%i`). What differs
    per profile is in a file next to it that the manager reads before the unit: OpenRC `rc/conf.d/pdmount.<profile>`
    (`pdmount_secrets`, `retry`, `output_log`, `error_log`; OpenRC sources `conf.d` before the script, so the script uses the
    variables), systemd a drop-in `pdmount@<profile>.service.d/pdmount.conf` (`Environment=PDMOUNT_SECRETS=<flag>`,
    `TimeoutStopSec`, `ExecStopPost=-<binary> --profile %i unmount --if-stale <mountpoint>`; the template's `ExecStart`
    expands `$PDMOUNT_SECRETS`, which is no argument when unset). The template names the instance with `%i`: `%I` would
    unescape a `-` in the profile into `/`. `service install` rewrites both files, so the shared one follows the latest
    binary; `uninstall` removes the shared file with the last profile.
  - **Quoting.** Profile names are validated by the profile type (`a-z0-9-_`, 1 to 64 characters), so they need no quoting.
    The binary, the mountpoint and the log path are quoted for the target syntax (POSIX shell, applied twice where
    `supervise-daemon.sh` evaluates a value again; systemd's command-line quoting with `%` and `$` doubled) and refused when
    they contain a control character or are not UTF-8.
  - **Only a stale mount is cleared.** systemd runs `ExecStopPost=` also when the start failed, and `install` may run next to
    a daemon started by hand or by autostart, so the line runs `pdmount unmount --if-stale <mountpoint>`, which applies
    D093's stale rule (`stale_action`) and exits 0 whatever it finds; a bare `fusermount3 -uz` would detach that live
    daemon's mount without a flush. The unit's own daemon is gone at `ExecStopPost=`, so a dead mount left by its crash is
    still detached. `doctor` compares the end of the line (`unmount --if-stale <mountpoint>`, not the binary) with the
    configured mountpoint, and so also reports an older form of the line.
  - **Install starts the service:** OpenRC `rc-update --user add` (skipped when the runlevel link exists) and `rc-service
    --user … start`; systemd `systemctl --user enable --now`. Next to a daemon that no service runs, `install` enables the
    service without starting it (systemd `enable` without `--now`; OpenRC `rc-update add` without `rc-service start`) and
    says so: a start would only fail in `preflight`; the service takes over at the next login, or after `pdmount unmount` and
    its start command. A tool that fails ends the command with an error and leaves the files, so `service uninstall` can
    clean up. `uninstall` stops the service first, which runs the flush and can take the grace plus 30 s; a failing stop is
    only a warning, and the files are removed anyway. `install` refuses while the autostart entry exists or another profile
    shares a mountpoint (D093).
  - **A failed start is final; a crash is restarted.** For both managers a start that fails before the daemon reports ready
    is final and reported as a failed start; a daemon that exits after readiness is restarted (OpenRC's supervisor; systemd
    `Restart=on-failure`, `RestartSec=5`).
    - *OpenRC:* the generated script defines `start()`: it runs `default_start`; when that fails, it waits briefly (at most
      2 s) for the supervisor's pid file and stops that supervisor (`supervise-daemon <service> --stop`), so no respawn
      follows and the next start works. A supervisor that was already running before the start (a stray) is not stopped: the
      start fails with "already running", and `status` and `doctor` warn about a daemon running outside OpenRC's state, with
      the command that stops it (`supervise-daemon pdmount.<profile> -U --stop`, `-U` for user mode since OpenRC 0.64).
    - *systemd:* under `--service`, every failure before readiness exits 78 (`EX_CONFIG`, `supervise::START_FAILED_EXIT`)
      and says so on stderr; after readiness a failure exits 1. The unit sets `RestartPreventExitStatus=78`, so
      `Restart=on-failure` restarts only a daemon that failed after readiness.
    - *Readiness descriptor:* `notify_fd_ready` writes only when the descriptor is a pipe (FIFO); otherwise it logs and skips
      the write, so a respawned daemon does not overwrite its log.
  - **OpenRC log.** `supervise-daemon` discards a service's output unless it is given a file, and the foreground daemon logs
    to stderr, so `output_log` and `error_log` name the profile's own log (`~/.local/state/pdmount/<profile>.log`), created
    0600 in a 0700 directory at install. systemd's output goes to the journal.
  - **Printed, never written.** The elogind drop-in of D091 is printed by `install` (or a note that the limit already
    suffices); nothing under `/etc` is touched. `doctor` reads elogind's files (main file and `logind.conf.d` directories,
    layered as elogind does) without root, and `user@.service`'s `TimeoutStopSec` from the unit and its drop-ins in the same
    way (120 s, said to be assumed, when nothing sets it; `DefaultTimeoutStopSec` is not read). `doctor` compares the stop
    timeout in the profile's settings with `timeouts.shutdown_grace` + 30 s, and the systemd drop-in's mountpoint with the
    configured one, and warns when they differ.
  - **A fake drive in test builds.** For M5.6's manual runs, a build with the feature `fake-backend` accepts a hidden `service
    install --backend fake:<dir>` (same parser as `mount --backend`; the directory must exist and, since one quoting layer per
    manager is kept, contain no quote or backslash). It is stored beside the secret flag and reaches `mount` as the one word
    `--backend=fake:<dir>`: OpenRC `pdmount_mount_args` in `conf.d` (backslash-escaped eval words, since the script's
    `command_args` is split at spaces and evaluated again, which single quotes would not survive for a path with two spaces
    in a row), systemd `Environment=PDMOUNT_MOUNT_ARGS=…` (double-quoted for the split in `ExecStart=`, then for
    `Environment=`; `%` doubled). The shared script and template expand the variable after `mount`, empty or unset giving no
    argument. `service` shows the backend; `doctor` does not read it. Release builds do not have the option.
- **Alternatives:**
  - One service file per profile (no shared file): no cross-profile rewrite, but every profile repeats the command line, and
    D093's checks and the plan name the shared file.
  - Settings in the shared file from the last `install`: wrong for the other profiles.
  - Refusing the install next to a daemon no service runs: it would leave nothing written for a mere timing issue.
  - `install` only enables and leaves starting to the user: two commands for what systemd's `--now` does in one, and an
    enabled but stopped service is the surprise.
  - The daemon rotating its own log under a supervisor: not done in `mount --foreground`; left as a known gap.
  - The daemon never exits under `--service`, always reports ready and waits in an error state (D106's pattern): the service
    reads "started" with nothing mounted for a broken config or a profile never signed in; a large change.
  - A `start_pre` preflight only: catches permanent errors before the supervisor exists, not failures during the start
    (network, FUSE, the engine), and duplicates checks that can race. `start_post`: does not run when the start fails. Exit
    codes for `supervise-daemon`: ignored by it.
  - Stopping a stray supervisor at the next start and starting afresh: the user preferred to leave it and say how.
- **Consequences:**
  - A binary that moves needs `service install` again (as autostart), and the next install of any profile points all
    profiles at the new binary; until then the unit's `ExecStopPost` clean-up fails harmlessly (`-`).
  - Under OpenRC the log grows without a limit (no rotation in `--foreground`), known gap.
  - `service install` looks up `rc-update`, `rc-service` and `systemctl` on `$PATH`, with no shell.
  - A first start that fails for a transient reason (offline on a profile never mounted) is not retried by the manager; the
    user starts the service again (the error is in the log and `rc-service`'s output). Profiles that have mounted before
    start offline or wait (D106), so this is rare. A failed OpenRC start takes about 5 s longer (the supervisor's
    `respawn_delay` sleep). Reinstalling the service rewrites the script and unit.
  - `systemd-analyze verify` runs on the template in the unit tests where it is installed; it has not run on the Gentoo
    machine, which has no systemd.
- **Refs:** DESIGN.md §14.2, §14.4; docs/plans/m5.md M5.4, M5.5, M5.6 (Results: Gentoo, A9, B2); D074, D091, D093, D106;
  `crates/pdmount/src/service.rs`, `crates/pdmount/src/supervise.rs`; `tests/scenarios/svc.sh`.
  - Merged from: D094 (claude, 2026-11-12), D109 (user, options proposed by claude after an investigation, 2026-11-14).

## D095 — The warning at the next mount counts what the last session left; parked entries are warned about in the log only
- **Status:** merged into D096 (2026-11-17, D129)

## D096 — What a stop leaves behind: the warning at the next mount, the pending marker, reading other devices' markers
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** M5.2 and M5.7 build D075's warning at the next mount and D076's marker. D075 does not say what counts as "N
  changes from the last session", how a crash is told from a clean stop, or what "went out" means; parked entries (a
  conflict, a permission error, a user's `queue park`) do not upload by themselves. The plan (docs/plans/m5.md, M5.7) leaves
  open how a flush can know 10 s before the deadline that the grace will end with entries left, what counts as a drain, the
  exact JSON and its bounds as untrusted input (D070), what "once" means across remounts, and how far the read-only
  `.pdmount` reaches. The M5.8 security review (V-4 Medium from C1-3 with C4-5's note, V-8 Low from C4-3) found markers read
  in every tree, viewer shares included, without a count cap, each fetched and announced with its own `notify-send` carrying
  a device name chosen by whoever wrote the file; a `time` above `i64::MAX` panicked the reader task for good in that tree;
  and an adopted own marker was trashed without checking that it still had its name and folder.
- **Decision:**
  - **What the last session left.** The journal's content when the engine opens is what the last session left, whether it
    stopped cleanly or crashed: no marker tells them apart, and none is needed, since the next mount has the same duty
    either way.
  - **The warning at the next mount.** The WARN counts all entries and says `queue list` shows them. The "still uploading"
    notification counts only the entries that are not parked, because only those upload. A queue of parked entries alone
    gets the WARN and no notification: `status` and the earlier stop's "left for the next mount" line already show it. The
    second notification follows when none of the counted entries is queued any more; entries parked meanwhile are counted out
    of the "uploaded" number and named for `queue list`. Entries made after the mount are not watched. "Went out" means
    `notify-send` ran and exited 0 (checked, unlike the fire-and-forget notifications of D091); with no session bus or no
    tool, nothing is sent and no second one follows. The watch reads the queue every 2 s and forces nothing: the debounce and
    back-offs apply as usual.
  - **When the marker is written.** With `sync.pending_marker`, the flush waits for the barrier until 10 s before the
    deadline. If it is still moving then (the wait ended at that point, not at the barrier, a park, or a lost connection),
    the marker is written at once, bounded by the deadline, and the flush goes on to the deadline. A grace of 10 s or less
    writes it at the start. A barrier that is reached early with parked entries left writes nothing: parked changes are not
    on their way.
  - **Trash.** A watcher trashes the marker whenever the engine's queue (pending and parked) is empty: in the rest of the
    grace, after a PrepareForShutdown flush while the daemon stays mounted, or at the next mount. The watcher stops with the
    daemon, so a flush that wrote the marker and then reached its barrier with the queue empty trashes it itself before it
    ends, bounded by the deadline (not after a second signal); the two never trash at once. The link is kept in the store
    (`meta.pending_marker`); a marker found in the listing of `.pdmount` under this device's id counts too (after a
    `reset`). Before trashing, the engine checks that the link is still a file named `<device id>.pending` whose parent is a
    folder `.pdmount` in the tree's root; otherwise it forgets the link without trashing it (WARN). The watcher trashes even
    with `sync.pending_marker` turned off since.
  - **Format.** `{"version":1,"device":"<name>","time":<unix seconds>,"entries":<n>,"bytes":<n>}`, mode 0444,
    `application/json`; `entries` is the engine's queue when written, `bytes` the content still to upload. `device` is
    optional (left out in a share, D114). A reader takes version 1 only and ignores unknown fields.
  - **Where markers are read.** Markers of other devices are read only in a tree whose write gate is open: My Files, and a
    share where the user is editor or admin (this narrows D076's "reading is always on" and D114's markers of further
    trees). A viewer's share, a tree whose write was refused and a retired tree read none and show none (their `seen` is
    cleared; what was announced stays remembered, so a gate that opens again does not repeat it). Photos is not an engine
    and reads none.
  - **Bounds.** Only canonical `<uuid>.pending` names count. At most 16 markers of other devices (`MAX_MARKERS_READ`) are
    considered per pass: devices already shown first, so markers planted later cannot push them out, then by device id. The
    rest are counted, not fetched, logged once per change of their number (WARN) and shown in `status`. The listed size must
    be at most 4 KiB, the revision one block, fetched into a 4 KiB buffer (a longer block is refused by the backend's
    contract); then JSON with typed fields. `parse` refuses a `time` that no `SystemTime` can hold (above `i64::MAX`
    seconds); `IncomingMarker::age` uses checked arithmetic (out of range counts as age zero). The device name's control and
    formatting characters (bidirectional overrides, zero-width marks) each become `?`, and it is cut to 64 characters, before
    it is stored, shown or logged. A marker that fails is logged with its device id and not read again until its revision
    changes. A fetch that fails (network, server) is tried again at the next pass, and the revision stays remembered as
    announced meanwhile. The reader loop catches a panic of a pass, logs it and goes on.
    - **Amended (M6.0.4.17, security review V-12; D126's cap):** "already shown" lived only in memory, empty after a start
      and cleared when the gate closes, so sixteen planted markers with low ids kept the user's other devices out after
      every start. The devices whose markers passed the checks are now also kept in the store (`meta.incoming_devices`,
      oldest known first, at most 64; a store without the key knows none). The cap's order: devices shown at the last
      pass, then known devices, oldest first, then the rest by id. When the list is full, a new device takes the place of
      the newest known one not read in that pass, so planted markers in numbers only replace each other; a share member
      who was known before the user's other device still comes first.
  - **Notifications.** Each marker revision is announced once, remembered in the store (`meta.incoming_notified`, pruned to
    the markers present), so a remount does not repeat it and a new unfinished stop of the same device notifies again. A
    stale marker (over 7 days) is shown in `status` but not announced. The engine sends one notice per tree and pass for the
    markers not announced before (`IncomingNotice`: the markers, the number not read), and the daemon makes one notification
    of it: for one marker "PdMount: changes on their way from <device>"; for several "… from <n> devices: <a>, <b>, <c>, <k>
    more", at most three names, each a cleaned device name or `device <id prefix>`; a further tree adds " in <tree>" (the
    tree name without control characters). The body, which servers may read as markup, holds only numbers and a time: the
    summed changes and bytes, the oldest marker's time, and how many markers were not read.
  - **`status`.** At most 5 `Incoming:` lines per tree, then `+N more` with the rest and the markers not read
    (`incoming_not_read` in the control protocol, absent from older daemons).
  - **Read-only name.** The name `.pdmount` in the root is reserved even before the folder exists: it cannot be created,
    removed or renamed, and nothing inside it can be changed, whatever the access rules say (EROFS, write bits cleared,
    `user.pdmount.access` = `ro`).
  - **Reading** runs after each event pass and at least every 2 minutes, in background turns (D027), once the root has been
    listed by use (it never lists the root itself); it lists `.pdmount` once, and events keep it current.
  - Scenarios: X4 (the warning), X12 (`tests/scenarios/x12.sh`, the marker; X5 is the manual run), X16
    (`tests/scenarios/x16.sh`, the review's bounds).
- **Alternatives:**
  - Counting parked entries in the "still uploading" notification: it would say "uploading" about changes that wait for the
    user.
  - A marker file for "unclean stop": a second source of truth, and the WARN is the same either way.
  - Forcing the leftovers at mount: a flush at start is a behaviour change nobody asked for.
  - Writing the marker at the deadline itself: the stop would run past the grace, and D062's wait already ends there.
  - Writing only if the remaining 10 s cannot finish (an estimate from the bytes left and the rate): needs a rate model the
    daemon does not have; the next drain trashes a marker that turned out unnecessary.
  - Trashing only at the next mount: a device that finishes in the last 10 s, or keeps running after a PrepareForShutdown
    flush, would announce changes that have arrived.
  - A notification at every mount while a marker exists: repeats old news on every remount of the reader.
  - Reserving `.pdmount` only once it exists: a local `mkdir .pdmount` before the first marker would be uploaded and then
    clash with the marker folder.
  - Not reading markers in any tree on another user's volume (the review's suggestion): an editor member's own other devices
    would lose the warning D076 and D114 give them; the gate rule keeps it where the user writes.
  - Announcing only device ids known from My Files' markers: a member's devices write nameless markers in shares, and a
    device that never left one in My Files would never be announced.
  - A time-based coalescer (one notification per 30 s): a pass already gathers the markers that arrived together, and comes
    at most once per event pass.
  - Choosing the 16 by name alone: names (device ids) are the writer's choice, so planted markers sorted first would hide the
    devices already shown.
- **Consequences:**
  - An entry held up by a parked one (a child of a parked folder) stays counted as uploading, so the second notification does
    not come while it is held up. Each mount gets at most these two notifications.
  - A marker can name changes that arrived in the last 10 s; it is trashed at the next drain. Parked entries keep a marker
    until they are resolved. A user's own `.pdmount` folder in the root, made with another client, becomes read-only in the
    mount. Each reader makes one listing of `.pdmount` and two calls per new marker revision, at most 16 per pass.
  - In a share where the user is an editor, any member can still make it show up to 16 markers and one notification per pass
    with new revisions; the text is cleaned. A member's markers reach every member with write access, not only the member's
    own devices (D114's wording described the intent, not the reading side). A viewer whose own other device writes in the
    share does not see its markers; it cannot have written there either.
  - With more than 16 devices of the account leaving markers in My Files at once, some are only counted.
  - The marker's file name still carries the device id in shares (V-4, Info). The other long-lived engine tasks are still not
    supervised (C5-5); only the marker reader catches its panics.
- **Refs:** DESIGN.md §13.2, §14.4, §14.5, §15.3 (X4, X12, X16), App. B; docs/plans/m5.md M5.2, M5.7;
  docs/security/2026-11-15-review/verification.md (V-4, V-8), area1.md (C1-3), area4.md (C4-3, C4-5);
  docs/security/2026-11-18-review/verification.md (V-12);
  docs/security/threat-model.md; `crates/pdmount-core/src/engine/marker.rs`, `crates/pdmount/src/flush.rs`,
  `crates/pdmount/src/incoming.rs`, `crates/pdmount/src/status.rs`; `tests/scenarios/x12.sh`, `tests/scenarios/x16.sh`;
  D019, D027, D062, D070, D075, D076, D091, D114.
  - Merged from: D095 (claude, 2026-11-12), D096 (claude, 2026-11-12), D126 (claude, fix chosen by the user 2026-11-15,
    2026-11-16, accepted by user 2026-11-17).

## D097 — Release archives with cargo-dist, built by GitHub Actions; a quick CI workflow on GitHub; a tag per milestone push
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; amended 2026-11-18 by claude for M6.0.3 V-4 and V-15, a fix the user chose
- **Context:** The only way to install PdMount is `cargo install --path crates/pdmount`, which needs Go, clang, protoc and the
  Rust toolchain. The user asked for one command that makes a `.tar.gz` of the release build, using cargo-dist, and for CI on
  GitHub now that the repository is public. D089 kept hosted CI and Actions off.
- **Decision:**
  - **cargo-dist** (`dist`, version pinned in `dist-workspace.toml`) packages `pdmount` as
    `pdmount-x86_64-unknown-linux-gnu.tar.gz` with a SHA-256 file: the stripped binary, `LICENSE`, `README.md`,
    `docs/user-guide.md` and the third-party licence texts (`cargo-about`, pinned). No installer scripts. Only
    `x86_64-unknown-linux-gnu`, built on Ubuntu 22.04 (glibc ≥ 2.35).
  - **Releases are built only on GitHub:** dist's generated `release.yml` runs on a `v*` tag push and creates the GitHub
    Release. A local `dist build` is for checking the contents only, since it embeds local build paths, and is never published.
  - **A quick CI workflow** (`ci.yml`) runs `scripts/ci.sh --quick` on pushes and pull requests to `master`, and the full
    `scripts/ci.sh` on demand and weekly, on the fake backend only. Actions are pinned by commit, permissions are read-only
    except the release job's `contents: write`, no secrets beyond `GITHUB_TOKEN`, no `pull_request_target`, never the real
    account (D028, D030).
  - **Build attestations** (amended 2026-11-18, M6.0.3 V-4, V-15): `github-attestations = true` in `dist-workspace.toml`.
    The build job attests the archive and runs with `contents: read` (plus `attestations` and `id-token: write`), so
    build scripts and proc-macros never hold the write token; only dist's `plan`, `build-global-artifacts`, `host` and `announce` jobs keep
    `contents: write`. A Release is checked with `gh attestation verify` as well as `sha256sum -c`.
  - **Versions and tags:** the workspace version follows the milestone (M5 → 0.5.0); every milestone push to `master`
    (one commit per milestone, D090) gets the tag `v0.<milestone>.0` and so a Release.
  - The local full CI before every push stays (D084); the GitHub CI is in addition to it. Pushing still needs the user's
    agreement.
- **Alternatives:** An in-repository `cargo xtask dist` (nothing to install, no GitHub coupling; claude's recommendation):
  the user chose cargo-dist and GitHub releases. Building archives locally and uploading them by hand: leaks local paths and
  needs a manual step each time.
- **Consequences:** cargo-dist, cargo-about, the GitHub runner image and the pinned actions join the build-time supply chain
  (threat model, reviewed in M5.8). The binary needs `libdbus-1` and `fusermount3` at run time and glibc ≥ 2.35. The GitHub
  repository needs Actions enabled; `release.yml` asks for its write permission itself, so the default workflow
  permissions stay read-only (corrected 2026-11-19; the settings that limit the token are in the threat model). Work is planned as M5.15.
- **Refs:** docs/plans/m5.md M5.15; DESIGN.md §15.1, §16; D023, D070, D084, D089, D090.

## D098 — `scripts/ci.sh` runs every step with one scenario root per checkout; multi-task requests follow `docs/multi-task-runs.md`
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12
- **Context:** In the M5 agent session two full CI runs (about 35 minutes each) lost their scenario half, because
  `scripts/ci.sh` stopped at a flaky unit test (`set -e`). Runs in several worktrees at once were safe only because each
  agent was told to export its own `SCENARIO_ROOT`; `ci.sh` itself fell back to the shared `/dev/shm/pdmount-tests`. The
  user asked for both to be fixed, and for the way that session handled a request for many tasks to be written down, so
  that requests like "implement Mn until Mn.m" or "Mn except Mn.m" are handled the same way each time.
- **Decision:**
  - `scripts/ci.sh` runs every step, records PASS, FAIL or SKIP and the time, and ends with a summary; it exits 1 if any
    step did not pass. Steps that need a failed one (the scenarios and `kill9` need the fake-backend build) are skipped.
    Each scenario group is its own step. `--fail-fast` stops at the first failure.
  - Unless `SCENARIO_ROOT` is set, `ci.sh` uses `/dev/shm/pdmount-ci-<cksum of the checkout's path>` (or the same name under
    `${XDG_CACHE_HOME:-~/.cache}` without a writable `/dev/shm`) and holds `flock` on `<root>.lock`; a second run in the
    same checkout fails at once. Scenario scripts run directly keep lib.sh's default root.
  - `docs/multi-task-runs.md` is the procedure for requests that cover several plan tasks: scope rules, waves, the agent
    brief, integration on a separate branch, CI (agents quick, the orchestrator full on the merged tip), a cross-task
    review, finishing and hygiene.
- **Alternatives:** Full CI inside every agent: about 35 minutes per task, more load and more flaky tests, and the merged
  result still needs its own run. Keeping `set -e` and rerunning failed runs: loses the rest of the run each time.
- **Consequences:** A failing run takes as long as a passing one unless `--fail-fast` is given. Roots of removed worktrees
  stay in `/dev/shm` until cleaned (the document's hygiene step). AGENTS.md points to the document.
- **Refs:** `scripts/ci.sh`; `docs/multi-task-runs.md`; DESIGN.md §15.1; D056, D084, D097.

## D099 — Before M6: rebase the SDK fork onto upstream 0.5.1, check PdMount and the fork against the newest official SDK, and a Fable security review
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12
- **Context:** The fork's patches P1–P18 sit on `base/0.4.0`. Upstream has released 0.5.0 and 0.5.1, and its maintainer
  suggests updating. DESIGN §16 had the fork rebase in M7. The official SDK reference (`cs/`) is pinned at `js/v0.21.0`,
  and newer tags exist. M6 builds on the notification path and M5.9–M5.14 on the SDK's share, device and photo APIs, so an
  outdated base or a behaviour that drifted from the official client would cost more later.
- **Decision:** Four tasks run before M6.1 (`docs/plans/m6.md`):
  - **M6.0.1:** rebase onto upstream `v0.5.1`. Each patch is dropped when upstream merged or superseded it, otherwise
    rebased as its own branch. The new base is tagged `base/0.5.1`, and a new integration branch `pdmount-0.5` is built.
    PdMount's pin moves after the full CI and, with the user's consent, a short real-account check. The fork's push needs
    the user's agreement.
  - **M6.0.2:** a read-only parity report, `docs/sdk-parity.md`. It compares PdMount and the fork, area by area, with the
    newest official SDK tag, including the operational rules of `cs/README.md`.
  - **M6.0.3:** a security review (added by the user the same day): Opus orchestrates, the reviewers and the verifier run
    on Fable, as in M4.0.1. It covers M5 so far, the release pipeline and the rebased fork.
  - **M6.0.4:** fixes of every High and Critical finding of M6.0.3, and of the parity findings the user picks.
- **Alternatives:** Keep the rebase in M7, with the risk that M6 and the further roots are built on 0.4.0 APIs that upstream
  has since changed. Only rebase, without the parity check: it would not catch behaviour that the official client changed.
- **Consequences:** M6.1 depends on M6.0.4. DESIGN §16's M7 row keeps the upstream PRs, the crypto migration and later
  rebases. Old `pin/*` tags and `base/0.4.0` stay, so older PdMount commits still build.
- **Refs:** docs/plans/m6.md M6.0.1–M6.0.3; docs/sdk-patches.md; DESIGN.md §16; D002, D030, D089.

## D100 — `doctor` warns when an installed service's session bus is not the desktop's
- **Status:** merged into D102 (2026-11-17, D129)

## D101 — Keyring calls first ask whether a Secret Service owns its name
- **Status:** merged into D106 (2026-11-17, D129)

## D102 — The desktop hands its session bus to the service (`session attach`); `doctor` warns when the two buses differ
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** In M5.6 on Gentoo with SDDM, the desktop session had a session bus of its own: SDDM's `Xsession` runs
  `/etc/X11/xinit/xinitrc.d/80-dbus`, which wraps the session in `dbus-launch` when no bus address is set. The OpenRC user
  `dbus` service runs another bus at `$XDG_RUNTIME_DIR/bus`, which the PdMount service uses (DESIGN §14). The service then
  reached neither the keyring nor the notification server (D091, D075, the sign-in notification of B2; M5.0's `notif=no`
  on Gentoo had the same cause), and nothing reported it. A `~/.xprofile` snippet that moved the desktop onto the OpenRC
  bus broke USB mounting (Thunar: "not permitted"; most likely gvfs's D-Bus-activated UDisks2 volume monitor then runs
  outside the elogind session and polkit refuses it), so a bus that the desktop shares with the service is not an option.
  The Gentoo checks of M5.17 and M5.16 then showed that the keyring and the notification server need not be on the same
  bus (with i3, the PAM-started gnome-keyring owns `org.freedesktop.secrets` on the service's bus, while the desktop's bus
  has only an activation file whose gnome-keyring never answers; M5.6 saw the opposite split), that the service's bus
  cannot open an unlock dialog without the desktop's display, that a restart lost the hand-over, and that an attach at
  login can run before the daemon is up.
- **Decision:**
  - **The attach entry.** `service install` also writes an XDG autostart entry, `pdmount-<profile>-attach.desktop`, that
    runs `pdmount --profile <p> session attach` at each login; `uninstall` removes it. It is not autostart (D059, D093).
    When `XDG_CURRENT_DESKTOP` names `i3` or `sway`, or is unset, `service install` and `pdmount service` also print the
    line for the window manager's configuration (`exec --no-startup-id <binary> --profile <p> session attach` for i3,
    `exec <binary> …` for sway), since plain window managers run no XDG autostart. The entry is still written (for `dex -a`
    and the like); the window manager's configuration is never edited.
  - **`session attach`** sends the desktop's `DBUS_SESSION_BUS_ADDRESS` (only `unix:path=` or `unix:abstract=`, checked on
    both sides) to the daemon over the control socket, with those of `DISPLAY`, `XAUTHORITY` and `WAYLAND_DISPLAY` that
    are set. An unreachable bus is refused (exit 1). The daemon compares bus IDs (`org.freedesktop.DBus.GetId`): the
    daemon's own bus clears any address kept before; another bus is kept. Every attach lets a daemon that waits for the
    keyring try it again (D106). `session attach` prints the bus each service now uses.
  - **Own user only.** Every connection the daemon makes to a kept address checks the socket's peer (`SO_PEERCRED`
    through zbus, the uid of the listening process), at the attach and again just before each keyring helper or
    `notify-send` runs with it; one that fails is dropped like a gone bus. A freed abstract name or `/tmp` path of an
    ended desktop bus could otherwise be taken by another local user, who would get the session JSON of the next token
    save or answer the cache key read. `guid=` is not enough: libdbus and zbus refuse a server with another GUID, GDBus
    (`notify-send`) does not, and the systemd user bus's address has none.
  - **Children, not the daemon's environment.** With an address kept, `notify-send` and the keyring calls run in children
    with that address in their environment: the keyring through a hidden `pdmount keyring-helper` that passes secrets
    over stdin and stdout (D071). The daemon never changes its own environment. A failed call drops the address only when
    the bus then does not answer `GetId` within 2 s: a bus that answers but has no Secret Service or notification server
    stays attached.
  - **The bus is chosen per service**, separately for the keyring (`org.freedesktop.secrets`) and for notifications
    (`org.freedesktop.Notifications`):
    1. the attached bus, if the name is owned there;
    2. else the daemon's own bus, if the name is owned there;
    3. else the attached bus, if the name is activatable there;
    4. else the own bus, if it is activatable there;
    5. else none: the keyring is unavailable at once, and no notification is sent.

    Owned beats activatable, because an activatable service on the wrong bus may never answer. The checks are
    `NameHasOwner`, and `ListActivatableNames` only when the name has no owner (zbus, 2 s per call, on connections that
    pass the user check; the own bus is asked only when the attached bus does not own the name). The answers are cached
    per bus and name for 30 s (`bus.rs`); an attach, a dropped address, and a failed keyring call or `notify-send` clear
    the cache. A chosen attached bus is still checked (`GetId`, peer uid) just before each child runs. A change of a
    service's bus is logged at INFO (`the keyring: using the daemon's own session bus`), and `status` with a daemon shows
    both on a `Bus:` line while an address is kept. Without a kept address the daemon uses its own bus, gated by D106's
    ownership check for the keyring.
  - **Without an attached bus** (a command run without a daemon, such as `doctor`, `status`, `login` or `trash`, or one
    that talks to a daemon but reads the keyring itself), the keyring's bus is chosen between the process's own bus and
    the service's bus (`$XDG_RUNTIME_DIR/bus`, when its ID differs from the own bus's), in the order: own bus owned,
    service's bus owned, own bus activatable, service's bus activatable, none. The service's bus is used through the
    keyring helper as an attached bus (peer uid checked). D106's keyring messages and `doctor`'s keyring line name the bus
    that was chosen.
  - **The desktop's display for the daemon's own bus.** gnome-keyring starts its prompter (`gcr-prompter`) by D-Bus
    activation on its own bus, and the OpenRC bus's activation environment has no `DISPLAY`, so `pdmount login` failed
    with "unlock prompt was dismissed". When an attach is not a no-op and the keyring or notifications are routed to the
    daemon's own bus, the daemon calls `org.freedesktop.DBus.UpdateActivationEnvironment` there with the attach's checked
    display variables, so programs that bus starts open on the desktop. Only these three names are passed, variables
    missing at the attach are not removed from the bus, and the last login's display wins. The call is logged at INFO;
    one that fails is logged and does not fail the attach.
  - **The attach survives a restart.** Each attach that keeps an address saves it, with the checked display variables,
    in `$XDG_RUNTIME_DIR/pdmount/<profile>.attach` (JSON, mode 0600, written to a temporary file and renamed); without a
    runtime directory nothing is saved. The file is removed when an attach finds the daemon's own bus and when the kept
    address is dropped (bus gone, or the user check fails). At start, before the keyring is first tried, the daemon reads
    the file (a regular file of its own user, not a symlink, at most 16 KiB) and treats it as an attach without a
    retry: the same address, peer uid and bus ID checks, and the display goes to its own bus by the same rule. A file
    that fails a check is removed and logged at INFO; one that passes is logged at INFO ("the desktop's session bus
    saved by the last attach"). The runtime directory is emptied at the user's last logout, and a bus of an ended session
    fails the checks, so a stale file is not used.
  - **An attach before the daemon is up.** `session attach` that finds no daemon of the profile writes the saved attach
    itself (same file, format and value checks), unless the desktop's bus is the service's (`$XDG_RUNTIME_DIR/bus`, same
    bus ID) or there is no runtime directory; it says so in one line ("its next start takes this session's bus") and
    exits 0. The daemon takes it at its start like any saved attach.
  - **A service daemon without a keyring waits** instead of exiting, for an attach, a `login` or a retry (D106).
  - **`doctor`'s desktop bus line.** When a user service is installed for the profile and `XDG_RUNTIME_DIR` and
    `DBUS_SESSION_BUS_ADDRESS` are set, `doctor` compares the terminal's bus with the service's bus
    (`unix:path=$XDG_RUNTIME_DIR/bus`, on OpenRC and systemd) by bus ID, not by address string. If they differ, the line
    (WARN unless attached) says whether the desktop's bus is attached: the daemon's `attached_bus` (in the `status`
    reply) has the terminal's bus ID. Another desktop's bus, an attached bus that does not answer, or no daemon reads
    "not attached", with the note that keyring prompts and notifications will not reach the service until the next login
    or `pdmount session attach`. When the buses differ and a daemon answers, the line adds whether
    `org.freedesktop.secrets` and `org.freedesktop.Notifications` are owned or activatable on the service's bus. With the
    same bus the line stays short; otherwise there is no line.
- **Alternatives:**
  - Move the desktop onto the service's bus (`~/.xprofile` or the session script): breaks udisks mounting.
  - Let the service use the desktop's bus from its start: the address is not known before the graphical session and
    changes at every login.
  - One bus for both services, the attached one: on Gentoo with i3 the keyring was then unreachable after every login.
  - Owned or activatable in one step, without an order: picks the desktop's activatable gnome-keyring that never answers.
  - Detect the window manager's own autostart and edit its configuration: intrusive; the configuration is the user's.
  - Start the service from the desktop session (autostart): loses the supervisor and the stop at logout and shutdown (D074).
  - Set the address in the daemon's own environment: unsound in a multithreaded process.
  - Pass the secrets from `session attach` to the daemon: the daemon also writes the keyring (token refresh), long after
    attach has exited.
  - `--allow-file-secrets` only: secrets in files, and still no notifications; it stays a workaround.
  - A documented second line for the window manager's configuration that runs `dbus-update-activation-environment`
    against the service's bus: works, but every such user must add it by hand.
  - Keep the attach in memory only: every restart waits for a login. Save it in the state or data directory: it would
    outlive the session; the runtime directory ends with it.
- **Consequences:** one more file per service; a child process per keyring call while a bus other than the process's own
  is used (keyring calls are rare: start, token refresh, stop). The service shows notifications on the desktop. Between
  the service's start and the login, keyring and notifications use the service's own bus, unless a saved attach applies.
  On systemd systems where the desktop uses the user bus, the attach is a no-op. `doctor` makes a few D-Bus calls on two
  buses (zbus, since D092), each with a short timeout. The user guide warns against moving the desktop onto the
  service's bus and has a troubleshooting row.
- **Refs:** DESIGN.md §12.3, §12.4, §13 (`<profile>.attach`), §14 (`doctor`, `session attach`, `status`), §14.4
  (`pdmount service`); docs/plans/m5.md M5.6 (Results: Gentoo), M5.16, M5.17; `crates/pdmount/src/bus.rs`,
  `crates/pdmount/src/autostart.rs`; `scripts/repro/m56.sh keyring`; D029, D059, D071, D074, D075, D091, D092, D093, D094,
  D106.
  - Merged from: D100 (claude, 2026-11-12, accepted by user 2026-11-13; amended as built in M5.16, approved by the user
    2026-11-14), D102 (claude, approach chosen by the user, 2026-11-13, accepted by user 2026-11-13; own-user bullet
    confirmed by the user; amendments of 2026-11-13 and 2026-11-14 approved by the user).

## D104 — A read-only command does not open a keyring unlock dialog
- **Status:** merged into D106 (2026-11-17, D129)

## D105 — The age of a queued entry counts from when it was queued, across restarts
- **Status:** accepted
- **Decided by:** claude (schema change approved by the user, 2026-11-13)
- **Date:** 2026-11-13
- **Context:** M5.6 finding 3: `status` showed "oldest 1m" a minute after the start for an entry queued five minutes
  before the last session ended. The journal is derived from the inode rows at mount (§8.2) and nothing stored when an
  entry was queued, so `Entry::dirty_since` (a monotonic `Instant`) started at the daemon's start. Pending work is more
  than a gen difference (a rename or a create has none), so the time cannot be a column of the inode that follows the
  gens.
- **Decision:**
  - Migration 4 adds `queued(ino PRIMARY KEY, queued_at_ms)`. The journal writes a row when it makes an entry, deletes it
    when the entry leaves, both through the store's write queue under the journal lock, so the rows follow the entries.
  - At mount the rows are read. An entry made for a restored inode carries `now - queued_at_ms` (the wall clock),
    clamped to 0 .. 365 days, so a clock that went back or jumped gives neither a negative nor an absurd age. Rows of
    inodes that get no entry are deleted.
  - The age shown (`status`, `queue list`, the `queue_oldest_secs` gauge) is that carried age plus the monotonic time since
    the entry was made in this process. `dirty_since` stays an `Instant` for `upload.max_dirty_age`, which still counts
    from this process's start of the entry; the debounce and the back-offs are unchanged.
- **Alternatives:**
  - Restore `dirty_since` itself: an old entry would then be past `max_dirty_age` at once and skip its debounce at the
    start. Not a display fix, a behaviour change.
  - A column on `inodes`: set at many places (gens, placements, tombstones); the journal is the one place that knows an
    entry is new.
  - Reuse the unused `journal` table: its columns (`state`, `attempts`, ...) promise a persisted journal that the design
    does not have (§8.2).
- **Consequences:** one extra small write per entry at creation and at removal, batched with the store's other writes (a
  file that is written, uploaded and written again does it each time). A downgrade is refused as for any migration.
  The age counts time the daemon was not running, which is what "queued for" means to the user.
- **Refs:** DESIGN.md §13.2, §14.2; docs/plans/m5.md M5.6 (Results: Gentoo); D095.

## D106 — The keyring at start and in queries: ownership checked first, queries never prompt, the daemon mounts and waits
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** M5.6 on Gentoo found three keyring problems. `dbus-secret-service` 4.1 gives every D-Bus method call a
  fixed 2 s timeout (`dbus-secret-service-4.1.0/src/proxy/mod.rs:17`; only the wait for an unlock prompt is longer).
  With no owner of `org.freedesktop.secrets` on the bus, each call started gnome-keyring by D-Bus activation, the helper
  waited for a daemon on another bus, and the call failed after 2 s with "Did not receive a reply", while PdMount's note
  pointed at an unlock dialog (D029's messages assume a slow keyring is a prompt). Finding 7: with the default
  collection locked, `status` without a daemon opened an unlock dialog for a query, since resuming the session (§14.2)
  reads the session and the cache key. Finding 6: a service daemon that found the keyring unavailable at its start
  (dialog cancelled, or no Secret Service on the service's bus, D102) exited, and `supervise-daemon` respawned it into a
  loop of unlock dialogs (finding 5). Finding 8: a restart's start read the session, Proton accepted it, and the token
  write that followed failed with `NoReply` (gnome-keyring rewrites its whole file in `SetSecret`/`CreateItem` within the
  2 s), which counted as "keyring unavailable" and dropped the verified session.
  What the keyring holds: **the session** (every API call needs it) and **the cache key** (32 bytes), which encrypts the
  disk block cache (one XChaCha20-Poly1305 key derived from it, §6.2) and, through the SDK's `EncryptedCacheRepository`,
  the secret cache, the account key store `sdk-keys.db` and the entity cache (§12.4). A wrong key makes every cached
  block fail authentication (dropped); a new key deletes all these caches (D029), `sdk-keys.db` with them, which costs a
  new login. **Not keyed:** `state.db` (rusqlite is built with SQLCipher for the SDK, but the store sets no key), staging
  (plaintext, 0700, §17), `proton-root.json`, the device id and the log. So a daemon without the keyring can serve the
  stored tree, staged content and every local write, rename and delete (the queue waits), but no clean content: D042's
  `needs_login` mount minus the disk cache.
  Constraints on the start: no exit (a supervisor respawns it); the mountpoint must not stay unmounted for long, or
  applications write into the directory below it; the supervisor needs readiness. OpenRC's `supervise-daemon --notify`
  waits for the readiness newline with no time limit, so the start and the user runlevel at login would block; systemd
  fails a `Type=notify` start after `TimeoutStartSec` (90 s by default) and `Restart=on-failure` loops.
- **Decision:**
  - **Ask whether a Secret Service owns its name.** Before a keyring call on the process's own session bus, a process
    asks it whether `org.freedesktop.secrets` has an owner (`NameHasOwner`, then `ListActivatableNames`; zbus, 2 s per
    call, the check capped at 6 s and by the call's timeout and the start's deadline; answers cached 30 s per bus, the
    cache of D102). Without `DBUS_SESSION_BUS_ADDRESS`, `$XDG_RUNTIME_DIR/bus` counts as the session bus, as libdbus's
    fallback does (X11 autolaunch is not considered). With an attached or service bus, D102's per-service order chooses
    the bus with the same check.
    - **Owned:** the call is made; the note after 2 s names the unlock dialog. A "Did not receive a reply" from an owned
      service is unavailable, with the D-Bus error.
    - **Not owned, activatable:** the note says that D-Bus is starting the Secret Service. If the call then fails, the
      error says that it did not start and names the bus address and the activation file's command, when that file is
      found in the standard D-Bus service folders (`$XDG_DATA_HOME`, `$XDG_DATA_DIRS`, `dbus-1/services`).
    - **Not owned, not activatable, or no session bus:** unavailable at once, "no Secret Service on the session bus",
      with D029's flags; no keyring call is made.

    The unavailable flag stays separate from this cache and latches as before (but see token writes below). `doctor`'s
    keyring line shows the same states and names the chosen bus. Notifications on the process's own bus are not checked
    this way; their bus is D102's.
  - **Queries open no unlock dialog.** A command that reads secrets only to display something asks
    `credentials::read_would_prompt` first: in keyring and allow-file mode, and only without a daemon, it probes the
    default collection's lock state (`keyring_state`, no prompt; through the keyring helper when another bus is used,
    D102). If locked, it reads no secret: `status` prints
    `Session:    unknown (keyring locked; unlock it or run `pdmount login`)`, keeps its device and mount lines and exits 1.
    An unavailable keyring is not locked: it fails at once with its own message. Force mode never probes. With a daemon,
    `status` reads no secret; `stats`, `queue`, `conflicts`, `cache`, `sync`, `access` and `pin` use the control socket
    only. Commands that act (`mount`, `login`, `logout`, `trash empty`) may still prompt: the user asked at the terminal.
  - **Mount at once.** When the session or the cache key cannot be read because the keyring is unavailable
    (`credentials::Unavailable` anywhere in the error, also in allow mode, where `load` would say "not logged in"), and
    the profile has mounted before (its stored root, and a `state.db` whose `meta.root_link` equals it, as for D042), the
    daemon mounts in `needs_login`: the engine opens with a stand-in backend (`keywait::Deferred`) that answers `account`
    from the stored root and every other call as `Unauthorized`, with the disk cache closed
    (`CacheOptions::master_key: None`). Readiness is signalled as soon as the mount answers (D093). A profile without a
    stored root fails as before. A service daemon never exits for this.
  - **A service's start reads no locked keyring.** Under `--service` the start's keyring calls together wait at most
    30 s (`credentials::limit_keyring_until`), and a profile that has mounted before first probes the default collection
    (`keyring_state`); unless it is unlocked, every keyring call of the start fails at once as unavailable
    (`credentials::hold_keyring`), so the daemon mounts and waits within seconds. A foreground `mount` without
    `--service` still reads and may prompt.
  - **Disk cache closed, not replaced.** Without its key the disk cache keeps its index (eviction, pins and `cache`
    commands work) but reads no block (a miss, never "corrupt", so nothing is deleted) and writes none; downloaded blocks
    go to RAM only. `BlockCache::unlock` gives it the key later; a second key is refused.
  - **Retries:** at `pdmount session attach` (D102), at `pdmount login` (the daemon tries before it would start a
    sign-in, waits for that attempt and, if the mount came up without a rejected session, answers that no sign-in is
    needed) and by a timer. Attach and login read and may prompt. What a failed attempt waits for (`keywait::Wait`)
    decides the timer:
    - *the keyring* (unavailable, or the collection locked): every 60 s, probing `keyring_state` first and reading only
      when unlocked, so a dismissed dialog is not shown again;
    - *the user* (no session in the keyring, no cache key, a session of another account or drive): no timer, only an
      attach or a login; `status` and `login` say what to do;
    - *the backend* (keyring answered, the start's network failed: a 429, a 5xx, no answer): exponential back-off from
      60 s, doubled per failure up to 30 min, at least Proton's `Retry-After`; an attach or login within it does not call
      Proton either.

    `PDMOUNT_KEYRING_RETRY_SECS` shortens the interval for tests. A `login` waits for its attempt up to the keyring
    timeout plus 60 s; an attempt still running then is reported as running, not as failed.
  - **When the keyring answers:** the cache key is read (on a thread of its own), never made: once a process opens its
    caches it makes no key (`credentials::caches_open`), since a new key would delete the caches under the running mount;
    a missing key is a wait for the user. The backend is opened as at a start (`open_backend`: resume, offline or rejected
    session) with the mount's root expected: a session that reaches another root fails before its root is stored
    (`proton-root.json` keeps the mount's). Then the disk cache is unlocked; with a Proton session its token watch starts
    before the backend replaces the stand-in, so no rotation goes unsaved; the state becomes the backend's (`online`,
    `offline` or `needs_login`), and only then the refresh and D042's sign-in start.
  - **Exit:** the wait's keyring calls run on threads of their own, and the runtime waits at most 2 s for work still
    running once the stop has finished (store committed, tokens saved), so a call waiting for a dialog does not hold up
    the exit for its 120 s.
  - **Shown:** one WARN in the log at the start; `status` says
    `Session: needs login, run `pdmount login` (the daemon waits for the keyring: <reason>; …)` with
    `Connection: needs login`; one desktop notification ("keyring needed"), sent on the bus D102's per-service order
    chooses for `org.freedesktop.Notifications` (an attached bus alone does not count). It counts as sent only once
    `notify-send` succeeded (at most 10 s), so a name that is only activatable on the daemon's own bus before the attach
    does not use up the one notification. The keyring's bus is chosen the same way meanwhile, so a keyring on the
    service's bus is read even while a desktop's bus is attached.
  - **Token writes do not make the keyring unavailable.**
    1. A start writes the session only when its tokens differ from what it loaded (`Credentials::save_changed`).
    2. A write that fails after the server accepted the session does not fail the start (nor a command without a daemon:
       `status`, `login`, `trash empty`): the process goes on with that session and keeps the unsaved tokens in memory;
       the daemon's token saver writes them later (the token timer, the next rotation, the shutdown's last save). Reads,
       deletes and the start's probe still set the latch that makes later keyring calls fail at once; a failed write does
       not. While tokens are unsaved, every save but the shutdown's first probes `keyring_state` and writes only when
       unlocked (in allow mode also when unavailable, since that write goes to the file), so a retry opens no dialog.
       `status` shows `Tokens:     not yet saved to the keyring (<reason>)` (`StatusReply.tokens_unsaved` with a daemon);
       the log has one WARN per failure streak and an INFO when saved.
    3. A write whose call timed out (`org.freedesktop.DBus.Error.NoReply`) is not taken as failed: the value is read back
       after a short pause and compared (never logged); if it differs or cannot be read, the write is retried once, then
       read back again. Only then does it count as failed. Other write errors count at once.

    Moving a secret from a file into the keyring (D029) keeps its handling, with rule 3 for a timed-out write.
- **Alternatives:**
  - Retry a no-reply error until the 120 s deadline: slower and no clearer.
  - A longer per-call timeout: `dbus-secret-service` 4.1 has none (`connect_with_max_prompt_timeout` covers prompts
    only); forking it or writing an own Secret Service client on zbus adds a patched crate or new crypto and prompt code,
    for cases the ownership check and the token-write rules cover.
  - Read the keyring with a short timeout in queries: the dialog still opens, and closing it counts as unavailable.
  - Print `not logged in` when a locked read is skipped: wrong, and hides the lock.
  - Skip the query probe when a secrets file exists: the resume stores its tokens in the keyring again, which opens the
    dialog in allow-file mode all the same.
  - Wait for the keyring before mounting, readiness only then: blocks OpenRC's start and the login without limit, fails
    systemd's start after 90 s into its restart loop, and leaves the mountpoint unmounted meanwhile.
  - Mount an empty read-only placeholder until the key comes, then swap it: every listing is empty and the swap detaches
    what applications have open.
  - Exit and rely on the supervisor: the loop of finding 5.
  - Open the disk cache with a temporary key: every cached block would fail authentication and be dropped.
  - When the keyring answers without a cache key, make one and reset the disk cache: the SDK caches and `sdk-keys.db`
    would still be deleted under the running daemon, and a keyring without the key is more often the wrong keyring
    (another desktop attached) than a lost key.
  - A longer `TimeoutStartSec` in the systemd unit: only delays the restart loop; the unit keeps systemd's default.
- **Consequences:**
  - One or two extra D-Bus calls per process that reads secrets, and one lock probe per `status` without a daemon. The
    messages tell a missing or failed Secret Service apart from a pending prompt. D029's modes and flags are unchanged.
  - With the collection locked, `status` cannot tell whether a session is stored.
  - Until the keyring answers, clean content not in RAM (none after a start) reads as EIO, as uncached content in
    `needs_login`; directories never listed cannot be opened; writes are staged and upload once it answers.
  - If the keyring answers without a cache key, the daemon keeps waiting and deletes nothing; `status` says to attach
    the desktop whose keyring holds the key, or to restart the mount, whose start then makes a new key under D029's rule
    and deletes the encrypted caches (`sdk-keys.db` with them, so a sign-in may follow).
  - If the keyring answers without a session, the daemon keeps waiting; `pdmount login` cannot start a sign-in then
    (D042's sign-in needs a stored session to replace), so `status` and `login` say to stop the mount, run
    `pdmount login` and start it again.
  - A service that starts with the collection locked never shows the unlock dialog by itself; the next desktop login's
    attach, or a `pdmount login`, does.
  - If the daemon is killed while tokens are unsaved, the next start may need `pdmount login`.
  - The daemon's control handler, its stop and its token saves read the session parts from one shared place
    (`keywait::Late`), set at the start or when the keyring answers.
- **Refs:** DESIGN.md §6.2, §12.3, §12.4 ("Waiting"), §14 (`doctor`, `status`), §14.2, §14.4, §15.3 (X13);
  docs/plans/m5.md M5.6 (Results: Gentoo, B2), M5.16, M5.17; `crates/pdmount/src/keywait.rs`,
  `crates/pdmount/src/bus.rs`; `tests/scenarios/x13.sh`; `scripts/repro/keyring-d024.sh` cases `s1c`, `o1`–`o4`, `w1`;
  D024, D029, D042, D093, D102.
  - Merged from: D101 (claude, 2026-11-12, accepted by user 2026-11-13; amended as built in M5.16, approved by the user
    2026-11-14), D104 (claude, 2026-11-13, accepted by user 2026-11-13), D106 (claude, 2026-11-13, accepted by user
    2026-11-13; amended for finding 8, approved by the user 2026-11-14).

## D107 — After the M5.9 probe: share polling, share names, thumbnails
- **Status:** merged into D112 (polling, names) and D115 (thumbnails) (2026-11-17, D129)

## D108 — `pdmount login` with a working session says so; `--force` signs in anew
- **Status:** accepted
- **Decided by:** user (option proposed by claude, 2026-11-14)
- **Date:** 2026-11-14
- **Context:** finding 9 of the M5.17 checks: on Gentoo, `pdmount login` against a daemon that was online and signed in
  started a new web sign-in, opened the browser, and the daemon sent the notification "sign in needed". `login` always
  meant "sign in again" (D042); a user who runs it to unlock the keyring or to check the session gets a new session
  they did not need, and the notification's wording says something is wrong when nothing is.
- **Decision:**
  - With a daemon: when it waits for the keyring, `login` lets it try first, as before (D106). Then, unless the daemon
    is in `needs_login`, `login` prints that profile <p> is already signed in as <account> and exits 0; nothing changes.
    Online and offline both count as signed in: offline is a network state, not a rejected session.
  - Without a daemon: when a session is stored, `login` resumes it first (the same resume `status` uses, with D104's
    rule: a locked keyring is read, since `login` may prompt). A session that resumes is reported as above and kept;
    one that the server rejects leads to the web sign-in as before; any other failure (no network, keyring
    unavailable) is reported, exit 1, with a pointer to `--force`.
  - `pdmount login --force` skips these checks and starts a new web sign-in, as `login` did before; with a daemon,
    the new session replaces the old one there (D042, `adopt`).
  - A sign-in the user asked for (`login`, `login --force`) is announced, if at all, as "PdMount: sign-in link ready"
    ("open it from `pdmount login` or `pdmount status`"); "sign in needed" stays for a sign-in the daemon found
    necessary (a rejected session). The link stays out of logs and notifications (D071).
- **Alternatives:** keep `login` as "sign in again" and change only the wording: still a new session, and a browser
  window, for a user who only wanted to unlock the keyring. Keep as is.
- **Consequences:** scripts that relied on `login` forcing a new session need `--force`. `login` without a daemon
  makes a network call to check the stored session.
- **Refs:** DESIGN.md §12, §14.2; D042, D071, D104, D106; TODO findings (M5.17 checks).

## D109 — A failed service start is final; a crash after readiness is restarted
- **Status:** merged into D094 (2026-11-17, D129)

## D110 — Further trees: engines, router, write gate, pollers, `[[roots]]`, mounts and stop, the session's gate
- **Status:** accepted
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
  - **Tree unit.** A tree is a backend value for (volume, root link): `ProtonBackend::tree(volume, root)` shares the
    session (`live` behind an `Arc`, so a new login reaches every tree), client and transfer limits; its `root()` fetches
    the root by id, while My Files' keeps `get_my_files_folder`. `FakeBackend::tree` does the same on the fake.
    `account().root` is the tree's root, so the engine's stored-root check works per tree unchanged.
  - **Engine per tree**, unaware of the tree's kind. Further trees keep their state under
    `~/.local/share/pdmount/<profile>/trees/<key>/` (`state.db`, `staging/`) and
    `~/.cache/pdmount/<profile>/trees/<key>/blocks/`, `<key>` being 32 hex digits of a BLAKE3 hash of volume and root (no
    server id becomes a path). My Files' paths are unchanged. A further tree's engine gets the profile's config without
    `[access]` rules, `fsync.remote_paths` and `sync.pending_marker` (they name My Files' paths; the marker is M5.14's
    opt-in), the smallest RAM pool (16 MiB), the same cache key and the profile's `.pdignore`.
  - **One disk cap per profile.** `cache.max_bytes` covers My Files and every further tree together. One `DiskBudget` per
    daemon is passed in `CacheOptions::shared` to every tree's `BlockCache`, which reports its unpinned bytes there and
    evicts only its own blocks. Each tree has a share (My Files half the cap, the further trees the other half evenly; a
    cache alone all of it); shares only pick who evicts, free room is anyone's. Above 90 % of the cap in total a cache
    that grew makes room down to 80 %: over its share it evicts its own blocks first; then each other tree over its share,
    the furthest over first, evicts down to its share at most; last its own. So no other tree takes My Files below half.
    One enforcement runs at a time, under a budget lock taken before any cache's index lock and never while one is held.
    Pinned blocks stay outside the cap. My Files alone behaves as before.
  - **Session limits.** PdMount's own limits apply per session, as D033 meant: one `SessionLimits` per daemon is passed to
    every tree (`EngineOptions::limits`, DESIGN §6.4 "Per session"), with the download permits (5), the upload permits
    (`upload.concurrency`) and the background gate (D027). A request a user waits on in any tree holds back every tree's
    background work. Per-tree limits allowed N trees N times as many; the SDK's shared client queues capped the real
    account's transfers but not the priorities, the pacing or the fake.
  - **Shared connectivity.** `EngineOptions::health` passes My Files' `Health` to every further engine: one state for the
    session; only the engine that made it probes, the others wake their journals on `online`.
  - **The session's gate.** Its queue holds turns only. A turn waits for the foreground before it queues, and again, out
    of the queue, when a user's request came during the spacing (`Gate::background`). `background_within` (scan reads,
    Photos' user waits; D111, D119) waits the same way, all within its patience. `Gate::background_patient(patience)`
    waits for the foreground at most `patience`, then takes its place in the queue and the spacing like any turn, never
    going ahead without one. The event sync's steps use it with `EVENT_PATIENCE` = 2 s: a poll, a fresh cursor, a
    `get_nodes` batch, a listing of an event page. Refresh listings, prefetch, pins' listings and the markers stay plain
    turns.
  - **Turns hold metadata requests only.** A pin's file takes a turn for its block list and downloads its blocks at
    prefetch priority without one, as readahead does (D027 leaves readahead ungated): the session's one prefetch slot of
    five bounds them (D033). This amends D060's fetching: its new turn every 16 blocks is gone. A Photos thumbnail batch
    takes the prefetch slot, then a turn to start its URL request, and holds the slot, not the turn, across its downloads
    (`fetch_thumbnails` is one backend call, so the turn cannot end between the request and the downloads).
  - **Pacing (`cs/README.md`):** no rate goes up. Metadata turns are one at a time over the session and at least 500 ms
    apart; a patient turn only stops waiting for users, never for the queue or the spacing. Block downloads stay within
    the five per session (D033); a pin's blocks go one at a time. The one overlap is a thumbnail batch's URL request,
    which may still run when the next metadata turn starts (two in flight at most, starts still 500 ms apart).
  - **Write gate.** `EngineOptions::write_gate` and `Engine::set_write_gate` (runtime): closed, `ensure_writable` (where
    D019's rules and `mount -o ro` are checked), the reported modes and `user.pdmount.access` act as under `-o ro`; work
    already accepted still uploads (§11.4). A change invalidates the kernel's attributes of the tree. My Files' gate is
    open; every further tree's is closed except where the `test` kind's `writable` opens it. A gate is not a kernel `ro`
    mount, so it can open at runtime.
  - **Router.** Only a mount with several trees has one. The top level is inode 1, read-only (mode 0555); inode `n` of
    tree `i` is `(i + 1) << 48 | n`, so tree roots are the top level's folders and the `..` of a tree root is 1. A rename
    between trees is EXDEV; changes in the top level are EROFS. Each tree has its own notify thread whose invalidations
    are mapped the same way. A mount with one tree maps nothing, so My Files keeps its inode numbers.
  - **Pollers.** `pdmount_core::poller`: one `Poller` per volume reads the stream once and hands each page to every tree
    on the volume. Each tree keeps its cursor in its own store (written after the page's rows, as §9.1): a pass locks all
    the trees' cursors in tree order, polls from the first tree's, and a tree with another cursor (added later, a crash
    between two stores) or one that failed to apply a page refreshes (§9.4) from the common cursor; only a page every tree
    failed is retried. The engine's own event task (`run_events`, used without `[[roots]]` and in tests) is a poller with
    one tree. Intervals (D107): the own volume `sync.poll_interval`; other users' 10 min, except the volume used last
    (`Cadence::touch` from the FUSE layer on lookup, open and opendir in a tree) at `sync.poll_interval`; a poller whose
    volume becomes the one in use recomputes its wait. `Pollers::share_refresh` with `ShareListener` is the hook for the
    core stream's `DriveShareRefresh` (D112). With `[[roots]]`, My Files joins its volume's poller too; without, the
    daemon runs as before.
  - **The refresh task is a background task.** `begin_refresh` adds it to the engine's tasks, which `shutdown_by` aborts;
    a shutdown first marks the refresh stopped, so none starts after it (it stays owed: no cursor is stored, and the next
    mount refreshes). A pass whose listing of the tree's root fails with `NotFound` or `PermissionDenied` stops there and
    ends the task, the refresh still owed; the daemon removes such a tree (D112). `events_refreshing` means "owed".
  - **Config.** `[[roots]]` with `kind`, `mountpoint` and `read_only`; mountpoints may not overlap My Files' or each
    other. `kind = "test"` (test builds with a fake drive only) takes `[[roots.tree]]` entries with `name`, `volume`,
    `root` and `writable`. `shared` and `photos` are D112 and D113; `computers` parses but is refused ("not available
    yet", D122). `pdmount fake root` adds a root folder on
    the fake, on the drive's own volume or shared from another user's with a role.
  - **Fake.** Several volumes (`vol-N`, besides `fake` for My Files' and devices' roots) with owners, shares with members
    and roles (`viewer`, `editor`, `admin`): reads need ownership or membership (not found otherwise), changes need
    ownership, `editor` or `admin` (PermissionDenied otherwise), moves between volumes are InvalidMove, events keep their
    volume and each tree handle polls only its own (ids stay absolute).
  - **Failures stay local.** A tree that does not open is left out of its mount; a mount that cannot mount is reported
    failed; My Files and the other mounts go on.
  - **Per mount.** The roots mount in the background after the readiness report: a slow or failing root shows in `status`
    and the log and never delays or fails a start (D109 makes a failed start final). Each mount has a state
    (`Unmounted`, `Mounting`, `Mounted`, `Unmounting`, `Failed`) behind one lock held only for short steps: a command
    takes its first step under it, does its long work (opening the trees, the drain, the stop) without it, then takes
    its last step. `status` reads the states and never waits; a second command on a mount whose command still runs is
    refused (`is being mounted`, `is being unmounted`). `unmount <mountpoint>` drains for up to 10 min (the client prints
    the pending count and waits 11 min), then runs `fusermount3 -u`; a busy mount goes back to `Mounted`, and `--force`
    detaches it (`-uz`). `-o ro` holds until the next plain `mount`; `read_only` in `[[roots]]` and the daemon's `-o ro`
    always hold.
  - **A mount ended from outside.** A watch task (every second), and each `mount` and `unmount` of the mount, stop the
    trees of a mount whose FUSE session ended without the daemon (`fusermount3 -u` from outside, a forced detach) or that
    is no longer in the mount table, as My Files' is: pollers removed, running steps get 10 s, stores committed; trees
    still held by open files are retired. `status` then says `not mounted (unmounted from outside)` and a new `mount`
    works.
  - **Dead mounts.** `--clear-stale` and `unmount --if-stale` apply D093's stale rule to the further roots' mountpoints
    too; and a root's mount detaches a pdmount mount at its mountpoint whose connection answers ENOTCONN (its daemon is
    gone), since its own daemon is the one now running.
  - **The daemon's stop.** A running `unmount`'s drain ends and its mount is stopped with the others, never put back as
    mounted; the stop also takes any mount a command left mounted. The further mounts drain all at once to the flush's
    deadline, then each is unmounted (`-u`, `-uz` when busy) and its trees stopped, all at once. A mount still opening
    stops opening further trees (a Shared root between shares) and is unmounted before its trees stop. The stop waits
    for running commands until 5 s after the deadline. A second stop signal ends the drains, gives sessions, commands and
    cleanups 0.3 s and running steps none.
  - **Retired engines** (`Engine::retire`): the write gate closes, and a change whose store commit ends after it is
    answered EIO instead of acknowledged (`Engine::after_commit_kept`); a poll pass skips a retired tree, and a pass that
    took it before is waited for (`Engine::wait_for_event_pass`).
  - **A gone share** is retired before its queue is counted and exported; its cleanup is kept by tree key: a share that
    comes back waits up to 20 s for it or is left for a later listing, and an unmount and the stop wait for it within
    their deadline.
  - **Answers of a removed tree:** ENOENT for requests on a name (as a deleted folder), EIO for requests on a handle opened
    before, `close` included; the name's kernel entry is invalidated before its inodes.
  - **Names:** an over-long share name is cut to 255 bytes; a share already shown keeps its last name when its new one
    cannot be a file name. A share the listing names degraded (D119) is kept exactly as shown (its tree, name and role);
    one not shown yet waits until it can be read. `status` prints control characters in root, tree and orphaned lines as
    `?`.
  - **`reset --keep-login --orphan-trees`** moves further trees with changes not uploaded to `orphaned/tree <key>
    (<time>)/state/`, with a manifest; without it, the refusal names those directories.
  - **After a keyring wait.** A daemon whose start waits for the keyring (D106) mounts the further roots by itself when the
    wait ends: the real backend takes over from the stand-in, the trees get the session and the cache key, and every
    configured root mounts in the background, as after the readiness report; one that still fails is reported as
    before. During the wait `status` shows them as `waits for the keyring`, and `mount <mountpoint>` is refused.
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
    counted from its mount on, and one over the cap at its open makes room as after a write. `status` and `cache stats`
    show the profile's total against the cap beside My Files' figures, and each tree's line its own bytes; `cache gc`
    evicts My Files' blocks only, by default as far as takes the profile's total to 80 %. RAM is still 16 MiB per further
    tree; a Shared mount with many shares may need a shared pool.
  - Path-based commands (`access`, `pin`, `queue`, `conflicts`, `sync`, `cache wipe`) reach My Files only.
  - The service's readiness says only that My Files answers; a root may still be mounting.
  - After a keyring wait My Files keeps its own event task and the further trees get the pollers of their volumes, so a
    further tree on My Files' volume makes that volume polled twice until the next start.
  - Remote changes arrive under a steady load in any tree within about 2 s per step of a sync (a typical page: a poll, a
    batch, a listing or two, so well within D037's `poll_interval` + 10 s).
  - A pin downloads during user requests, in the prefetch slot (interactive reads keep at least two of five), and between
    files still waits for the foreground (its block list's turn). A waiting speculative turn may lose its place in the
    queue to one asked for later; nothing waits for good that did not before.
  - R-9 (`docs/security/2026-10-31-review/verification.md`) suggested a free-space check per pin turn; with no turn per
    16 blocks, such a check goes per block in `fetch_pinned` (still open).
  - A second stop signal may leave a further tree's queued entries for the next mount, as My Files' (D092). A write to a
    share that is revoked while it is in flight fails with EIO although its content may still be in `orphaned/`. `fstat`
    of an open file in a revoked share answers ENOENT (the kernel sends no handle). A gone share's state moved by
    `--orphan-trees` is the raw state only (the files cannot be exported without the share).
- **Refs:** DESIGN.md §3.1, §3.2, §4.3, §5.3, §6.4, §9, §11.2, §13.1, §14.2, §14.4, §14.5, App. B; docs/plans/m5.md M5.10;
  D019, D027, D033, D037, D060, D075, D076, D079, D080, D081, D092, D093, D106, D107, D109, D111, D112, D113, D114, D119,
  D122; `crates/pdmount-core/src/{gate,events,poller}.rs`, `crates/pdmount-core/src/engine/{background,pins,shutdown}.rs`,
  `crates/pdmount-core/src/photos/thumbnails.rs`, `crates/pdmount-fuse/src/lib.rs`, `crates/pdmount-fuse/src/trees.rs`,
  `crates/pdmount/src/roots.rs`, `crates/pdmount/src/roots/shared.rs`, `crates/pdmount/src/daemon/launch.rs`,
  `crates/pdmount/src/daemon/reset.rs`; scenario X14; `shares_come_and_go_in_a_live_shared_mount`.
  - Merged from: D110 (user, 2026-11-14, amended by user 2026-11-15: profile-wide cache cap, automatic mount after the
    keyring wait; accepted by user 2026-11-15), D118 (claude, 2026-11-15, accepted by user 2026-11-15), D120 in part:
    the gate, pins, thumbnails' slot and the refresh task (claude, 2026-11-15, accepted by user 2026-11-15; Q12: a pin
    may download during the user's activity).

## D111 — The bulk-read guard: scans by bursts of opens, paced scan reads, a cache share that follows the disk
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-15; consolidated 2026-11-17
- **Context:** D081 fixes the shape of the guard (many different files opened in quick succession become a scan: below
  interactive priority, paced like background work, no readahead, a limited share of the block cache; a single open stays
  interactive) and leaves the thresholds to M5.9's measurements. M5.9's desktop part was not run, so nothing was measured.
  The guard also sees `rsync` and `git`, which open many files (D081), and the scenarios read thousands of files from a cold
  cache on a fake without latency (fresh and second modes). The M5 cross-task review found that an interactive read of a
  block a scan download was fetching waited behind the scan queue, and that the guard counted scan blocks that had left
  the disk by another path (so its share over-counted) and evicted a block another read had downloaded again as "the
  oldest scan block".
- **Decision:**
  - **One guard per session** (`pdmount_core::scan::ScanGuard`), made by My Files' engine from `[scan]` and the profile's
    cap and passed to every further tree through `EngineOptions::scan`, as the connectivity is (D110). The engine, not the
    FUSE layer, notes the opens, so every tree is covered and the router is untouched.
  - **Detection:** an open counts when it is for reading alone and a program asked for it (not the engine's own reads, not
    `O_CREAT` of an existing file). A scan begins when `scan.opens` = **10** different files (by tree and inode) were opened
    within `scan.window` = **5 s**, and ends at an open after which at most one file was opened within the window. A handle
    is classed when opened.
  - **Scan reads:** reads through a handle opened during a scan, until `scan.first_bytes` = **8 MiB** (two blocks) were read
    through it. A scan read that needs the network takes a turn of the guard's gate (the `Gate` of D027,
    `background_within`, D110): one at a time over the session, starts `scan.interval` = **100 ms** apart, none while a
    user's request (interactive read, listing, write that fetches) is in flight in any tree, and a wait of at most a third
    of `timeouts.block` (20 s), after which it goes anyway. A read whose blocks are cached or already being downloaded
    takes no turn. It downloads at a new priority, `Scan` (1 permit), gets no readahead, and does not hold back the tree's
    background work.
  - **A user's read raises a waiting scan download.** A scan flight registers a signal while it waits for the scan permit
    (under the flights' lock, so a joiner always finds it); an interactive caller that joins it fires the signal, and the
    flight waits for an interactive permit instead. Such a block is part of the working set.
  - **Cache share:** blocks a scan read stored on disk are tracked by age over all trees; above `scan.cache_share` =
    **10 %** of `cache.max_bytes` the oldest are evicted from whichever tree holds them (pinned and protected blocks stay).
    The tree's scan seat lives with its disk cache: a block that leaves the disk (eviction by the cap, `cache gc`, a wipe,
    a corrupt file) or is pinned is forgotten by the guard, and a block an interactive read uses, or any download other
    than a scan read's, leaves the scan blocks.
  - Counters `scans`, `scan_reads`, `scan_evictions` in `stats`. `scan.opens = 0` turns the guard off.
  - **Why these values:**
    - *10 in 5 s:* a person opens a file or a few at a time; a viewer opens one and preloads a neighbour or two. A
      sequential scanner on a cold cache needs about two round trips per file (block list, block), so at 80 ms RTT it
      opens about 5 files a second and begins a scan within 2 s; a thumbnailer with several threads, at once. The window
      keeps a paced scan running (it opens about one file per turn), and the end rule ends it within a window of the last
      burst.
    - *8 MiB:* covers what a thumbnailer reads of a photo (JPEG and HEIC of 2–8 MB, the preview inside a raw file) and the
      start of a video it samples; a file read on past it, like a copy, gets full speed after its first two blocks.
    - *100 ms, not D027's 500 ms:* D027 paces guesses nobody waits for; a scan is read by a program that waits. At 500 ms
      a cold `rsync --checksum` of 1,000 small files takes at least 8 minutes on any network. At 100 ms a sequential
      reader on a real network (two round trips per file, at least 160 ms at 80 ms RTT) is not slowed at all, while a
      parallel or local-speed scanner is capped at 10 downloads a second, one at a time, below the official clients'
      download concurrency (D033). The waiting for users' requests, not the spacing, is what keeps interactive reads fast.
    - *20 s:* a FUSE read has 60 s (`timeouts.block`); a thumbnailer that gets EIO records a failed thumbnail and does not
      retry, so the guard must not cause one.
    - *10 %:* scan blocks are mostly read once (the file manager keeps the thumbnail); 1 GiB of the default 10 GiB still
      holds a folder's worth for a second look, and the working set keeps 90 %.
- **Alternatives:**
  - Detection per process (the request's pid): a user's photo opened during a thumbnailer's scan would stay interactive,
    but FUSE reports thread ids, so a thumbnailer's thread pool and `find -exec` (one process per file) would escape it.
  - Classing reads instead of handles (scan reads only while a scan runs): a handle opened in a burst would turn
    interactive mid-file when the burst pauses.
  - "Past the first blocks" by offset instead of bytes read: a video thumbnailer seeking to 10 % would read as
    interactive.
  - D027's 500 ms spacing (see above); no spacing at all (one at a time only): nothing would bound the request rate of a
    scan of cached block lists on a fast link.
  - Keeping scan blocks out of the disk cache: a second look at the same folder would download everything again.
  - Hooking `PdFs::target` in the FUSE layer: the same coverage, but untestable without a mount and in the router's code.
  - Starting a second download at interactive priority beside a waiting scan flight: two downloads of one block.
- **Consequences:**
  - While a scan runs, a file another program opens is part of it: its first 8 MiB wait their turn behind the scan's,
    one turn each (a few hundred ms with a thumbnailer of a few threads). Photos' stored thumbnails (D115) take most of
    the reads away; X10 checks the rest (D123).
  - A cold copy out of the mount of many small files runs as a scan: one file at a time, at most 10 a second. On a real
    network that is about the pace of a sequential reader anyway; on the fake without latency it is all the cost: the
    scenarios' fresh and second modes take about a second more per ten files read cold (R1 fresh with 1,000 files 134 s
    against 33 s with `scan.opens = 0`, G3 fresh 108 s against 31 s), so the full CI runs some minutes longer.
  - The share is not kept across a restart: earlier scan blocks are ordinary blocks then.
  - `rsync` and `git` on a warm cache are unchanged: cached reads take no turn, and readahead of cached blocks fetches
    nothing.
- **Refs:** DESIGN.md §3.1, §5.3, §5.8, §6.4, §14.5, App. B; docs/plans/m5.md M5.10; D027, D033, D081, D107, D110, D115,
  D123; `crates/pdmount-core/src/scan.rs`, `crates/pdmount-core/src/engine/scan.rs`,
  `crates/pdmount-core/src/cache/{block_cache,disk}.rs`.
  - Merged from: D111 (claude, 2026-11-15, accepted by user 2026-11-15), D120 in part: a user's read raises a waiting
    scan download, scan blocks follow the disk (claude, 2026-11-15, accepted by user 2026-11-15).

## D112 — Shared-with-me: a tree per share, other volumes' polling, sticky names, trees that come and go, revocation
- **Status:** accepted; amended by the user 2026-11-19 (parity E2, below)
- **Decided by:** user
- **Date:** 2026-11-13; consolidated 2026-11-17; amended 2026-11-19
- **Context:** M5.12 (`docs/plans/m5.md`, "M5.11–M5.13") mounts the shared-with-me listing on the shape of D110. The M5.9
  probe (Outcome) answered what D080 had assumed:
  - New shares, role changes and revocations arrive on the core event stream (`DriveShareRefresh`, polled every 30 s).
    Files added under a share arrive only on the owner's volume stream.
  - D080's 60 s for other users' volumes came from the official client's `OTHER_VOLUME_POLLING_INTERVAL`, now
    deprecated. The current `EventScheduler` (official SDK `js/v0.21.0`) polls them every 10 min, and the one shared
    volume the user is in at 30 s; `cs/README.md` binds PdMount to the official clients' load.
  - The API does not make share names unique: one probe share had the same name as a file inside another share.
  - Left open after that: where the listing and the core stream come from, where shared single files go, how a mount
    whose trees change keeps the kernel's inode numbers right, what "revoked" sets off, and the bounds on what other
    users put in the listing (D070).
  - The M5.8 security review (V-3, from C1-2): names computed from each listing alone let a share another user renamed
    to `Team (alice@…)` take that shown name, moving Alice's share to `Team (alice@…, 2)`, so paths the user's tools
    write through led into the other user's volume.
- **Decision:**
  - **Listing** (`pdmount_backend::shared::SharedWithMe`, Proton and fake): the shared-with-me pages (at most 64), each
    share's creator and creation time once (`get_share`, kept for the session), then the share roots fresh, one
    `get_nodes_uncached` batch per volume, for name, kind and role (`direct_role`; `Inherited` counts as viewer). A share
    whose root is not returned is left out; one whose root is returned but cannot be decrypted is listed apart
    (`SharedWithMe::shared_listing`, `SharedListing::degraded`; D113's "degraded is not absent"). Read at the mount, at
    each `DriveShareRefresh` or `refresh` of the core event stream (which also re-reads the share roots), and at the next
    core poll after a listing that failed (nothing changes until then).
  - **Core stream:** one task per daemon while a Shared mount is mounted (`Pollers::watch_core`), every
    `sync.poll_interval` (30 s, the official client's), with the volume pollers' back-off, from the position read before
    the first listing.
  - **Other users' volumes** (amends D080): one poller per volume, every 10 min. The volume of the share last used through
    the mount (a lookup, an open or a listing under it) is polled every 30 s, one volume at a time, as the official
    client's foreground scope, until 5 min pass without such a use (amendment below). Each share joins its owner's
    volume poller.
  - **Trees:** one engine tree per share (D110's unit), its write gate set from the role (D114); at most one `shared` root
    per profile (its trees' state is keyed by volume and root); at most 32 shares opened, oldest first, because each tree
    keeps a 16 MiB RAM pool. The nodes under a share pass the engine's bounds as My Files' do (S-5, S-6: sizes and block
    layouts; remote names that cannot be file names are skipped), since the engine is the same.
  - **Names**, per folder of the listing: folders in the top level, single files in `Shared files`, which counts as taken
    in the top level.
    - A share already shown keeps its shown name for as long as it stays in the listing and its own name is the one the
      shown name was given for. These names are placed first.
    - Shares new to the mount, and shares their owner renamed, are named after them, in the order the shares were created
      (ties by share id). A share keeps its own name when no other share has it, neither shown nor among them. When two
      or more of them have the same name, or a share's name is shown already (a suffixed one included) or is
      `Shared files`, each of them is shown as `<name> (<owner>)`, then `<name> (<owner>, n)` from 2, avoiding every name
      in use (another share's own name included).
    - A suffix stays while the share is listed, also after the share it was added for has gone: names change only when
      the owner renames the share.
    - Names that could not be file names are left out; a share already shown keeps its last name when its new one cannot
      be a file name. The owner has control characters and `/` replaced and is cut to 64 bytes; a name, suffixed or not,
      is cut to 255 bytes.
    - **Persisted:** the shown names, per share key with the share's own name, go to
      `~/.local/share/pdmount/<profile>/shared-names.json` after each listing that changes them (written to a new file
      and renamed). The first listing of a mount names the shares listed there by the file, so a remount or restart keeps
      the names. A file that is missing or cannot be read names the shares anew; a share no longer listed leaves the file
      at the next listing. `reset` keeps the file.
  - **Shared single files** (`ShareTree`): a virtual root folder holding only the file under a fixed name, so the engine
    is unchanged; only the file's events pass; its changes are refused. The mount shows the file under the share's name
    in the virtual folder `Shared files` (inode 2), present while one exists.
  - **Trees that come and go** (`mount_dynamic`, `TreeSet`): a Shared mount always has a router, may hold no tree, and
    numbers a tree by its slot, never reused in the mount's life, so a tree that stays keeps its inodes and a removed
    one's inodes never reach another. Each change invalidates the name's kernel entry and the virtual folder; a removal
    also drops the kernel's cached pages of the tree's inodes.
  - **Revocation:** a share goes when the listing drops it or at the first "not found" of its root (listing the root,
    fetching it, or a refused event stream whose root check finds it gone), whichever comes first, without waiting for
    the core event; one gone by "not found" is not opened again while the listing still has it. Only an absent root is
    "not found": `ShareTree` reports a root gone only when absent, a degraded shared file is `Transient`, and a share the
    listing names degraded is kept exactly as shown (its tree, name and role), one not shown yet waiting until it can be
    read (D118). A gone share's tree leaves the mount at once: every request on a name in it answers ENOENT (as a deleted
    folder), every one on a handle opened before EIO, `close` included; its name's entry is invalidated before its
    inodes. Its poller and engine stop; its queued changes and local-only files are exported to `orphaned/` (D114), and
    then its state and cached blocks are deleted.
  - **Status:** each share's line adds its role and its volume's current interval.
- **Alternatives:**
  - Polling every other volume at 60 s: faster for new files, but more load than the current official client, with only
    a deprecated API as precedent. Every volume at 10 min without a foreground one: lightest, but a share being worked
    in lags 10 min.
  - One tree holding every shared file: its nodes would span volumes, so one cursor and one poller per tree (D110) would
    not hold.
  - Shared files directly in the top level: names would clash with folders.
  - A folder per owner: no clash between owners, but one more level. Always adding the owner: stable, but long.
  - Naming from the listing's creation order without a file: the creation time is the server's and cannot be forged,
    but an old share of the other user can be renamed at any time to a name that sorts it ahead; at a remount the
    oldest share would win the name.
  - Treating any name of the form `<text> (<other owner>)` as clashing, so it always gets its own owner: closes also the
    remaining case below, but suffixes ordinary names such as `Photos (2024)` unless restricted to e-mail-like labels,
    which the owner label does not guarantee; not taken, open point for the user.
  - Notifying when a shown name changes: with sticky names it changes only by its owner's rename, which the log records.
  - Reusing a removed tree's slot: the kernel may still hold its inodes, which would then lead into another share.
  - Opening a share only when it is first used (no engine and no poll until then): lighter for many shares, but the
    first access waits for the open over the network; left for later with a shared RAM pool.
  - Keeping a gone share's state for a re-share: a cache of data the user may no longer read.
- **Consequences:**
  - A file the owner adds to a share that is not in use appears after up to 10 min; a share in use shows it within 30 s.
  - Two shares of the same name that arrive at different times read differently (`Team` and `Team (bob@…)`); two that
    arrive together, or at a first mount without the file, both get the owner.
  - Still possible: a share that is shown first with a name like `Team (alice@…)` (before Alice's `Team` is listed, or at
    a first mount where it is created earlier) keeps it, and Alice's share shows as `Team (alice@…, 2)`. The user sees
    the name before writing to it; the owner suffix is not an authentication.
  - One more file in the profile's data directory, with other users' share names (as the state stores already hold).
  - Started offline, a Shared mount stays empty until the listing can be read; the last listing is not kept.
  - A shared file renamed by its owner shows its new name at the next listing (a core event), not from the volume's
    events.
  - A share root that cannot be decrypted stays as it was known, possibly stale, until it can be read.
  - Real-account check: that `get_nodes_uncached` reports `direct_role` of share roots as `get_node` did in M5.9, and
    whether a revoked share's volume stream is refused.
- **Amended (user, 2026-11-19, parity E2, M6.0.8):** the volume in use goes back to 10 min after a quiet period of
  5 min without a use (`pdmount_core::poller::QUIET_PERIOD`), as the official scheduler's `setBackground` does when a
  share's view is left. Before, nothing sent it back: the last share touched, by a person or once by an indexer, polled
  every 30 s until the daemon stopped. A use after the quiet period brings it forward again and polls it at once if its
  last pass is older than 30 s, as a change of the volume in use does.
  - Why 5 min, the top of the 2–5 min range: a mount sees only requests, not a view being left, and a person working in
    a share pauses between them (reading a file, editing between saves); 5 min keeps the 30 s through such pauses. The
    cost is at most ten polls of a share no longer used, and a return after a longer pause polls at once anyway.
  - Alternatives: 2 min (fewer polls after use, but more falls back during work, each return one extra poll); a
    setting (one more key for a constant the official client does not expose).
- **Amended (claude, 2026-11-19, M6.0.9, parity F1; a note):** the listing's pages are read by PdMount's own client
  (`SharedApi` in `proton.rs`, as the timeline's own types in D113) with the share target type as a number. The SDK's
  closed `ShareTargetType` failed a whole page for one link of a new type, so the listing failed and a Shared mount stayed
  empty; now such a link alone is left out, with a warning once per type, as the official clients skip it
  (`cs/client/js/src/internal/sharing/apiService.ts:191-194`). Types 0 and 3–5 are left out as before. A page without
  `Links` is an error, never an empty listing.
- **Refs:** DESIGN.md §9.2, §13.1, §14.5, §15.1, §15.3 (X15), App. B; docs/plans/m5.md M5.9 (Outcome), M5.10,
  M5.11–M5.13; docs/security/2026-11-15-review/verification.md (V-3), area1.md (C1-2); D070, D080, D110, D113, D114,
  D118; `crates/pdmount-backend/src/shared.rs`, `crates/pdmount-fuse/src/trees.rs`, `crates/pdmount/src/roots/shared.rs`,
  `crates/pdmount-core/src/paths.rs`; `cs/client/js/src/internal/events/eventScheduler.ts`.
  - Merged from: D107 (user, 2026-11-13; its polling and naming rules, the thumbnail rule in D115), D112 (claude,
    2026-11-15, accepted by user 2026-11-15), D125 (claude, 2026-11-16, rule chosen by the user 2026-11-15, accepted by
    user 2026-11-17).

## D113 — Photos as a read-only tree in stages; backends after the M5 review: degraded is not absent, one session per call
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-15; consolidated 2026-11-17
- **Context:** M5.13 (`docs/plans/m5.md`, "M5.11–M5.13") mounts Photos read-only (D080) as a virtual tree, not an engine
  tree, with folders in stages (D081) and the read path of the engines; the stored thumbnails are M5.13b (D115). M5.9
  (Outcome, item 4) gives the API: a volume and an event stream of its own, the timeline (500 per page, newest first,
  `PreviousPageLastLinkID`; link, capture time, name hash, content hash, related photos, tags), photo nodes as files with
  the Photos root as parent. Left open: how the FUSE layer serves a tree that is not an engine, where its state lives,
  what a stage does, how events reach it, what a new photo needs, and how Live Photos show. The M5 cross-task review
  (group P1) then found that the Photos tree and the backends could lose or stop showing a library for causes that
  pass or that an untrusted party controls:
  - The SDK's timeline types refuse a whole page for one tag above 9 (a closed `Deserialize_repr` enum) or a capture
    time chrono cannot hold, so the read restarted from page 1 forever, and an event poll whose new photo needed the
    timeline returned before the cursor moved, replaying the same events forever.
  - The server answers an empty page when the page's anchor went meanwhile; ending the read there removed every photo
    after it. Any page error restarted the read from page 1.
  - Ordinary background turns of the session's gate, which a sustained foreground load in My Files never gives, made
    names, the first timeline page and lookups answer EIO at the 20 s deadline; a panicked stage task never ran again.
  - A node the SDK returns as `Degraded` (its metadata cannot be decrypted, or a name it refuses) came back as "not
    found": a share's root that does was removed from the mount and its state purged (its owner can cause this), and a
    photo was removed until a refresh.
  - A re-login replaced the drive client and the Photos clients in two writes, and a Photos call read the clients and
    the credential separately, so a call could run on My Files' client or on a session whose Photos share key was not
    ready.
  - A draft set aside as a "stranger" was never looked at again, and each such event cost a read of the whole timeline.
- **Decision:**
  - **A read-only tree beside the engines.** `pdmount_core::readonly::ReadOnlyTree` is what the FUSE layer calls for a
    tree that is not an engine: lookup, getattr, opendir with the listing's snapshot, open, `read_local`/`read`, release,
    and `resolve`, the slow path while a folder's entries are still arriving. `PhotosTree` implements it;
    `pdmount_fuse::mount_read_only` serves it with an adapter of its own (`RoFs`) as a mount of its own: a `photos` root
    has one tree, so it needs no router, no slots and no write path. The kernel mount is `ro`, and `RoFs` answers every
    change EROFS without asking the tree. The engine does not implement the trait. The same `Mounted` comes back, so a
    Photos root has the states, the outside-unmount watch, `unmount` and `mount` of every further root.
  - **Gate and guard.** The tree takes the session's `SessionLimits` and `ScanGuard` (`PhotosOptions::limits`, `::scan`;
    D110, D111): its background work takes turns of the session's gate (500 ms spacing, D027), and its opens and reads
    go through the bulk-read guard as an engine tree's.
  - **Stages.** (1) The timeline, read once from the mount on, after taking the volume's event cursor: a page per
    background turn, or with `background_within(2 s)` while the tree shows nothing; years and months from capture times
    in the local time zone. (2) Names, sizes and revisions when a month is opened (`opendir`, or a lookup of a name it
    lacks), 50 nodes per request (`get_nodes`), a request per background turn, the month opened last first; a month
    opened once also gets its new photos' names. The first `opendir` of a month without names waits for the first batch;
    a lookup of a missing name waits for the month, except hidden names. (3) Events (below).
  - **Requests a user waits on are not starved by the gate.** `resolve` of a month fetches its next names batch itself:
    the first batch of a month without names as user work (`user_wait`, no turn), as the engine's `ensure_listed`; a
    later batch with `background_within(2 s)`. A lock (`names_flight`, taken after any gate turn) keeps it and the names
    task from fetching the same batch. The stage tasks run again 5 s after a panic, counted in `status`.
  - **Timeline types of PdMount's own** (`proton::TimelineClient`): the endpoint as the SDK's `get_timeline_photos`
    sends it (the query escaped), read into PdMount's DTO: tags any numbers (those over 255 dropped), capture times any
    number of seconds (beyond `i64` saturated, a fraction cut, none the epoch). A non-2xx status or a `Code` other than
    1000 is the API's error, and a body without `Photos` is an error, never an empty page. No SDK fork change.
  - **A timeline read ends only at its end.** An empty page after a link asks for the page after the link before it
    (the last 8 links of the page kept), then from the first page again, at most 3 times per attempt. A read that fails
    keeps its progress (cursor, links seen, anchors) and goes on from its last page at the next attempt; photos it did
    not list go only after a read that finished. A refresh drops the progress.
  - **D072 in the tree.** `opendir` hashes the snapshot (inode, kind, name) and gives `FOPEN_KEEP_CACHE` only when the
    hash equals the one the kernel was given at the folder's last open and no other handle of it is open, as the engine
    does; each names batch also invalidates the month's inode and the new names' entries, so neither the kernel's pages
    nor a cached absence hide names that arrived.
  - **Events.** The Photos volume is the user's own (D112's polling of other volumes does not apply): the tree polls its
    stream every `sync.poll_interval`, with the pollers' back-off and the session's connectivity, in a poll loop of its
    own (M5.10a's `Pollers` hold engines), keeping its cursor in its own store. A link it does not know is read with its
    node; a file in the Photos root that is not trashed is looked for in the timeline, newest pages first, for its
    capture time, and shows at once with its node's name. Trashed or deleted: it goes, with its related photos. Changed
    and named: its node is read again. `refresh`: the whole timeline again, keeping names; what it no longer lists goes.
    - **The cursor always moves on.** A link whose node or timeline place cannot be read is put in `pending` (stored in
      `meta` as `photos.pending` before the cursor moves, counted in `status`) and tried again at each poll.
    - **Searches for new photos are bounded:** the first page at every poll; further pages only when the last search
      beyond the first page is at least 5 min old. A candidate the whole timeline does not list (a draft, a photo only in
      an album), or a node that cannot be decrypted, is a stranger until its next event, which looks at it again.
  - **Degraded is not absent** (all backends). `Backend::get_nodes_checked` answers `Found`, `Absent` or `Degraded`
    (default from `get_nodes`, which keeps answering `None` for both; the wrappers forward it). The Photos tree keeps a
    degraded photo's name, or stops waiting for an unnamed one until its next event. `ShareTree` reports a root gone only
    when absent, and a degraded shared file is `Transient`; a further tree's degraded root is `Transient` from `root()`.
    `SharedWithMe::shared_listing` lists degraded shares apart (`SharedListing::degraded`), and the daemon keeps them as
    they were (D112, D118); a share name over 255 bytes is the daemon's check too.
  - **Store.** `trees/<key>/state.db` (key from the Photos volume and root, D110's paths), with a `photos` table of its
    own beside the store's usual schema (whose cache tables the tree's block cache uses) and `meta` keys for the volume,
    root, a finished timeline read, the cursor and `photos.pending`. A remount loads it and reads neither the timeline
    nor the names; a store of another volume or root is emptied.
  - **Reads:** the tree's own `BlockCache` on the profile's `DiskBudget` with a further tree's share (D110), 16 MiB of
    RAM, the backend's block map with its manifest verification; interactive priority, no readahead.
  - **Proton:** `PhotosClients` (the SDK's Photos client, whose drive client reads through the Photos link endpoints
    once `get_photos_root_folder` has given it the share's key, and the Photos API client for the timeline, whose
    `RelatedPhotos` the SDK's `get_timeline_page` drops), made per session; `ProtonBackend::photos_tree` sends a tree's
    calls through them. **One session per call:** `replace_session` takes the new Photos clients and replaces the whole
    `Live` in one write; `PhotosClients` keep their session's credential; a Photos call takes the drive client and
    credential of the clients `photos_ready` gave for the whole call, its token refresh included, and fails without them
    instead of using My Files' client.
  - **Live Photos and Motion Photos** (tags 3, 4): the timeline item's related photos (a Live Photo's video) show beside
    the main photo, in its month, under their own names, and go with it. No merging into one file: both are what Proton
    stores, and a file manager shows them side by side as the official clients' downloads do.
  - **Names:** the server's; names that cannot be file names are left out; equal names in a month become `name (2).ext`
    in link order, `unique_name` cutting the extension too when it leaves no room for ` (n)` within 255 bytes. Folders
    0555, photos 0444, times the capture time.
  - **Thumbnail hook:** `ThumbnailHook::month_opened` with the month's named photos, when a month whose names are all
    there is opened and when they become complete: where M5.13b queues its thumbnail work (D115).
  - **Fake:** a Photos volume (`photos`) with a root, photos with capture time, tags and a main photo, the timeline in
    pages of 500, Create events; `pdmount fake photo add|seed|delete`.
- **Alternatives:**
  - The engine over a virtual backend (years and months as folders): the engine lists a folder whole, so a month's names
    could not come in stages, and its store and journal would hold a tree no server keeps.
  - The trait inside `PdFs`, the engine implementing it: one adapter for both, but `PdFs` is built around the engine's
    write path and commit-before-reply, and every callback of its hot path would be rewritten for a tree that is always
    alone in its mount.
  - Joining the volume pollers: they need an engine per tree; a second kind of tree in them would touch the cursor and
    refresh logic of every tree for a volume no other tree shares.
  - Names for the whole timeline at the mount: one request per 50 photos for every photo, the load D081 avoids.
  - A related video folded into its photo or hidden: it is a file of its own on the server, with its own name.
  - Patching the SDK fork's `PhotoTag` and `epoch_seconds`: a fork change needs a push, and the user's agreement for it;
    PdMount needs three fields of the page.
  - Treating an empty page as the end and leaving removals to a later refresh: the library stays partly gone until the
    server asks for one, which may never happen.
  - Skipping a link whose search fails: the photo would not show until a refresh.
  - Reading the whole timeline for each new link, or only ever its first page: the first costs a full read per poll
    during an upload; the second never finds a new photo with an old capture time.
  - Making all names batches user work while someone waits: one user lookup in a large month would send its batches
    without any pacing; the patient turn keeps the 500 ms spacing when the gate is free.
  - Changing `get_nodes` to return the three-way answer: every caller and test of the engine would change.
- **Consequences:**
  - A month is listed in stages: the first listing of a large month shows its first batch; tools that need every name
    list it again, or look a name up (which waits).
  - A lookup of a year or month during the first timeline read waits for the read, and a lookup of a name in an unopened
    month for that month's names: within the metadata deadline, or EIO. Under a sustained My Files load, a Photos `ls`
    waits up to about 2 s per page or batch it needs.
  - A photo with an old capture time uploaded during a sustained upload may take up to 5 min to show.
  - A photo or share root that cannot be decrypted stays as it was known, possibly stale, until it can be read.
  - Capture times are the uploader's claims; a change of the local time zone moves photos near a month's edge.
  - Real-account checks: that the Photos client's drive client reads nodes and blocks of the Photos volume after
    `get_photos_root_folder`; the timeline's `Tags` and `RelatedPhotos`; the Photos volume's events for an upload and a
    trash; that a refresh and the event cursor behave as on other volumes.
- **Refs:** DESIGN.md §14.5 ("Photos, as built", "Revocation"), §15.1 (fake), App. B; docs/plans/m5.md M5.9 (Outcome),
  M5.11–M5.13; D027, D070, D072, D080, D081, D110, D111, D112, D115, D118; `crates/pdmount-core/src/photos.rs`,
  `crates/pdmount-core/src/photos/{sync,model,rows}.rs`, `crates/pdmount-core/src/readonly.rs`,
  `crates/pdmount-fuse/src/readonly.rs`, `crates/pdmount-backend/src/photos.rs`,
  `crates/pdmount-backend/src/{lib,proton,shared,fake}.rs`, `crates/pdmount/src/auth.rs`;
  `cs/client/js/src/internal/photos/`.
  - Merged from: D113 (claude, 2026-11-15, accepted by user 2026-11-15), D119 (claude, 2026-11-15, accepted by user
    2026-11-15).

## D114 — Writes in shares: the role's gate, lost rights, only the profile's `.pdignore`, orphaned changes, marker, tests
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-15; consolidated 2026-11-17; amended 2026-11-18
- **Context:** M5.14 (`docs/plans/m5.md`) opens the write gate of shares and Computers (D080); the user split it, and
  M5.14a covers shares only. D080 fixes the rule (`Editor`, `Admin` writable; `Viewer` and shared single files EROFS; a
  lost right parks; staged data to `orphaned/<tree>/` once the share is gone) and D076 the marker per tree, opt-in per
  root and nameless in a share. Left open: when the role is applied, what "parks" means for entries a local change would
  otherwise resume, what a refusal of the server does when the listing still allows writing, what `orphaned/` holds and
  when, how the marker of a further tree is written at a stop, and how the existing scenarios run in a share. The M5.8
  security review (`docs/security/2026-11-15-review/verification.md`) found two faults in the rules a share took from
  its root's `/.pdignore` (DESIGN §7.7), a file the owner and every editor write: V-1 (High, from C1-1), a `*` there made
  everything the member wrote local-only, and at the revocation only the journal's entries were counted, which never
  hold a local-only file, so `trees/<key>/` was deleted with the only copy (the same loss followed without malice for
  files the user's own rules keep local-only); V-2 (Medium), the share's file came after the user's, so a `!*` line
  there uploaded the user's local-only files into the other user's volume.
- **Decision:**
  - **Gate.** A folder share's gate is open while the listing's role is `Editor` or `Admin`, at the open and at each
    listing (`DriveShareRefresh`); the role change is applied in place. My Files' gate and engine are unchanged.
  - **Losing the right** (`engine::rights`). Closing the gate holds every queued entry with one reason, as `queue park`
    does (D061): a local change, such as closing a file still open, does not lift it, so no request is made that the
    server will refuse. The hold also covers entries made while it lasts, keeps other park reasons, and parks an entry
    whose step ran at the hold only if it needs another step (D121). Two triggers: a role that does not allow writing,
    and, on a tree that follows the server (every share; never My Files), a `PermissionDenied` of a journal step. A
    refusal also reads the listing again, logs once and notifies once; `status` adds a note. Opening again needs a role
    change seen in a listing, or the next mount: a refusal while the listing still says `Editor` keeps the gate closed,
    so a server that disagrees with its listing is not retried in a loop. Held entries are RAM state like every park and
    are tried again at the next mount, held at once there when the role still does not allow writing.
  - **Whose rules.** A tree on another user's volume (every share; `TreeSpec::own` false) takes its rules from the
    profile's `.pdignore` only (`EngineOptions::remote_ignore = false`): the share's `/.pdignore` is an ordinary file,
    syncs like any other, and is never read as rules. My Files and trees on the user's own volume take the profile's
    file followed by the root's `/.pdignore`. This is the one exception in a share to D080's "no second write path".
  - **Orphaned changes** (`engine::orphan`). A share that leaves the mount (the listing, or its root's first "not
    found", D112) with queued entries or local-only files is exported before its engine stops. The engine is retired
    first (a change committed later answers EIO), a poll pass that holds the tree is waited for, and the queue is held.
    `Engine::local_only_staged` lists the tree's staged files that are local-only (attached, never uploaded);
    `SharedRoot::remove` counts them with the queued and parked entries, as `reset`'s `pending_changes` adds the staged
    inodes. `export_queued` exports the union of the journal's inodes and these: each file's whole content is read as an
    upload reads it and written to `orphaned/<share> (<YYYYMMDD-HHMMSS>)/files/<path>`, folders queued for creation are
    made, and `pdmount-orphaned.json` lists every change with its path and kind (`local-only` for a local-only file), the
    file it was written to or why not. Renames and deletions are listed only. A file whose content cannot be written
    (base blocks not cached once the share is gone, an unreadable base, no plain path) gets an `error`, and the tree's
    raw state moves to `state/` beside the export instead of being deleted; when the export cannot be written at all,
    the state stays in `trees/<key>/`. The state is purged only when every entry was exported; nothing staged is deleted
    (RQ3). One notification and a log line; `status` shows an `Orphaned:` line per such directory, read by the client
    from the manifests, so it holds across restarts until the user deletes the directory. Nothing is ever uploaded from
    there. The cleanup is tracked so the share is not reopened under it and a stop waits for it, and
    `reset --orphan-trees` moves state kept in `trees/<key>/` to `orphaned/` (D118).
  - **Files stay readable while possible:** a share that lost the right stays in the mount with its staged files; only a
    gone share leaves it (D112: lookups ENOENT, open files EIO).
  - **Marker.** `pending_marker` under `[[roots]]` sets the engine's `sync.pending_marker` of that mount's trees; the
    profile's `sync.pending_marker` stays My Files'. A tree on another user's volume writes it without the device name.
    At the daemon's stop, after My Files' flush, the further trees of every mount drain concurrently, each with the flush
    logic of D076/D096 against the shared deadline (D118).
  - **Conflicts and markers of further trees** are logged and notified with the tree's name, and the markers show under
    the tree's line in `status`; path commands stay My Files' (D110). Markers are read only while the tree's gate is
    open (none in a viewer's share), at most 16 per pass, with one notification per tree and pass (D126).
  - **D076 in shares** (user, option (a)): an owner's PdMount reads `.pdmount` only in its My Files root, so it does not
    see a member's marker inside a folder it shared, where the folder is an ordinary subfolder. Every member with write
    access whose PdMount mounts the share reads every member's markers (D126). Option (b), the owner's daemon also
    reading `.pdmount` at the root of each folder it shares, is left as a later improvement.
  - **Tests.** `TARGET=share` in `tests/scenarios/lib.sh` runs a scenario in the editor share `pdmount-share` of a fake
    drive of its own, with profiles and mountpoints of its own; the verify modes drain or unmount the Shared root too;
    the A scenarios skip there (path commands), and the M scenarios read conflict kinds from the log. `x16.sh` covers
    the gate, the refusal, the role change, the revocation into `orphaned/` (local-only files included), EXDEV and the
    marker with a second daemon. `scripts/ci.sh` runs x16 and `TARGET=share` r1 g1 in its live step, and with `--full`
    r1 g1 n1 m1 m3 in every mode.
- **Alternatives:**
  - Plain automatic parks for a lost right: a close of a file still open would resume the entry and send a request the
    server refuses, once per change.
  - Reopening the gate when a refusal's listing still says `Editor`: a loop of refused requests against a server that
    disagrees with its own listing.
  - Applying the share's rules but the user's last, or ignoring `!` lines from a share: closes V-2 only; the owner still
    decides what of the member's stays local-only and so never reaches the share (V-1's malicious half).
  - An opt-in per root for the share's rules: a setting whose safe value is the default; nobody asked for it.
  - Moving the raw `trees/<key>/` into `orphaned/` every time: the user would get a store and sparse staging files, not
    their files; it is kept only when some content could not be exported.
  - Exporting every staged inode, clean ones included: a staging kept for a file already uploaded (a removal waiting for
    its store commit) would be exported and announced as a change.
  - Counting local-only folders: an empty local-only folder has no content to lose; folders come with the files exported
    into them.
  - Making `access`, `conflicts`, `queue` and `sync` take paths in further roots: a protocol change across many requests,
    and not needed for writing; left for later (the A scenarios on a share wait for it).
  - Draining further trees one after the other at the stop: the first tree with a large queue used the whole grace, and
    the others got neither uploads nor a marker.
- **Consequences:**
  - A refused change while the listing allows writing leaves the share read-only until a role change or the next mount.
  - A member's rules for a share are the profile's `~/.config/pdmount/<profile>.pdignore`, which applies in every tree;
    a share's team cannot keep build output local-only for its members through the share. The user guide says so.
  - A share's `/.pdignore` shows and syncs as an ordinary file; editing it changes nothing in any member's PdMount, nor
    in the owner's, whose My Files holds the shared folder as a subfolder (§7.7 reads only the root's file).
  - `orphaned/<share> (<time>)/` can hold local-only files: the notification counts them among the "changes".
  - `df` on the Shared mount shows the user's own quota; a full share shows only as ENOSPC (§7.8).
  - `hot_path_network_calls` and `pdmount stats` count My Files' engine only, so the scenarios' hot-path check in a share
    covers My Files.
  - A daemon killed with a Shared root mounted leaves that mount dead; `pdmount unmount --force <shared mountpoint>`
    removes it (the share harness does so in crash mode), and the root's next mount detaches it (D118, D127).
  - Real-account check (X9, with the user's D028 exception for `pdmount-test/` in an editor share): a small rsync and git
    run in the share; whether a write as a viewer is refused with code 2011 or HTTP 403 (the refusal path) or another
    code; that the role change shows at the next `DriveShareRefresh`; the uploads' signature address (the fork's
    `get_membership_address`) and the owner seeing the content and author in the official client; that a revoked share's
    queued changes land in `orphaned/`. The rules and local-only export need none: the change is local; x16 covers it on
    the fake.
- **Amended (claude, 2026-11-18, for M6.0.3 V-1, a fix the user chose):** the M6.0.3 review
  (`docs/security/2026-11-18-review/verification.md`, V-1, High; area4.md C4-1) found a third class of staged content the
  export missed: an uploaded file moved into a local-only folder and edited there. Its edit is staged but never queued
  (the planner has nothing to do inside a local-only folder, D121), and the node is not `local_only` because it has a
  remote, so the count was 0 and `trees/<key>/` was purged with the edit, or, with other changes queued, the export
  skipped it. The export no longer depends on why a staged file is not queued: `Engine::unqueued_staged` (replacing
  `local_only_staged`) lists every staged inode not in the journal whose node is an attached, not deleted file that is
  `local_only` or has content not uploaded (`content_pending`); `Engine::changes_to_keep` adds them to the queued and
  parked entries for `SharedRoot::remove`'s count, and `export_queued` exports the union with the journal's inodes, each
  once. The manifest keeps `local-only` for a file without a remote and lists one with a remote as `not-uploaded`. A
  staged file whose content the drive already has is still not exported (the alternative above). The planner is not
  changed (the review's third point, not adopted): such a file keeps its old remote place and its edits stay local
  (DESIGN §7.7). Tests: `engine/tests.rs` (`an_edit_in_a_local_only_folder_is_exported_as_not_uploaded`,
  `an_edit_in_a_local_only_folder_counts_as_a_change_to_keep`, `a_queued_staged_file_is_exported_once`), `x16.sh`.
- **Refs:** DESIGN.md §7.7, §11.2, §13.1, §14.5, §15.3 (X8, X16), App. B; docs/plans/m5.md M5.14; docs/user-guide.md;
  docs/security/2026-11-15-review/verification.md (V-1, V-2), area1.md (C1-1);
  docs/security/2026-11-18-review/verification.md (V-1), area4.md (C4-1); D019, D028, D061, D070, D076, D080, D096,
  D110, D112, D118, D121, D126; `crates/pdmount-core/src/engine/rights.rs`, `crates/pdmount-core/src/engine/orphan.rs`,
  `crates/pdmount-core/src/engine/ignore.rs`, `crates/pdmount/src/roots.rs`, `crates/pdmount/src/roots/shared.rs`,
  `tests/scenarios/x16.sh`.
  - Merged from: D114 (claude, 2026-11-15, accepted by user 2026-11-15; D076 in shares, option (a), decided by user
    2026-11-15), D124 (claude, 2026-11-16, fix chosen by the user 2026-11-15, accepted by user 2026-11-17).

## D115 — Photos' stored thumbnails: the 512 px WebP as PNG after PdMount's manifest check, three sizes, GLib's URIs
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-13; consolidated 2026-11-17
- **Context:** D081 decided that Photos' thumbnails go to `~/.cache/thumbnails` as PNG for the file manager, at prefetch
  priority, after the manifest check, with `photos.thumbnail_cache` to turn it off, assuming "JPEG, about 512 px". The
  M5.9 probe (`docs/plans/m5.md`, "M5.9", Outcome) found Proton's thumbnails are WebP, 512 px (about 26 KB) and 1920 px
  (about 200 KB). Left open for M5.13b: what verifies a thumbnail, which sizes, the exact URI, how finished work is
  skipped, the pacing, and the bounds on untrusted bytes. The SDK's `enumerate_thumbnails` checks nothing but that a
  thumbnail decrypts, as the official SDKs do: the JS SDK passes no verification keys ("We ignore verification for
  thumbnails", `cs/client/js/src/internal/download/cryptoService.ts`), and the C# `BlockDownloader` computes the SHA-256
  that `DownloadThumbnailAsync` drops. What can be checked is what the block path checks: a revision's manifest
  signature covers the SHA-256 of each encrypted thumbnail, then of each block (`sdk/node/download.rs`,
  `build_revision_manifest`; `sdk/node/file/block_map.rs`, `verify_block_listing`). The M5.8 security review (V-5, from
  C2-1) found that the decoder's dimension check did not bound memory: for an extended WebP (`VP8X`) `dimensions()` are
  the canvas, but `image-webp` 0.2.4 decodes the inner `VP8 ` frame, and an `ANMF` frame's, at the size the frame's own
  header declares (up to 16383 × 16383, about 0.4 GB of planes) before comparing it with the canvas, and
  `set_memory_limit` covers only ICCP/EXIF/XMP.
- **Decision:**
  - **Source** (amends D081): only Proton's 512 px WebP, the revision's type 1 thumbnail, is used. It is decoded, scaled
    down where a freedesktop size needs it, and written as PNG. The 1920 px preview is never fetched for the cache.
  - **Verification** (`Photos::thumbnail_ref`, `Photos::fetch_thumbnails`): the photo's revision is listed with its
    blocks (`get_revision_with_all_blocks`), and the listing's manifest signature verified with the keys `get_block_map`
    uses (the node key, or the signer's address keys); the reference is the listed type 1 thumbnail with its digest and
    size. The downloaded encrypted thumbnail's SHA-256 must be that digest before it is decrypted with the file's content
    key. Built in PdMount from the SDK's public parts (`verify_block_listing`, `FileOperations::get_secrets`, the
    thumbnail-blocks and storage API clients, an account client of the session for the address keys), without an SDK
    patch.
  - **Pacing:** background turns of the session's gate (D110; 500 ms spacing, D027), one queued at a time, so the
    thumbnails and the other trees' background work take turns in order: one turn per photo's listing, one per batch of
    at most 30 thumbnails for the request of their URLs and the downloads (8 at a time, as the SDK's
    `enumerate_thumbnails`). About two photos a second; the month opened last first, from the Photos tree's
    `ThumbnailHook::month_opened` (D113).
  - **Sizes:** `normal` 128 px, `large` 256 px, and `x-large` 512 px (thumbnail spec 0.9, which file managers ask for at
    large icon sizes): Proton's thumbnail scaled down to fit, aspect ratio kept, never scaled up; no `xx-large`.
  - **What the PNG says:** `Thumb::URI` is `file://` plus the photo's absolute path in the mount (the mountpoint as
    configured, `~/` expanded, symlinks not resolved), escaped as GLib's `g_filename_to_uri` escapes it, which is what
    file managers hash: every byte but ASCII letters, digits and `-._~!$&'()*+,:=@/` as upper-case `%XX`.
    `Thumb::MTime` is the capture time in seconds, the mtime the mount reports. Also `Thumb::Size`, `Software`, and
    `X-PdMount::Revision`, so that a photo replaced by a new revision with the same capture time gets a new thumbnail.
    The file name is the MD5 of the URI in lower-case hex, `.png`.
  - **Skipping:** a size whose file has the same URI and mtime (and size and revision, where it has them) is valid and
    kept, whoever wrote it; only missing sizes are written. In a session, photos done and photos without a usable
    thumbnail (none, refused, a failed check) are noted and not looked at again, for that revision; nothing is stored, so
    a new session reads the files' text chunks once per photo of a month it opens.
  - **Untrusted bytes:** at most 1 MiB encrypted (the listed size before the download, then the stream) and decrypted.
    Before decoding, PdMount walks the RIFF chunks itself (at most 1024, lengths checked against the buffer, nothing
    after the RIFF's end, no nesting below `ANMF`) and reads every frame's size from its `VP8 ` key frame or `VP8L`
    header. It refuses the thumbnail when a frame is over 1024 px a side or larger than the canvas (a still's frame must
    equal it, an animation frame must fit its rectangle), when all frames together have more than 1024 × 1024 pixels,
    when a chunk is malformed or truncated, or when the layout is not a simple `VP8 `/`VP8L` file, a `VP8X` still with
    one image, or a `VP8X` animation of `ANMF` frames.
    The decoder's size must then equal the checked canvas, itself at most 1024 px a side. The
    decoder's memory limit stays but bounds only metadata; the bound on pixels is the header walk's. Decoding and
    scaling run in a blocking task under `catch_unwind`. Any failure refuses that photo for the session, with a logged
    warning; nothing is written for it, and the photo is left to the file manager.
  - **Writes:** a temporary file of mode 0600 in the size's folder, then a rename; the folders are made with mode 0700.
  - **Config and wiring:** `photos.thumbnail_cache` (default `true`); `$XDG_CACHE_HOME/thumbnails`
    (`ProfilePaths::thumbnails_dir`). The fake gives each photo a 512 × 384 WebP of one colour;
    `pdmount fake photo add --thumbnail <w>x<h>|none|tampered|not-webp`.
- **Alternatives:**
  - Also fetching the 1920 px preview for `xx-large`: sharper large icons, about 8 times the bytes.
  - The SDK's `enumerate_thumbnails`: no check beyond decryption, so the server could show any picture for a photo.
  - An SDK patch keeping the thumbnails' digests in the `BlockMap`, or verifying in `enumerate_thumbnails`: one listing
    for both reads and thumbnails, but a fork change and push, which needs the user; possible later.
  - The digest from the node's active revision (`ActiveRevisionDto.thumbnails`), which `get_nodes` already has: no
    request more, but no signature covers it without the block digests.
  - `normal` and `large` only: fewer files, but a file manager at large icon sizes would open the originals.
  - A stored note of what is done: no file reads after a remount, but it goes stale when the cache is cleaned; the files
    say it already.
- **Consequences:**
  - One listing request per photo, which the official clients do not make; paced, only for opened months, and once per
    photo as long as its thumbnails stay in the cache. A month of 300 photos takes about two and a half minutes.
  - A photo without a thumbnail costs one listing per session in which its month is opened.
  - Icon sizes above 512 px are left to the file manager, which scales up or reads the original.
  - Thumbnails of deleted photos stay until the file manager's or the user's clean-up, as with any thumbnailer.
  - The URIs follow the mountpoint's path: a file manager that reaches the mount through another path (a symlink it
    resolves) finds none and reads the originals.
  - Real-account checks: a photo's revision listing and its manifest through the Photos drive client; a revision signed
    by an address (its keys); the thumbnail-blocks response; that a file manager shows the thumbnails without opening the
    originals.
- **Refs:** DESIGN.md §14.5, App. B; docs/plans/m5.md M5.9 (Outcome, item 6), M5.10, M5.11–M5.13;
  docs/security/2026-11-15-review/verification.md (V-5), area2.md (C2-1); D027, D081, D110, D113;
  `crates/pdmount-core/src/photos/thumbnails.rs`, `crates/pdmount-core/src/photos/thumbnails/frames.rs`,
  `crates/pdmount-backend/src/photos.rs`, `crates/pdmount-backend/src/proton.rs`; `sdk/node/file/mod.rs`
  (`enumerate_thumbnails`); freedesktop Thumbnail Managing Standard 0.9.
  - Merged from: D107 (user, 2026-11-13; its thumbnail rule, the polling and naming rules in D112), D115 (claude,
    2026-11-15, accepted by user 2026-11-15; amended by the M5.8 security review, V-5).

## D116 — Journal waits: trash waits on the child's entry, cycles move aside, waits apart from attempts, holds
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-15; consolidated 2026-11-17
- **Context:** The trash pre-check of a folder (§8.4) waits while a child folder deleted inside it is not trashed yet, or a
  child moved out locally has not moved remotely yet. It waited by failing as a transient error, with a back-off that
  doubled per look; a folder is never trashed in the batch that trashes its child, so level n of an `rm -rf` waited about
  2^n seconds, and pjdfstest's PATH_MAX trees (`dirgen_max`, about 30 levels) showed "waiting for the folders deleted
  inside it" for many minutes. Recording that wait made visible cycles the back-off had hidden: the planner broke only a
  swap of two names, so other nodes waiting for each other's places (a child moved onto its deleted parent's name,
  `mv d/a b; rmdir d; mv b d`; three names rotated; a folder created at the old name of a node moved into it,
  `mv d b; mkdir d; mv b d/b`) waited until the next local change, and for good when changes queued together (offline,
  after a stop, a slow server) met in the executor. The M5.8 security review
  (V-7) found that a move aside whose reply was lost was adopted as the node's local name. The M5 cross-task review found
  that a deleted folder whose child went into a local-only folder looped (its trash check gave the child an entry that
  left at once and woke the folder: two API calls about once a second, outside the gate of D027, until HTTP 429); that
  waits counted as failed attempts and undid a `retry`, force or change made meanwhile; that a hold (D114) missed entries
  made while it lasted and replaced other park reasons; and that a moved-aside folder showed in `queue` under its
  temporary name.
- **Decision:**
  - **A folder's trash waits on the child's entry.** The pre-check reports the wait with the inode it waits for
    (`TrashCheck::Wait`). The entry records that dependency like a blocked entry (`Journal::wait_on`): the child gets an
    entry if it has none, and the folder is planned again as soon as the child's entry finishes a step or leaves
    (`unblock`), so a deep tree goes one level per executor turn. `queue show` names what it waits for, the reason stays
    its last error, and `sync` of the folder forces the child too.
  - **A dependency made only by a wait does not wake when it leaves at once.** An entry that `block` or `wait_on` created
    and that neither changed nor ran a step since leaves without waking what waits for it: its node is as the waiting
    entry saw it. The waiting entry is then planned after its own back-off (a blocked one after 5 s, a folder's trash by
    its waits). A step's success, a replan, a dependency that had changes of its own leaving, and `queue drop` still wake
    at once.
  - **Waits are not attempts.** An entry counts its waits in a row apart from its failed attempts; the waits set the
    back-off of the next look (1 s to 5 min), since each look asks the server, and reset with a success, a local change
    or `retry`. A wait found by a step that ran while the entry changed, or was retried or forced, changes nothing: the
    entry is planned as that asked.
  - **A deleted folder whose child went into a local-only folder is kept.** The trash check counts such a child as one the
    local delete does not account for (`LocalDeleteRemoteChildren`), as for an unknown child: the folder is not trashed
    (its trash would take the file along, whose content may be only remote), comes back, and the server is not asked
    again. The file stays in its local-only folder (§7.7).
  - **Cycles are broken through `.pdmount-swap-<ino>`.** The planner follows what a blocked node waits for, by the tree:
    the folder it goes into while that has no link, else the node holding its target name remotely, up to a tombstone, a
    node that waits for nothing, or 4096 steps. If that leads back to the node and it has a remote place, it moves to
    `.pdmount-swap-<ino>` in its remote folder first. The swap of two is the shortest such cycle. Steps run one at a time
    and each plan sees the last step, so one node of a cycle moves aside, not all.
  - **A folder whose trash waits while a local node is placed at its remote name** moves to `.pdmount-swap-<ino>` in its
    remote folder first, then waits as before and is trashed under that name. The edge into a tombstone is always its name
    (a deleted folder's parent waits for it as a child, and that parent's own name is the way in), so this breaks every
    cycle through one.
  - A blocked entry that starts to wait for an entry which waits itself makes that entry look again at once, so the
    folder's trash does not sleep through its back-off while a node newly waits for its name.
  - **A move aside whose reply was lost** (a timeout, a 5xx after the commit, the SDK's resend of the rename with the old
    name hash answered with `NameConflict`, S-25; or a crash before the node's row was committed): a node found at its own
    `.pdmount-swap-<ino>` in the folder it is known in remotely is that move aside. Its remote state takes the temporary
    name, its local placement stays, the move aside counts as done and the plan goes on to the local name. Neither the
    journal's fresh look before a rename nor a listing adopts a node's own temporary name as its local name. A node found
    anywhere else is decided as for any remote change (§8.3; a move to the very target of ours is no conflict). The
    trash's move aside works the same way.
  - **A moved-aside tombstone keeps its name.** A tombstone keeps the name it had remotely before the swap (stored with its
    row, as for every tombstone), and `queue` and the export (`pdmount-orphaned.json`) show and find its entry at that path.
  - **Holds.** A hold (D114) is the journal's while it lasts: an entry made meanwhile is under it. An idle entry is parked
    with the hold's reason at once; an entry already parked keeps its reason; one whose step runs, or one made meanwhile,
    is planned as usual and parked with the hold's reason instead of starting a step. A local change lifts an automatic
    park but not the hold; lifting the hold retries only the entries parked by it.
  - The property test has `Pause` (no step starts until the next drain), so random changes queue up and meet in the
    executor, and paths three levels deep (`/d/a/<name>`).
- **Alternatives:**
  - Ordering the batch so that children are trashed first: the folder would still be checked before its child's trash
    call, unless each level got its own trash call, and the wait for a move out would stay.
  - Checking for deleted child folders locally in the planner (no server call): it needs an index by remote parent for
    tombstones; the server's listing is what the check must see anyway.
  - A shorter or flat back-off: the waits would still not follow the child, and every waiting folder would list itself
    again every few seconds.
  - The child moves out first under a temporary name: it covers the child and the grandchild, not a sibling's rename or a
    new folder in between, where the node waiting for the name is not the one the trash waits for.
  - Renaming the folder aside only when a cycle is proven: needs the children a tombstone waits for, which only a server
    listing tells; a name wanted locally is cheap to see.
  - Trashing the folder with the child in it and restoring the child: a restore is not atomic and a failure loses the
    child's place. Trashing a folder whose child went into a local-only folder along with the child: the child's content
    may be only remote, and goes when the trash is emptied.
  - Moving such a child out of the folder remotely first: it would show on other devices as a move nobody made, and needs
    a place the user never chose.
  - A journal-wide hold that parks new entries at once: a dependency with nothing to do would stay shown as held until
    the hold ends.
- **Consequences:**
  - A deep tree is trashed in about one executor turn per level. A folder whose child waits for long (offline, parked, a
    move that keeps failing) asks the server again only after its back-off.
  - One more rename per cycle. A folder deleted while something takes its name goes to the Proton trash as
    `.pdmount-swap-<ino>`, not under its old name; a restore from the trash brings it back under that name. An
    `rm -rf d; mkdir d` no longer waits for the old tree's trash before the new folder is created. `queue drop` of such a
    delete brings the folder back under the temporary name. The temporary name is not unique (V-18).
  - `rmdir` of a folder whose file was moved into a `.pdignore`d folder brings the folder back, with a
    `local_delete_remote_children` conflict; other devices keep seeing the file there.
  - A node blocked for good on a remote occupant of its name inside a local-only folder still waits (rechecks every 5 s,
    no API call); it is not resolved (open point).
  - Older tombstone rows have no name and show the remote name.
- **Refs:** DESIGN.md §7.7, §8.2, §8.3, §8.4, §14.5; D027, D114; `docs/security/2026-11-15-review/verification.md` (V-7,
  V-18); `crates/pdmount-core/src/journal.rs` (`Entry`, `done`, `trash_check`, `wait_on`, `Journal::block`,
  `waits_for_me`, `move_aside`, `name_wanted`, `moved_meanwhile`, `found_aside`, `hold_all`, `release_held`,
  `in_local_only_folder`), `engine/queue.rs` (`entry_path`), `vfs.rs` (`apply_listing_at`, `Tree::row`); tests:
  `journal.rs` (`a_dependency_that_leaves_at_once_…`, `waits_are_not_failed_attempts`, `a_wait_keeps_a_change_…`,
  `entries_made_after_a_hold_are_held`, `a_hold_keeps_other_park_reasons`, `an_entry_running_at_a_hold_…`),
  `engine/tests.rs` (`a_deep_tree_removed_locally_is_trashed_level_after_level`,
  `a_deep_rm_rf_cut_off_by_a_stop_is_trashed_after_the_restart`,
  `a_folder_whose_child_went_into_a_local_only_folder_is_kept`, `a_folder_moved_aside_keeps_its_path_in_the_queue`),
  `engine/tests/swap.rs` (a lost reply in a swap of two and a rotation of three: retried, after an event pass, after a
  restart), `engine/proptests.rs` (`regression_cases`, `cycles_of_nodes_waiting_for_each_other`, `Op::Pause`); the
  fake's `lose_rename_reply`.
  - Merged from: D116 (claude, 2026-11-15, accepted by user 2026-11-15), D117 (claude, 2026-11-15, accepted by user
    2026-11-15; amended 2026-11-16 by claude for V-7, a fix the user chose), D121 (claude, 2026-11-15, accepted by user
    2026-11-15).

## D117 — Cycles of nodes waiting for each other's places
- **Status:** merged into D116 (2026-11-17, D129)

## D118 — Further roots at the daemon's stop, after a crash and when a share goes: review fixes
- **Status:** merged into D110 (2026-11-17, D129)

## D119 — Photos and the backends after the M5 review: own timeline types, reads that end only at the end, user requests outside the gate, degraded is not absent
- **Status:** merged into D113 (2026-11-17, D129)

## D120 — The session gate, the bulk-read guard and the engine's tasks after the M5 review
- **Status:** merged into D110 (session gate, refresh task) and D111 (scan downloads and blocks) (2026-11-17, D129)

## D121 — Journal waits and holds after the M5 review: no wake loop, waits apart from attempts, holds that cover new entries
- **Status:** merged into D116 (2026-11-17, D129)

## D122 — M5's scope and exit: Computers out of scope, X10 covered by the existing tests
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-15; consolidated 2026-11-17
- **Context:** D078 and D080 put Computers into M5: read-only in M5.11, read-write in M5.14b. Neither could be built or
  checked: the test account has no device (M5.9's question 3), and M5.11 was skipped and M5.14 split for that reason.
  DESIGN §16 also lists X10 (open a folder of 2,000 images in a file manager on the fake with the network profile,
  thumbnails on and off, then the same in My Files) among M5's exit criteria; no script for it was written, and its two
  halves were built and tested separately in M5.10b and M5.13b. M5.8, the exit check, needed to know whether M5 waits for
  either.
- **Decision:**
  - **Computers are out of M5's scope.** M5.11 and M5.14b are dropped from M5 and get no milestone for now; their
    specification stays in `docs/plans/m5.md` for when a device exists on the test account. M5's exit criteria (DESIGN
    §16) lose Computers, X8's device part and X9's test device; `kind = "computers"` stays refused.
  - **X10 gets no scenario of its own.** It counts as covered by x17 (a month's thumbnails in every size, their
    `Thumb::URI` and `Thumb::MTime`, no rewrite of ones already there), `crates/pdmount-fuse/tests/bulk_read.rs` (a burst
    of opens on a mount becomes a scan with paced downloads) and the guard's unit tests (`engine/tests/scan.rs`,
    `scan.rs`, the scan tests in `cache/tests.rs` and `photos/tests/session.rs`).
- **Alternatives:**
  - Waiting for a device: blocks the M5 release on an account change with no date. Moving Computers to M6: the same
    block, one milestone later.
  - A scenario for X10 with a real file manager: needs a display, which the sandbox user lacks; one with a scripted
    stand-in would repeat what the tests above check.
- **Consequences:**
  - M5 exits with My Files, Shared-with-me (read-write where the role allows) and Photos (read-only). D080's write path for
    Computers is unbuilt; the tree, router and poller of D110 already allow a device's tree.
  - No end-to-end run of a file manager with the thumbnail cache on against one with it off; M5.9's question 6 (Thunar and
    tumbler on a fake mount) stays optional, for the user.
- **Refs:** D078, D079, D080, D081, D110, D111, D115; DESIGN.md RQ8, §14.5, §15.3 (X8, X9, X10), §16, Appendix B;
  `docs/plans/m5.md` (M5.9, M5.11–M5.14).
  - Merged from: D122 (user, 2026-11-15), D123 (user, 2026-11-15).

## D123 — X10 through the existing tests
- **Status:** merged into D122 (2026-11-17, D129)

## D124 — Shares take no rules from their own `/.pdignore`; a gone share's local-only files are exported
- **Status:** merged into D114 (2026-11-17, D129)

## D125 — Share display names stay with the share that had them
- **Status:** merged into D112 (2026-11-17, D129)

## D126 — Pending markers are read only in writable trees, at most 16 per pass, with one notification per tree and pass
- **Status:** merged into D096 (2026-11-17, D129)

## D127 — A live mount is never stale; profiles on one mountpoint are refused, and a mount names its profile
- **Status:** merged into D093 (2026-11-17, D129)

## D128 — A file removed remotely and written through a handle opened before comes back
- **Status:** accepted (user, 2026-11-17)
- **Decided by:** claude, accepted by user
- **Date:** 2026-11-16
- **Context:** the 10 000-case run of `two_devices_and_an_app_converge` (M5.8) lost content device A had acknowledged.
  The app trashed folder `/d`, which held A's clean file `/d/d`. A's event pass (its own folder creation inside `/d`
  failed, so the folder was resolved as vanished) kept `/d` for A's pending folder and removed the clean `/d/d`
  (§10.5, D040: clean descendants are removed locally). The removal came between the write's lookup of `/d/d` and the
  write itself, so the write went to the detached node: it succeeded, the content was readable through the inode, and
  the journal had nothing to do for a node that is in no folder. When the last reference went, the node was dropped
  and the content was gone from the drive and from the disk. The race needs the event to land in that window, so the
  replay failed in about 2 of 5 runs. Through FUSE the same happens to any process that holds a file open (or opens it
  through a dentry the kernel cached before the invalidation) when another device trashes the file or its folder or
  moves it where this tree cannot follow, and that writes afterwards: the write is acknowledged and lost, against RQ3.
- **Decision:**
  - A node that a listing or a resolution removes because of the remote (`Tree::remove_subtree`: trashed, moved away
    where it cannot follow, a clean node that lost its name) is marked `removed_remotely` (memory only, like the handles
    that keep it). Placing it anywhere clears the mark; `queue drop` clears it for what it removes.
  - A write or a truncate (also `O_TRUNC`) on such a detached node brings it back (`Tree::bring_back`) as a new local
    node, the rule "remote delete, local edit: resurrect" (§10.5) applied after the removal: its removed folders above
    it that are still in memory come back with it, each with only the chain to it; the topmost goes into the nearest
    attached folder under its old name, or its conflict name (§10.7) when a local or remote node holds that name, or
    into the root when its folder is no longer known. A `RemoteDeleteLocalEdit` record is written, and the journal
    creates the folders and uploads the file (its content from the staging, unmaterialized ranges from the old
    revision, as for a resurrected file).
  - A file removed locally (`unlink`, `queue drop`) does not come back: a write to it after the unlink is discarded,
    as POSIX has it.
- **Alternatives:**
  - Keeping a clean file that has open writable handles when its folder is removed remotely: it would undo the other
    device's delete for every file an editor merely holds open, and still lose a write through a handle opened just
    after the removal through a cached dentry.
  - Refusing the write (`ENOENT`, `ESTALE` or `EIO`): no content is lost, but a program writing to a file it holds open
    fails because of another device; the conflict rules keep both instead (§10.5).
  - Recording the path at the removal, to recreate folders the tree has dropped already: needs inode numbers and
    folder creations on the write's hot path; the kernel keeps the folders above an open file referenced, so the root
    fallback is rare.
- **Consequences:**
  - A program that keeps writing to a file another device deleted keeps its content on the drive, at its old place or
    a conflict name, with a conflict record; the other device sees the file come back.
  - A chmod or touch alone on such a file does not bring it back (no content is at stake).
  - The case of the property test is replayed by `a_write_into_a_folder_the_app_trashed_survives` (20 runs).
- **Refs:** DESIGN.md §9.3, §10.5; D040; `crates/pdmount-core/src/vfs.rs` (`Node::removed_remotely`, `remove_subtree`,
  `bring_back`), `engine/io.rs` (`write_local`, `truncate`, `brought_back`); tests: `engine/tests/brought_back.rs`,
  `engine/proptests.rs` (`a_write_into_a_folder_the_app_trashed_survives`).

## D129 — At a milestone's publication its decisions are consolidated
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-17
- **Context:** M5 added 37 entries (D091–D128), several with long chains of amendments (D102, D106, D110) and later entries
  that amend earlier ones of the same milestone. Reading the rule in force meant reading its whole trail. The milestone's
  103 commits become one commit for publication (D090), so the log was the only remaining record of that trail.
- **Decision:**
  - When a milestone is published, its commits are squashed into one commit `Mn: <title>` (D090) and its decisions are
    consolidated in that commit.
  - Consolidation folds each amendment into its entry, which then states the rule in force, with the reason for a change
    kept where it still explains the rule. Closely related entries of the milestone are merged into one surviving entry,
    whose Refs end with a "Merged from" line naming each original with who decided it and when.
  - A merged ID keeps a stub: its heading and `Status: merged into Dnnn`. IDs stay unique and are never reused; citations
    in DESIGN.md, TODO.md, the plans and the code keep resolving through the stubs and are not rewritten.
  - Only the milestone's own entries are consolidated. Earlier entries keep their text; their status lines keep naming the
    entries that amend them.
  - The rule of the log that entries are append-only holds between publications.
- **Alternatives:** Renumbering the merged decisions and rewriting about 1,700 citations: churn in code comments and
  plans for no gain in meaning. Consolidating the whole log at once: touches accepted M0–M4 entries that already read as
  current state. Folding amendments without merging: leaves 37 entries where fewer describe the same rules.
- **Consequences:**
  - The amendment trail of a milestone's decisions is gone from the repository once it is published, as its commits are.
    `docs/handoff-log.md` keeps the sessions' account of when and why each change was made.
  - M5: 37 entries became 20 surviving entries and 17 stubs. See the "Merged from" lines.
  - M6: 12 entries became 10 surviving entries and 2 stubs. See the "Merged from" lines.
  - Hashes of the milestone's commits cited in documents resolve nowhere once it is published, as with D090.
- **Refs:** docs/decisions.md (rules at the top); AGENTS.md "Release"; D090.

## D130 — An event page that keeps failing is given up for a refresh; a node under an undecryptable parent is degraded
- **Status:** accepted (user, 2026-11-19)
- **Decided by:** claude, accepted by user
- **Date:** 2026-11-18
- **Context:** The M6.0.3 security review (V-3, `docs/security/2026-11-18-review/verification.md`) found that one node
  whose parent folder cannot be decrypted failed the whole P13 batch (`get_fresh_nodes_metadata` resolved each link's
  parent key with `?`), so `get_nodes` failed for every link of the request. The poller retried a page that every tree
  failed with back-off and without limit (§9.2), and the stored cursor stayed before the page, so the tree stopped
  following remote changes for good, across restarts. A share member can cause this with a client of their own; it also
  happens without malice whenever a known node's parent becomes undecryptable. The user chose the proposed fix on
  2026-11-18.
- **Decision:**
  - **Fork (P13 amended):** a link whose parent key cannot be had because the parent, or a folder above it, does not
    decrypt is returned degraded ("Parent folder key is degraded") and the batch goes on; PdMount sees it as
    `NodeLookup::Degraded` (D113). A failed request or an API error still fails the call. The two are told apart by type
    (`UndecryptableNodeError`), not by message text.
  - **Poller:** a page that every tree fails to read or apply is counted by its cursor when the error is the page's
    (`BackendError::is_permanent`). At the third such failure the pass logs a warning naming the volume, takes a fresh
    cursor, refreshes every tree of the volume from it (§9.4) and goes on, as for a server's `refresh`. Transport
    failures, 429 and 5xx (`Transient`, `RateLimited`), `Offline`, `Unauthorized` and errors that are not the backend's
    neither count nor reset the count.
- **Alternatives:**
  - Skip only the failing page (cursor to its `next`) and refresh the trees: the same refresh, but a later page that names
    the same node fails three more times; a fresh cursor skips them all.
  - Give up after the first failure: a page error that a second try would not see (a node read in the middle of a move)
    would cost a full refresh.
  - Count transient failures too, or let them reset the count: either refreshes during an outage, or lets a broken page
    that alternates with 5xx answers stay for ever.
  - The fork fix alone: other page errors (a node that fails to decrypt by itself, R1's remainder) would still stall.
- **Consequences:**
  - A broken page costs three polls (about a minute and a half at 30 s) and a refresh of every tree of its volume; the
    changes between the old and the fresh cursor reach the trees through the refresh's listings. The cursor is stored
    once the refresh succeeds, so a restart before that meets the page again.
  - A folder listing with a child that fails to decrypt still fails through `NodeBatchLoader` (upstream code), and so does
    a refresh that lists it; that is `docs/sdk-parity.md` R1's remainder (P26), not covered here.
  - Tested by the fork's `a_link_under_a_degraded_parent_is_degraded_and_the_batch_goes_on`, the poller's
    `a_page_that_keeps_failing_is_given_up_for_a_refresh` and `transient_failures_do_not_give_a_page_up`, and E1's live
    step with `pdmount fake fault broken-nodes`.
- **Refs:** DESIGN.md §9.2, §9.4; docs/sdk-patches.md P13; docs/sdk-parity.md R1; D034, D035, D110, D113.

## D132 — Nodes that do not decrypt or verify: degraded children kept, unverified nodes refused or reported per root, `pdmount signatures`
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-19; consolidated 2026-11-20
- **Context:** Parity finding R1 (`docs/sdk-parity.md`): a node that failed to decrypt by itself (its passphrase, key,
  name, hash key or content key) was an error in the SDK's converter, so one such child failed the listing of its whole
  folder, and every event page and refresh that named it (D130 covered only a node under an undecryptable parent). The
  fork's P26 (M6.0.4.9) returns such a node degraded in folder listings, the trash listing and P13's batch, as the
  official SDKs do. PdMount's adapter then dropped degraded children from a listing, and the engine takes a known child
  missing from a listing for one removed remotely: it would delete the local entry (or, with local changes inside,
  upload it again), and the trash pre-check of a folder deleted locally would not see the child.
  Parity finding R8: the fork's P27 (M6.0.4.10) keeps signature verification failures of a node's name, key and content
  key on the node, as the official SDKs do, where before nothing reported them. PdMount needed to choose what to do
  with such a node; the official clients show it with a warning and still open it. The first proposal did the same and
  only logged it; the user chose instead to make such nodes visible and, on the user's own volumes, refused until
  accepted, of three options (only a mount flag `--accept-invalid-signatures`; commands `list`, `accept` and `delete`;
  a mode per root with `list` and `accept`): the third, without `delete`, and added `check`. M6.0.6 built it.
- **Decision:**
  - **Degraded nodes:**
    - `Backend::list_children_checked` returns `Listing { children, degraded }`: the children that were read, and the
      links of those the server lists but whose metadata cannot be decrypted. `list_children` keeps returning the
      readable ones; the default `list_children_checked` knows no degraded children; wrappers forward it.
    - A directory listing (`Engine::list_now`, and so every refresh) keeps a known child named degraded as it was:
      degraded is not absent (D119). An unknown degraded child is not shown (it has no name to show); the adapter logs
      it at WARN at each listing.
    - The trash pre-check of a folder deleted locally counts each degraded child as one the delete does not account
      for: the folder is kept (`LocalDeleteRemoteChildren`, §8) instead of trashing a child nobody here can read.
  - **Unverified signatures, mode per root:** `signatures = "refuse" | "warn"` in the profile config (My Files' only)
    and in each `[[roots]]` entry, with a default per root: `refuse` for My Files, Photos and a `test` root on the
    user's own volume (the signer is the user, with keys unlocked by the user's own password), `warn` for shared roots
    and a `test` root on another user's volume (other members' keys come from the server, and former members' deleted
    keys make harmless failures likely).
  - *Found* whenever the adapter decodes a node from the server (a folder listing, an event batch, a single fetch). The
    adapter logs it at WARN once per node and process (link and which signatures; at most 10 000 nodes remembered,
    then the set starts again). The tree keeps it in a `signatures` table of its store (schema 5) with the claimed
    signer, the parts that failed, the digest and the first-seen time, written in the same store write as the node's
    `remote` row and joined to it at load, so the tree's remote state carries the failures and the refusals need no
    lookup but a small map of accepted digests; a remote state the executor builds from its own change keeps the
    failures it had. The row goes when the node verifies or its remote state goes. A node decoded but not placed in
    the tree (an event of a folder never listed) is not recorded; it is found when its folder is listed.
  - *Digest:* one token per failed part, the first 16 hex digits of a SHA-256 over the part, its claimed signer and what
    the signature covers as PdMount sees it: the decrypted name for the name; the link for the key and the content key,
    which do not change for a node's life. The SDK does not give the signed packets or the signatures, so this is what an
    accept can be bound to without a fork change.
  - *Ids:* the first 8 hex digits of the BLAKE3 hash of the link: stable across remounts and trees, short to type; an id
    that names two nodes is refused rather than guessed.
  - *Refused node* (in `refuse` mode, until accepted): listed under its name, `stat` works; opening it (a folder's
    `opendir` too), renaming, moving and deleting it, and a change of its mode, size or mtime, answer EACCES, so tools
    report it and delete nothing elsewhere (hiding it would make `rsync --delete` from the mount remove it from a
    backup). Replacing it by a rename is a delete of it. Renames and moves are refused because PdMount signs a name it
    changes with the user's key, which would make a name nobody could verify look valid to every client. Nothing is
    created in, moved into or renamed within a folder whose key (or hash key) did not verify, since what is written
    there, the new name included, is encrypted to a key not proven to be the owner's; a folder whose name alone failed
    takes new entries.
  - *`pdmount signatures list [--json]`:* id, root, path (the name marked unverified when its own signature failed),
    claimed signer, failed parts, first seen. *`pdmount signatures accept <id>`:* the node is handled as verified on this
    device and profile while every failed part's token is among the accepted ones: a part that verifies later keeps the
    accept (PdMount's own rename signs the name, which then verifies); a new part, another claimed signer or another name
    asks again. The accept is stored with the found node and goes with it: a node that verifies, or whose remote state
    goes, is forgotten, and failing again later asks again. No `delete`: after an accept, `rm` works, and a delete by id
    would act on the server without the file being looked at.
  - *`pdmount signatures check [<path>]`* (added by the user): lists every folder under the path, or the whole mount,
    from the server and checks every node in it, through the tree's own listings (`Engine::list`), so what it finds is
    applied as any listing and the folders stay listed. Paced as a refresh (D027), on background turns. A path is in My
    Files (as other path commands, D110); without one, every tree of every mount, Photos by reading every photo's node
    again. One check runs in the daemon at a time; the command polls it each second, prints progress every 10 s, and at
    the end the folders and nodes checked and the unverified nodes found, which then appear in `signatures list`.
  - *Reported:* a desktop notification per tree at most every 10 minutes with the count of nodes newly found (counted
    when a batch's rows are persisted; the count of what came in between) and the command to run, never node names
    (they are unverified remote text); the tree's name in it is cleaned by `notify::clean_name` (D139). A `status`
    line `Signatures: N unverified, M refused`; the WARN log line.
  - *Limit:* a node is checked only when it is decoded: a folder never listed on this device, or a node unchanged since
    its listing, is not checked again until a refresh (DESIGN §9.4) or `check` lists it.
- **Alternatives:**
  - Keep dropping degraded children: a node that stops decrypting would be deleted locally at the next listing.
  - A `degraded` flag on `RemoteNode`: every consumer of a listing would have to filter it; a separate list keeps the
    readable children as they were.
  - Show an unknown degraded child under a placeholder name: no name hash or size to build a stable entry from, and
    nothing could be read from it.
  - Show and read every unverified node with a WARN only, as the official clients (the first proposal): not what the
    user chose for the user's own volumes, where the signer is the user; it stays the `warn` mode of shares.
  - Hide a refused node, or answer EIO: `rsync --delete` from the mount would remove it from a backup, and a key lookup
    that fails for a while would hide the author's files.
  - Only a mount flag `--accept-invalid-signatures`, or a `delete` command: not chosen by the user; a delete by id acts
    on the server without the file being looked at.
  - A `user.pdmount.*` xattr per node: more surface; `signatures list` names them.
  - A digest over the signatures themselves: needs a fork change to expose them; the name and signer cover the cases an
    accept should not survive.
  - One digest for all parts, accepted only when equal: PdMount's own rename of an accepted node would ask again.
  - Numeric ids per tree: they collide across trees and change with a reset.
  - `check` over the backend without the tree: it would find nodes the tree does not place, with nowhere to show them
    and nothing to refuse.
- **Consequences:**
  - A child that stops decrypting stays visible with its last known name and attributes; reading it fails at the block
    level as before. One that never decrypted is invisible on this device, as before P26.
  - A folder holding a degraded child cannot be deleted from this device (it comes back, with the conflict recorded).
  - Not covered: a create that finds its name taken looks for the occupant by name (`journal.rs`, the name is free
    again); a degraded occupant is not found, so the create is retried until the occupant is readable or gone.
  - A wrong verification rule in the fork would show as refused nodes in My Files and Photos, which `accept` recovers,
    and as warnings in shares; on the test account no node fails (0 of 3,720).
  - A server that swaps a node's key and its signature without changing the claimed signer is not asked about again
    after an accept; the content's own signatures (the manifest, P2, P17) still fail on read.
  - A store from before schema 5 has no found nodes until its nodes are decoded again (a listing, a refresh, `check`).
  - `check` makes every folder of the tree listed in memory and in the store, as browsing all of it would.
  - Tests: no scenario for degraded nodes (the fake marks a node degraded only in its own process, `set_degraded`); the
    fork's `a_listed_child_that_does_not_decrypt_is_degraded_and_the_listing_goes_on` and
    `a_fresh_link_that_does_not_decrypt_by_itself_is_degraded`, the tree's `a_degraded_child_stays_and_a_missing_one_goes`,
    the poller's `a_refresh_with_a_degraded_child_finishes_and_keeps_it` and the engine's
    `a_local_folder_delete_keeps_a_remote_child_that_does_not_decrypt`; the adapter's logging by
    `an_unverified_node_is_logged_once_and_shown`; the refusals, `list`, `accept` and `check` by X18 (`x18.sh`, with
    `pdmount fake unverified`).
- **Known gaps (accepted by the user, 2026-11-19; recommendation by claude):**
  - *An accept survives a later swap of the node's key or content key* that keeps the claimed signer: their digest
    covers the link and signer only. The content stays protected (a swapped content key fails the manifest, P2, P17,
    which the server cannot re-sign), so the exposure is the node's key, which children's names and keys are encrypted
    to. Recommendation: fix in M7, as a fork change that exposes a digest of the signed packets (a P27 amendment), with
    the upstream work; low priority while no node fails (0 of 3,720 on the test account). Fixed by D146 (M7.0.6;
    the writes bound to it too in M7.0.7b).
  - *A node seen only in an event of a folder never listed is found when the folder is listed.* No gap in protection:
    the node cannot be opened before its folder is listed, and that listing finds and refuses it; only `list`, `status`
    and the notification learn of it later. Recommendation: no fix.
  - *A full `check` lists every folder of the tree*, as browsing all of it would, and stays listed afterwards; on the
    real account it is a long-running test (D030). Recommendation: no fix; the pacing is a refresh's.
  - *If My Files' root folder fails, the whole mount is refused* (its `opendir`) until it is accepted; the CLI still
    works, so `signatures list` and `accept` recover it. Recommendation: no fix; one sentence in the user guide's
    section when it is next edited.
- **Refs:** DESIGN.md §3, §6.3, §8, §9.2, §13.2, §14.2, Appendix A, Appendix B, §15.3 (X18); docs/sdk-patches.md P26,
  P27; docs/sdk-parity.md R1, R8; docs/user-guide.md; D027, D030, D110, D113 (D119), D130, D139.
  - Merged from: D132 (claude, 2026-11-19, accepted by user 2026-11-19; the handling of unverified signatures amended
    by the user 2026-11-19, `check` added by the user), D134 (claude, 2026-11-19, accepted by user 2026-11-19, with its
    known gaps).

## D133 — Crypto time: signatures verified at server time, a bounded offset from the Drive API
- **Status:** accepted (user, 2026-11-19), with the known gaps below
- **Decided by:** claude (the design of the bounds, V-9, by the user in `docs/plans/m6.md`)
- **Date:** 2026-11-19
- **Context:** Security review findings V-8 and V-9 (`docs/security/2026-11-18-review/verification.md`). V-8: the fork
  dates keys and signatures at server time (the device clock plus the offset from the API's `Date`, P19) but verified
  them at the device clock, and rPGP refuses a signature dated after the verification time. On a device whose clock is
  slow, anything signed in its last seconds failed: a manifest with EIO, node metadata as an unverified author, which
  M6.0.6 refuses (D132). V-9: any answer of any client (API, block storage, Photos, public links) set the offset, without
  a bound; once verification takes server time, a wrong offset also makes fresh signatures fail or future-dated ones
  pass. The user added M6.0.7 (`docs/plans/m6.md`) with the design of the bounds; this entry records how both were
  built and the choices the plan left open.
- **Decision:**
  - Every signature verification in the fork takes `server_time::check_now()` (P29): manifests (P2, P17), the content
    key (P27), the decryptor behind names, passphrases, hash keys, extended attributes, share passphrases and names and
    URL passwords, and memberships (P24).
  - `proton-sdk-rs2` verifies address key tokens and has no server clock: it gets `crypto_time::set_source`, which
    `ProtonDriveClient` calls with the SDK's clock when it is built; before that, the device clock.
  - `proton-srp`'s modulus signature check stays at the device clock: a third-party crate without a date parameter,
    over a signature years old.
  - The offset comes only from answers to the Drive API's scheme, host and port (P19 amended): the Drive API client and
    the Photos API client (same host). Not from block storage, not from the public-link clients (the same host, but
    the account's own clients suffice and the plan excludes them), not from `create_client_with_timeout`, which has no
    host of its own.
  - The first offset after a start is adopted within a day (86 400 s) of the device clock, else refused with a WARN
    (once per refused value) and the device clock is used. Later, a change of more than 60 s waits for a second answer
    whose offset is within 2 s of it; until then the old offset stays, with a WARN per pending value; an answer that
    confirms nothing replaces the pending value, one that agrees with the current offset clears it. Changes from 2 to
    60 s are adopted at once, as before; P19's floor stays.
  - `doctor`'s clock line adds the SDK's offset: the running daemon's (`status` reply field `server_time_offset`), with
    a `WARN` when it is more than a minute from what doctor's own request measured (a change being held, or a wrong
    answer adopted); without a daemon, the offset the SDK adopts from doctor's own answer, or that it refuses it.
- **Alternatives:**
  - Verify at the device clock with a tolerance: rPGP has none, and a tolerance would also accept signatures dated
    ahead of the server.
  - Move the server clock into `proton-sdk-rs2`: a larger upstream change for one check of old signatures.
  - Bound every adopted offset to a day, not only the first: a device clock stepped wrongly by more than a day after
    the start could then not be corrected; the plan bounds the first only.
  - Confirm by the same answer's `x-pm-date` and `Date`: both come from one server answer, so they do not confirm each
    other.
  - A `status` line for the offset: `doctor` is where the clock is checked; `status --json` carries the field.
- **Consequences:**
  - The official clients verify at server time too (C# through its PGP library's process-wide time provider, JS
    through its CryptoProxy), so the fork now agrees with them; it still differs in which server time (P19's offset,
    bounded, where C# takes the latest `Date` seen without a bound).
  - A device more than a day off the server's clock signs and verifies at its own clock; when it is ahead, the API
    rejects its new keys, as before upstream's offset existed. The WARN in the log and `doctor` say so.
  - A real correction of more than a minute takes effect at the second answer after it; one answer's worth of keys
    and signatures is dated with the old offset.
  - Two agreeing wrong answers still move the offset after the start; `doctor` shows it.
  - PdMount's code only reads the offset (`pdmount-backend`'s `server_time_offset`, `observe_server_time` for
    `doctor`); V-8's EIO window closes with the pin move. On the fake backend the daemon adopts no offset, which the
    `ops` scenario checks in `doctor`'s line.
- **Known gaps (accepted by the user, 2026-11-19; recommendation by claude):**
  - *Two agreeing wrong answers move the offset after the start.* Only the Drive API host, over TLS, sets it, and that
    host is trusted for the time anyway; `doctor` shows the offset. Recommendation: no fix; reconsider if a wrong
    offset is ever seen.
  - *A device clock more than a day off signs and verifies at its own time,* and if it is ahead the API rejects its new
    keys. A misset clock; the WARN and `doctor` say so. Recommendation: no fix.
- **Refs:** DESIGN.md §6.3, §14.2; docs/sdk-patches.md P19, P29; docs/plans/m6.md M6.0.7; docs/security/2026-11-18-review/
  verification.md V-8, V-9.

## D134 — Unverified signatures: the choices D132 left open (M6.0.6)
- **Status:** merged into D132 (2026-11-20, D129)

## D135 — Large-file reads: block lists by range (M6.0.11)
- **Status:** accepted (user, 2026-11-19), with the manifest verified before the first byte and video thumbnails
  checked by decryption only
- **Decided by:** claude (block lists by range chosen by the user in `docs/plans/m6.md`)
- **Date:** 2026-11-19
- **Context:** the user's large phone video took minutes to appear from the Photos mount. The fake reproduced 1–12 s
  (the rate, not the size) and found, among other causes, that the adapter lists every block of a revision in pages of
  10 before its first byte (17 requests for 650 MiB, 126 for 4.9 GiB), again after the map's 10 min mid-read while its
  lock holds the file's other downloads, and that the thumbnail task lists every block of every video. The user chose
  "block lists by range" (`docs/plans/m6.md`, M6.0.11).
- **Decision:**
  - *Page size 20:* the official JS SDK's `BLOCKS_PAGE_SIZE` (`cs/client/js/src/internal/download/apiService.ts:7`),
    the larger of the official clients' (C# `RevisionReader.DefaultBlockPageSize` is 10). The API documents no maximum
    (`GetRevisionQueryParameters.PageSize`, `driveTypes.ts`); a page that answers fewer blocks than asked for, not past
    the end, is followed by a listing from the block read, so a capped server still finds every block.
  - *By range:* the layout comes from the node's claimed block sizes (fork P4), without a listing; a read lists its
    block's page only (fork P30 `get_block_page`), as the JS SDK's seekable stream lists one block at its index with
    offsets from the claimed block sizes (`fileDownloader.ts` `getSeekableStream`, `blockIndex.ts`). A file without
    claimed sizes, or an older revision, is listed whole as before, in pages of 20.
  - *Expiry per page:* a listed target is used for 10 min, then listed again with its page alone, under that page's
    lock; the verified hashes stay, so the new page needs no manifest, only the same hashes.
  - *The manifest still first:* the first read of a revision lists the other pages in order, one at a time, beside its
    own download, and gives its bytes only once the manifest verified (P30 `verify_listed_block_hashes`). S-4 (P17)
    stays closed: no byte of a block whose listed hash the manifest does not cover is ever given or cached.
  - *Thumbnails:* one request per photo, the first page without URLs (`NoBlockUrls`); its manifest is verified when that
    page is the whole listing (fewer than 20 blocks); a larger revision's thumbnail is checked by decryption, as the
    official clients check every thumbnail (`thumbnailDownloader.ts` checks no digest).
  - *Fork:* P30 on `0.5/feat/block-list-range` from `pdmount-0.5`: `get_block_page`, `check_block_page`,
    `verify_block_hashes`, `verify_listed_block_hashes`, `listed_block_sizes`; `get_block_map` unchanged.
  - *Fake:* the adapter's logic lives in `pdmount-backend/src/block_lists.rs`, which the fake uses too, a round trip
    per page listed, so the fake measures the adapter's listing.
  - *Photos readahead:* the Photos tree's reads get the engine's detector and readahead (`readahead.rs`), with the
    session's readahead permits (2, shared with every engine tree, D110), none for scan reads (D111), as the engine's.
  - *Readahead held until the pattern is known:* a handle's readahead starts once its reads in order (each starting
    where the one before ended) cross into the next block: 2 blocks ahead, 4 once they crossed two. Before, two adjacent
    reads started it, which the kernel's 128 KiB reads make at once, so blocks 1–2 competed with a player's jump to the
    index in the last block. A copy crosses its first boundary after one block; the crossing read starts the readahead
    before waiting for its own block, so the next block's download starts with it, not after.
- **Alternatives:**
  - Readahead after N bytes in order (1 MiB, say): a player's probe of the head can read that much before its jump;
    a block boundary is what readahead fetches by anyway.
  - The official clients' order, the manifest last: C# and JS write a download's blocks out and verify the manifest at
    the end (`RevisionReader.cs`, `fileDownloader.ts` `internalDownloadToStream`); the JS seekable stream never
    verifies it and skips the block hash too. For a mount this would give, and cache, bytes the manifest may later
    reject, reopening S-4; the gain is the listing's time on a large file's first read only.
  - The other pages in parallel: fewer seconds for a 4.9 GiB file's first read, but the official clients list pages
    one at a time, and the session's request rate is shared with first-party clients (`cs/README.md`).
  - The pages without URLs for the manifest (`NoBlockUrls`): cheaper for the server, but a sequential read then lists
    its pages a second time.
  - A video's thumbnail with its whole listing, as before: one request per 20 blocks per video in the background,
    which D115 (§14.5) meant to be one per photo.
- **Consequences:**
  - A revision's first read waits for max(its page and its download, the whole listing at one request per 20 blocks);
    later reads, and reads of a revision whose listing expired, wait for one page at most.
  - The verified hashes of up to 256 revisions stay in RAM (32 bytes per block).
  - A video's thumbnail is no longer tied to its revision by the manifest: a server could give the thumbnail of
    another revision of the same file (the same content key). It is a picture in the file manager's cache, not file
    content.
  - A copy waits for its second block without readahead (it is fetched by the read that crosses into it, with the
    readahead of the two after it); measured on the fake: `scripts/bench/read.sh` the same within noise.
  - Measured on the fake (80 ms, a 633 MiB 34 Mbit/s video, mpv): first frame at 20 MB/s 2.2–2.7 s before, 1.5–2.0 s
    after; at 5 MB/s 4.2–6.0 s, 3.4–4.0 s; at 2 MB/s, where the transfer dominates, within noise (7–9 s); 10 s of
    playback 0.4–1.2 s sooner at 20 and 5 MB/s; a 256 MiB copy from Photos 21.7 → 15.8 s at 20 MB/s.
  - Real account (2026-11-19): a ~633 MiB MP4 with its index at the end, uploaded to `pdmount-test/` and read from My
    Files, its blocks wiped and the daemon fresh before each run: every page of 20 answered 20 blocks, 73–400 ms per
    page; first frame (mpv) 1.5–4.0 s, median 2.6 (7 runs), against 2.4–7.3 s, median 4.5 (9 runs) on `10a4471`; 10 s of
    playback 12.3 s against 14.1 s; a full copy 43–44 s against 36–51 s; no 429. The test account's Photos holds no
    video, so neither a Photos video nor a video thumbnail of 20 blocks or more was checked; the three photos'
    thumbnails, made again, were byte-identical.
- **Refs:** DESIGN.md §5.3, §6.1, §14.5, §15.1; docs/sdk-patches.md P30; D115; S-4 (P17).

## D136 — `cache wipe` reaches every mount (M6.0.10)
- **Status:** accepted (user, 2026-11-20)
- **Decided by:** claude
- **Date:** 2026-11-19
- **Context:** the user asked for repeated cold-cache runs of the slow-video diagnosis. Photos and each share have a block cache of
  their own; `cache wipe` reached My Files' only (D110: path commands reach My Files only), so a Photos video stayed cached.
- **Decision:**
  - `cache wipe` without a path wipes the cache of every mounted tree: My Files, Photos, each share and test tree.
  - With a path, a relative one is My Files' (as every path command), and an absolute one is resolved by the mount it is in:
    My Files, a Photos mount (`<mount>/2024`, `<mount>/2024/06`, `<mount>/2024/06/<name>`: a year or month wipes every named
    photo below it), or a Shared mount (`<mount>/<share>/<path>`; the files folder, or a shared file below it, wipes the shared
    files' trees; the mount root wipes all its trees). A path outside every mount, or one that names nothing, is refused and
    nothing is wiped by it.
  - The reply names what each tree freed (the root as `signatures list` names it) and what is left of the profile's cache; the
    new fields are optional, so older peers parse it. Pinned and protected blocks stay, as before. `cache gc` stays My Files'
    (D110 amended).
- **Alternatives:** a `--all` flag instead of the no-path default: the no-path form wiped My Files only until now, and the user
  asked for every tree. A mount named by an option: the path says it already.
- **Consequences:** a relative path in a Photos or Shared mount is not taken from the shell's directory (relative paths stay My
  Files'); give an absolute one. A subfolder wipe reaches only the files the tree has listed, as it did in My Files. A
  daemon from before M6.0.10 answers the new client's absolute path with "no such file or directory" and wipes nothing
  (seen in the M6.0.11 real-account check); restart the daemon after an upgrade.
- **Refs:** DESIGN.md §14.2, §14.5, §15.3 (X19); D009, D110; docs/user-guide.md.

## D137 — A slow-download notification with the file's name (M6.4)
- **Status:** accepted
- **Decided by:** user (claude: the 5 s wait, the limits, the setting's name)
- **Date:** 2026-11-20
- **Context:** the user opened a ~650 MiB phone video from the Photos mount in a file manager and waited minutes with
  nothing on screen. M6.0.11 made the first frame sooner, but a large file on a slow link still takes as long as its
  blocks take. The question left open was whether a notification may show the file's name.
- **Decision:**
  - When a read the user waits for (not a scan read, D081, D111) has waited 5 s for a file's blocks, in any tree, a
    notification "PdMount: downloading" names the file (not its path) and its size, cleaned and escaped like every
    remote name (D070, D139).
  - At most one per file per 10 minutes and three per 30 s (`notify::Burst`), the rest summed in one, which counts as
    one of the three; closed when the wait ends, where the notification service supports it, and every one still open
    when the daemon stops.
  - `notify.downloads` in the `[notify]` table (Appendix B), default `true`; `false` turns it off: the daemon then does
    not subscribe, and the engine measures nothing. `notify.conflicts` and `notify.conflict_names` (D139) are in the
    same table.
  - Sent over D-Bus (D138), so the name is not in a process's arguments as it would be with `notify-send`.
- **Alternatives:** no name ("a file is downloading"): says too little when several files open; the name only when
  `notify.conflict_names` allows: ties two kinds of notification to one setting; a progress bar: the notification
  spec's `value` hint is not widely shown.
- **Consequences:** a file's name can appear on screen, and on a lock screen that shows notifications; set
  `notify.downloads = false` to avoid that. A thumbnailer or indexer reading files does not cause notifications.
- **Refs:** docs/plans/m6.md M6.4; DESIGN.md §6.4, §14.4, §15.3 (X20), Appendix B; D070, D077, D081, D111, D135, D138,
  D139; `crates/pdmount-core/src/slow.rs`, `crates/pdmount/src/downloads.rs`. Accepted by user 2026-11-20: the file's
  name shown, a setting to turn it off, on by default; the timing and limits proposed by claude.

## D138 — The notification client: zbus on a runtime of its own, handles, one stub for the tests (M6.1)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-20; consolidated 2026-11-20
- **Context:** D077 replaces `notify-send` with `org.freedesktop.Notifications` over zbus, so that actions, closing and
  `replaces_id` become possible (M6.2, M6.4) and no notification text appears in `/proc/<pid>/cmdline` (D071). The callers
  are synchronous and asynchronous, on short-lived runtimes (`bus.rs`'s blocking helpers run one call each). The M6.5
  security review (`docs/security/2026-11-20-review/verification.md`, V-4) found that capabilities asked once per
  connection outlive a change of the server behind the name.
- **Decision:**
  - One connection per bus address (the route of D102 amended: the attached bus or the process's own), checked as every bus
    connection is (the peer's uid, `bus::connect`), kept on a runtime of its own with one worker, made again after a
    failure (one retry when a send or a close fails on an old connection), and made outside the lock of the table of
    connections, so a bus that does not answer holds up no call on another. A call has the 2 s of `BUS_TIMEOUT`;
    `desktop_sent` at most 10 s in all, because a server that D-Bus starts at the first call needs time.
  - `GetCapabilities` once per connection and again after the service's `NameOwnerChanged` (another server, or one
    restarted with another configuration), so a server that reads markup never gets an unescaped body because an
    earlier one did not (V-4): buttons only with `actions`, the body escaped only with `body-markup`.
  - A notification is named by a `Handle` (bus and id), not an id alone: ids belong to one server, and the route can change
    between a send and a close. `subscribe()` is a broadcast of `ActionInvoked` and `NotificationClosed` for ids this
    process sent (a bounded set per connection).
  - `desktop` queues in order (bounded, the rest dropped) instead of one thread per message; the first failure is
    logged once at INFO, the following at debug level until one goes out.
  - `deliverable()` asks the bus whether the name is owned or activatable (as before, without the tool check); `doctor`
    gets a `notifications` line from the same question.
  - Tests: `pdmount fake notifications serve|invoke` (and the same module in unit tests) is a server on a private bus
    that logs every call as JSON and sends `ActionInvoked` or `NotificationClosed` on request; the scenarios use it
    through `lib.sh`, and D-Bus activation starts it in `x13`.
- **Alternatives:** a connection per call (a handshake each, no signals); the caller's runtime (a connection dies with a
  blocking helper's runtime); `notify-send` kept for the plain ones (two paths, names still in arguments); asking
  `GetCapabilities` before every send (one more call per notification, for a change that is rare).
- **Consequences:** a notification that is queued when the process exits may not be sent (`notify-send` outlived the
  daemon); the notices that matter at an exit (the flush's) are sent before the flush. The signals reach a listener only
  while the connection lives. No new crate or feature: `zbus` stays `default-features = false, features = ["tokio"]`
  (M5.1); the proxy and interface macros are in `zbus_macros`, already in the tree.
- **Refs:** docs/plans/m6.md M6.1; DESIGN.md §14.4, §15.3; docs/security/2026-11-20-review/verification.md V-4; D042,
  D071, D077, D091, D102, D106, D137, D139.
  - Merged from: D138 (claude, 2026-11-20, accepted by user 2026-11-20), D141 in part: capabilities asked again after
    an owner change (claude, 2026-11-20, from the M6.5 review, accepted by user 2026-11-20).

## D139 — Conflict notifications: one announcer per daemon, the text, Show with a fallback on the bus's error (M6.2)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-20; consolidated 2026-11-20
- **Context:** D077 asks for a notification per `open` conflict with the file's name, what happened and a **Show**
  action; the plan (M6.2) sets three per 30 s with the rest summed, `notify.conflicts` and `notify.conflict_names`.
  Before, each tree announced on its own: My Files "N new conflicts" at most every 30 s, each further tree one
  "conflict in <tree>" per conflict without a limit. The M6.5 security review of the notifications
  (`docs/security/2026-11-20-review/verification.md`, two areas, nothing above Low) found that **Show**'s fallback
  also ran on a bus that did not answer (V-6), that any process of the session could invoke **Show** without limit
  (V-9), that names could still hide or fake text (V-2, V-3), and that the `xdg-open` child inherited a `PATH` lookup
  in the working directory and `NOTIFY_SOCKET` (V-8); the rules below include their fixes.
- **Decision:**
  - **One announcer per daemon** (`conflict_notify.rs`): every tree's conflicts go through one task, so the limit is
    the profile's, not each tree's. Its limiter is `notify::Burst` (three of their own per 30 s; once one is held,
    later ones wait with it; the sum counts as one of the three), not `Coalescer`, which allows one per gap.
  - **Looked up when sent:** a conflict is announced only while it is `open` (`Engine::conflict_view`), so the text
    has the copy's current path and a conflict resolved in the meantime is not shown. Held ones are looked up again
    when the sum goes out; a sum of one becomes that conflict's own notification. Conflicts a lagging receiver missed
    are counted in the sum unseen.
  - **The text:** summary "PdMount: conflict"; body the file's path in its tree (the original name beside the copy;
    for `local_delete_remote_edit`, the file that came back), prefixed with the tree ("My Files: ", a share's name)
    when the profile has further roots, then one sentence per kind. `notify.rs` escapes the markup.
    `notify.conflict_names = false` leaves out the whole first line, the tree included (a share's name can say as much
    as a file's).
  - **One rule for names in notifications,** `notify::clean_name` (DESIGN.md §14.4), used by every notification that
    shows a name (conflicts, downloads D137, the unverified-signatures summary D132): a name from another device must
    not reorder, split or hide the text or read as a path (D070). It replaces with U+FFFD the control characters, the
    line and paragraph separators (U+2028, U+2029), the bidirectional formatting characters, the invisible characters
    of the device-name rule (`marker::is_hidden`) and further ones (U+034F, U+180B–U+180D), the tag characters and the
    supplementary variation selectors, the blanks that are letters (U+115F, U+1160, U+3164, U+FFA0, U+2800) and the
    slash look-alikes (U+2044, U+2215, U+29F8, U+FF0F); emoji's variation selectors (U+FE00–U+FE0F) stay.
  - **Show:** offered when the server has `actions` and a copy is in the tree. `ShowItems` on the bus the
    notification went to, through the user check of every bus connection, with 10 s for a file manager that D-Bus
    starts. Only when that bus answers the call with an error (no file manager, a failed activation; the answer came
    over the connection that passed the check) does `xdg-open <folder>` run, with that bus and the display of the last
    attach (D102; none once the attached bus was dropped). A connection that fails during the call, or no answer within
    the 10 s, opens nothing, and the bus is dropped if it no longer answers `GetId` (V-6: a logout's bus whose address
    another user may take; it also ends the double opening after a slow activation). A bus that cannot be reached or
    fails the check gets neither (logged at WARN): its address must not go to a program.
  - **The `xdg-open` child:** looked up in the absolute directories of `PATH` only, run in `/` and without
    `NOTIFY_SOCKET` (V-8), in a process group of its own, not waited for.
  - **Show acts once per notification:** the first `ActionInvoked` for it removes it from the open ones (V-9: any
    process of the session can send the signal; servers send it once). The announcer subscribes to the signals only
    while it has notifications with **Show** on screen (at most 64 remembered), and forgets one at its
    `NotificationClosed`.
  - **Notified:** a conflict counts as notified when the server took the notification that names or sums it
    (`conflict_notify::notified`), the point where D140 records `notified_at`.
- **Alternatives:** the limit per tree (several shares could each send three); the text at record time (a path from
  before the copy's rename, and conflicts resolved within the 30 s still shown); `xdg-open` only (it opens the folder
  without selecting the copy); `ShowFolders` (no selection either); waiting for `xdg-open` (some implementations run the
  file manager in the foreground); a re-check of the bus just before `xdg-open` (adds nothing after an error reply on
  the checked connection); `chdir("/")` for the whole daemon (would change how relative paths in commands resolve; the
  child alone is enough).
- **Consequences:**
  - A desktop without a file manager service and without `xdg-open` gets nothing from **Show** (logged at WARN). A
    **Show** clicked after the daemon restarted does nothing: the new daemon does not know the old ids. A click on
    **Show** while the desktop logs out or the file manager starts slowly opens nothing (the file manager, once
    started, shows the folder itself). A second click on the same notification's **Show** does nothing.
  - `xdg-open` and a file manager it starts are in a process group of their own, so a signal to the daemon's group does
    not end them; under systemd they stay in the service's cgroup, and a stop of the service (its default
    `KillMode=control-group`) ends them. `systemd-run --user --scope` would move them out; it is not used until it can
    be tested under systemd (review of M6, 2026-11-20).
  - Names with ZWJ emoji sequences show U+FFFD between the emoji, as device names already did.
  - Open for M7 or no fix (the user's choice): V-1 (a renamed share keeps its old name in its notifications), V-5
    (names that look like addresses become links on some servers), V-10, V-11 of the review.
- **Refs:** docs/plans/m6.md M6.2, M6.3; DESIGN.md §10.8, §14.4, §15.3 (X6), Appendix B;
  docs/security/2026-11-20-review/ (V-2, V-3, V-6, V-8, V-9); D070, D077, D102, D132, D137, D138, D140, D142.
  - Merged from: D139 (claude, 2026-11-20, accepted by user 2026-11-20), D141 in part: **Show**'s fallback, once per
    notification, `clean_name`, the `xdg-open` child (claude, 2026-11-20, from the M6.5 review, accepted by user
    2026-11-20).

## D140 — Conflicts missed while no desktop ran (M6.3)
- **Status:** accepted (user, 2026-11-20)
- **Decided by:** claude (the plan's M6.3; the choices below)
- **Date:** 2026-11-20
- **Context:** D077 wants a conflict recorded while nobody was logged in (or no notification service ran) to be shown
  later, once. M6.2 (D139) left the point where a conflict counts as notified, `conflict_notify::notified`.
- **Decision:**
  - **Store schema 6** (`store/0006.sql`): `conflicts.notified_at INTEGER NULL`, unix seconds. The migration marks every
    existing row notified (now), so nothing old pops up after the upgrade. `store_conflict` is an upsert that writes
    `notified_at` only for a new row (the plain `INSERT OR REPLACE` would unmark a conflict whenever its other copy
    turned up); `store_notified` sets it, once. The engine queues its conflict writes under the registry's lock
    (`record_conflict`, `set_conflict_other`, `mark_conflicts_notified`: queueing is below every lock), so a mark is
    never queued before the row it marks.
  - **Marked** when the `Notify` call was answered, for the conflict's own notification and for the ones a summary
    names. A write that is lost to a crash within the commit window shows the conflict once more at the next start:
    at most once is the rule for a clean run, not a guarantee against `kill -9`.
  - **Shown when a service is there.** `notify_watch.rs` runs a task per daemon: it watches the bus notifications are
    routed to (the attached bus, else the process's own; with neither owning the name, whichever exists, so a server that
    starts later is seen) for `NameOwnerChanged` of `org.freedesktop.Notifications` with a new owner, and runs a callback at
    the start when the name is owned or activatable, and at each new owner. The bus is chosen again every 60 s and at once
    after an attach or a drop (`bus::attach_changes`, a generation every watcher sees); a daemon with no reachable bus tries to connect every 60 s (one
    cached lookup, debug-level log only). The announcer then takes the `open`, unshown conflicts of every followed tree
    (each from its own store, `Engine::unnotified_conflicts`): a tree followed while a service is up does the same at
    once. A conflict resolved meanwhile is not shown (`Tree::pending`: open and unshown at its turn).
  - **How many:** up to three go out on their own (each with **Show**, its text as a live one); more than three, one
    notification "PdMount: conflicts" with "N conflicts were recorded while no desktop was listening; see `pdmount
    conflicts list`" at once, counted as one of the window's three (with the window full, they are held for its "N more
    conflicts"). Not "3 now and the rest after 30 s", which would make a user who comes back to five conflicts wait half
    a minute for the fourth.
  - **A send the server did not take does not use up the window** (`Burst::retract`): conflicts that arrive while no
    service runs are tried, fail, and wait, unmarked, for the catch-up instead of filling the window and being summed
    later. **It is tried again** 60 s later, whether or not the service is seen to restart (a timeout or an error while it
    runs sends no `NameOwnerChanged`): the retry takes every followed tree's unshown conflicts as an appearance does; a sum
    that failed keeps its held conflicts and its count of missed ones for the next try (review of M6, 2026-11-20).
  - **`notify.conflicts = false`:** nothing is sent, and the conflicts are marked notified without a notification, at the
    start, as they are recorded, and when a lagging receiver missed some (every followed tree's unshown ones). The plan said "nothing is marked", but also that turning the setting on later must
    show nothing old; the two cannot both hold, and the second is what a user who turned them off expects (a
    notification weeks later about a conflict they chose not to hear of is noise). The conflicts stay in `conflicts
    list` and `status`. With the setting off no watcher runs.
- **Alternatives:** a timestamp compared with the daemon's start (misses a conflict made while the daemon ran without a
  service, and shows one twice after a restart); a `notified` boolean (no time to look at when debugging); showing the
  missed ones as three plus a delayed sum; leaving the unmarked ones pending forever with the setting off (they all
  appear on the day it is turned on).
- **Consequences:** a downgrade to a binary that knows schema 5 refuses the database (the existing rule, `reset
  --keep-login`). A service that is started and stopped repeatedly shows nothing twice. A conflict counted unseen by a
  lagging receiver (D139) is shown, on its own, at the next start or appearance, since it was never marked.
- **Refs:** docs/plans/m6.md M6.3; DESIGN.md §10.8, §13.2, §15.3 (X6); D077, D102, D105, D138, D139. Accepted by user
  2026-11-20; on the `notify.conflicts = false` choice the user noted that old conflicts not notified after the setting
  is turned on again is acceptable, since `pdmount conflicts list` shows them.

## D141 — The M6 notifications after their security review (M6.5)
- **Status:** merged into D138 (capabilities), D139 (**Show**, `clean_name`, `xdg-open`) and D142 (X21) (2026-11-20, D129)

## D142 — M6's checks by hand on GNOME and KDE (X21): defined, not run for M6 (risk accepted)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-20; consolidated 2026-11-20
- **Context:** M6's exit criteria (§16) include X21, the notification checks by hand on GNOME and KDE. The user cannot
  install a test build on those desktops.
- **Decision:**
  - X21 is the check by hand on the user's desktops, GNOME and KDE: run by the user with `scripts/repro/m6-desktop.sh`
    on a fake drive (a test build, the daemon started from a terminal of the desktop session; checklist in
    `docs/plans/m6.md`, "Running the M6 checks"). The script's steps are tested without a desktop
    (`tests/scenarios/m6desktop.sh`).
  - X21 is not run for M6; the user accepts the risk. M6's exit rests on the automated checks: X6, X20 and the test of
    `scripts/repro/m6-desktop.sh`, against the stub notification server, file manager and `xdg-open` on private buses,
    plus the security review (2026-11-20). The script and its checklist stay for a later check.
- **Alternatives:** wait with the M6 release until a desktop is available (not possible now); run X21 on another
  desktop (none named).
- **Consequences:** not seen on a real desktop: how GNOME Shell and Plasma show the text (the two lines, escaping, how
  long a notification stays), **Show** through Files or Dolphin (`FileManager1.ShowItems`, the copy selected), a missed
  conflict at a real login, and V-5 (names that look like addresses become links), whose fix needs a desktop to choose.
  A desktop that differs from the stubs may show a notification badly or open nothing on **Show**; a conflict is still
  listed by `pdmount conflicts list` and `status` (D140).
- **Refs:** DESIGN.md §15.3 (X21), §16; docs/plans/m6.md, "Running the M6 checks"; docs/security/2026-11-20-review/;
  D139, D140.
  - Merged from: D142 (user, 2026-11-20), D141 in part: X21 as the checks by hand and the test of its script (claude,
    2026-11-20, accepted by user 2026-11-20).

## D143 — Orchestration profile and task specification for multi-task runs
- **Status:** accepted (user, 2026-12-05)
- **Decided by:** claude
- **Date:** 2026-12-05
- **Context:** Multi-task runs follow `docs/multi-task-runs.md` (D098). The user generalized that procedure into
  Claude Code skills kept outside this repository (`orchestrate`, `init-orchestration`): the procedure in the skill, a
  project's settings in an orchestration profile. The skill checks each task in scope against a task specification
  before an agent is briefed. PdMount's plans so far gave ID, title, model, dependencies and the specification text, but
  not acceptance criteria, areas touched, size or whether a decision may be needed; those lived in the prose or in the
  orchestrator's head. Plans also used "(user)" both for tasks the user asked for and for tasks the user runs.
- **Decision:**
  - `docs/orchestration.md` is PdMount's orchestration profile: the settings for multi-task runs, pointing to
    `docs/multi-task-runs.md`, which stays the procedure and overrides the skill where they differ. D098 is unchanged.
  - Every new or changed plan task meets the task specification T1–T9 in that file. Acceptance, areas touched, size,
    marks and whether a decision may be needed go in a Fields block at the top of the task's plan section (user,
    2026-12-05).
  - A task the user runs or gates is marked **user-run**, with what the user does; "(user)" only means requested or
    decided by the user (user, 2026-12-05).
  - Plans written before this decision are dated records and are not rewritten; the orchestrator fills their gaps per
    run, with the user's approval, in the plan.
- **Alternatives:** Extra columns in the task table (rejected by the user: acceptance and areas are too long for a
  table cell). No decision entry, the profile only (rejected by the user).
- **Consequences:** Planning a task takes a few more lines. An orchestrated run leaves out a task whose required fields
  are still missing after one question round. AGENTS.md has a rule and a document-map line for the profile.
- **Refs:** `docs/orchestration.md`; `docs/multi-task-runs.md`; AGENTS.md, Rules; D098, D084. Accepted by user 2026-12-05.

## D144 — Extended-attribute signatures count (parity U8)
- **Status:** accepted (user, 2026-12-05; the fix chosen as "Fix U8 as suggested", the details accepted after)
- **Decided by:** claude
- **Date:** 2026-12-05
- **Context:** M7.0.3's U8 (`docs/sdk-parity.md`): at `cs/v0.34.0` both official SDKs keep a failed signature of a
  node's extended attributes on the node: a file's revision attributes give its content author, a folder's go into the
  node author, and the content key's signature also goes into the node author. The fork (P27) only logged a failure of
  the extended attributes, so D132 neither listed nor refused such a node, and PdMount served its mtime and size as
  given. The content itself is checked against the manifest (P17), so what a forger could change unseen is metadata.
- **Decision:**
  - Fork: P27 amended to the official SDKs' behaviour (M7.0.4a, `docs/sdk-patches.md` P27).
  - PdMount: the part `content-key` becomes `content`: a file's active revision whose extended attributes did not
    verify against the revision's signer. `key` also covers the content key and a folder's extended attributes. The
    `content` digest covers the link and the active revision id, so an accept holds for one revision; the others stay
    as D132 says.
  - D132's refusal and listing apply unchanged to the wider set. No store migration: the part bit stays; a stored row
    refuses until the node is decoded again; an accept of an old `content-key` failure asks again.
- **Alternatives:**
  - A fourth part for the extended attributes, keeping `content-key`: departs from what the SDK reports (the content
    key's failure is in `author`), so the fork would need fields the official SDKs do not have.
  - The `content` digest over the link only: an accept would cover every later revision's attributes, forged or not.
  - A store migration rewriting old rows: nothing to migrate on the real account (P27's check found no unverified node),
    and a row is rewritten at the next decode anyway.
- **Consequences:** more nodes can be refused in My Files and Photos, for example files whose extended attributes a
  client signed with a key the server no longer lists. P27's real-account check should be repeated before the pin
  moves. `fake unverified --part` takes `content`.
- **Refs:** `docs/sdk-parity.md` U8; `docs/sdk-patches.md` P27; D132; `docs/plans/m7.md`, M7.0.4. Accepted by user 2026-12-05.

## D145 — Encrypted block bodies bounded at 8 MiB (security review V-11)
- **Status:** accepted (user, 2026-12-15)
- **Decided by:** claude (the cap's value and its form, a fixed value rather than a config key, chosen by the user on
  2026-12-15)
- **Date:** 2026-12-15
- **Context:** security review M6.0.3, V-11 (`docs/security/2026-11-18-review/verification.md`): the fork read a block's
  encrypted body whole into memory before its hash check (`block/download.rs:79`, `node/download.rs:387` at `5cc72a7`),
  and the thumbnail downloads did the same, so a server, or anyone in the middle with a valid certificate, could make
  the client hold any amount. The largest block the storage accepts was not tested. Every official client writes
  4 MiB plaintext blocks (C# `RevisionWriter.DefaultBlockSize`, `cs/v0.34.0`), and encryption adds well under 1 %.
- **Decision:**
  - The fork reads a storage blob's body (a block's or a thumbnail's that it downloads) up to
    `MAX_ENCRYPTED_BLOCK_SIZE`, 8 MiB (8 388 608 bytes), a constant: the fork's limit. A `Content-Length` above it
    fails before the body is read; a body is read as a stream into a buffer that stops at the cap, so a chunked body
    fails as soon as it crosses it. PdMount's own Photos thumbnail reader (`download_thumbnail`, `proton.rs`) has a
    lower cap of its own, `MAX_THUMBNAIL_BYTES`, 1 MiB, encrypted or decrypted.
  - The failure is a `DataIntegrityException` naming the block index (or "a thumbnail") and the cap, without the URL
    or the token (P16). It is not retried, by the fork or by PdMount: another fetch of the same target gets the same
    answer. PdMount maps it to `Integrity` (EIO, the block not cached, logged at ERROR) without a code change.
  - Implementation: fork P2 amended (`docs/sdk-patches.md`, P2, M7.0.5).
  - The body of a storage error (an answer that is not a success, on download and upload) is read up to 64 KiB and
    cut there (P2 amended again, M7.0.7a, review finding 2): before, it was read whole, and a retryable 5xx up to five
    times.
- **Alternatives:**
  - A config key: no known server or client writes larger blocks, so nobody would set it, and a wrong value either
    reopens the gap or breaks reads; the constant can change with a fork commit if Proton ever writes larger blocks.
  - 16 MiB: doubles what a hostile server can make each block in flight hold (several are in flight at once:
    downloads in parallel and readahead, DESIGN §4, §6), and reads no real block that 8 MiB does not.
  - The listed block size: the block listing (`BlockDto`) carries no size, and the block sizes in a revision's extended
    attributes are the uploader's claim and optional; a cap per block from them adds code and a failure
    mode of its own for little gain over a fixed bound at twice the largest block.
- **Consequences:** memory held per block download is bounded at 8 MiB plus one network chunk. A block over 8 MiB,
  should Proton ever write one, is unreadable (EIO) until the constant changes. The hash mismatch's one retry (P2,
  M6.0.4.12) is unchanged; the fork now handles it where the hash is checked, not by its error type.
- **Refs:** `docs/security/2026-11-18-review/verification.md` V-11; `docs/sdk-patches.md` P2; `docs/plans/m7.md`,
  M7.0.5; DESIGN.md §6.3.

## D146 — D132's key-swap gap closed: an accept of `key` bound to the key material
- **Status:** accepted (user, 2026-12-15)
- **Decided by:** claude (the scope, all of the node's key material, and the encrypted passphrase left out for moves,
  chosen by the user on 2026-12-15)
- **Date:** 2026-12-15; amended 2026-12-15 (M7.0.7b, the write side; the review of M7.0.5 and M7.0.6, findings 1,
  3, 4 and 5, all chosen for fixing by the user, finding 4 as a known gap); amended 2026-12-15 (M7.0.7c: the user's
  answers to M7.0.7b's open questions, an accept that retries the writes it refused and the notification's wording)
- **Context:** D132's first known gap (from D134): the `key` part's digest covered the link and the claimed signer only,
  so an accept survived a server that swapped a node's key or a file's content key, with new signatures, under the same
  claimed signer. The node key is what children's names and keys are encrypted to. The fork had no way to tell; P27's
  amendment in M7.0.6a gives every decoded node `key_material_digest` (`node::KeyMaterialDigest`, 32 bytes, hex through
  `Display`/`to_hex()`): a SHA-256, in a fixed length-prefixed layout, of the link's key material as the API sent it,
  before anything is decrypted (`docs/sdk-patches.md` P27, "Amended again (M7.0.6a)").
- **Decision:**
  - The `key` token is SHA-256 over `pdmount-signature-1`, `key`, the claimed signer, the link and the 64 hex digits of
    the node's `key_material_digest`, each followed by a zero byte; its first 16 hex digits after `key:` as before. So
    an accept of `key` holds for that key material only: a swap of the node key, the passphrase's signature or
    signature email, a file's content key packet or its signature, or a folder's hash key or extended attributes asks
    again, even under the same signer. The `name` and `content` tokens are unchanged.
  - Scope (user, 2026-12-15): all of the link's key material the fork hashes; the encrypted node passphrase is left
    out, because a move re-encrypts it to the new parent's key, and a passphrase changed alone no longer unlocks the
    node key, so the node does not decrypt (P26) and there is nothing to accept.
  - *All-zero digest:* the fork gives all zeros only for a node it did not build from a link or a creation request (a
    test literal, or an entity cache entry written before the field existed). It is hashed as it is, like any other
    value, not treated as absent with the token of the old form. PdMount's conversions all read the link fresh (folder
    listings, P13's batch, the My Files root through a fresh fetch; the one cached `get_node`, for a revision's block
    sizes, is not converted), so none is expected; if one came, an accept bound to it covers no real key material and
    an accept bound to real key material does not cover it: the node is asked about again, never let through on
    unknown key material. The old form for it would have let an accept from before D146 cover a node whose key material
    is unknown.
  - No store migration: the part bits and the token's form stay. A stored row keeps its digest until the node is
    decoded again; an accept of the old `key:` form covers its stored row and asks again once the node is decoded
    with the same failure.
  - The fake gets the same model: each node has a key generation, and its digest of the key material is a SHA-256 over
    a domain, the link, the kind and that generation; `FakeBackend::rekey` and `pdmount fake unverified --rekey --path
    <path>|--photo <name> <dir>` swap it, keeping the marks and signers, with an `UpdateMetadata` event. A rename, a
    move or a new revision leaves it as it is.
  - *Amended (M7.0.7b): writes bound to the key material.* The `key` token bound only the accept: the SDK encrypts to
    keys it decodes itself, and on a secrets-cache miss it decoded the link fresh without PdMount seeing it, so a server
    that swapped an accepted folder's key or a file's content key without an event got the next create or revision
    encrypted to the swapped key (review finding 1). Now:
    - *Where the digests live:* `RemoteNode::key_material` (`KeyMaterial`, opaque to the core: the fork's
      `key_material_digest` in hex, all zeros as `None`; the fake's own digest) and the tree's
      `RemoteState::key_material`, from the node's last decode (a listing, an event's node, `check`, a fresh decode
      after a write). The store keeps it in the `remote` row's new `key_material` column (schema 7, an `ALTER TABLE ...
      ADD COLUMN`, no rewrite), so it holds across a restart. A row from before schema 7 has none until the node is
      decoded again; a folder or file made here has none until its event's echo, which fills it in without a listing
      (or the next listing of its folder). A node without one is not checked; the fork then reads its secrets as
      before.
    - *The write check:* every write the executor sends passes what the tree knows of the nodes it encrypts to
      (`KnownKeys`, through the `_with_keys` form of `upload_new`, `upload_revision`, `create_folder` and `rename`, which
      every backend and wrapper implements; the plain form expects nothing): a new file's or folder's parent, a
      revision's file, a rename's or move's node and the folder it ends up in, a move aside's node and folder, and the
      pending marker's folder and file. The adapter makes one checked clone of the fork client per write
      (`with_expected_key_material`, P27 amended a third time, M7.0.7a), maps the fork's `KeyMaterialChanged` to
      `BackendError::KeyMaterialChanged { node, fresh }` and decodes the node again (P13's fresh batch) for `fresh`;
      the fake checks the same nodes and answers the same way. The tree's refusal (D132) is asked before each write,
      so a change queued before its node or folder was refused is not sent either.
    - *On a changed key material:* nothing was sent. The fresh node gives the tree its key material and failures,
      through its row, as a listing would (the `signatures` table, the counts and the notification follow); the write
      then fails with EACCES if the tree now refuses that node (in `refuse` mode: a parent whose `key` part, or the
      changed node whose any part, is not covered by an accept), or else is sent once more with the new key material.
      A second change, or a node that could not be read again, fails the step as an error that is neither retryable
      nor unreachable: it backs off and parks after the usual attempts. A refused write is parked with its reason, and
      the node's next `close` or `fsync` answers EACCES; an accept of the node that refused it (M7.0.7c, below),
      `queue retry`, a new change or the next mount sends it.
    - *Refused again, warned (review finding 3):* a node whose accept covered its failures and no longer does (other
      key material, a new part, another signer) is counted with the newly found nodes of the notification and logged
      at WARN once, with its link and what changed: "key material or its signer changed since the accept", "`<part>`
      changed since the accept" or "`<part>` failed since the accept" (`Signatures::observe`). Before, only nodes not
      found before were counted.
  - *Amended (M7.0.7c): an accept retries the writes it refused; the notification's wording* (user, 2026-12-15, the
    answers to M7.0.7b's open questions):
    - *The retry:* a write the tree refuses carries the link of the node that refused it (`WriteRefused { reason, link
      }`, the first of the write's nodes that refuses); the executor parks the entry with that link
      (`UploadError::Refused`, `Journal::park_refused`, the entry's `refused_by`). `pdmount signatures accept <id>`,
      after storing and noting the accept, retries the entries parked for that link (`Journal::retry_refused_by`):
      the same as `queue retry` for them (park, attempts and back-off cleared, forced); other parked entries stay
      parked. It also clears the EACCES the refusal left for those files' next `close` or `fsync` (user,
      2026-12-15): the refusal it reported no longer holds, and an application that closes the file after the
      accept would otherwise be told its write failed although it is sent. It is cleared before the retry, so a step
      refused again (by a second node) sets it anew. `queue retry` alone keeps it, as before. The command prints how many ("N changes parked because of its signatures are sent again"; the reply's
      `retried`, 0 from an older daemon). The link goes with the park: a new park (another reason, `queue park`, a
      hold under which the entry is parked with the hold's reason), a change or a retry drops it, so the accept
      touches only entries parked by its node's refusal now. An entry refused by two nodes is parked with the first;
      its accept retries it and the second parks it again with its own link. A step refused while an accept runs
      parks and then asks the tree again: when the node no longer refuses, it retries the entry itself, so an accept
      between the refusal and the park leaves nothing behind (and lifts its EACCES the same way).
    - *Kept in memory, with the park:* parked state lives in the journal's memory (§8.2) and every parked entry is
      retried at the next mount, so after a restart there is nothing parked to bind; the entry's next step finds the
      refusal again, if it still holds, and parks with the link again. No store change.
    - *The notification's text:* "N files or folders newly found with signatures that do not verify, or no longer
      covered by their accept; see `pdmount signatures list`" (one: "1 file or folder … by its accept"), the same
      count as before (newly found and refused again), still without names. It does not say "refused": in `warn`
      mode the nodes counted are reported, not refused.
  - Implementation: `Unverified::of` takes the key material's hex (`crates/pdmount-backend/src/lib.rs`), the adapter
    passes `key_material_digest.to_hex()` (`proton.rs`, `unverified_of`), the fake its own (`fake.rs`). The core's
    signatures code compares tokens only and is unchanged.
- **Alternatives:**
  - The node key alone: a swapped content key or hash key under the same node key would keep the accept; the user
    chose all of the key material.
  - The encrypted passphrase included: every move of an accepted node (by this device or another) would ask again.
  - (M7.0.7b) Expected digests only for nodes with an accepted `key` failure: a verified node's swapped key does not
    verify, but the SDK encrypts to it on a cache miss all the same, and the tree would not see the failure before the
    write; passing every known digest costs a fresh decode only where the secrets cache has another or none.
  - (M7.0.7b) New parameters on the four writes instead of `_with_keys` forms: the same check, but every test and tool
    call site changes; with the plain form provided by the trait, a wrapper still has to forward the `_with_keys`
    form, which the compiler enforces (it is the one without a default).
  - (M7.0.7b) The core decoding the node after the error (`get_nodes_checked`): the same request; the plan put it
    in the adapter, where the error then carries all the core needs and a fake or test backend shows the same.
  - (M7.0.7b) Key material in memory only: after a restart an accepted folder's writes would go unchecked until its
    next listing; the column is one `ALTER TABLE`.
  - (M7.0.7c) Selecting the entries by their park reason's text ("refused: the signatures of …"): it names no node,
    so an accept would retry every refused entry, and a reworded reason would break the selection.
  - (M7.0.7c) The refusing link in the store: parked state is not stored, and the next mount retries every parked
    entry, so a stored link would have nothing to select after a restart.
  - (M7.0.7c) The EACCES kept after the accept, as `queue retry` keeps it: the next `close` or `fsync` would report
    a failure for a write the accept sends; the user chose to clear it.
  - (M7.0.7c) An accept that retries every refused entry: an entry refused by another node is sent once more and
    parked again, at no gain; the user chose those of the accepted node.
  - (M7.0.7b) A retry without limit, or none: one retry covers a key material that changed legitimately (a verified
    node re-encoded, an anonymous node moved here, a folder made here that the tree knew no digest of) without
    looping on a server that keeps changing it.
  - An all-zero digest treated as absent, with the old token: an old accept would cover such a node whatever its key
    material, and the token would change between a cached and a fresh decode in any case.
  - A store migration rewriting `key` tokens: the new token needs the key material, which only a decode gives; and the
    test account has no unverified node (P27).
  - A new part bit or token prefix (`key2:`): a store change for no gain; an old token simply no longer matches.
- **Consequences:**
  - An accepted `key` failure is asked again after a key swap under the same signer; X18 shows it with the fake's
    `--rekey`. A refused folder's key covers what is created in it (D132), so a swapped folder key stops new entries
    again until accepted.
  - A move of an anonymous node changes its digest (the fork writes a new passphrase signature and signature email);
    its `key` part then most likely verifies, since the move signs it anew, so the accept is no longer needed; if it
    still fails, it asks again. A move of a node that is not anonymous, a rename or a new revision keeps the digest.
  - (M7.0.7b) A write whose node's key material changed is refused or retried once; a write into a folder this device
    made is not checked until the folder's echo or next listing gives its key material. (M7.0.7c) An accept made after a
    swap sends the writes its node refused; an entry refused by a node that later verifies again, with no accept,
    stays parked until `queue retry`, a change or the next mount. The state
    database is at schema 7: an older PdMount refuses it (`reset --keep-login`), as with every migration.
  - Accepts of `key` given before D146 ask again once, at the node's next decode; none exist on the test account (no
    unverified node, P27).
  - The fork's digest is computed from the response as sent: a server that re-encodes the same key material (other
    armor line breaks, for example) asks again too. Acceptable: it fails toward asking.
  - Tests: `a_key_digest_follows_the_key_material` (lib, including the old form), the adapter's
    `the_key_digest_follows_the_key_material_digest`, the fake's `a_rekey_changes_the_key_digest_and_nothing_else`,
    the engine's `an_accept_of_a_key_failure_holds_for_its_key_material` and
    `an_accept_of_the_old_key_form_asks_again_once`; X18's rekey step. M7.0.7b: the fake's
    `writes_expecting_old_key_material_fail_before_anything_is_written`, the adapter's
    `a_changed_key_material_is_read_again_and_reported`, the engine's
    `a_quiet_key_swap_of_an_accepted_folder_refuses_the_next_create_in_it` (EACCES, parked, WARN, the notification's
    count) and `a_quiet_key_swap_of_a_verified_folder_is_taken_over_and_the_write_tried_again` (retry once, the
    echo, the store), the core's `a_node_whose_accept_stops_covering_it_counts_again`,
    `what_an_accept_no_longer_covers_is_named` and `migration_0007_keeps_remote_rows_without_key_material`; X18's quiet
    rekey step (`fake unverified --rekey --quiet`). M7.0.7c: the journal's
    `an_accept_retries_only_the_entries_its_node_refused`, the engine's
    `an_accept_retries_the_writes_its_node_refused_and_no_other` (also: the `fsync` after the accept's retry gets no
    EACCES, after `queue retry` alone it does) and the quiet-swap test above with the accept alone,
    the daemon's `the_notification_gives_the_count_and_the_command_never_names` (the new text) and the accept's line
    of retried changes; X18's quiet-swap step without `queue retry`.
- **Known gaps (recommendation by claude):**
  - *The `content` token covers the link and the active revision id only* (D144; review finding 4): a server that
    rewrites a revision's extended attributes (mtime, size, digests) under the same revision id, with a signature that
    fails the same way, keeps a `content` accept. The content itself stays checked against the manifest (P2, P17); what
    such a server could change unseen is the metadata the extended attributes carry. No fix chosen (user,
    2026-12-15). A fix would need a digest of the revision's extended attributes as sent, from the fork (a P27
    amendment like M7.0.6a's).
- **Refs:** D132 (its first known gap), D134, D144; `docs/sdk-patches.md` P27 ("Amended again (M7.0.6a)"); DESIGN.md
  §3, §6.3, §13.2, §15.1 (fake), §15.3 (X18), Appendix A; `docs/user-guide.md`; `docs/plans/m7.md`, M7.0.6, M7.0.7;
  `docs/sdk-patches.md` P27 ("Amended a third time (M7.0.7a)").
