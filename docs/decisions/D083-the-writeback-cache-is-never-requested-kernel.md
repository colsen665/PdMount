# D083 — The writeback cache is never requested; `kernel.writeback_cache` is removed (supersedes part of D064)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** D064 kept the option for a mount whose files no other device or app changes. Its measurements (D064) show no
  benchmark gain worth having: untar 9 % slower, reads unchanged, `git status` slightly slower; fsync p99 and the SLO count were
  a little better, within a spread that may be noise. Large-file writes and a real network were not measured. Further roots (D078,
  D080) would each need the option limited (D082). D064 had set removal aside only because the M4 plan kept the code.
- **Decision:** `FUSE_WRITEBACK_CACHE` is not requested on any mount. The key, its WARN and the test switches `KERNEL_WRITEBACK` and
  `PDMOUNT_TEST_WRITEBACK` are gone. Supersedes the option part of D064; "off" and its measurements stand.
- **Alternatives:** Keep it for My Files only (D082, rejected): a setting that can cost correctness, for no measured gain.
- **Consequences:**
  - A6's failure, unseen remote size changes and the conflict hazard of unseen dirty pages cannot occur through this path.
  - A profile that still has the key fails to load, as with any unknown key (the parser rejects them); the line must be removed.
  - Trying it again means restoring about 10 lines and rerunning the M4.8 suite.
- **Refs:** docs/design/05-low-latency.md §5.4, §5.4.1; docs/plans/m5.md M5.1; D017, D064, D082.
