# D041 — Connectivity state machine: one shared failure count, a probe, fast-failing reads, offline mount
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
- **Refs:** docs/design/09-sync-engine.md §9.2, §9.6, docs/design/13-storage.md §13.1, docs/design/appendix-b-configuration.md; docs/plans/m3.md M3.15; `crates/pdmount-core/src/health.rs`.
