# D067 — A staging file without a base has no sidecar; `local` fsync keeps flushing data and store in turn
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
- **Refs:** docs/design/05-low-latency.md §5.6, docs/design/07-write-path.md §7.1; D032; D066; docs/plans/m4.md M4.6.2. Accepted by user 2026-10-29.
