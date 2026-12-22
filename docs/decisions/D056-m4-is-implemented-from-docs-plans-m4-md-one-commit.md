# D056 — M4 is implemented from `docs/plans/m4.md`, one commit per task, several tasks per session allowed
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-27
- **Context:** M4 is planned like M3 (D039): Opus plans and triages, Sonnet implements, Opus reviews. D039 covered M3
  only. The user asked to allow several tasks in one session where the context suits, with the batches recommended up
  front.
- **Decision:**
  - The M4 task specifications live in `docs/plans/m4.md`; status and checkboxes stay in TODO.md.
  - A session does one task or a batch from the plan's "Sessions" table. Each task gets its own commit once
    `scripts/ci.sh` passes, message `M4.n: <title>`; nothing is pushed. This is an exception to AGENTS.md's "commit
    only when the user asks" for M4, as D039 was for M3.
  - Deviations from the plan are recorded in the commit body and in TODO.md Handoff notes.
  - The efficiency items of the pre-M4 review (E1–E19) are measured first: benchmarks and the fake's network profile
    come first, then an Opus triage (M4.5) chooses the fixes. One real-account task (M4.15) checks P7 and Q7, gated
    by the user (D030). git.git for the benchmark comes from kernel.org (D023).
  - The M4.0 commit is tagged `m4-start`, so the final review can diff `m4-start..HEAD`.
  - The plan's decision numbers D057, D058 and D060–D070 are reserved for its tasks.
- **Alternatives:** One task per session (D039's rule): more sessions for small tasks. No commits until review: one
  large diff.
- **Consequences:** Commits stay per task, so the review can still take them one at a time.
- **Refs:** docs/plans/m4.md; AGENTS.md (Git); TODO.md (M4 tasks); D039.
