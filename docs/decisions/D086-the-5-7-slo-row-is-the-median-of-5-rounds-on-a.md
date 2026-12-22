# D086 — The §5.7 SLO row is the median of 5 rounds on a quiet disk; `fsync` p99 < 40 ms (amends D057, D066)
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
- **Refs:** docs/design/05-low-latency.md §5.7, docs/design/15-testing-strategy.md §15.1, docs/design/16-milestones.md §16; `scripts/bench/slo.py`, `scripts/bench/fdatasync.py`; D057, D066.
