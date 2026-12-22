# D064 — The kernel writeback cache stays off by default, behind `kernel.writeback_cache`
- **Status:** accepted (option part superseded by D083)
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** D017 left the writeback cache off until an M4 experiment; it becomes the default only if everything passes
  and it helps measurably (docs/plans/m4.md M4.8). Measured on the fake, Linux 6.18, frozen binary, on against off:
  - Scenario matrix (4 modes, R/G/N/A/E/M/sha): 120 of 124 against 124 of 124. A6 fails in `live`: a write on a handle
    opened before a switch to `ro` returns success, EROFS arrives at fsync and close, and until a remount the file
    has the kernel's size and reads as zeros past the daemon's end (`first` plus 6 zero bytes; `first` after the remount).
    The other three modes fail on the `ro` rule the aborted `live` run leaves behind.
  - pjdfstest passes with both, with the same counts; `FSX_DURATION=3600 tests/fsx.sh` passes with it on (62 million operations).
  - `m4.sh`: untar 12.52× against 11.09× (12 alternating runs without the network profile: 0.848 against 0.777 s, 5000
    writes instead of 11 433 but 10 101 `setattr` instead of 5101); read 1079 against 1078 MB/s; `git status` 2.72
    against 2.53× in alternating runs; fsync p99 30.2–39.0 against 30.4–52.6 ms, with one default run at 112 ms.
  - A remote edit that changes a file's size stays unseen: the file still had the old size after 60 s, closed or open.
- **Decision:** off by default. The code stays behind `kernel.writeback_cache`, with a WARN at mount, for a mount whose
  files no other device or app changes.
- **Alternatives:**
  - On by default: fails both conditions, and needs an answer to A6 and to remote size changes.
  - Remove the option: the plan keeps the code behind it either way.
- **Consequences:** the M4 exit needs no 6 h fsx with it on. The hazard that dirty pages the daemon has not seen lose the
  conflict check (§5.4.1) comes from reading the kernel; no test demonstrates it.
- **Refs:** docs/design/05-low-latency.md §5.4, §5.4.1; D017; D068; docs/plans/m4.md M4.8.
