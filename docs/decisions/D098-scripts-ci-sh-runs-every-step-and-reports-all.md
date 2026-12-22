# D098 — `scripts/ci.sh` runs every step and reports all failures, with one locked scenario root per checkout; multi-task requests follow `docs/multi-task-runs.md`
- **Status:** accepted; amended 2026-12-16 (user): every code change is reviewed independently
- **Decided by:** user
- **Date:** 2026-11-12
- **Context:** In the M5 agent session two full CI runs (about 35 minutes each) lost their scenario half, because
  `scripts/ci.sh` stopped at a flaky unit test (`set -e`). Runs in several worktrees at once were safe only because each
  agent was told to export its own `SCENARIO_ROOT`; `ci.sh` itself fell back to the shared `/dev/shm/pdmount-tests`. The
  user asked for both to be fixed, and for the way that session handled a request for many tasks to be written down, so
  that requests like "implement Mn until Mn.m" or "Mn except Mn.m" are handled the same way each time.
- **Decision:**
  - `scripts/ci.sh` runs every step, records PASS, FAIL or SKIP and the time, and ends with a summary; it exits 1 if any
    step did not pass. Steps that need a failed one (the scenarios and `kill9` need the fake-backend build) are skipped.
    Each scenario group is its own step. `--fail-fast` stops at the first failure.
  - Unless `SCENARIO_ROOT` is set, `ci.sh` uses `/dev/shm/pdmount-ci-<cksum of the checkout's path>` (or the same name under
    `${XDG_CACHE_HOME:-~/.cache}` without a writable `/dev/shm`) and holds `flock` on `<root>.lock`; a second run in the
    same checkout fails at once. Scenario scripts run directly keep lib.sh's default root.
  - `docs/multi-task-runs.md` is the procedure for requests that cover several plan tasks: scope rules, waves, the agent
    brief, integration on a separate branch, CI (agents quick, the orchestrator full on the merged tip), a cross-task
    review, finishing and hygiene.
  - Amended 2026-12-16 (user): every commit that changes code (Rust, scripts, CI) is reviewed by an independent
    read-only reviewer before it reaches `master`: task commits through the cross-task review, and also the fix agents'
    commits and follow-up tasks outside a run. The review repeats on each round of fixes until a round finds nothing
    above a nit; a third round needs the user. Commits that change only documentation are exempt. Reason: the DS run's
    fix commits (D148's retry, the journal move, two check scripts) were checked only by their own tests and CI.
- **Alternatives:** Full CI inside every agent: about 35 minutes per task, more load and more flaky tests, and the merged
  result still needs its own run. Keeping `set -e` and rerunning failed runs: loses the rest of the run each time.
- **Consequences:** A failing run takes as long as a passing one unless `--fail-fast` is given. Roots of removed worktrees
  stay in `/dev/shm` until cleaned (the document's hygiene step). AGENTS.md points to the document.
- **Refs:** `scripts/ci.sh`; `docs/multi-task-runs.md`; docs/design/15-testing-strategy.md §15.1; D056, D084, D097.
