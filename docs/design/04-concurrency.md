# 4. Concurrency model

## 4.1 fuser 0.18 facts

| Fact | Evidence | Consequence |
|---|---|---|
| `Filesystem` is a sync trait with `&self`, `Send + Sync + 'static` | `fuser/lib.rs:400` | Shared state needs interior mutability |
| `experimental::AsyncFilesystem` covers only lookup, getattr, read, readdir; `TokioAdapter` builds a private runtime | `fuser/experimental.rs:220-257`, `:126-140` | Not usable for a read-write FS. **Use the sync trait** |
| Reply objects are `Send + 'static` | `fuser/reply.rs:104` | Slow operations move the Reply into a tokio task |
| A Reply dropped unsent answers EIO | `fuser/reply.rs:150-160` | A failed task cannot hang a request |
| A panicking loop thread fails `run()` ("event loop thread panicked") | `fuser/session.rs:310-316` | Every callback body runs in `catch_unwind(AssertUnwindSafe(..))`; build profile `panic = "unwind"` |
| `FUSE_INTERRUPT` returns ENOSYS | `fuser/request.rs:117-120` | No cancellation. **Every slow path has a deadline** |
| `Config { n_threads, clone_fd }` (non-exhaustive) | `fuser/mnt/mount_options.rs:16-20` | `n_threads = 4`, `clone_fd = true` |
| `Notifier`: `inval_entry`, `inval_inode`, `store`, `delete` | `fuser/notify.rs:72-104` | Remote changes reach the kernel cache explicitly |

## 4.2 Hot path and slow path

| Path | Operations | Runs on | Budget |
|---|---|---|---|
| Hot | lookup, getattr, readdir/readdirplus of listed dirs, forget, opendir/releasedir, open, create, mkdir, unlink, rmdir, rename, setattr, write into materialized ranges, read hits, flush, release, statfs, fsync (`local`) | fuser thread, RAM plus local disk only | 05-low-latency.md §5.7 SLOs |
| Slow | first listing of an unlisted directory, read miss, materializing a partially overwritten remote block, `fsync` in `remote` mode, `rmdir`/rename-over of an unlisted directory | tokio task holding the Reply; bounded by a semaphore (64) | metadata 20 s, block 60 s; when not online, `timeouts.offline_read` (2 s) |

When a deadline expires, the request replies EIO and logs it. The background fetch continues so that the cache warms.

## 4.3 State and locking

- **Inode table** (RAM, authoritative for FUSE): `HashMap<Ino, Node>` plus per-directory `BTreeMap<Name, Ino>` child maps.
  Each node holds its local state, its last known remote state and its generations (08-namespace-operations.md §8.2). The whole table is under one
  `RwLock`, held for microseconds and never across `.await`; it is loaded completely from the store at mount. Sharding
  is a later option if profiling shows contention.
- **Per-inode staging lock**: the staging file and its sidecar (07-write-path.md §7.1) of a changed file have their own mutex, so file I/O
  never holds the table lock. A write or truncation changes the staging and the node (size, `content_gen`) under the
  staging lock, and an upload commit compares the generations and takes a clean staging out of the map under it
  (07-write-path.md §7.4 7–8); otherwise a write between the two is lost (fsx, M2.9). A staging file is closed only after the map of
  staged inodes is unlocked: on btrfs, closing a file that was truncated to 0 bytes flushes it and waits for a commit
  in progress.
- **Lock order**, outermost first: one inode's staging lock, the map of staged inodes, the access rules (11-access-control.md §11), the
  table, then leaf locks that take nothing while held (journal entries, the conflict registry, `.pdignore` rules); queueing
  a store write (a short mutex and an unbounded channel send, no wait) is below all of them (the journal's `queued` rows,
  D105). A
  lock is taken only while holding locks above it, so the table is never read recursively (with a writer waiting, the
  second read blocks for good). Debug builds check the order on every acquisition and panic on a violation
  (`lock_order.rs`), so the tests and property tests enforce it. No lock is held across `.await` or while calling the
  Notifier. The full order, with the asynchronous locks, is in the `engine.rs` module doc.
- **SQLite** (WAL): one writer thread owns the write connection. Mutations are sent as batches, with group commit: everything
  queued when the writer wakes goes into one transaction. The writer does not sync: it commits with
  `synchronous=NORMAL` and automatic checkpoints are off. Callers that need durability (fsync, fsyncdir, `access set`,
  inode reservations, staging removal) are acknowledged by a sync thread once it has fsync'd the WAL after their
  commit, which is what `synchronous=FULL` does. A WAL fsync and a staging fsync never overlap, since on btrfs that
  stalls commits for milliseconds; staging fsyncs may overlap each other (D087). The same thread runs a `PASSIVE` checkpoint once no commit has come for
  1 s, or after 20 000 writes under steady load: on btrfs a checkpoint slows every file creation in the file system for
  as long as it runs (600 ms measured after a burst). A passive checkpoint never catches up with a writer that keeps
  committing, so under steady load the WAL never starts over (14 GB in a few hours of fsx, M2.9). When 64 MiB or more
  is left in it after a passive checkpoint, the writer runs a `TRUNCATE` checkpoint before its next batch, which
  copies the rest and empties the file. It runs on the writer's connection because on another one it made writes in
  the writer's transactions fail with `SQLITE_BUSY` (lost rows); between two batches a failed checkpoint loses
  nothing. Readers use a separate read connection.
- **Replies wait for the commit** (D032): a successful reply to a request that changes state (create, mkdir, unlink,
  rmdir, rename, setattr, open, write, flush, release) is sent only once the batch holding the rows it queued has
  committed (`synchronous=NORMAL`, no fsync). The fuser thread does not wait: the Reply goes into a waiter list, which
  the writer drains after each commit, and is sent from there; waiting adds no write of its own. A request that queued nothing, or whose rows are already committed, is answered at once; on the
  hot path only the rows queued by the handler's own thread count. Errors are answered at once.
- **Kernel notifications** go through a single notify thread, fed by a channel (09-sync-engine.md §9.5). They are never sent from a FUSE handler thread, because invalidating
  an inode with a request in flight on the same channel can deadlock.

## 4.4 Runtime layout

```
main
 ├─ tokio multi-thread runtime (workers = num_cpus, max 8)
 │   ├─ sync engine task
 │   ├─ journal executor (upload workers = 4, namespace worker = 1 ordered)
 │   ├─ cache scheduler (block downloads: 5 in total per session; interactive 5, readahead 2, prefetch 1; D033)
 │   ├─ auth task (proactive refresh, needs_login)
 │   ├─ logind task (system bus: delay lock, PrepareForShutdown; §14.4) and, at a stop, the flush task
 │   └─ control socket server
 ├─ store writer thread and store sync thread (§4.3)
 ├─ `pdmount-notify` thread (kernel invalidations, §9.5; owned by pdmount-fuse)
 └─ fuser BackgroundSession (4 threads, clone_fd)
```

`Session::new` performs the handshake and calls `init` (`fuser/session.rs:186`). The notifier is obtained via
`Session::notifier()` (`fuser/session.rs:493`) before `spawn()`.

Before mounting, the daemon raises its soft open-file limit to the hard limit and grows its descriptor table once, to
min(hard limit, 65 536). Each staged file holds a descriptor, and each later growth of the table makes every thread that
opens a file wait for an RCU grace period: 30–80 ms stalls of all FUSE threads at once, measured with 4 writers.
