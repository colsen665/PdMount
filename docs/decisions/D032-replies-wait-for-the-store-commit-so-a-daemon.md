# D032 — Replies wait for the store commit, so a daemon crash loses nothing acknowledged
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-20
- **Context:** Scenario G5 in `crash` mode lost git's last checkout steps (the `index.lock` → `index` rename, the HEAD
  update). The daemon had answered those requests, but their store rows were still queued when `kill -9` came, and git
  does not fsync them. §5.6 promised only fsync'd data across a crash, so this was allowed, but a daemon crash (bug, OOM
  kill) is far more likely than a power loss, and it left repositories half switched. TODO.md Q9 offered (a) fsync in the
  scenarios before the kill, or (b) commit the store before replying. The user chose (b), to be measured against the
  §5.7 SLOs.
- **Decision:**
  - A successful reply to a request that changes state (create, mkdir, unlink, rmdir, rename, setattr, open, write,
    flush, release) is sent once the store batch holding its rows has committed with `synchronous=NORMAL` (written to the
    WAL, no fsync). The fuser thread hands the Reply to the store writer and goes on; requests that queued nothing are
    answered at once. A crash of the daemon then loses nothing the kernel was told. A power loss still loses what was
    not fsync'd.
  - The writer never waits for the disk. A sync thread acknowledges durable writes after fsyncing the WAL (what
    `synchronous=FULL` did at commit), and checkpoints when the store is idle for 1 s or after 20 000 writes.
  - Staging removals are batched for 1 s to share one fsync.
- **Alternatives:**
  - (a) fsync before the kill in the scenarios: no hot-path cost, but real daemon crashes keep losing acknowledged
    renames.
  - Blocking the fuser thread until the commit: same guarantee, but 4 threads would serialize on the writer.
  - `synchronous=FULL` per reply: a fsync per namespace operation, several ms on SSD.
- **Consequences:**
  - Measured 2026-10-20 with `scripts/bench/latency.sh` (Python client timing 8 operations per iteration, fake backend
    on tmpfs, daemon state on the btrfs SATA SSD or on tmpfs; 1 client × 2000 iterations and 4 × 1000), p99 in µs,
    baseline (replies not deferred) → D032: btrfs 1 client create 84 → 214–285, other namespace ops 25 → 141–259, write 21 → 54–58; btrfs 4
    clients create 149 → 300–321, others 49 → 251–317, write 39 → 210–218; tmpfs 4 clients create 119 → 303, others
    76 → 262, write 63 → 210. Every case is within §5.7 (namespace < 2 ms, write < 1 ms); the maximum stayed ≤ 1.7 ms.
  - Getting there exposed three older stalls that hit every case, baseline included, and were fixed with it: the
    descriptor table growing under load (§4.4), staging files closed under the staged-map lock while btrfs flushed them,
    and inode reservations running out (now 16 384 at a time). Before D032's sync thread, a reply could also wait behind
    a `synchronous=FULL` batch: btrfs create p99 was 12 ms.
  - Proptests' `kill()` (store flushed first) now models the mount exactly.
  - RQ6 reworded by the user (2026-10-20) to match: acknowledged writes survive a daemon crash; fsync'd writes also
    survive a power loss.
- **Refs:** docs/design/04-concurrency.md §4.3, §4.4, docs/design/05-low-latency.md §5.2, §5.6, docs/design/07-write-path.md §7.1; crates/pdmount-core/src/store/mod.rs (`Store::after`, `Syncer`);
  crates/pdmount-fuse/src/lib.rs (`PdFs::committed`); TODO.md Q9.
