# D143 — Orchestration profile `docs/orchestration.md` for multi-task runs (pointing to `docs/multi-task-runs.md`, D098 unchanged); every new or changed plan task meets the task specification T1–T10, with a Fields block (Acceptance, Areas, Size, Decision, Marks; T10 `Read:` added by D147) in its plan section; **user-run** marks tasks the user runs or gates
- **Status:** accepted (user, 2026-12-05)
- **Decided by:** claude
- **Date:** 2026-12-05 (amended 2026-12-15 by D147: T10 `Read:`, brief reading list)
- **Context:** Multi-task runs follow `docs/multi-task-runs.md` (D098). The user generalized that procedure into
  Claude Code skills kept outside this repository (`orchestrate`, `init-orchestration`): the procedure in the skill, a
  project's settings in an orchestration profile. The skill checks each task in scope against a task specification
  before an agent is briefed. PdMount's plans so far gave ID, title, model, dependencies and the specification text, but
  not acceptance criteria, areas touched, size or whether a decision may be needed; those lived in the prose or in the
  orchestrator's head. Plans also used "(user)" both for tasks the user asked for and for tasks the user runs.
- **Decision:**
  - `docs/orchestration.md` is PdMount's orchestration profile: the settings for multi-task runs, pointing to
    `docs/multi-task-runs.md`, which stays the procedure and overrides the skill where they differ. D098 is unchanged.
  - Every new or changed plan task meets the task specification T1–T9 in that file. Acceptance, areas touched, size,
    marks and whether a decision may be needed go in a Fields block at the top of the task's plan section (user,
    2026-12-05).
  - A task the user runs or gates is marked **user-run**, with what the user does; "(user)" only means requested or
    decided by the user (user, 2026-12-05).
  - Plans written before this decision are dated records and are not rewritten; the orchestrator fills their gaps per
    run, with the user's approval, in the plan.
  - Amended by D147 (2026-12-15): T10, a `Read:` line in the Fields block naming the `DESIGN.md` subsections, the
    decisions whose subject the task changes, other documents' sections and code items; a task agent reads
    `docs/agent-brief.md`, the task section and what `Read:` names. Older tasks keep no `Read:`.
- **Alternatives:** Extra columns in the task table (rejected by the user: acceptance and areas are too long for a
  table cell). No decision entry, the profile only (rejected by the user).
- **Consequences:** Planning a task takes a few more lines. An orchestrated run leaves out a task whose required fields
  are still missing after one question round. AGENTS.md has a rule and a document-map line for the profile.
- **Refs:** `docs/orchestration.md`; `docs/multi-task-runs.md`; AGENTS.md, Rules; D098, D084. Accepted by user 2026-12-05.
