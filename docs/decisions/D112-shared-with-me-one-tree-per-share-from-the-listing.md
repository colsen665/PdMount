# D112 — Shared-with-me: one tree per share from the listing, read at the mount and on the core stream's `DriveShareRefresh`; other users' volumes polled every 10 min, 30 s for the share in use until 5 min without a use (amends D080); a shown name stays with its share, later or renamed shares get `<name> (<owner>)`, kept in `shared-names.json`; shared files in `Shared files`; trees in never-reused slots; a share goes on the listing or its root's first "not found" (degraded is not absent); at most 32 shares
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
  - The M5.8 security review (V-3, from C1-2): names computed from each listing alone let a share another user renamed
    to `Team (alice@…)` take that shown name, moving Alice's share to `Team (alice@…, 2)`, so paths the user's tools
    write through led into the other user's volume.
- **Decision:**
  - The listing is read by PdMount (Proton and fake) at the mount and at each share event of the core stream, which one
    daemon task polls every 30 s while a Shared mount is mounted.
  - Other users' volumes are polled every 10 min, the volume of the share last used every 30 s until 5 min pass without a
    use (amends D080).
  - One engine tree per share, its write gate from the role (D114); at most one `shared` root and 32 opened shares.
  - Names are sticky: a shown name stays with its share while it is listed and not renamed by its owner; clashes and
    newcomers get `<name> (<owner>)`, then `<name> (<owner>, n)`; the shown names persist across remounts. Shared single
    files sit in a virtual folder `Shared files`.
  - Trees come and go in a mount that always has a router, numbered by slots never reused.
  - A share goes at the listing's drop or its root's first "not found"; its tree leaves the mount at once (ENOENT on
    names, EIO on old handles), its changes are exported to `orphaned/` (D114) and its state deleted. A root that does not
    decrypt is not "not found".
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
  - Opening a share only when it is first used: lighter for many shares, but the first access waits for the open over
    the network; left for later with a shared RAM pool.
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
  5 min without a use, as the official scheduler's `setBackground` does when a share's view is left. Before, nothing sent
  it back: the last share touched, by a person or once by an indexer, polled every 30 s until the daemon stopped.
  - Why 5 min, the top of the 2–5 min range: a mount sees only requests, not a view being left, and a person working in
    a share pauses between them (reading a file, editing between saves); 5 min keeps the 30 s through such pauses. The
    cost is at most ten polls of a share no longer used, and a return after a longer pause polls at once anyway.
  - Alternatives: 2 min (fewer polls after use, but more falls back during work, each return one extra poll); a
    setting (one more key for a constant the official client does not expose).
- **Amended (claude, 2026-11-19, M6.0.9, parity F1; a note):** the listing's pages are read by PdMount's own client with
  the share target type as a number: the SDK's closed `ShareTargetType` failed a whole page for one link of a new type,
  so a Shared mount stayed empty; now such a link alone is left out, as the official clients skip it
  (`cs/client/js/src/internal/sharing/apiService.ts:191-194`).
- **Refs:** docs/design/09-sync-engine.md §9.2, docs/design/13-storage.md §13.1, docs/design/14-cli-socket-operations.md §14.5, docs/design/15-testing-strategy.md §15.1, §15.3 (X15), App. B; docs/plans/m5.md M5.9 (Outcome), M5.10,
  M5.11–M5.13; docs/security/2026-11-15-review/verification.md (V-3), area1.md (C1-2); D070, D080, D110, D113, D114,
  D118; `crates/pdmount-backend/src/shared.rs` (`SharedWithMe`, `ShareTree`), `crates/pdmount-backend/src/proton.rs`
  (`SharedApi`), `crates/pdmount-fuse/src/trees.rs` (`mount_dynamic`, `TreeSet`), `crates/pdmount/src/roots/shared.rs`,
  `crates/pdmount-core/src/paths.rs`, `crates/pdmount-core/src/poller.rs` (`QUIET_PERIOD`, `Pollers::watch_core`);
  `cs/client/js/src/internal/events/eventScheduler.ts`.
  - Merged from: D107 (user, 2026-11-13; its polling and naming rules, the thumbnail rule in D115), D112 (claude,
    2026-11-15, accepted by user 2026-11-15), D125 (claude, 2026-11-16, rule chosen by the user 2026-11-15, accepted by
    user 2026-11-17).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.5.2 (listing, core stream, trees, names, shared files, trees that change, revocation,
  `status`), §9.2 (intervals, quiet period), §13.1 (`shared-names.json`), App. B (`kind = "shared"`).
