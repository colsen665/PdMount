# D048 — The M3 soak runs 3 h instead of 24 h; the risk is accepted
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-23
- **Context:** The M3 exit criteria (docs/design/16-milestones.md §16) and task M3.19 asked for a 24 h soak on the fake. The user cut it to
  3 h and accepted the risk.
- **Decision:**
  - The soak runs 3 h (`SOAK_DURATION=10800`), still on the fake only (D030).
  - Its loops are rescheduled so that each fault recurs within 3 h: network flaps every 40 ± 10 min (was 2 h ± 20 min),
    token expiry every 60 min from minute 30 (was every 6 h, which a 3 h run would never reach).
  - The RSS check compares the last third of the run with the window from 1/6 to 1/3 of the run (at 3 h: the last hour
    against minutes 30–60), instead of fixed hours.
- **Alternatives:** The 24 h run as planned: not wanted by the user.
- **Consequences:** Faults that take many hours to show can pass the M3 exit unseen: slow memory or disk growth (an RSS
  increase below 25 % over the run, store or cache growth), rare races that need more loop iterations, and timers longer
  than the run. A longer run needs only a larger `SOAK_DURATION`.
- **Refs:** docs/design/15-testing-strategy.md §15.1, docs/design/16-milestones.md §16, docs/design/17-risks.md §17; docs/plans/m3.md (M3.19); TODO.md M3.19.
