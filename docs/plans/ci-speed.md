# CI speed-up: scenario lanes, overlapped builds, parallel test binaries

Plan for shortening `scripts/ci.sh` (user, 2026-12-17: the measured proposals become plan tasks). Not a milestone. The
measurements and the proposals' reasoning are in a local report that is not in the repository; the numbers this plan
relies on are repeated below. No task needed a decision of its own (CI.1 amended D098; D152 is about CI.3's finding).
Status stays in `TODO.md` once the work starts.

## Measurements

| Run | Commit, date | Wall time | Notes |
|---|---|---|---|
| `scripts/ci.sh` (full run of D084), agent worktree, warm `target/` | 2026-12-16 | 3,033 s | scenario steps 2,846 s (93.8 %); x16 failed after 1 s |
| `scripts/ci.sh`, main checkout after a rebuild | 2026-12-16 | 3,664 s | scenario steps 3,295 s (89.9 %); all passed |
| `scripts/ci.sh --quick`, warm | 2026-12-16 | 137 s | the test step 94 s of running after 24 s of compiling |
| The full run's steps and commands, scenarios in six lanes (scratch script, not in the repository) | `f3c3a12`, 2026-12-17 | 810 s | all passed; details below |

The six-lane run (observed, from its output): the quick steps took 167 s with the release build running beside them;
the fake-backend build 12 s; the lanes then ran together for 452 s, each with its own `SCENARIO_ROOT` under `/dev/shm`
and its own `LOG_DIR` under `target/ci/`:

| Lane | Scenarios | Wall time |
|---|---|---|
| crash | `live crash` set (r1 r3 r4 r6 r7 g3 g4 g6 g6_read n1 a1 a6 sha), the share step (r1 g1), m6desktop, kill9 | 184 s |
| second | r1 r3 g3 a1 in `second` | 205 s |
| l1 | x16 x12 x17 queue ops svc x3 x19 | 261 s |
| l2 | e1 m1 m5 m7 x1 | 378 s |
| l3 | e2 x2 x4 x6 x13 x20 | 378 s |
| l4 | m3 m4 m6 x11 x14 x15 x18 | 452 s |

Single scenario times stayed within a few seconds of the sequential runs (e1 168 s, m7 219 s, x20 98 s), except `a1
[second]`: 106 s against 436 s in both sequential runs (observed). Inference: in the sequential run, `a1 [second]`
waited for device B to apply the events that the lane's earlier scenarios left (`prepare_mount`), and its own lane had
fewer. (Corrected by CI.3, `docs/reports/ci3-second-waits.md`: it waited mostly for device A.) Not measured in that run:
peak `/dev/shm` use, load average, CPU time, x16's "Other's Incoming:" wait.

Inference from the table: the scenarios are bound by timers (30 s polls, a 90 s offline window, 40 s visibility
checks), not by CPU, so lanes shorten the run until the longest lane is one long scenario chain.

## Tasks

| Task | Title | Model | Depends on |
|---|---|---|---|
| CI.1 | Scenario lanes in `scripts/ci.sh`, per-scenario logs kept, the release build overlapped | Opus, high | the user's agreement to amend D098 |
| CI.2 | Test binaries run in parallel | Sonnet | — |
| CI.3 | Second-run waits: where `a1 [second]`'s time goes (report) | Sonnet | CI.1 |
| CI.4 | The CI's temporary files in a configured directory (`PDMOUNT_CI_TMP`) | Sonnet | — (before CI.1 and CI.2: user, 2026-12-18) |

CI.1 and CI.2 both change `scripts/ci.sh` (CI.1 the scenario part and the release build, CI.2 the test step and
`excerpt`); they can run side by side, and the second cherry-pick may need a merge in the step list. Not planned:
fake-only shorter timers (the user's call: they conflict with the service rule in `cs/README.md`); an option to rerun
only what failed (it needs a decision on what counts as a D084 full run).

## CI.1: Scenario lanes in `scripts/ci.sh`, per-scenario logs kept, the release build overlapped

- Acceptance: 5 full runs (`scripts/ci.sh`, no flag) on one commit all pass, each under 20 min on this machine with no
  other CI running; their per-lane times, peak `/dev/shm` use (sampled every 10 s), load average and x16's
  "Other's Incoming:" wait are in the commit message's body; `--lanes 1` runs the scenarios in today's order and
  passes once; a full run with one scenario made to fail (for the check only, not committed) shows that scenario's
  line, its log's path and the lane's name, and every other lane's result; two full runs in two worktrees at once both
  pass or the second is refused with a message, as today; `tests/selftest-scripts.sh` covers the lane roots' locks
  and the `--lanes` parsing; `scripts/ci.sh --quick` unchanged in what it runs
- Areas: `scripts/ci.sh`; `tests/selftest-scripts.sh`; `docs/agent-brief.md` "CI" (roots, logs, "about an hour");
  `docs/multi-task-runs.md` §5 (full run's duration); `AGENTS.md` Commands (`full: 1 h`); `docs/testing.md` if it
  names the root; D098's entry (amended)
- Size: one agent
- Decision: none of its own; amends D098 (accepted, user): ask the user before the task runs
- Marks: [full]
- Read: `docs/design/15-testing-strategy.md` §15.3 (scenario list); `docs/agent-brief.md` "CI" and "Scenarios and
  the fake"; `docs/multi-task-runs.md` §5; D098; `scripts/ci.sh` (`run`, `run_after`, `summary`, `clean_up`, the
  scenario part); `tests/scenarios/run-all.sh` (`LOG_DIR`); `tests/scenarios/lib.sh` (`SCENARIO_ROOT`, `private_root`)

The full run's scenario part changes from one sequence to lanes that run at once; what runs stays the same (D084).

1. **Lanes.** Fixed lists in `scripts/ci.sh`, balanced by measured time (longest first into the least-loaded lane);
   the six lanes of the measurement are the starting point. x16 and the `second` runs go into lanes with light
   partners. Each lane is a sequence of `run-all.sh` calls (and, in its lane, m6desktop and kill9).
2. **Roots.** Each lane has its own `SCENARIO_ROOT`: the checkout's root name plus `-lane-<name>`, created private
   (0700, owner and symlink checks, as today) and locked by its own `.lock`. The checkout's lock (`target/ci.lock`)
   stays. `clean_up` runs once per lane root after its lane. `SCENARIO_ROOT` set by the caller: lanes under it as
   subdirectories.
3. **Count.** `--lanes <n>` (1 to the number of lists); default: the number of lists, lowered to `nproc / 2` when that
   is smaller (GitHub's runner has 4 vCPU). `--lanes 1` is today's order in one root.
4. **Results.** A lane writes its exit code and one line per scenario to files; `scripts/ci.sh` waits for all lanes,
   then reports one step per lane (`scenarios, lane <name>`) in the summary, with the failing scenarios' lines and
   their log paths. Every lane runs to its end even when another fails (D098); `--fail-fast` stops after the first
   failed lane.
5. **Logs.** Each `run-all.sh` call gets `LOG_DIR=target/ci/scenarios/<lane>` (today they go to a `mktemp` directory
   that is lost); kill9's and m6desktop's logs go there too. `target/ci/` is still emptied at the start of a run.
6. **Release build.** It starts in the background when the quick steps start and is collected before the summary,
   as its own step. It writes only `target/release/`; the scenarios use `target/debug/pdmount`. The fake-backend
   build stays before the lanes.
7. **`--full`.** Unchanged (sequential), unless splitting it by verify mode is one line per lane; then the same
   mechanism, and one `--full` run's time goes into the commit message.
8. **Docs.** D098's "one locked scenario root per checkout" becomes "one per lane", in its entry (amended, with the
   user's agreement); the brief, `docs/multi-task-runs.md` §5 and `AGENTS.md` give the new duration.

Risks: timing-sensitive scenarios under load (x16, the visibility checks of the `second` runs; known flaky tests in
`docs/agent-brief.md`); never loosen a limit to make a lane pass. `/dev/shm` holds up to six datasets and caches
(up to `CACHE_MAX` 1 GiB per profile); if the peak comes near the free space, lower the lane count or `CACHE_MAX` for
lanes and say which in the report.

## CI.2: Test binaries run in parallel

- Acceptance: the test step's time over 10 `scripts/ci.sh --quick` runs before and after (median and range) in the
  commit message's body; the same tests run (counts per binary equal, from the logs); a unit test made to fail (for
  the check only) shows its name, its assertion and its log's path as today; doc-tests still run; `CI=true` streams
  every binary's output; known flaky tests (`docs/agent-brief.md`) counted over the 10 runs against the sequential
  runner's rate
- Areas: `scripts/ci.sh` (the test step, `excerpt`'s test kind); `docs/agent-brief.md` "CI" if the log layout
  changes
- Size: one agent
- Decision: none
- Marks: none
- Read: `docs/agent-brief.md` "CI" and "Known flaky tests"; `scripts/ci.sh` (`run`, `excerpt`, `kind_of`)

No new tool (`cargo-nextest` would need an install here and on GitHub: the user's call, not this task). `cargo test
--workspace --locked --no-run --message-format=json` lists the test binaries; they start together, each with its own
log, and the step fails when any fails; doc-tests run as `cargo test --workspace --locked --doc` beside them. A
binary's own threads stay as they are. Measured before: 94 s of running, of which `mounted.rs` 34 s, so the step is
expected near 35 s (inference).

## CI.3: Second-run waits: where `a1 [second]`'s time goes

- Acceptance: a report in the task's commit, `docs/reports/ci3-second-waits.md`, answering: in a full run's `second`
  lane after CI.1, and in a run of the same scenarios in today's order, how long `prepare_mount`, each barrier marker
  and the scenario's own steps take for r1, r3, g3 and a1; how many events device B applies first, and where it waits
  (poll interval, paced work of D027); which change would cut the wait without loosening an assertion or shortening a
  timer below `cs/README.md`'s rules (D033), with the expected saving
- Areas: `docs/reports/` (new report); no code
- Size: one agent
- Decision: none
- Marks: none
- Read: `tests/scenarios/lib.sh` (`prepare_mount`, `send_marker`, `second_marker`, `event_barrier`);
  `tests/scenarios/a1.sh`; `docs/design/15-testing-strategy.md` §15.3; D027, D033, D037

Read-only: the agent runs scenarios with the fake backend and reads their daemon logs. Measured so far: `a1 [second]`
436 s in two sequential runs, 106 s in its own lane.

## CI.4: The CI's temporary files in a configured directory

- Acceptance: with `PDMOUNT_CI_TMP` set in the local settings, a `scripts/ci.sh --quick` run and a full run pass, and
  during them nothing new appears directly under `/tmp` from the CI (checked by listing `/tmp` before and after, or by
  watching it); the directory is created (0700) when missing; with the key missing, `scripts/ci.sh` stops before the
  first step with a message naming the key and the file, exit code distinct from a failed step (as
  `scripts/seed-target.sh`'s exit 3); `TMPDIR` already set by the caller wins; `tests/selftest-scripts.sh` covers the
  three cases (set, missing, caller's `TMPDIR`); GitHub (`CI` set) unchanged: no key needed there
- Areas: `scripts/ci.sh`; `tests/selftest-scripts.sh`; `AGENTS.md` "Local paths" (the key's row); `docs/agent-brief.md`
  "CI"
- Size: one agent
- Decision: none
- Marks: none
- Read: `AGENTS.md` "Local paths"; `scripts/local-env.sh` (header); `scripts/seed-target.sh` (how it asks for a missing
  key); `scripts/ci.sh` (option parsing, the test step's private `TMPDIR` from CI.2, kill9's and the excerpt's
  `mktemp`); `docs/agent-brief.md` "CI"

The user chose on 2026-12-17 to keep the CI's temporary files out of `/tmp` (on the system disk here): `scripts/ci.sh`
exports `TMPDIR=<dir>/tmp`, `<dir>` from the local key `PDMOUNT_CI_TMP` (read through `scripts/local-env.sh`; the path
is never written into the repository, D090), for every step: the unit tests' and FUSE tests' temporary directories,
CI.2's per-run directory, `run-all.sh`'s, kill9's and the excerpt's files. A plain directory is accepted, created when
missing; no check of its file system type (user). The scenario roots stay in `/dev/shm` (CI.1). Only locally: with
`CI` set (GitHub Actions) the key is not read.
