# Orchestration profile

Settings for running several tasks with agents (the `orchestrate` skill, D143). The procedure is
`docs/multi-task-runs.md` (D098); this file and the documents it names override the generic skill.

| Key | Value |
|---|---|
| Procedure | `docs/multi-task-runs.md` (D098) |
| Plans | `docs/plans/m<n>.md`, one section `## M<n>.<k>: <title>` per task. IDs `M<n>.<k>`; sub-tasks `M<n>.<k>.<j>`; parts with a letter (`M5.10a`) |
| Task table | The plan's `## Tasks` table: Task, Title, Model, Depends on. The full-CI mark `[full]` is on the task's line in `TODO.md` ("M<n> tasks") and in its Fields block |
| Exit task | The row whose title begins "Exit check" (M3.21, M4.16, M5.8, M6.5; not always the last row: M4.17.n follows M4.16), or `exit` in the Fields block; never started unless named |
| User-run tasks | Marked **user-run** in the task's Fields block, with what the user does (D143). "(user)" in a plan only means requested or decided by the user. Older plans: **user-gated**, or a title that names manual runs (M5.6). Also left out: tasks that need real-account data or setup, an exception to D028, or consent to a long real-account run (D030) |
| Status files | `TODO.md` (Last updated, Next action, task checklist, Handoff notes, Known gaps) and `docs/handoff-log.md`; orchestrator only. A task is done when its checkbox in `TODO.md` is ticked, in the task's commit |
| Pre-assigned IDs | Decisions `D<n>`, one file each in `docs/decisions/` (next free number in the index, `docs/decisions.md`; how the agent records it: `docs/agent-brief.md`, "Agent rules"); fork patches `P<n>` in `docs/sdk-patches.md` for a task that may add one |
| Docs agents update | `docs/agent-brief.md`, "Agent rules" |
| Brief reading list | `docs/agent-brief.md`; the task's plan section; what its `Read:` field names (T10) |
| Quick CI | `scripts/ci.sh --quick` and the task's scenarios: `docs/agent-brief.md`, "CI" |
| Full CI | `scripts/ci.sh`, about 12 minutes; when: AGENTS.md "Which CI" (D084); run by the orchestrator on the merged result (`docs/multi-task-runs.md` §5) |
| CI isolation | `docs/agent-brief.md`, "CI" (D098) |
| Worktree setup | After the base check, `scripts/seed-target.sh` seeds the agent's `target/` (`docs/multi-task-runs.md` §3 item 1, D147); exit 3: ask the user for `PDMOUNT_TARGET_SEED` |
| Max agents | 3 |
| Agent rules | `docs/agent-brief.md`, "Agent rules" |
| Commit | `M<n>.<k>: <title>`, ending with the model's `Co-Authored-By` trailer; one commit per task. In a multi-task run the user asked for, agents commit and the orchestrator cherry-picks (`docs/multi-task-runs.md` §3–4); otherwise only when the user asks |
| Integration target | `master`, fast-forward, only when the user asks and after the final full CI. Push only with the user's agreement (publishing scan); releases as AGENTS.md "Release" says |
| Merge rules | `docs/multi-task-runs.md` §4 |
| Review focus | `docs/multi-task-runs.md` §6 |
| Per-task review | `/code-review medium <branch>` on each task's branch before its cherry-pick; tasks that change only documentation exempt; `/simplify` off (user, 2026-12-16). Fix commits and follow-ups: `docs/multi-task-runs.md` §6 (D098 amended) |
| Driven check | Not used (user, 2026-12-16): PdMount has no interactive screen; its behaviour is checked by the scenario scripts in the quick and full CI |
| Security reviews | A task whose title names a security review, or the security step of an exit check. Threat model `docs/security/threat-model.md` (D070); reports in `docs/security/<date>-review/` (area reports, `verification.md`). Reviewers and verifier on Fable/high; each report names the model and effort of every reviewer and of the verifier |
| Hygiene | `docs/multi-task-runs.md` §8 |
| Log | Not used (user, 2026-12-16) |
| Not met | P1 in part: tasks planned before D143 have no Fields block; `orchestrate` works out or asks for T4–T6, T8 and T9 for each run. P7 in part: plans name a model but no effort level; agents then run at their usual effort. T10 in part: tasks planned before D147 have no `Read:` field; the brief names their reading instead |

## Task specification

Every new or changed task meets this before `orchestrate` runs it. `orchestrate` checks it for each task in scope and
leaves out a task that still lacks a required field. Plans written before D143 are dated records and are not rewritten.

| # | Field | Required | Where and how it is written in this project |
|---|---|---|---|
| T1 | ID and title | yes | The plan's `## Tasks` table and the section heading `## M<n>.<k>: <title>` |
| T2 | Depends on: task IDs, or "none" | yes | The "Depends on" column: task IDs, a milestone (`M6`), or `—` |
| T3 | Specification: what to build and why, the decisions it follows | yes | The task section's text, naming its decisions (`D<n>`) and patches (`P<n>`) |
| T4 | Acceptance: the tests and scenarios that must pass, and the tests the task adds | yes | Fields block, `Acceptance:`; scenario IDs from docs/design/15-testing-strategy.md §15.3 and scenario scripts. For a read-only report: its output and the questions it must answer |
| T5 | Areas touched: modules, files or shared code it changes | yes | Fields block, `Areas:`: crates and modules, fork patches, documents |
| T6 | Size: fits one agent, or the parts it is split into | yes | Fields block, `Size:`: `one agent`, or the parts `M<n>.<k>a`, `M<n>.<k>b` |
| T7 | Model and effort suited to its complexity | recommended | The "Model" column; an effort level after the model when it matters (`Opus, high`) |
| T8 | Marks: exit task, user-run (and what the user does), needs from the user, full CI, security review | when they apply | Fields block, `Marks:` with `[full]`, `**user-run**: <what the user does>`, `needs: <real account, D028 exception, D030 consent>`, `security review`, `exit`. `[full]` also on the task's line in `TODO.md` |
| T9 | Whether it may need a new decision (an ID is then pre-assigned) | yes | Fields block, `Decision:`: `may need one` or `none` |
| T10 | Reading: what the agent reads beside `docs/agent-brief.md` and the task section | yes, for tasks planned from D147 on | Fields block, `Read:`: design subsections by file and number (`docs/design/06-read-path.md §6.3.1`; list them with `scripts/doc-index.sh docs/design`), never line numbers; a decision only where the task changes its subject; other documents' sections (`docs/sdk-patches.md` P27); code items where known (`vfs.rs` `impl Tree`, `engine/tests/support.rs`) |

The Fields block is the first thing in the task's section:

```markdown
## M7.1: <title>

- Acceptance: <tests and scenarios that must pass; tests the task adds>
- Areas: <crates, modules, fork patches, documents>
- Size: one agent
- Decision: may need one
- Marks: [full]
- Read: <docs/design/ files and subsections; decisions whose subject the task changes; document sections; code items>

<specification>
```
