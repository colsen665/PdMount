# D065 — The untar exit criterion is ≤ 15× local (was 3×; amends §16 and D057)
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
- **Refs:** docs/design/16-milestones.md §16; D032; D057; docs/plans/m4.md "M4.5 outcomes".
