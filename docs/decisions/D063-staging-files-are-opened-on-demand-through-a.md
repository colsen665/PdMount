# D063 — Staging files are opened on demand through a descriptor LRU
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-28
- **Context:** every staged file held an open descriptor from its first write until its staging was removed, so the
  number of pending files was bounded by the open-file limit (4096 in the sandbox). The M4.3 benchmark checked out
  git.git (about 4700 files) on the fake mount and hit EMFILE: creates failed, and the fake backend's own file I/O
  failed with an `Other` error that parked 29 entries for good; the 3834 entries behind them never ran.
- **Decision:**
  - `staging.rs` has an `FdCache`: an LRU of `Arc<File>` by inode under a mutex, capacity 1024, or a quarter of the soft
    open-file limit when that is lower (at least 16). Each staging operation takes the descriptor from it and drops
    it at the end; a miss opens the file read-write. Opens and the close of an evicted descriptor run outside the
    mutex.
  - Creating a staging file puts its new descriptor into the LRU; reopening at startup only reads the length; removal
    closes the descriptor before deleting the files. `fsync` uses whichever descriptor is current: it flushes the inode.
  - `staged_open_files` is the LRU's length.
  - A backend's local EMFILE/ENFILE (`BackendError::local_io`) is `Transient`, so it is retried instead of parking.
- **Alternatives:**
  - Raise the limit further: the hard limit bounds it, and the next large tree hits it again.
  - Open and close on every operation: an `open` per 4 KiB write on the hot path, and on btrfs a close after a
    truncation flushes the file.
  - A fixed capacity of 1024 as first planned: under a soft limit of 512 (the M4.4 test) it would run out itself.
- **Consequences:** files beyond the capacity cost an `open` when they are used again; a close of an evicted file can
  run on a FUSE thread, outside every lock. Pending files are bounded by disk space and the queue, not descriptors.
- **Refs:** docs/design/05-low-latency.md §5.8, docs/design/07-write-path.md §7.1; docs/plans/m4.md M4.4; D057. Accepted by user 2026-10-29.
