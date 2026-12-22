# D057 — How the M4 exit criteria are measured: fake network profile, benchmark definitions, SLOs in the daemon
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-28
- **Context:** docs/design/16-milestones.md §16 states the M4 exit criteria in one line each ("`git status` on warm git.git ≤ 2× local
  btrfs", "untar of 5k small files ≤ 3× local", "cached sequential read ≥ 500 MB/s", "`cache gc` holds the cap ±5 %",
  "§5.7 SLOs met", all "over the fake backend with an 80 ms RTT / 20 MB/s profile"). Each needs a dataset, a
  procedure and a number, fixed before the baseline (M4.5), so that later fixes are measured the same way.
- **Decision:**
  - **Network:** the fake's network profile (docs/design/15-testing-strategy.md §15.1, M4.2) with rtt 80 ms and 20 000 000 B/s each way: one
    RTT per call, one per 150 children or ids, three per upload, transfers on one shared pipe per direction per
    process.
  - **Harness:** `scripts/bench/m4.sh [git|untar|read|slo|gc|all]`: release build with `--features fake-backend`,
    profile `bench`, state and cache in `BENCH_ROOT` (default `~/.cache/pdmount-bench`, the disk: §5.7 is defined
    on SSD), the fake drive in tmpfs (a real backend writes nothing locally), local comparisons in
    `$BENCH_ROOT/local` on the same filesystem. The profile has the default config except `cache.max_bytes = 4GiB`.
    Results go to `target/bench/m4-<date>/report.md` (row, mount, local, ratio or value, limit, PASS/FAIL/SKIP) with
    raw logs; the exit status is 1 if a row fails. Not part of `scripts/ci.sh`.
  - **git:** a mirror of `https://git.kernel.org/pub/scm/git/git.git` (cloned once, its HEAD recorded); local and
    mount each `git clone --no-hardlinks --branch v2.50.0`; the mount's queue drains; `sync -f` after the local clone
    (its writeback slowed the local side's first runs); `git status` twice untimed per side, then 11 timed pairs, local then mount, so a slow spell of the disk hits both sides (M4.6.3; was 5 runs per
    side, one side after the other). `git.log` notes whether the first timed run rewrote the mount's `.git/index`
    (its mtime and `queue_pending` before and after); `git-stats.json` holds the daemon's stats over the timed runs.
    Pass: median(mount) / median(local) ≤ 2.0.
  - **untar:** `scripts/testdata/make-untar-dataset.sh`, a deterministic tar of 5000 files of 0–16 KiB in 100
    directories on 2 levels, mode 0644, fixed mtimes. Three `tar -xf` per side into fresh directories, timed until
    `tar` exits (time to acknowledgement); the mount's queue drains between runs. Pass: median ratio ≤ 15.0 (3.0
    until M4.5, D065).
  - **read:** a deterministic 1 GiB file, read once through the mount (download), then a remount (daemon RAM cold,
    disk cache warm), the page cache dropped (`POSIX_FADV_DONTNEED`), and a sequential read in 1 MiB reads. Pass:
    ≥ 500 MB/s (10^6 bytes).
  - **gc:** `cache.max_bytes = 512MiB`, 6 files of 256 MiB read through the mount while `du -sb` of the block cache
    is sampled every second, then `pdmount cache gc` and one more sample. Pass: every sample ≤ 1.05 × the cap, the
    last ≤ the cap. SKIP while `cache gc` does not exist (M4.9); the samples are still taken.
  - **slo:** `pdmount stats --reset`; latency.sh's workload (4 clients × 1000 iterations of create, write 4 KiB,
    every tenth an fsync, close, chmod, rename, mkdir, rmdir, every second an unlink), the read row's sequential
    read and 5 runs of the git row's `git status`; then `pdmount stats --json | scripts/bench/slo.py`. Pass: p99 per
    histogram key below the §5.7 limit (`getattr`, `lookup`, `readdir`, `readdirplus` 1 ms; `create`, `mkdir`,
    `unlink`, `rmdir`, `rename`, `setattr` 2 ms; `write` 1 ms; `read_ram` 1 ms; `read_disk` 5 ms; `fsync` 30 ms, 10 ms until M4.5, D066) and
    `hot_path_network_calls == 0`. A key without samples fails, except `readdir`/`readdirplus` (the kernel chooses)
    and `read_ram`. Latencies are the daemon's own (§5.8: callback entry to reply, commit waits included).
  - **Network counts:** the "first byte" and "first listing" rows of §5.7 are counts of backend calls, not times;
    engine tests check them with the per-method backend counts
    (`first_bytes_and_listings_cost_the_slo_round_trips`).
- **Alternatives:**
  - Client-side timing (`latency.sh`, `read.sh`): includes the kernel and the client, and §5.7 is defined in the
    daemon.
  - A git.git tree as files instead of a clone: `git status` would not see a repository written the way git writes
    one.
  - A real network shaper (`tc netem`): needs root, and would shape the whole machine.
- **Consequences:** M4.5 takes its baseline with this harness, and the M4.16 exit check reruns it. The git and untar
  rows, and so the slo row, need M4.4: pending files hold a descriptor each until then, and the first run (2026-10-28)
  hit EMFILE during the checkout of git.git (about 4700 files). The gc row passes only after M4.9.
- **Refs:** docs/design/05-low-latency.md §5.7, §5.8, docs/design/15-testing-strategy.md §15.1, docs/design/16-milestones.md §16; docs/plans/m4.md M4.2, M4.3; D056. Limits amended in M4.5 by D065
  (untar) and D066 (fsync); M4.6.3 changes the git row's method (its ratio ranged 0.42–2.68 over the three M4.5
  runs). Accepted by user 2026-11-01.
