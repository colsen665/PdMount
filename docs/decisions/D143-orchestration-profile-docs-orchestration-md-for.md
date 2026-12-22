# D143 — Orchestration profile `docs/orchestration.md` for multi-task runs; every new or changed plan task meets the task specification T1–T10; **user-run** marks tasks the user runs or gates
- **Status:** accepted (user, 2026-12-05)
- **Decided by:** claude
- **Date:** 2026-12-05; consolidated 2026-12-22
- **Context:** Multi-task runs follow `docs/multi-task-runs.md` (D098). The user generalized that procedure into
  Claude Code skills kept outside this repository (`orchestrate`, `init-orchestration`), which read a project's
  settings from an orchestration profile and check each task against a task specification before an agent is briefed.
  PdMount's plans did not give acceptance criteria, areas touched, size, or whether a decision may be needed, and used
  "(user)" both for tasks the user asked for and for tasks the user runs.
- **Decision:**
  - `docs/orchestration.md` is the profile: the settings, pointing to `docs/multi-task-runs.md`, which stays the
    procedure and overrides the skill where they differ. D098 is unchanged.
  - Every new or changed plan task meets the task specification T1–T10 there. Acceptance, areas, size, marks and
    whether a decision may be needed go in a Fields block at the top of the task's plan section (user, 2026-12-05).
  - T10 (D147, 2026-12-15), the `Read:` line: the design subsections, the decisions whose subject the task changes,
    other documents' sections and code items. A task agent reads `docs/agent-brief.md`, the task section and what
    `Read:` names.
  - A task the user runs or gates is marked **user-run**, with what the user does; "(user)" only means requested or
    decided by the user (user, 2026-12-05).
  - Plans written before are dated records and are not rewritten; the orchestrator fills their gaps per run, in the
    plan, with the user's approval. Tasks planned before D147 have no `Read:`; the brief names their reading.
- **Alternatives:** extra columns in the task table (rejected by the user: acceptance and areas are too long for a
  cell); no decision entry, the profile only (rejected by the user).
- **Consequences:** planning a task takes a few more lines. A run leaves out a task whose required fields are still
  missing after one question round.
- **Refs:** `docs/multi-task-runs.md`; AGENTS.md, Rules; D084, D098, D147.
- **Specified in:** `docs/orchestration.md` (settings; "Task specification").
