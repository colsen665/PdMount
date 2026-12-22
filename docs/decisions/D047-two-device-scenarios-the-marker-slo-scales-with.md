# D047 — Two-device scenarios: the marker SLO scales with the number of change pages; catch-up barriers; the fake daemon ends `needs_login`
- **Status:** accepted
  Accepted by user 2026-10-26.
- **Decided by:** claude
- **Date:** 2026-10-22
- **Context:** M3.18 runs the existing scenarios with a second device (`second` mode) and adds the M scenarios. D037 sets
  the visibility SLO at `poll_interval` + 10 s (40 s) for a remote change. Measured on the fake with two daemons: a single
  change shows within 26–36 s, but a scenario that makes hundreds of changes (a git repository, 200 rsync'd files) needs more
  than one event page of 50, and the daemon applies a page in about 12 s because listings and lookups are paced (D027); the
  fake's trash purges (events in pages of 50) and the previous scenario's backlog add to it. Separately, nothing ended
  `needs_login` on the fake: no sign-in exists, and `fault clear` did not kick the probe (M3.16 left the kick to the login).
- **Decision:**
  - The marker check keeps D037's 40 s for the first page of changes and adds 15 s per further page of 50 changes the
    scenario made (counted in the fake's change log; the real account gets no allowance until M3.20 has data).
  - Before a `second` run (and before E1) the devices wait for each other's earlier events with a marker each way, so the
    check times the scenario's own changes and A has applied what checks on B wrote (`git status` refreshes the index; A then
    deleting that file would revive it, M4).
  - A fake-backend daemon in `needs_login` kicks the probe every 2 s (`watch_fake_session`), standing in for the user
    signing in again; the first answer after `fake fault clear` ends the state.
  - E1's limit goes from 75 s to D037's 40 s.
- **Alternatives:** A flat 40 s (fails on big scenarios for reasons of pacing, not of the sync); a flat 120 s (hides a
  regression of the poll loop); no check outside the dedicated visibility tests (the plan wants it in every `second` run).
- **Consequences:** `second` runs take as long as the daemons need to digest the changes: the CI set (r1, r3, g3 with 30
  commits, a1) takes about 5 minutes. On the real account the check may need an allowance too; M3.20 decides.
- **Refs:** docs/design/15-testing-strategy.md §15.1, §15.3; `tests/scenarios/lib.sh` (`second_marker`, `send_marker`, `event_barrier`),
  `crates/pdmount/src/daemon.rs` (`watch_fake_session`).
