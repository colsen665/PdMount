# D082 — `kernel.writeback_cache` applies to the My Files mount only
- **Status:** rejected (2026-10-30, by the user: with D083 there is no option to limit)
- **Decided by:** claude
- **Date:** 2026-10-30
- **Context:** M4.8 kept the writeback cache off by default and left the option for "a mount whose files no other device or app
  changes" (D064). D080 adds Computers and writable shares, which other people or devices write to by nature. With the option on, a
  remote size change is not seen, and a write can reach the daemon after the gate has closed (scenario A6).
- **Decision:** Further mounts never request `FUSE_WRITEBACK_CACHE`. D079's one mountpoint per root makes this possible, since each
  mount has its own FUSE session. When the option is set, the mount log and `doctor` say it covers My Files only.
- **Alternatives:** A per-root setting (a way to get wrong results in a share, for no measured gain: untar was 9 % slower with it);
  leaving it global (the option would then silently affect shares).
- **Consequences:** One setting has a narrower effect than its name suggests, so Appendix B must state it.
- **Refs:** docs/design/05-low-latency.md §5.4.1, docs/design/14-cli-socket-operations.md §14.5; docs/plans/m5.md M5.14; D064, D079, D080.
