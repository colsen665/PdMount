# Documentation and code structure: a tight context for task agents

Plan for restructuring the documents and the code layout that task agents read (user, 2026-12-15). Not a milestone:
it runs after the M7.0.5/M7.0.6 run, rebased onto `master` then, because it rewrites large parts of `TODO.md` and
`DESIGN.md` and moves code that M7.0.6b changes. Its
decision takes the next free D number at commit time (`D<new>` below), status `proposed`, by `claude`; R5 amends D129,
which the user chose on 2026-12-15. Status stays in `TODO.md` once the work starts.

## Measurements (`master` at `1b01d5e`, 2026-12-15)

Sizes in bytes; tokens estimated at 4 bytes each.

| Document | Size | Note |
|---|---|---|
| `TODO.md` | 97 KB | +8 KB over the 14 commits since `a66041b` (2026-11-20). "Last updated" is one line of 18 KB; Next action 23 KB (done items back to M5.6); Handoff notes 24 KB; Known gaps 19 KB |
| `AGENTS.md` | 22 KB | Loaded into every agent through `CLAUDE.md`. Commands is 10.7 KB, mostly `fake …` test commands |
| `DESIGN.md` | 326 KB | §14 is 93 KB: §14.4 42 KB, §14.5 36 KB, both without subheadings. One `####` heading in the file |
| `docs/decisions.md` | 428 KB | Index 31 KB. D110 19 KB, D106 15 KB, D113 14 KB, D132 13 KB, D114 13 KB, D112 13 KB, D096 12 KB, D102 12 KB |
| `docs/plans/m4.md` | 78 KB | Holds the "Ground rules for all tasks" (1.2 KB) that every task brief since M4 names |
| A task section with a Fields block (D143) | 2–2.5 KB | M7.0.5, M7.0.6a/b: the part that is already tight |

The reading list of a brief (`docs/orchestration.md`, "Brief reading list") for a task like M7.0.6b comes to about
85 KB (21k tokens) before any code, about half of it not about the task. `AGENTS.md` "Session start" adds `TODO.md`
Next action and the decision index (54 KB more) for an agent that follows it, since nothing says a brief replaces it.

Content problems seen beside the size:
- Handoff notes hold standing notes that agents need (Pitfalls, Scenario pitfalls, Tmpfs layout, Property tests,
  Secrets mode, SDK fork line endings, frozen binaries named `pdmount`) mixed with session history (M4 deviations, M4
  benchmark numbers, "Current state (2026-11-12)").
- Stale standing notes contradict current ones: "`cs/` sources" says the checkout is at `js/v0.21.0`, while
  `AGENTS.md` and M7.0.1/M7.0.3 moved it on.

Code (Rust, 140 files, 3.5 MB; a Read returns about 100 KB at most, so larger files are read in parts):

| File | Size | Note |
|---|---|---|
| `pdmount-core/src/engine/tests.rs` | 245 KB | 161 tests; helpers in lines 26–150 and scattered (`share_engine` 1499, `eventually` 2872, `client` 2884); no module doc. Six topic files exist in `engine/tests/` |
| `pdmount-backend/src/fake.rs` | 178 KB | 1,572 lines of inline tests (32 %); `impl State` 804 lines |
| `pdmount-backend/src/proton.rs` | 143 KB | 1,371 lines of inline tests (36 %) |
| `pdmount-core/src/journal.rs` | 138 KB | `impl Engine` of about 1,980 lines from line 1293, after `impl Journal` |
| `pdmount-core/src/vfs.rs` | 128 KB | 1,165 lines of inline tests (33 %) |
| `pdmount/src/` | 1.1 MB | 38 modules side by side under `main.rs`, no module map |

- Inline tests are also large in `credentials.rs` (62 %), `bus.rs` (47 %), `status.rs` (46 %), `poller.rs` (44 %),
  `conflict_notify.rs` (42 %), `service.rs` (29 %). Sibling `tests.rs` files are already the pattern in `cache/`,
  `photos/` and `engine/`.
- Code maps: the module docs of `engine.rs`, `cache.rs` and `daemon.rs` (with the lock order in `engine.rs`), and
  docs/design/03-architecture.md §3.1 for the workspace. docs/design/03-architecture.md §3.1 does not name 23 source files (about 580 KB): `photos/`, `roots/shared.rs`,
  `conflict_notify.rs`, `notify_watch.rs`, both `signatures.rs`, the backend's `shared.rs` and `block_lists.rs`, the
  fuse crate's `trees.rs` and `readonly.rs`, `probe_parity.rs`, `probe_roots.rs`, and smaller ones.
- `engine.rs`'s map says the methods of `impl Engine` are in the `engine/` submodules; the largest block of them is in
  `journal.rs`, a smaller one in `events.rs`.
- Cost: a task whose Areas name `journal.rs` or `vfs.rs` reads 30–35k tokens; an engine task adding a test reads the
  head of a 61k-token file for its helpers.

Build and CI (observations unless marked):
- `scripts/ci.sh` streams every step's whole output; the test step runs about 850 tests, one line each. Inference: a
  `--quick` run prints 80–150 KB, more than an agent's whole reading list, and agents run it several times per task.
  `.github/workflows/ci.yml` runs the same script, so a change must leave GitHub's logs complete.
- Every agent worktree builds from nothing: no `sccache`, no shared `CARGO_TARGET_DIR`; an agent worktree's
  `target/` was 6.5 GB. `/home` is btrfs, so a reflink copy costs neither time nor space.
- `.pdmount-local.env` exists only in the main checkout (and as a hand-made copy in one worktree); scripts read it from
  their own checkout (`tests/fsx.sh`, `tests/pjdfstest.sh`), so in an agent worktree its keys are unset.
- The main checkout's `target/` was 111 GB and another worktree's 55 GB (2026-12-15).
- `docs/orchestration.md` repeats parts of `docs/multi-task-runs.md` (agent rules, merge rules, review focus,
  hygiene); the orchestrator reads both (about 17 KB).
- `tests/scenarios/lib.sh` is 39 KB with 70 functions; its header explains the flow but lists no functions.

## Target

| Agent reads | Budget |
|---|---|
| Automatically: global and project `CLAUDE.md`, `AGENTS.md` | ≤ 12 KB for `AGENTS.md` |
| `docs/agent-brief.md` (new) | ≤ 10 KB |
| The task section | as written (2–3 KB) |
| `DESIGN.md` subsections named in the task's `Read:` field | the subsections only, each ≤ 10 KB |
| Decisions named in `Read:` | only where the task changes their subject |
| Code: the crate's module map, then the files and items named in `Read:` and Areas | implementation files without their tests; tests through `support.rs` and one topic file |

About 30–40 KB in all (8–10k tokens), every part addressed by a heading.

## Tasks

| Task | Title | Model | Depends on |
|---|---|---|---|
| DS.1 | `TODO.md` trimmed; standing notes separated from session state (R1) | Opus | M7.0.6b merged |
| DS.2 | `docs/agent-brief.md`; the brief's reading list and a `Read:` field (R2, R6) | Opus | DS.1 |
| DS.3 | `AGENTS.md` slimmed; test-tool reference moved (R3) | Sonnet | DS.2 |
| DS.4 | `DESIGN.md` subsections and a section index (R4) | Opus | — |
| DS.5 | D129 amended; long decision entries reduced to reasons (R5) | Opus, high | DS.4 |
| DS.6 | `journal.rs`'s `impl Engine` to `engine/journal.rs`; `engine/tests.rs` split (C2, C4) | Opus | M7.0.6b merged |
| DS.7 | Inline tests of the core and backend crates to sibling files; `fake.rs` split (C3) | Sonnet | M7.0.6b merged |
| DS.8 | The binary crate's modules grouped into directories, their large inline tests split off (C5, C3) | Opus | DS.7 |
| DS.9 | Module maps in the crate roots, a drift check, docs/design/03-architecture.md §3.1 reduced (C1) | Opus | DS.4, DS.6, DS.8 |
| DS.10 | `scripts/ci.sh` output: a log per step, a summary on the terminal (O1) | Sonnet | M7.0.6b merged |
| DS.11 | Agent worktrees: the local env file found from any worktree; `target/` seeded by reflink (O2) | Opus | M7.0.6b merged |
| DS.12 | Stale build artifacts: measured, cleaned with the user's agreement (O3) | Sonnet | DS.11 |

DS.4 can run beside DS.1–DS.3; the files do not overlap except `AGENTS.md`'s document map (DS.3 takes DS.4's map
lines). DS.1–DS.5 touch no code; `scripts/ci.sh --quick` is enough for them, plus the publishing scan on the diff.

DS.6–DS.8 are moves: no behaviour changes, one move per commit where it can be, reviewed with `git diff -M
--color-moved`; only `mod`, `use` and visibility lines change beside the moved text. DS.6 and DS.7 can run side by side
(DS.6 has `journal.rs`, `engine/`; DS.7 the other core and backend files). They touch the engine, the journal and the
backend adapters, so the orchestrator runs the full `scripts/ci.sh` once on their merged result (D084). History is one
commit per milestone (D090), so the moves cost little `git blame`.

## DS.1: `TODO.md` trimmed

- Acceptance: `TODO.md` ≤ 20 KB; every removed item is present in `docs/handoff-log.md` (checked by grep per item, list
  in the commit message's body); no fact is lost that is not elsewhere
- Areas: `TODO.md`, `docs/handoff-log.md`, `docs/agent-brief.md` (created with the standing notes only; DS.2 completes it)
- Size: one agent
- Decision: `D<new>` (shared with DS.2–DS.5)
- Marks: none

1. "Last updated": one line, date and one sentence. Its chained history goes into `docs/handoff-log.md` where an entry
   lacks it.
2. Next action: open items only, newest first. Done items go to the handoff log where they are not already there.
3. Handoff notes, split by this test: *would an agent implementing an arbitrary next task act differently without it?*
   - Yes, and it is about tools, tests or the environment: **standing note**, moved to `docs/agent-brief.md`
     ("Standing notes"). Stale ones are corrected or dropped (example: "`cs/` sources").
   - Yes, and it is about the current state of branches, pins or pushes: stays, under "Current state", ≤ 3 KB.
   - No (M4 deviations, benchmark numbers of past runs, "M5–M7 planned", "Current state (2026-11-12)"): dropped from
     `TODO.md`; already in the handoff log or the plan's outcome sections.
4. Known gaps: unchanged in content; each entry one or two lines with a pointer to its details (security reports,
   `docs/sdk-patches.md`, the decision). Gaps that a later task closed are removed.
5. The comment above Handoff notes and `AGENTS.md`'s "End of every session" rule gain the budget: `TODO.md` ≤ 20 KB,
   Current state ≤ 3 KB; history goes to the handoff log, never into `TODO.md`.

## DS.2: `docs/agent-brief.md` and the reading list

- Acceptance: a brief written from the new reading list for one finished task (M7.0.5 as the sample) names ≤ 40 KB of
  reading, measured with `scripts/doc-index.sh` (DS.4) and recorded in the commit message
- Areas: `docs/agent-brief.md`, `docs/orchestration.md` ("Brief reading list", "Agent rules", the T-fields table and
  the Fields block template), `docs/multi-task-runs.md` §3, `docs/decisions.md` (`D<new>`, D143 amended), `TODO.md`
  (Open questions if any)
- Size: one agent
- Decision: `D<new>`
- Marks: none

`docs/agent-brief.md` is what every task agent reads first, ≤ 10 KB:
1. **Ground rules** (moved from `docs/plans/m4.md` "Ground rules for all tasks"; `m4.md` is a dated record and keeps
   them; new plans point here).
2. **Agent rules** (from `docs/orchestration.md` "Agent rules" and `multi-task-runs.md` §3 item 4): fake backend only,
   no push or tags, no bare `git stash`, public-repository rules, never edit `TODO.md` or `docs/handoff-log.md`,
   documents to update, the pre-assigned decision.
3. **CI**: the quick and full runs, scenario roots, which scenarios to add.
4. **Standing notes** (from DS.1).
5. **Finish and report** (from `multi-task-runs.md` §3 items 6–7).

O4: `docs/orchestration.md` keeps the settings only; what it repeats of `multi-task-runs.md` (agent rules, merge
rules, review focus, hygiene) becomes a pointer to the section there, or to `docs/agent-brief.md` for the agent rules.

`docs/orchestration.md` and `multi-task-runs.md` §3 item 2 then point to it; "Brief reading list" becomes:
`docs/agent-brief.md`, the task section, and what its `Read:` field names. `TODO.md` leaves the list: facts from
earlier tasks go into the brief itself (§3 item 3 already says so).

**R6, the `Read:` field** (D143 amended): a sixth line in the Fields block, required for new tasks:
`- Read: docs/design/06-read-path.md §6.3, docs/design/14-cli-socket-operations.md §14.5.2; D132 (reasons for the refusal); docs/sdk-patches.md P27`. Subsection numbers, not
line numbers (lines drift). A task that changes a decision's subject names that decision; otherwise decisions are
left out, since the specification is in `DESIGN.md`. T-field T10 in the profile's task-specification table.
`Read:` also names code items where they are known (C6): `vfs.rs` `impl Tree`, `engine/tests/support.rs`,
`engine/tests/namespace.rs`.

## DS.3: `AGENTS.md` slimmed

- Acceptance: `AGENTS.md` ≤ 12 KB; every command now outside it is findable from its document map in one step
- Areas: `AGENTS.md`, `docs/testing.md` (new) or docs/design/15-testing-strategy.md §15.1, `README.md` if it points at moved text
- Size: one agent
- Decision: `D<new>`
- Marks: none

1. Commands: keep the commands a session uses daily (`scripts/ci.sh`, `cargo test`, the CLI commands, `dist`, the
   licence file). Move the `fake …` test commands, the bench scripts, the probes and the `scripts/repro/*` runs to
   `docs/testing.md` ("Test tools"), linked from the map. Inference to check: docs/design/15-testing-strategy.md §15.1 already specifies
   some of them, in which case they move there and are not repeated.
2. "Session start": add "A task agent with a brief follows the brief's reading list instead."
3. Document map: the subsections DS.4 adds; the new `docs/agent-brief.md` and `docs/testing.md`.
4. O5: a function index at the top of `tests/scenarios/lib.sh`, one line per function a scenario calls (helpers used
   only inside `lib.sh` left out), grouped by setup, mounts, waits, checks, stubs.

## DS.4: `DESIGN.md` subsections and a section index

- Acceptance: no `###` subsection over 10 KB without `####` headings; every existing `§n.m` citation in the repository
  still resolves (no renumbering of `##`/`###`); `scripts/doc-index.sh DESIGN.md` lists every heading with its line
  range and size
- Areas: `DESIGN.md`, `scripts/doc-index.sh` (new), `AGENTS.md` document map (lines handed to DS.3 if it runs later)
- Size: one agent
- Decision: `D<new>`
- Marks: none

1. docs/design/14-cli-socket-operations.md §14.4 "Unmount and hang safety" (42 KB): `####` subsections along its existing bold bullets, for example
   14.4.1 Autostart and user services (D059, D074, D094), 14.4.2 Under a supervisor (D093), 14.4.3 Profiles and
   mountpoints (D127), 14.4.4 Flush and logind (D075, D091, D092), 14.4.5 Warning at the next mount (D095),
   14.4.6 Pending marker (D076, D096), 14.4.7 Starting and unmounting, 14.4.8 Copies in other mount namespaces.
2. docs/design/14-cli-socket-operations.md §14.5 "Further roots" (36 KB): 14.5.1 Trees and the router (D110), 14.5.2 Shared with me (D112), 14.5.3 Writes in
   shares (D114), 14.5.4 Photos (D113, D115), 14.5.5 Bulk-read guard (D081, D111).
3. Then every other `###` over 10 KB: docs/design/06-read-path.md §6 (read path), docs/design/10-multi-device-conflicts.md §10, docs/design/12-authentication-session.md §12, docs/design/15-testing-strategy.md §15.1, §15.3 as measured by the script.
4. `scripts/doc-index.sh <file>`: heading, first and last line, size in KB. The orchestrator uses it to check a
   brief's budget and an agent uses it to read one subsection with offset and limit.
5. Moving docs/design/14-cli-socket-operations.md §14.5 out of docs/design/14-cli-socket-operations.md §14 (it is architecture, not CLI) would renumber docs/design/15-testing-strategy.md §15–docs/design/17-risks.md §17, which many documents cite; not done.

## DS.5: D129 amended, long decisions reduced

- Acceptance: every entry over 5 KB among D091–D142 is ≤ 3 KB or states why not; for each, a check that every
  specification sentence removed is present in `DESIGN.md` (the agent lists the `DESIGN.md` subsection per removed
  paragraph in its report); the index unchanged except Status where amended
- Areas: `docs/decisions.md`, `DESIGN.md` (only where a removed sentence is missing there)
- Size: two agents by range (D091–D115, D116–D142), after DS.4 so they can cite subsections
- Decision: D129 amended (user, 2026-12-15)
- Marks: none

D129 amended: at a milestone's publication, consolidation also reduces each entry to what was decided, why, the
alternatives rejected and the `DESIGN.md` subsection that specifies it; specification text that `DESIGN.md` already
holds is removed from the entry. Earlier entries (D001–D090) are short already and stay as they are.

## DS.6: The engine's journal methods and the engine tests

- Acceptance: `scripts/ci.sh --quick` per commit; the full run on the merged DS.6/DS.7 result (orchestrator); `cargo
  test -p pdmount-core` runs the same number of tests before and after (counts in the commit messages)
- Areas: `pdmount-core/src/journal.rs`, `engine.rs` (module map), `engine/journal.rs` (new), `engine/tests.rs`,
  `engine/tests/*.rs`
- Size: one agent, two commits
- Decision: `D<new>`
- Marks: [full]

1. C2: the `impl Engine` block of `journal.rs` (from line 1293 at `1b01d5e`) moves to `engine/journal.rs`; `journal.rs`
   keeps `Journal`, `Entry` and their helpers. Its tests follow the code they test. The `engine.rs` map names the new
   submodule; the `events.rs` block stays (small) and is named in the map.
2. C4: `engine/tests.rs` becomes `engine/tests/mod.rs` with only the `mod` lines and a module doc listing the topic
   files; helpers to `engine/tests/support.rs` (every function that is not a test, with a one-line doc each); tests
   into topic files named after the engine submodule they exercise (`namespace.rs`, `io.rs`, `listing.rs`,
   `conflicts.rs`, `pins.rs`, `queue.rs`, `staging.rs`, …), joining the six that exist. No topic file over 60 KB; a test
   that crosses topics goes where its assertion is.

## DS.7: Inline tests of the core and backend crates; `fake.rs`

- Acceptance: as DS.6 (test counts per crate before and after)
- Areas: `pdmount-backend/src/fake.rs`, `proton.rs`; `pdmount-core/src/vfs.rs`, `poller.rs`; new sibling test files
- Size: one agent
- Decision: `D<new>`
- Marks: [full]

1. Inline test modules over about 500 lines move to a sibling file (`mod tests;` → `vfs/tests.rs` and so on, the
   pattern of `cache/tests.rs`).
2. `fake.rs` becomes `fake/mod.rs` with `fake/state.rs` (`State` and its `impl`, 804 lines) and `fake/tests.rs`;
   further splits (Photos, shares) only where an `impl` block of its own exists.

## DS.8: The binary crate in directories

- Acceptance: `scripts/ci.sh --quick`; every path to a moved file in the repository's documents and scripts updated
  (`git grep` for each old path finds nothing but dated records: the handoff log, M3–M6 plans, security reviews)
- Areas: `crates/pdmount/src/` (all modules), `crates/pdmount/tests/`, `DESIGN.md` and other current documents that
  cite those paths
- Size: one agent, one commit per directory
- Decision: `D<new>`
- Marks: none (no engine, journal or daemon-start logic changes; the daemon modules move unchanged)

Groups, from the modules' jobs (the agent may move a module by its callers and says so in its report):

| Directory | Modules |
|---|---|
| `notify/` | `notify.rs` (client), `notify_stub.rs`, `notify_watch.rs`, `conflict_notify.rs`, `downloads.rs`, `incoming.rs` |
| `service/` | `service.rs`, `supervise.rs`, `autostart.rs`, `logind.rs`, `logind_stub.rs`, `flush.rs`, `resume.rs` |
| `session/` | `auth.rs`, `session.rs`, `credentials.rs`, `secret_cache.rs`, `keywait.rs`, `bus.rs` |
| `commands/` | `access.rs`, `cache.rs`, `conflicts.rs`, `pins.rs`, `queue.rs`, `trash.rs`, `stats.rs`, `status.rs`, `doctor.rs`, `signatures.rs` |
| `probes/` | `probe.rs`, `probe_parity.rs`, `probe_roots.rs` |
| stay | `main.rs`, `daemon.rs` and `daemon/`, `mounts.rs`, `control.rs`, `roots.rs` and `roots/`, `test_support.rs` |

The large inline tests of the moved modules (`credentials.rs`, `bus.rs`, `conflict_notify.rs`, `service.rs`,
`status.rs`, `notify.rs`) go to sibling files in the same commit as their module (C3).

## DS.9: Module maps and a drift check

- Acceptance: `scripts/ci.sh --quick` passes with the new check, and fails when a `mod` line is added without a map
  entry (shown once in the agent's report)
- Areas: `pdmount-core/src/lib.rs`, `pdmount-backend/src/lib.rs`, `pdmount-fuse/src/lib.rs`, `pdmount/src/main.rs`,
  the `mod.rs`/parent files of each directory, docs/design/03-architecture.md §3.1, `scripts/check-module-maps.sh` (new),
  `scripts/ci.sh`
- Size: one agent
- Decision: `D<new>`
- Marks: none

1. Each crate root and each module with submodules carries a `# Module map` section in its `//!` doc: one line per
   submodule, what it holds and its DESIGN subsection or decision (the form of `engine.rs`).
2. docs/design/03-architecture.md §3.1 keeps the workspace tree at crate and directory level and points to the maps; file-level lines
   move into the maps. Nothing a map now says is repeated in docs/design/03-architecture.md §3.1.
3. `scripts/check-module-maps.sh`: for every `mod <name>;` (with `pub`, `pub(crate)`, `#[cfg]`) the parent's `//!`
   doc names `<name>`; run by `scripts/ci.sh --quick`.

## DS.10: CI output

- Acceptance: a local `--quick` run on a passing tree prints ≤ 3 KB; with one failing unit test and one clippy warning
  added for the check, the terminal shows the failing test's name and assertion and the warning's location, and names
  the log files; `CI=true scripts/ci.sh --quick` streams as before (GitHub unchanged); `--verbose` streams locally
- Areas: `scripts/ci.sh`, `AGENTS.md` Commands (one line), `docs/agent-brief.md` CI section
- Size: one agent
- Decision: `D<new>`
- Marks: none

1. Locally (no `CI` variable), each step writes its output to `target/ci/<nn>-<step>.log`, the directory emptied at
   the start of a run (one run per checkout, D098), and prints one line: result, seconds, name.
2. A failed step prints an excerpt and its log's path: for `cargo test` the failing tests' names and their panic
   messages (`failures:` block), for clippy and fmt the diagnostics (`error`/`warning` lines with their locations), for
   scenarios the last 40 lines.
3. `CI=true` (GitHub Actions sets it) or `--verbose`: today's streaming, unchanged.
4. The summary at the end stays as it is.

## DS.11: Agent worktrees: local settings and a seeded `target/`

- Acceptance: in a fresh worktree, `scripts/local-env.sh` finds the main checkout's `.pdmount-local.env`; with
  `PDMOUNT_TARGET_SEED` unset, `scripts/seed-target.sh` exits 3 with the question to ask and changes nothing; with
  it set, a seeded worktree's first `cargo build --workspace` compiles at most the workspace crates and the fork's
  crates (count of `Compiling` lines, against a cold build, in the commit message); GitHub's workflows and
  `scripts/ci.sh` do not call either script
- Areas: `scripts/local-env.sh` (new), `scripts/seed-target.sh` (new), `tests/fsx.sh`, `tests/pjdfstest.sh`,
  `AGENTS.md` "Local paths", `docs/multi-task-runs.md` §3 and §8, `docs/orchestration.md`
- Size: one agent
- Decision: `D<new>`
- Marks: none

1. **Local settings from any worktree.** `scripts/local-env.sh`, sourced by the scripts that need a key: it reads the
   checkout's own `.pdmount-local.env` if there is one, else the main checkout's, found through `git rev-parse
   --git-common-dir` (no path is stored). `tests/fsx.sh` and `tests/pjdfstest.sh` use it. Hand-made copies in
   worktrees become unnecessary.
2. **The seed setting** (user, 2026-12-15): key `PDMOUNT_TARGET_SEED` in `.pdmount-local.env`: the `target/`
   directory to seed from, or `none` to turn seeding off. It is never in a tracked file, `.cargo/config.toml` or a
   workflow, so GitHub's builds and a plain `cargo build` are unaffected. When the key is missing, the script prints
   what to ask ("Which target/ should new worktrees be seeded from, or none?") and exits 3; the orchestrator asks the
   user and writes the answer (AGENTS.md "Local paths").
3. **Seeding.** `scripts/seed-target.sh` in a new worktree with no `target/`: copies `<seed>/debug` (and `release`
   when asked, for a full run) with `cp -r --reflink=always`, so the copy takes no space; a filesystem without
   reflinks makes it stop with a message, never a full copy. It copies under a shared `flock` on the seed's
   `debug/.cargo-lock` so a build running there is not copied half-written (inference to check: cargo's lock is a
   `flock`; if not, the script refuses while a cargo process uses the seed).
4. **The check first:** whether cargo reuses the copied artifacts at another checkout path (inference: registry
   crates yes, workspace and git or path dependencies rebuilt). If it reuses nothing, the task stops and reports;
   `sccache` through a local `RUSTC_WRAPPER` key is then the alternative to offer (installing it is the user's call).
5. `docs/multi-task-runs.md` §3 item 1 runs `scripts/seed-target.sh` after the base check; §8 removes seeded
   targets with their worktrees.

## DS.12: Stale build artifacts

- Acceptance: a report in the agent's result of what `target/` holds per profile and toolchain, and how much a clean
  frees; nothing deleted without the user's agreement, and only in checkouts of this session's orchestrator
- Areas: none tracked; `docs/multi-task-runs.md` §8 (one hygiene line)
- Size: one agent (read-only), then the orchestrator
- Decision: none
- Marks: none

`target/` of the main checkout is the seed (DS.11), so it is cleaned with `cargo clean` only between runs and
rebuilt once (about one full CI's build) before the next seeding. §8 gains: after removing agent worktrees, report
the remaining `target/` sizes; above a size the user names (a `PDMOUNT_TARGET_MAX_GB` key, asked for like the seed),
ask before cleaning. Another session's worktree is never cleaned.

## Risks

- Information lost in trimming: guarded by the grep checks in DS.1 and the per-paragraph mapping in DS.5.
- Conflicts with a concurrent session: DS.1 and DS.3 rewrite whole sections of `TODO.md` and `AGENTS.md`; run them
  only when no other session edits those files.
- Moves that change code: DS.6–DS.8 diffs are checked with `--color-moved`, and test counts per crate must match.
- Moves against concurrent work: a task on another branch that edits a moved file rebases with conflicts; DS.6–DS.8
  run only when no other branch has open work in those files.
- Budget erosion: the budgets in `AGENTS.md`'s end-of-session rule (DS.1) and the size check of the section index
  (DS.4) make growth visible; a soft warning in `scripts/ci.sh --quick` when `TODO.md` exceeds 20 KB is optional.
