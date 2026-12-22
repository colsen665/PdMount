# D122 — M5's scope and exit: Computers (M5.11 read-only, M5.14b read-write) are out of M5's scope, no device on the test account, their specification kept for later; X10 gets no scenario of its own, x17's thumbnail checks and the bulk-read guard's mounted and unit tests count for M5's exit
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-15; consolidated 2026-11-17
- **Context:** D078 and D080 put Computers into M5: read-only in M5.11, read-write in M5.14b. Neither could be built or
  checked: the test account has no device (M5.9's question 3), and M5.11 was skipped and M5.14 split for that reason.
  docs/design/16-milestones.md §16 also lists X10 (open a folder of 2,000 images in a file manager on the fake with the network profile,
  thumbnails on and off, then the same in My Files) among M5's exit criteria; no script for it was written, and its two
  halves were built and tested separately in M5.10b and M5.13b. M5.8, the exit check, needed to know whether M5 waits for
  either.
- **Decision:**
  - **Computers are out of M5's scope.** M5.11 and M5.14b are dropped from M5 and get no milestone for now; their
    specification stays in `docs/plans/m5.md` for when a device exists on the test account. M5's exit criteria (
    docs/design/16-milestones.md §16) lose Computers, X8's device part and X9's test device; `kind = "computers"` stays refused.
  - **X10 gets no scenario of its own.** It counts as covered by x17 (a month's thumbnails in every size, their
    `Thumb::URI` and `Thumb::MTime`, no rewrite of ones already there), `crates/pdmount-fuse/tests/bulk_read.rs` (a burst
    of opens on a mount becomes a scan with paced downloads) and the guard's unit tests (`engine/tests/scan.rs`,
    `scan.rs`, the scan tests in `cache/tests.rs` and `photos/tests/session.rs`).
- **Alternatives:**
  - Waiting for a device: blocks the M5 release on an account change with no date. Moving Computers to M6: the same
    block, one milestone later.
  - A scenario for X10 with a real file manager: needs a display, which the sandbox user lacks; one with a scripted
    stand-in would repeat what the tests above check.
- **Consequences:**
  - M5 exits with My Files, Shared-with-me (read-write where the role allows) and Photos (read-only). D080's write path for
    Computers is unbuilt; the tree, router and poller of D110 already allow a device's tree.
  - No end-to-end run of a file manager with the thumbnail cache on against one with it off; M5.9's question 6 (Thunar and
    tumbler on a fake mount) stays optional, for the user.
- **Refs:** D078, D079, D080, D081, D110, D111, D115; docs/design/01-goals-requirements.md RQ8, docs/design/14-cli-socket-operations.md §14.5, docs/design/15-testing-strategy.md §15.3 (X8, X9, X10), docs/design/16-milestones.md §16, docs/design/appendix-b-configuration.md;
  `docs/plans/m5.md` (M5.9, M5.11–M5.14).
  - Merged from: D122 (user, 2026-11-15), D123 (user, 2026-11-15).
