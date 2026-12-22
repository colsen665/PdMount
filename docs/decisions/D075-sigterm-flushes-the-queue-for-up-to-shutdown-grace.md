# D075 — SIGTERM flushes the queue for up to `shutdown_grace`, 90 s by default; warning at the next start (widens D062)
- **Status:** accepted (start of the flush amended by D091)
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** D062 (M4.12) has shutdown wait only for running uploads, so a change made just before logout stays on this
  machine until the next mount, and other devices do not see it.
- **Decision:**
  - Every SIGTERM, SIGINT or SIGHUP uploads what was queued at that moment, skipping the debounce, up to
    `timeouts.shutdown_grace`, configurable, default 90 s (was 30 s). This covers service stops and autostart alike.
  - No wait while offline or in `needs_login`; parked entries are not waited for; rate limits and backoff apply as usual.
  - What is left stays in the journal and resumes at the next mount. That mount warns with a desktop notification and a log line.
- **Alternatives:** 10 minutes (logout feels hung, and system stop limits need root changes); no limit (the service manager kills
  the daemon anyway).
- **Consequences:** Logout and shutdown can take up to 90 s when changes are pending, and take no longer when there are none. A 2 GB
  upload at 20 MB/s just misses the default. Unit stop timeouts are grace + 30 s. Whether the network is still up at SIGTERM
  depends on the system: M5.0 measures that before M5.1 is built, and if it is not, the requirement needs another mechanism
  on that system. `unmount --wait` keeps its 10 minutes.
- **Refs:** docs/design/14-cli-socket-operations.md §14.4; docs/plans/m5.md M5.0–M5.2; docs/plans/m4.md M4.12 (D062).
