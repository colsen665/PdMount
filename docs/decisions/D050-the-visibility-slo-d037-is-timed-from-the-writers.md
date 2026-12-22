# D050 — The visibility SLO (D037) is timed from the writer's commit, not its local write
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-25
- **Context:** M3.20's first real-account run (m1, live) failed the 40 s marker check: B's marker showed on A after about
  39 s. The time splits into B's upload debounce and upload (about 6 s), A's wait for the next poll (30 s after the end of
  the previous poll, as the official event manager does, `cs/client/js/src/internal/events/eventManager.ts:114-123`) and
  A's paced poll, `get_nodes` and listing (about 9 s). D037 budgeted only the receiving side; `send_marker` started the
  clock at the local write, although docs/plans/m3.md M3.18 already said to wait for the writer's queue first.
- **Decision:** The marker clock starts when the writer's queue is empty (`Queue: 0 pending`; debounced files count as
  pending), i.e. when the change is committed on the server. The bound stays `sync.poll_interval` + 10 s.
- **Alternatives:** Raise the bound to `poll_interval` + 20 s, timed from the local write. Both (+15 s, from the commit).
  Poll at a fixed rate instead of a fixed delay (more often than the official clients; against D033).
- **Consequences:** The upload debounce is outside the SLO. A slow poll on the receiver (listings paced by D027) can still
  exceed it; that would show in the M3.20 runs.
- **Refs:** D037, D033, D027; docs/design/15-testing-strategy.md §15.3; `tests/scenarios/lib.sh` `send_marker`.
