# D039 — M3 is implemented task by task from `docs/plans/m3.md`, one commit per task
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-22
- **Context:** The user plans M3 with Opus, has Sonnet implement it over several sessions, and reviews the result with
  Opus. The plan must therefore be detailed and self-contained, and the review needs small, separable changes.
- **Decision:**
  - The M3 task specifications live in `docs/plans/m3.md`; status and checkboxes stay in TODO.md.
  - Each implementing session does one task. It commits after `scripts/ci.sh` passes, one commit per task, message
    `M3.n: <title>`, never pushes. This is an exception to AGENTS.md's "commit only when the user asks" for M3.
  - Deviations from the plan are recorded in the commit body and in TODO.md Handoff notes.
  - M3.1 (the P14 patch and the Q1/Q6 check on the real API) and M3.21 (exit check) are done by Opus; real-account
    runs stay user-gated (D030).
  - The M3.0 commit is tagged `m3-start`, so the final review can diff `m3-start..HEAD`.
- **Alternatives:** Leave changes uncommitted until the user reviews them (one large diff to review).
- **Consequences:** The plan's decisions D040–D043 are created as `proposed` by the tasks that implement them, for the
  user's review.
- **Refs:** docs/plans/m3.md; AGENTS.md (Git); TODO.md (M3 tasks).
