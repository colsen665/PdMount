# 5. Low-latency design (RQ2)

## 5.1 Local-first metadata

- After a directory has been listed once, every lookup (including negative), getattr, readdir, readdirplus, and statfs is
  answered from RAM. The SQLite store persists the tree, so a remount serves the last known state immediately and catches up in
  the background.
- **Catching up after a mount (D034):** the event task resumes the stream from the stored cursor (09-sync-engine.md §9.1), so remote changes
  made while unmounted arrive as events and reach the kernel through the invalidations (09-sync-engine.md §9.5). The listed tree is
  walked (every listed directory listed again, one at a time, paced as in §5.3 by D027, root first) only when the server
  asks for a `refresh` or the profile has no cursor (09-sync-engine.md §9.4). This replaced startup revalidation on every mount (D025).
- **Network guard:** handlers marked hot run inside a `metrics::hot` scope. Any `Backend` call within that scope increments
  `hot_path_network_calls` and, in debug builds, panics. Tests assert the counter is 0.

## 5.2 Write-back

- A write is acknowledged after `pwrite` to the staging file and the in-RAM generation bump (and, for the first write
  that makes a file dirty, the commit of its row). Durability against power loss comes from fsync; uploads are
  asynchronous (07-write-path.md §7).
- Namespace operations (create, mkdir, rename, unlink, rmdir, setattr) are acknowledged after the in-RAM update and the
  group commit of their rows, without fsync (04-concurrency.md §4.3, D032).

## 5.3 Prefetch and pinning

| Mechanism | Behaviour | Budget |
|---|---|---|
| Listing prefetch | On a user opendir, once per directory per mount, background-list subdirectories to depth 2. One that is gone, or was listed meanwhile, takes no turn and does not count; the walk goes on below a listed one (D152) | 32 listings per trigger, prefetch priority |
| Small-file prefetch | Files ≤ 256 KiB in that directory are fetched into the block cache, one after the other: the block list and the first missing block's storage URL in a background turn, then, once no request of a user is in flight, the blocks without one, in the prefetch download slot (D153). No turn for a file that needs no request: one deleted or changed meanwhile, or whose block list and blocks are all here. Prefetch does not touch cached blocks: they are not read into RAM, nor does their place in the cache's LRU change (D152) | 16 MiB per directory |
| Sequential readahead | A per-handle detector (`readahead.rs`) prefetches the next 2 blocks (8 MiB) once the handle's reads, each starting where the one before ended, cross into the next block, and 4 (16 MiB) once they crossed two (D135). Reads within one block start nothing: a player reads the head, then jumps to the index at the end, and the kernel's 128 KiB reads are adjacent at once, so a readahead started there competed with that jump (first frame twice as late). The crossing read starts the readahead before it waits for its own block. None for scan reads (06-read-path.md §6.4) | readahead permits |
| Pins (`pdmount pin <path>`, D060) | Every file at or below the path is downloaded and kept, and new revisions are fetched as the tree learns of them. One background task looks at the tree when woken (pin, unpin, a listing or event that changed nodes, a rename, a removal, an upload), at the start and every 5 minutes: it pins the current revision of each clean remote file, lets go of the others, lists unlisted pinned folders depth first, then fetches what is missing: every metadata request of a file in background turns, one page of the block listing per turn (plain turns before the file's first download; after it, turns that wait for user requests at most 2 s, D110's Q12), and its blocks at prefetch priority without one (D120, D155), bounded by the prefetch download slot (06-read-path.md §6.4). Failures back off like the journal, without parking; it waits while offline or needing a login. A pin follows its inode; a file replacing a pinned one takes the pin over (atomic save); deleting the node deletes the pin | Not counted against `cache.max_bytes`, reported apart. `pin` is refused when what is known of the path does not fit in the free disk space less 1 GiB; the fetcher stops below 1 GiB free, with a WARN |

Background API work (listing prefetch, small-file prefetch, the event loop and refresh listings, 09-sync-engine.md §9) is paced (D027): one request at a time,
at most two starts per second, and none while a foreground listing or read is in flight. With further roots these count over the
session, all trees together (06-read-path.md §6.4, "Per session"). Proton rate-limits bursts with
HTTP 429, and the SDK's retry back-off exceeds the 20 s metadata deadline, so unpaced prefetch turns into EIO for users.

How the gate works (`gate.rs`, D120, D152): a turn is a place in a queue, held for the spacing and the request only.
Work waits for the foreground to end before it queues, and again, out of the queues, when a request came meanwhile, so
a waiting guess never holds up anything behind it. There are two queues. Guesses (everything below that takes a plain
turn) wait in their own, first come, first served, and only the one at its front stands in the queue for the next
start. The steps of the event sync stand there directly, and the front guess gives way while one of them waits,
keeping its place before the other guesses. So a step waits for the steps before it and at most the one turn under
way, not for the guesses queued; the guesses get few turns while a backlog of events lasts, those in the gaps between
two steps. A guess is asked before it waits, and again right before its turn would start, whether it still needs a
request; if not, it leaves without spending the spacing. It is not asked at each user request that sends it back to
wait, since the check may read the store. A turn of this gate holds metadata requests only, never a download from
storage
nor a wait for a download permit (D153): block downloads (readahead, small-file prefetch, a pin's blocks, a pending
marker's block, Photos' thumbnails) are bounded by the download permits (06-read-path.md §6.4) instead, so no turn
lasts as long as a download. The event sync is not a guess: each of its steps (a poll, a `get_nodes` batch, a listing
of an event page, a fresh cursor) waits for the foreground at most 2 s (`EVENT_PATIENCE`), then queues for the next
start and keeps the spacing like any turn, so remote changes arrive under a steady load in any tree and behind any
amount of prefetch, at the same pacing. The same holds for the requests of a Photos event pass
(14-cli-socket-operations.md §14.5.4); its timeline read, names and thumbnails are guesses. It holds as well for the
block page turns of a pin or of a local-only file's content once the file's downloads have started (D155): a pin
downloads during user requests (D110, Q12), so a page it lists again then (or the manifest's walk again, its block
list dropped meanwhile) waits for them at most 2 s and goes before the waiting guesses; the turns before the file's
first download (its layout and the manifest's walk) are guesses and wait for a gap, as between files. Turns with a
time limit
(`background_within`: scan reads on their own gate, and what a user waits for in Photos) queue for the next start too,
in the order asked, behind at most one guess: after the limit they go ahead without a turn, and behind all the
guesses, or giving way to a sync's steps, they would do so more often. Refresh listings (09-sync-engine.md §9.4),
prefetch, pins' and local-only files' block pages before the file's first download, and the pending markers' reads
stay plain turns. No rate goes up: a patient turn stops
waiting only for users, never for the turns before it or the spacing, and a pin's blocks go one at a time. Work that
holds a download permit never waits for a turn either, so the two cannot wait for each other.

What follows a turn (D153):

- *Small-file prefetch* waits until no foreground request is in flight (`Gate::quiet`), holding neither a turn nor a
  download slot, checks again that the file still needs the block, and downloads it at prefetch priority. Only a
  foreground request that starts later, also while the download is queued for the slot, may overlap with it.
- *Photos' thumbnails:* the batch's URL request runs in the turn; the batch waits for the prefetch slot after it.
- *A pending marker:* its block list and storage URL in the turn, its one block after it, one marker at a time over the
  session (`SessionLimits::markers`).
- *Pins and local-only files' content* (07-write-path.md §7.7) download each block at once after the turns its metadata
  needs, or without one, also during a user's requests (D120, D151, D155).

The turn of a small file or a marker also covers the page of the block listing with the block's storage URL
(`Backend::locate_block`, 06-read-path.md §6.1), so the download makes no metadata request. Exceptions: a URL older than
10 minutes at the download, or one the storage refuses as expired, is asked for again by the download; a file of more
than 20 blocks (only with a raised `prefetch_small_files`) has its other pages listed by its downloads.

Pins and local-only files' content make all their metadata requests in turns, at most one block page per turn (D155):

- *The first turn* of a file without its layout lists the page of block 1; each next turn lists the next page the
  manifest lacks, and once every hash is known the manifest is verified in that turn and the layout (the block sizes)
  taken. With a claimed count, a file of up to 20 blocks takes one turn, as before, and one of `n` pages `n` turns,
  0.5 s apart at least, before its first download: a 1 GiB file (256 blocks, 13 pages) about 6 s from the first turn to the 13th. Without a count the
  end shows only as a page shorter than 20, so a file of a multiple of 20 blocks takes one turn more, for the empty
  page past its end. The manifest's walk no longer runs as a burst beside the first download.
- *The verifying turn* may make more than its page: the signer's keys for the manifest, and on the Proton backend
  without claimed block sizes, the layout's own requests: the node (`get_node`) and the sizes of the listed revision
  (`listed_block_sizes`, a revision listing when the answer carries none; 06-read-path.md §6.1). While the count is
  not known, each turn's step also asks for the node, for its claimed sizes (from the SDK's node cache when it has it).
- *Before each block's download* the task asks the backend, without a request, whether the download would make one
  (`Backend::block_located`): a storage URL listed less than 8 minutes ago (the 10 minutes of 06-read-path.md §6.1 less
  a fifth, left for the wait for the prefetch slot) and the manifest verified. If so, no turn is taken; otherwise one
  turn lists the block's page again, whose hashes must equal the verified ones (no new verification). So a URL that
  expired behind slow downloads is asked for in a turn, not by the download. With a layout from the store (after a
  restart) the manifest is not verified in this session: the first missing block takes the walk's turns, `n` for `n`
  pages, before its download, and one more when its own URL is older than 8 minutes by the end of the walk (its page
  is listed again only after the verification, so turns far apart still end the walk).
- *Under user load:* the turns before a file's first download wait for a gap in user requests; once its downloads
  have started, a turn waits for them at most 2 s (`background_patient_if`, `STARTED_PATIENCE`), as described above.
- Left to the download: a URL that ages past 10 minutes during its wait for the prefetch slot (more than 2 minutes, a
  slot held by a hanging download), and a URL the storage refuses as expired, which the SDK's downloader refreshes
  (`docs/sdk-patches.md`, P2). A server that answers fewer blocks than asked for can make a turn list two pages, and
  with a count makes the walk take a turn per answer: more than `n` turns for `n` pages.
- *A walk in progress* (a block located, the manifest not verified) stays in the backend's block-list cache beyond
  its 256 revisions however old its URLs, up to 16 walks, those stepped last: turns that a user's load pushes more
  than 10 minutes apart go on with the walk instead of starting it again.
- *A local-only file deleted or replaced* during its fetch has nothing more fetched once its staging is dropped (no
  longer known to the kernel): the fetch stops before the next block's turns and its download, and a turn it waits
  for is not taken.

The refresh task is one of the engine's background tasks, so a stop ends it; it ends by itself when the tree's root is
gone or refused (a revoked share), with the refresh still owed (no cursor stored) and the tree left to the daemon to
remove.

## 5.4 Kernel caching

| Setting | Value | Reason |
|---|---|---|
| entry / attr TTL | 60 s (`fuser/reply.rs:257` `entry_with_ttls`) | Remote changes are pushed by invalidation, so a long TTL is safe |
| negative-entry TTL | 10 s (reply `ino = 0`) | git and rsync probe many missing paths |
| `FUSE_DO_READDIRPLUS` + `FUSE_READDIRPLUS_AUTO` | requested (`fuser/ll/flags/init_flags.rs:36-38`) | `ls -l` and `git status` avoid per-entry lookups |
| `FUSE_PARALLEL_DIROPS` | requested (`:46`) | Locking is per directory |
| `FUSE_ATOMIC_O_TRUNC` | requested (`:16`) | `O_TRUNC` opens never fetch the old content |
| `max_write` | 1 MiB (`fuser/lib.rs:299`) | Fewer write requests |
| `max_readahead` | kernel maximum (`fuser/lib.rs:316`) | Fast sequential reads |
| `max_background` | 64 (`fuser/lib.rs:356`) | Matches the slow-path semaphore |
| `FOPEN_KEEP_CACHE` | when the inode's content epoch equals the one last served to the kernel; the epoch moves when remote content replaces the cached content (`fuser/ll/flags/fopen_flags.rs:12`) | Page cache survives reopen |
| `FOPEN_CACHE_DIR` | on listed directories (`:16`) | Directory pages are cached |
| `FOPEN_KEEP_CACHE` on opendir | when the directory's entries hash to what its last open served and no other handle of it is open (D072) | `git status` lists unchanged directories from the kernel; local changes and 09-sync-engine.md §9.5 invalidations drop the pages, the hash catches the rest at the next open |
| `FOPEN_DIRECT_IO` | never | git mmaps packs and the index |
| `FUSE_WRITEBACK_CACHE` | **never** requested (`:42`) | See §5.4.1 (D064, D083) |
| `FUSE_HANDLE_KILLPRIV_V2` | not requested (`:66`) | It would spare about 0.8 `getxattr(security.capability)` per small file written, but untar was not measurably faster, and the daemon would have to clear setuid/setgid itself (D068) |

Capabilities are added with `KernelConfig::add_capabilities` (`fuser/lib.rs:342`). An unsupported flag is logged and
the mount continues.

### 5.4.1 Why the writeback cache is not used (D064, D083)

M4.8 measured `FUSE_WRITEBACK_CACHE` on Linux 6.18 behind an option (D064), and the option was then removed (D083). With it:
- **The kernel owns size, mtime and ctime of every regular file it caches** (`fuse_get_cache_mask`): it ignores them in
  attribute replies, also after `inval_inode`, as long as the inode lives (a dentry or an open file holds it). A remote
  edit that changes a file's size is not seen: reads stop at the old size or return zeros after it. Measured: a file
  grown remotely from 5 to 21 bytes still read 5 bytes after 60 s, closed or open.
- **Writes reach the daemon late**: `write()` returns once the page cache has the data; the daemon gets it at close,
  fsync, or the kernel's writeback. Until then the daemon treats the file as clean, so a remote revision can be
  adopted and the local data written over it later, without the conflict check of 10-multi-device-conflicts.md §10.5 (from reading the kernel; no
  test demonstrates it). A write on a handle opened before a switch to `ro` (11-access-control.md §11.4) succeeds and fails at fsync and
  close instead, and until a remount the file reads as zeros past the daemon's end (scenario A6 fails).
- **The kernel sends its own mtime and ctime** (`setattr` with `FATTR_MTIME` without `FATTR_MTIME_NOW`) at close and
  when it writes back dirty inodes. `rsync -t` and `touch -d` still end with their mtime: their `utimensat` comes after
  the close.
- **Reads arrive on write-only handles** (partial pages read before a write). Linux 6.18 passes `O_WRONLY` through
  unchanged; the daemon checks access at open, not per read, so nothing depends on it. Remote invalidation does not
  drop dirty pages: `invalidate_inode_pages2` writes them to the daemon first (`launder_folio`).
- **Requests per file**: small writes are merged (untar 11 433 writes → 5000), but each written file gets one more
  `setattr` (5101 → 10 101), which waits for the store commit like the write it replaces. untar took 9 % longer
  (median 0.848 against 0.777 s); `git status` and read throughput do not change.

It helped no benchmark and breaks coherence with other writers, so PdMount does not request it, on any mount.

## 5.5 Coherence without polling the kernel

Each remote change that is applied to the store produces invalidations (09-sync-engine.md §9.5): `inval_entry` for names, `inval_inode` for data
and attributes, and `delete` for removals (which also notifies inotify watchers). Local changes go through the kernel and need no
invalidation, except access-rule changes (11-access-control.md §11.4).

## 5.6 fsync semantics

| Mode | Meaning | Use |
|---|---|---|
| `local` (default) | `fdatasync(staging)` plus a durable store commit of the inode's generation and journal entry, one after the other (D067), then reply. Data survives a crash or power loss and is guaranteed to upload later | git fsyncs refs and packs on every commit. A remote round trip per fsync would make each commit cost several network RTTs |
| `remote` (global, or per glob via `fsync.remote_paths`, matched against the path from the mount root at fsync time, such as `/important/**`; `*` stops at a `/`) | Wait until the generation captured at fsync time is uploaded and committed, at most `timeouts.block` (`timeouts.offline_read` when offline): EIO at expiry, and the upload goes on. A parked entry gives EIO; quota and size errors come as ENOSPC/EFBIG at the inode's next flush or fsync | Workflows that need "on the server when fsync returns" |

- `fsyncdir` commits the store.
- A crash of the daemon (`kill -9`, panic, OOM kill) loses nothing a request was answered for: replies wait for the store
  commit (04-concurrency.md §4.3), and writes to staging files are in the page cache. Only a power loss or kernel crash is limited to what
  was fsync'd.
- `flush` (close) never blocks on uploads. It returns any error deferred from a previous upload of that inode (07-write-path.md §7.8).
- `pdmount sync [--timeout <s>] [<path>]` is the explicit remote barrier. It forces every entry under the path (or all), and
  what they wait for, and returns when none is left, also those that came up meanwhile. It prints the parked ones and exits 1 if any
  holds up the path, at once, or if the timeout (default 10 min) passes.

## 5.7 Latency budgets (SLOs)

These are measured in the daemon from request receipt to reply, on SSD, warm process. Kernel cache hits never reach the daemon.

| Operation | p99 target |
|---|---|
| getattr, lookup, readdir(plus) of a listed dir | < 1 ms |
| create, mkdir, unlink, rmdir, rename, setattr | < 2 ms |
| write into a materialized range | < 1 ms per request |
| read hit, RAM / disk (including at-rest decrypt) | < 1 ms / < 5 ms |
| fsync (`local`) | < 40 ms (D086; D066: two flushes, file data and store log; one bare `fdatasync` has p99 8.9 ms on the SATA SSD under the benchmark load) |
| first byte, small file, prefetched | 0 network RTT |
| first byte, small file, not prefetched | 1 API RTT (block map) + 1 storage RTT |
| first listing of a directory | ⌈children / page size⌉ API RTTs, once |

## 5.8 Instrumentation

- **Latency (M4.1):** one HDR histogram per key (`metrics.rs` `Op`), in µs, 1 µs–120 s, 3 significant digits; longer
  values count as 120 s.
  - **FUSE operations** (`lookup`, `getattr`, `setattr`, `readdir`, `readdirplus`, `opendir`, `releasedir`, `open`,
    `create`, `mkdir`, `unlink`, `rmdir`, `rename`, `write`, `flush`, `fsync`, `fsyncdir`, `release`, `statfs`,
    `getxattr`, `listxattr`, `access`, `forget`): from callback entry until right after the reply call. A
    `Stopwatch` travels with the Reply, so a reply deferred until the store commit (§5.6) or sent from the slow path
    counts that wait. Operations answered at once with a fixed error (`mknod`, `symlink`, `link`, `setxattr`,
    `removexattr`, `fallocate`) are not timed.
  - **Reads**, by where the bytes came from: `read_ram` (RAM cache, or past the end), `read_disk` (at least one block
    from the disk cache), `read_staging` (a file with local changes), `read_slow` (waited on the slow path).
  - **Backend calls** (`backend_<method>`, one per `Backend` method): the call into the backend as the engine makes
    it, inside the connectivity monitor (calls it refuses while signed out are not timed).
- **Counters:** cache RAM/disk hits, misses, evictions and corrupt entries, pool fallbacks, prefetched blocks, listings,
  scans begun, scan reads and blocks evicted for the scan share (`scans`, `scan_reads`, `scan_evictions`, 06-read-path.md §6.4), backend
  calls, `rate_limited` (backend calls answered HTTP 429), uploads, expired deadlines, handler panics and
  `hot_path_network_calls`.
- **Gauges,** computed when read: `queue_pending` and `queue_parked` (journal entries), `queue_oldest_secs` (how long the
  oldest entry that is not parked has been queued, counted across restarts, D105), `staged_open_files` (staging descriptors open in the LRU, 07-write-path.md §7.1).
- `pdmount stats [--json] [--reset]` prints counters, pool slots, gauges and a latency table (`count`, p50, p99, max;
  operations not seen are left out) over the control socket. `--json` prints the reply (adds p90); `--reset` clears the
  histograms after reading them (counters stay).
- **Prometheus textfile** (`[stats] prometheus_textfile`, off by default): written every 15 s, atomically (a temporary
  `.<name>.tmp` renamed into place). Counters as `pdmount_<name>_total`, gauges as `pdmount_<name>`, latencies as the
  summary `pdmount_latency_seconds{op,quantile="0.5|0.9|0.99"}` plus `_count`. Every series has a `profile` label, so
  several profiles can share a collector directory. `stats --reset` resets its summaries too.
- Slow-path requests run in a `debug_span!("fuse", op, unique, ino)`; the hot path has no span and logs nothing per
  request. A request slower than 50 ms that stayed on the hot path is logged at WARN (`op`, `ino`, `elapsed_ms`),
  except `flush`, `release` and `fsync`, which wait on commits or the disk. At most one line per operation per 10 s;
  the next line carries the number held back (`suppressed`).
- A slow-path request answered EIO is logged at WARN with its operation and cause, since EIO tells the caller nothing.
  Other failures are logged at DEBUG, except the expected ENOENT, EEXIST and ENOTEMPTY, which are not logged.
