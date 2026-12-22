# Multi-task runs: implementing several plan tasks with agents

How an orchestrating agent handles a request that covers more than one task of a milestone plan, for example
"implement M5", "M6 until M6.3", "M5 except M5.9–M5.14" or "M5.2 and M5.7". Written from the M5 agent session of
2026-11-12 (D098). Status stays in `TODO.md`; task specifications in `docs/plans/m<n>.md`; this file only describes the
procedure.

## 1. Resolve the scope

Read `TODO.md`'s task checklist for the milestone and the plan's task table (Model, Depends on) and the `[full]` marks.

| Request | Tasks |
|---|---|
| "Mn" | every open task of Mn |
| "Mn until Mn.m" | the open tasks up to and including Mn.m, in the plan table's order |
| "Mn except Mn.m[, …]" | every open task but those named; a range "Mn.a–Mn.b" excludes the tasks between them in table order |
| "Mn.a, Mn.b" / "Mn.a–Mn.b" | those tasks |

Leave out, and report as not started with the reason:
- tasks the user runs (manual runs, such as M5.6);
- tasks that need something from the user first: real-account data or setup, an exception to D028, consent for a long real-account
  run (D030);
- the milestone's exit task (the plan's "last" row), unless it is named;
- tasks whose dependencies are left out, unless the dependency is already done.

Ask the user only if the request is still ambiguous after this, and say which tasks were left out before starting.

## 2. Waves

- Order the tasks by "Depends on". A wave is the set of tasks whose dependencies are all merged; start the next wave's
  tasks as soon as their own dependencies are merged, not when the whole wave is.
- At most three agents at once. More slow each other's builds and make timing-sensitive tests flaky.
- Tell each agent which tasks run in parallel and which files they touch, so that it keeps shared code (the daemon's
  start and stop, `main.rs`, the scenario lists) to small, localized changes.
- Pre-assign decision numbers (the next free D numbers, one per task that may need one), so parallel agents do not
  collide.
- Two small tasks that build on each other (such as M5.4 and M5.5) can go to one agent as two commits.

## 3. The agent brief

Agents run with `isolation: worktree` and the model of the plan's Model column. The brief is all they know; it contains:

1. **Base check:** `git merge --ff-only <integration branch>` (or the main worktree's branch for the first wave), and the
   `git log --oneline` it must then show. A new worktree may start from an older commit; the check catches it. Then
   `scripts/seed-target.sh` (`--release` for an agent that runs the full CI): a reflink copy of the `target/` named by
   `PDMOUNT_TARGET_SEED` (AGENTS.md, "Local paths"; D147), so the first build recompiles the workspace crates and little
   else. Exit 3 means the key is missing: the agent reports it, the orchestrator asks the user (a `target/` path on the
   same btrfs file system, or `none`) and writes the answer into the main checkout's `.pdmount-local.env`.
2. **What to read:** `docs/agent-brief.md`, the task's section of the plan, and what the task's `Read:` field names
   (`docs/orchestration.md`, T10). For a task planned before D147, which has no `Read:` field, the brief names the
   `docs/design/` subsections, decisions and other sections itself.
3. **The task:** a pointer to the plan section, plus what earlier tasks provide (options, helpers, file names) and any
   facts from earlier results the task depends on.
4. **Rules:** those of `docs/agent-brief.md`, "Agent rules"; the brief adds the pre-assigned decision number and the
   tasks running in parallel with the files they touch.
5. **CI:** `docs/agent-brief.md`, "CI"; the brief names the scenarios to run when the task's section does not.
6. **At the end:** `docs/agent-brief.md`, "Finish and report"; the brief gives the commit message `Mn.k: <title>`.
7. **Report:** `docs/agent-brief.md`, "Finish and report".

## 4. Integration

- Keep an integration branch in a scratch worktree under the session's scratchpad, so that a CI run in the main worktree
  is not disturbed by checkouts.
- Cherry-pick the agents' commits in dependency order. Resolve conflicts: scenario lists and similar lists are unions;
  the decision index is regenerated (`scripts/decision-index.sh --write`), not merged by hand; two descriptions of one
  mechanism in `docs/design/` become one. After resolving: `cargo fmt --all -- --check` and both clippy runs.
- Amend each task's commit with its `TODO.md` checkbox and its entry at the top of `docs/handoff-log.md`, so that the
  one-commit-per-task rule holds.
- Read the code of every merged task once, aimed at what the agent's report does not show (lock order, exit paths,
  external input).

## 5. CI

- Agents run the quick CI. The orchestrator runs the full `scripts/ci.sh` on the integration tip once per wave or
  batch of waves, after fast-forwarding the main worktree to it, as D084 requires for `[full]` tasks and before anything
  is pushed. One full run covers every task merged so far; per-task full runs in the agents would cost about 12 minutes
  each and the merged result still needs its own run.
- `scripts/ci.sh` runs every step and reports all failures at the end (D098), so a failing unit test no longer hides the
  scenarios; use `--fail-fast` only for quick loops.
- Concurrent runs in different worktrees are safe (one locked root per scenario lane and checkout, D098 amended), but
  load makes timing-sensitive tests flaky. A failure in a test the task did not touch: rerun it once. If it fails
  again or recurs, give it to a fix agent that reproduces it under load and fixes the cause; never loosen the
  assertion. Record what was seen in `TODO.md` Known gaps until it is fixed.

## 6. Cross-task review

After the last wave, one read-only reviewer (Opus) reads the whole diff of the run. Its brief names the places where
separately written tasks meet: start and stop paths, supervisors and signals, notifications, locks and `.await`, config
defaults and documentation consistency. Fix agents take its findings, grouped by file area so they do not conflict, each
one commit (`Mn review: <what>`).

Every commit that changes code (Rust, scripts, CI) is reviewed independently before it reaches `master` (D098 amended):

- The fix agents' commits get a review round of their own: a fresh read-only reviewer with their diffs and the
  findings they answer, not the orchestrator's conclusions. Its findings go to fix agents again; rounds repeat until one
  finds nothing above a nit. A third round needs the user.
- Follow-up tasks outside a run (a change after the run, a task on its own) get the same review before the
  fast-forward.
- A mechanical rewrite (moves, citation rewrites) is checked mechanically by the reviewer: only the intended kind of
  line changed (comments only, renames with the similarity stated, equal test counts).
- Commits that change only documentation are exempt.

Then the final full CI, on the tip that includes the last round's fixes.

## 7. Finish

- Merge into `master` (fast-forward) only when the user asked for it and the final full CI passed. Never push without the
  user's agreement; before a push the publishing rules and D084 apply.
- Update `TODO.md`: Last updated, Next action, Current state, Known gaps, the checkboxes; add the session's entry at the
  top of `docs/handoff-log.md`.
- Report to the user: tasks done, decisions `proposed` that need their review (and any `accepted` decision whose status
  changed), known gaps, tasks not started and why, what the user has to do next.

## 8. Hygiene

- Stop test daemons left by agents: `fuse.pdmount` mounts under their scenario roots (`grep fuse.pdmount /proc/mounts`),
  with SIGTERM to the daemon.
- An agent that reports but stays "waiting on its own background work" keeps a task open; stop it once its report is
  in. A `while pgrep -f <pattern>` loop matches its own command line and never ends.
- After merging, remove the agents' worktrees and branches, after checking that each is clean (`git status
  --porcelain`) and its commit is on the integration branch (cherry-picked commits have new hashes). Remove the
  integration worktree and branch.
- A seeded `target/` goes with its worktree (`git worktree remove` deletes it; its reflinked blocks are freed once
  no copy uses them).
- Remove `/dev/shm/pdmount-ci-*` of removed worktrees when nothing is mounted under them (the lane roots
  `pdmount-ci-<n>-lane-<name>`, and the single roots `pdmount-ci-<n>` of runs before the lanes; each holds its `.lock`;
  older runs left a `pdmount-ci-*.lock` beside it, removed too).
- Report the sizes of the `target/` directories left (the main checkout's, the integration worktree's). When one is
  above `PDMOUNT_TARGET_MAX_GB` (`.pdmount-local.env`; asked for when missing, like the seed), ask the user before a
  `cargo clean`. The main checkout's `target/` is the seed (`PDMOUNT_TARGET_SEED`): clean it only between runs and
  rebuild it with one full `scripts/ci.sh` there before the next seeding. Never clean another session's worktree.
- Leave the user's untracked files alone.
