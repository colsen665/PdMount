# D060 — Pins: model, fetching, eviction and the cap
- **Status:** accepted; amended by D155 (a file's metadata requests in turns, one block page per turn)
  Accepted by user 2026-10-30.
- **Decided by:** claude
- **Date:** 2026-10-30
- **Context:** M4.10 adds `pdmount pin` (docs/design/05-low-latency.md §5.3). The plan gives each node a `pinned` flag recomputed on every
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
    file does not hold up event polling. Prefetch priority inside the download limits (D033). [Since D120 and D153 the
    blocks download without a turn; since D155 every metadata request of a file runs in a turn, one page of the block
    listing per turn (a file of up to 20 blocks takes one with a claimed count, a longer one a turn per page before its
    first download), and a block whose storage URL is older than 8 minutes takes one more before its download, waiting
    for users at most 2 s once the file's downloads have started; a block that needs no request takes no turn.] Failures back off like the
    journal without parking; it waits while offline or needing a login.
  - **Space:** `pin` is refused when the known missing bytes exceed free disk space less 1 GiB. The fetcher stops
    below 1 GiB free with a WARN (`waiting-space` in `pin list`, a state the plan did not list).
- **Alternatives:** `Node.pinned` kept up to date in every tree path: faster to read, but nothing needs it on the hot
  path, and every path is a chance to miss one. Fetching only on events: a change missed by a trigger would stay wrong
  until the next mount.
- **Consequences:** Between a change and the walk (0.5 s after a wake, to share one walk) a block has its old state: a
  `cache gc` in that window can evict a just-uploaded pinned block, which is then fetched again. A walk reads the store
  per file whose layout is not in memory, on a blocking thread, only when pins exist.
- **Refs:** docs/design/05-low-latency.md §5.3, docs/design/06-read-path.md §6.2, docs/design/13-storage.md §13.2, docs/design/14-cli-socket-operations.md §14.2; docs/plans/m4.md M4.10; `crates/pdmount-core/src/engine/pins.rs`; D027, D033.
