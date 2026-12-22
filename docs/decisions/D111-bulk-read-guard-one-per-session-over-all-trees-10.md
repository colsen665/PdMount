# D111 — Bulk-read guard: one per session over all trees; 10 different files opened within 5 s begin a scan, an open after which at most one was opened within the window ends it; the first 8 MiB read through a handle opened during a scan are scan reads: one download at a time over the session, starts 100 ms apart, none while a user's request is in flight, at most 20 s of waiting, no readahead; a user's read of the same block raises it to interactive; scan blocks fill at most 10 % of the disk cap, the oldest evicted first, and are forgotten when they leave the disk or another read downloads them; `[scan]` keys
- **Status:** accepted; amended by D153 (a scan read raises a queued prefetch download to the scan class, and its block then counts as a scan block)
- **Decided by:** user
- **Date:** 2026-11-15; consolidated 2026-11-17
- **Context:** D081 fixes the shape of the guard and leaves the thresholds to M5.9's measurements; M5.9's desktop part was
  not run, so nothing was measured. The guard also sees `rsync` and `git`, and the scenarios read thousands of files from a
  cold cache on a fake without latency. The M5 cross-task review found that an interactive read of a block a scan download
  was fetching waited behind the scan queue, and that the guard counted scan blocks that had left the disk by another path
  and evicted a block another read had downloaded again.
- **Decision:** one guard per session, fed by every tree's engine. A scan begins when 10 different files were opened for
  reading within 5 s; reads through a handle opened during a scan are scan reads for its first 8 MiB: one network turn at
  a time, 100 ms apart, none while a user's request is in flight, at most 20 s of waiting, scan priority, no readahead.
  Scan blocks may fill 10 % of the disk cap. A user's read that joins a waiting scan download raises it; a block that
  leaves the disk or is used interactively leaves the scan blocks.
- **Why these values:**
  - *10 in 5 s:* a person opens a file or a few at a time; a viewer preloads a neighbour or two. A sequential scanner on a
    cold cache at 80 ms RTT opens about 5 files a second and begins a scan within 2 s; a threaded thumbnailer at once. The
    window keeps a paced scan running (about one open per turn).
  - *8 MiB:* what a thumbnailer reads of a photo (JPEG and HEIC of 2–8 MB, the preview inside a raw file) and the start of
    a video it samples; a copy gets full speed after two blocks.
  - *100 ms, not D027's 500 ms:* D027 paces guesses nobody waits for; a scan is read by a program that waits. At 500 ms a
    cold `rsync --checksum` of 1,000 small files takes at least 8 minutes. At 100 ms a sequential reader on a real network
    (at least 160 ms per file at 80 ms RTT) is not slowed, while a parallel or local-speed scanner is capped at 10
    downloads a second, below the official clients' concurrency (D033). Waiting for users' requests, not the spacing, keeps
    interactive reads fast.
  - *20 s:* a FUSE read has 60 s (`timeouts.block`); a thumbnailer that gets EIO records a failed thumbnail and does not
    retry, so the guard must not cause one.
  - *10 %:* scan blocks are mostly read once; 1 GiB of the default 10 GiB holds a folder's worth for a second look, and the
    working set keeps 90 %.
- **Alternatives:**
  - Detection per process (the request's pid): FUSE reports thread ids, so a thumbnailer's thread pool and `find -exec`
    (one process per file) would escape it.
  - Classing reads instead of handles: a handle opened in a burst would turn interactive mid-file when the burst pauses.
  - "Past the first blocks" by offset instead of bytes read: a video thumbnailer seeking to 10 % would read as interactive.
  - D027's 500 ms spacing (above); no spacing at all: nothing would bound the request rate of a scan of cached block lists
    on a fast link.
  - Keeping scan blocks out of the disk cache: a second look at the same folder would download everything again.
  - Hooking `PdFs::target` in the FUSE layer: the same coverage, but untestable without a mount and in the router's code.
  - Starting a second download at interactive priority beside a waiting scan flight: two downloads of one block.
- **Consequences:**
  - While a scan runs, a file another program opens is part of it: its first 8 MiB wait their turn, one turn each (a few
    hundred ms with a thumbnailer of a few threads). Photos' stored thumbnails (D115) take most of the reads away; X10
    checks the rest (D123).
  - A cold copy of many small files out of the mount runs as a scan: one file at a time, at most 10 a second, about a
    sequential reader's pace on a real network. On the fake without latency it is all the cost: R1 fresh with 1,000 files
    134 s against 33 s with `scan.opens = 0`, G3 fresh 108 s against 31 s, so the full CI runs some minutes longer.
  - The share is not kept across a restart: earlier scan blocks are ordinary blocks then.
  - `rsync` and `git` on a warm cache are unchanged: cached reads take no turn.
- **Refs:** docs/design/03-architecture.md §3.1, docs/design/05-low-latency.md §5.3, §5.8, docs/design/06-read-path.md §6.4, docs/design/14-cli-socket-operations.md §14.5, App. B; docs/plans/m5.md M5.10; D027, D033, D081, D107, D110, D115,
  D123; `crates/pdmount-core/src/scan.rs` (`ScanGuard`), `crates/pdmount-core/src/engine/scan.rs`,
  `crates/pdmount-core/src/cache/{block_cache,disk}.rs`.
  - Merged from: D111 (claude, 2026-11-15, accepted by user 2026-11-15), D120 in part: a user's read raises a waiting
    scan download, scan blocks follow the disk (claude, 2026-11-15, accepted by user 2026-11-15).
- **Specified in:** docs/design/06-read-path.md §6.4 ("Bulk-read guard": detection, scan reads, cache share), docs/design/14-cli-socket-operations.md §14.5.7, docs/design/05-low-latency.md §5.8 (counters),
  App. B (`[scan]`).
