# D037 — Visibility SLO for remote changes: `sync.poll_interval` + 10 s
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-22
- **Context:** docs/design/16-milestones.md §16 asked for remote changes to be visible within 30 s for M3. D033 fixes the event poll
  interval at a minimum of 30 s, as the official clients do, so the worst case is 30 s plus the `get_nodes` fetch, the
  listings and the D027 pacing: a hard 30 s bound cannot be met without polling faster than the official clients.
- **Decision:** The M3 exit criterion becomes "remote changes visible within `sync.poll_interval` + 10 s" (40 s at the
  default). D033 stays unchanged.
- **Alternatives:** A median of 30 s with a maximum of 45 s (needs many samples per run). A hard 30 s (needs polling
  below 30 s, against D033).
- **Consequences:** Every `second`-mode scenario run measures the delay with a marker file and fails above the bound
  (docs/plans/m3.md M3.18). E1's limit (75 s) is tightened to 40 s in M3.18. A conflicting file that stays open for
  writing surfaces only at close or at `upload.max_dirty_age`; the SLO covers visibility, not that case.
- **Refs:** docs/design/09-sync-engine.md §9.2, docs/design/16-milestones.md §16; D033; docs/plans/m3.md M3.18.
