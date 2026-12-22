# D142 — M6's checks by hand on GNOME and KDE (X21, `scripts/repro/m6-desktop.sh` on a fake drive, its steps tested by `m6desktop.sh`) not run: the user accepts the risk (no machine to install on); the stubs on private buses (X6, X20) are M6's evidence, the script kept for a later check
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-20; consolidated 2026-11-20
- **Context:** M6's exit criteria (§16) include X21, the notification checks by hand on GNOME and KDE. The user cannot
  install a test build on those desktops.
- **Decision:**
  - X21 is the check by hand on the user's desktops, GNOME and KDE: run by the user with `scripts/repro/m6-desktop.sh`
    on a fake drive (a test build, the daemon started from a terminal of the desktop session; checklist in
    `docs/plans/m6.md`, "Running the M6 checks"). The script's steps are tested without a desktop
    (`tests/scenarios/m6desktop.sh`).
  - X21 is not run for M6; the user accepts the risk. M6's exit rests on the automated checks: X6, X20 and the test of
    `scripts/repro/m6-desktop.sh`, against the stub notification server, file manager and `xdg-open` on private buses,
    plus the security review (2026-11-20). The script and its checklist stay for a later check.
- **Alternatives:** wait with the M6 release until a desktop is available (not possible now); run X21 on another
  desktop (none named).
- **Consequences:** not seen on a real desktop: how GNOME Shell and Plasma show the text (the two lines, escaping, how
  long a notification stays), **Show** through Files or Dolphin (`FileManager1.ShowItems`, the copy selected), a missed
  conflict at a real login, and V-5 (names that look like addresses become links), whose fix needs a desktop to choose.
  A desktop that differs from the stubs may show a notification badly or open nothing on **Show**; a conflict is still
  listed by `pdmount conflicts list` and `status` (D140).
- **Refs:** docs/design/15-testing-strategy.md §15.3 (X21), docs/design/16-milestones.md §16; docs/plans/m6.md, "Running the M6 checks"; docs/security/2026-11-20-review/;
  D139, D140.
  - Merged from: D142 (user, 2026-11-20), D141 in part: X21 as the checks by hand and the test of its script (claude,
    2026-11-20, accepted by user 2026-11-20).
