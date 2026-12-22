# D147 — Documents and code laid out for task agents (`docs/plans/doc-structure.md`, DS.1–DS.12): `TODO.md` under a budget with history in the handoff log, one `docs/agent-brief.md` and a `Read:` field in the task's Fields block, `AGENTS.md` slimmed, `DESIGN.md` subsections and a section index, decision entries reduced to reasons (D129 amended), engine and test files split by job, the binary crate in directories, module maps with a drift check, quiet local CI output, worktrees that find the local settings and a reflink-seeded `target/`
- **Status:** accepted (user, 2026-12-22)
- **Decided by:** claude (scope, timing and the amendments of D129 and D143 chosen by the user, 2026-12-15)
- **Date:** 2026-12-15
- **Context:** a task agent's brief loaded about 85 KB of documents before any code, about half of it unrelated to the
  task: `TODO.md` (97 KB) kept history its rules say to move, `AGENTS.md` (22 KB, loaded into every agent) was half
  test-tool reference, `DESIGN.md` could be cited by section only (§14: 93 KB), long decision entries repeated the
  specification, and the ground rules sat in M4's plan. In the code, five files exceed what one read returns (about
  100 KB), `journal.rs` held most of `impl Engine`, the workspace map in §3.1 missed 23 files, and every local CI run
  streamed 80–150 KB (inference) into the agent's context. Measurements: `docs/plans/doc-structure.md`.
- **Decision:** the plan's twelve tasks, DS.1–DS.12, run as one multi-task run (D098) after M7.0.7c:
  - budgets: `TODO.md` ≤ 20 KB, `AGENTS.md` ≤ 12 KB, `docs/agent-brief.md` ≤ 10 KB, `DESIGN.md` subsections ≤ 10 KB;
  - a task agent reads `docs/agent-brief.md`, its task section and what the task's `Read:` field names (D143 amended:
    field T10), not `TODO.md`;
  - at a milestone's consolidation, decision entries keep what was decided, why, the alternatives and a `DESIGN.md`
    pointer (D129 amended);
  - code is split by job with no behaviour change, and each crate root carries a module map that `scripts/ci.sh
    --quick` checks;
  - local CI writes a log per step and prints a summary (GitHub unchanged, `CI=true`); local settings are found from
    any worktree, and new agent worktrees get a reflink-seeded `target/` from `PDMOUNT_TARGET_SEED` in the gitignored
    `.pdmount-local.env`, asked for when missing, never in a tracked file. The copy keeps the seed's timestamps, holds
    shared `flock`s on the seed's cargo lock files (cargo 1.100 builds under exclusive locks on `.cargo-build-lock`
    and `.cargo-artifact-lock`, measured in DS.11) and then touches the worktree's tracked files: cargo gives a
    workspace crate the same unit hash in every checkout and judges its freshness by mtime alone, so without the
    touch a worktree's changed sources could pass for built.
- **Alternatives:** leaving the documents and relying on briefs to name line ranges (lines drift, and `AGENTS.md` is
  loaded regardless); moving §14.5 out of §14 (renumbers §15–§17, cited throughout); `sccache` (not installed; kept as
  the fallback if seeding does not reuse artifacts).
- **Consequences:** DS.5 (2026-12-15, user's choice of R5) applied D129's reduction once to the published entries
  D091–D142.
- **Refs:** `docs/plans/doc-structure.md`; D098, D129, D143; `docs/multi-task-runs.md`; `docs/orchestration.md`.
