# D066 — The `local` fsync SLO is p99 < 30 ms (was 10 ms; amends §5.7 and D057)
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
- **Refs:** docs/design/05-low-latency.md §5.6, §5.7; D032; D057; docs/plans/m4.md "M4.5 outcomes".
