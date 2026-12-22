# D033 — Follow the official SDK's operational requirements: 5 block downloads, event-based sync before real-account runs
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
    all priorities, one below C#'s 6, with readahead 2 and prefetch 1 within them so interactive reads keep at least 2
    [since D111: 1 while a scan download runs too].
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
- **Refs:** docs/design/04-concurrency.md §4.4, docs/design/05-low-latency.md §5.1, docs/design/06-read-path.md §6.4, docs/design/09-sync-engine.md §9; crates/pdmount-core/src/cache.rs (`DOWNLOADS`); D025, D027, D030; TODO.md M2.10.
