# Agent brief

Every task agent reads this file first (D147). Then it reads its task's plan section and what the task's `Read:`
field names (`docs/orchestration.md`, T10); tools that only some tasks use are in `docs/testing.md`.

## Ground rules

- **Locks** (docs/design/04-concurrency.md §4.3, the lock order in the `engine.rs` module doc): no lock is held across `.await`; a staging
  lock comes before the tree lock; descriptors, files and threads are never closed or joined under the staged-map lock
  or the tree lock (D032's btrfs flush stall).
- **Service availability** (D033, binding): no test-only switches that bypass the operational rules; background API
  work stays paced (D027); downloads stay at 5 in flight, uploads below 5 files and 6 blocks.
- **Style:** match the surrounding code: comment density, naming, error enums, `tracing` fields, and the test helpers
  (`engine/tests/support.rs` `seeded`, `open_with`, `running`, `settle`, `write_file`, `read_file`; `fake_fs.rs` `fake_tree`).
- **Dependencies:** unsafe code is denied; use `nix`. No new crates unless the task names one.

## Agent rules

- Fake backend only: never `login`, `logout` or the real account (D028, D030).
- No push, no tags. Never a bare `git stash` (the stash is shared by all worktrees); set work aside in a WIP commit.
- The public-repository rules of `AGENTS.md`, Git (D090) hold for files and commit messages.
- Never edit `TODO.md` or `docs/handoff-log.md`: the orchestrator records status from the report, so these never
  conflict.
- Update `docs/design/` for what changes, the decision log (`docs/decisions/`), and `docs/user-guide.md` or
  `docs/sdk-patches.md` where the task touches them, in the task's commit (`AGENTS.md`, "Keeping documents in sync",
  without its `TODO.md` part).
- A decision the task needs takes the number the brief pre-assigns, status `proposed`, decided by `claude`: a new file
  `docs/decisions/Dnnn-<slug>.md` from the template in `docs/decisions.md`, then `scripts/decision-index.sh --write`
  for its index row. An `accepted` entry is changed only where the task says so.
- Tasks running in parallel (the brief names them and their files): keep shared code (the daemon's start and stop,
  `main.rs`, scenario lists) to small, localized changes.

## CI

- Which run: `AGENTS.md`, Git, "Which CI" (D084). An agent runs `scripts/ci.sh --quick` unless its brief says
  otherwise; the full run (about 12 minutes) is the orchestrator's, on the merged result (`docs/multi-task-runs.md` §5).
- Locally `scripts/ci.sh` prints one line per step and, for a failed step, an excerpt and the log's path; each step's
  whole output is in `target/ci/<nn>-<step>.log` (emptied at the start of a run). `--verbose`, or `CI` set as on GitHub
  Actions, streams everything (D147). Every run, quick or full, holds `target/ci.lock`: a second `scripts/ci.sh` in
  the same checkout is refused at once.
- Its temporary files go to `<dir>/tmp`, `<dir>` the local key `PDMOUNT_CI_TMP` (CI.4), not on a `noexec` mount (tests
  run scripts from it); without the key it exits 3: ask the user. A `TMPDIR` set by the caller wins; with `CI` set the
  key is not read.
- The `test` step runs the workspace's test binaries and the doc-tests at once (`parallel_tests` in `scripts/ci.sh`;
  the list comes from `cargo test --no-run`). Each has its own log, `target/ci/test/<package>-<kind>-<name>.log`;
  `target/ci/<nn>-test.log` holds them one after another, each under a `--- test binary: …; log: …` line, and a failed
  one shows that line, its `failures:` block and a `--- FAILED (exit <n>)` line. Two binaries' tests run at the same
  time, so a test that shares a path, port or mount point with another binary's fails only in CI.
- Plus the scenarios the task adds or changes and the neighbouring ones it could affect: `cargo build -p pdmount
  --features fake-backend`, then `BACKEND=fake tests/scenarios/<name>.sh`.
- Scenario lanes (D098 amended): the full run's scenarios run in lanes at once (`--lanes <n>`; `--lanes 1` runs them
  one after another), each a step `scenarios, lane <name>` with a root of its own, private and locked
  (`/dev/shm/pdmount-ci-<n>-lane-<name>`; with `SCENARIO_ROOT` set, its `lane-<name>`). A lane's scenario logs stay in
  `target/ci/scenarios/<lane>/`; a failed lane shows its failed runs with their logs' paths. A scenario script run
  directly gets its own `SCENARIO_ROOT` (the default `/dev/shm/pdmount-tests` is shared).
- No cargo commands in a worktree while `scripts/ci.sh` runs there (a rebuild replaces the binary the scenarios use).
- A failure in a test the task did not touch: rerun it once. Name it in the report either way; never loosen an
  assertion. Known flaky tests: below.
- Each crate root and directory module has a module map (`//!`, "Module map"); a new `mod` needs its line there
  (`scripts/check-module-maps.sh`, run by the quick CI).

## Standing notes

Facts about tools, tests and the environment that hold for any task. Session history is in `docs/handoff-log.md`;
the current state of branches, pins and pushes is in `TODO.md`, "Current state".

**Build and the SDK fork**
- PdMount builds the fork at the commit pinned in `Cargo.toml`. To build against a fork commit before it is pushed and
  pinned, point an untracked `.cargo/config.toml` `[patch.crates-io]` at a fork worktree (only that form) and check
  with `cargo tree -p pdmount-backend -i proton-drive-sdk`.
- The fork's files mix CRLF and LF: edit them only with tools that keep line endings (rustfmt and Python rewrites have
  turned files into whole-file diffs). Built by path, the fork warns of `fetch_update`'s deprecation in
  `server_time.rs` (not under `-D warnings`).
- `cs/` citations: the official SDK checkout's tag is the one in `AGENTS.md`, "Source citations". Upstream rewrote its
  history twice (November and December 2026; same content, new hashes; old tag targets kept in that checkout under
  `refs/pre-rewrite-tags/`, cited hashes mapped in `docs/sdk-parity.md`). A `git fetch --tags` there refuses moved
  tags; check with `git ls-remote --tags origin` before forcing.
- Commit hashes of M5 cited in the documents (`e991d2d`, `eba5175`, …) resolve only on the local branch
  `backup/m5-before-squash`, not on `master` or GitHub (D090, D129). Local checkouts and bare repositories from before
  the milestone rewrite hold the old history: never merge or push from them.
- No `gh` here, and GitHub job logs need an admin login: the user pastes them.
- Upstream since 0.5.0 deletes a draft after a failed upload write, so the Q1/Q6 probe's S3 logs a harmless "failed
  to delete upload draft … 2501" (P11 removed it already).

**Environment**
- Secrets mode (D029): the sandbox user has no session bus, so every command that reads secrets needs
  `--force-file-secrets` (the scenario scripts pass it, `SECRETS=force`). Profile `default`'s session is in files.
- No perf, strace or ptrace for the sandbox user: `docs/testing.md`, "Profiling".
- The desktop's session bus and Flatpak copies of the mount: `docs/testing.md`, "Desktop and user services".

**Pitfalls**
- `pkill -f <pattern>` kills the agent's own shell (exit 144), and `until ! pgrep -f <pattern>` never ends, when the
  pattern is in the command line.
- `grep 429` over a daemon log matches revision ids and sizes; grep `status: 429|RateLimited`.
- `date -d HH:MM:SSZ` takes today's date in the local zone, a day ahead of UTC after midnight.
- Frozen test binaries must be named `pdmount`: `is_pdmount_process` compares argv[0]'s basename, so with any other
  name `unmount --wait` and `reset` do not wait for the daemon and scenarios fail misleadingly. Use
  `<tools dir>/bin/<dir>/pdmount`. Swap a binary under a running test with `cp --remove-destination` ("Text file
  busy" otherwise).
- Interrupting `scripts/ci.sh` (Ctrl-C, SIGTERM) ends what it runs in the background, the release build, the test
  binaries and the scenario lanes, before it gives up its locks (exit 130 or 143 in the test step and the lanes; about
  10 s when a test hangs); an OpenRC supervisor of a `service` test can outlive it. The test binaries' mounts are detached; the scenarios' mounts and profiles may be left under
  the lane roots. A `mounted` or `bulk_read` test killed while its own mount has a request in flight can stay behind as
  an unkillable zombie (a thread in uninterruptible `fuse_check_timeout`, observed on kernel 6.18; without root only a
  reboot ends it); `ps -eo pid,stat,comm | awk '$2 ~ /^[ZD]/'` lists them. Interrupt the test step only when needed. A
  plain `cargo test` has the same problem on Ctrl-C.
- On tokio's paused clock a test that awaits a turn or a permit can hang instead of failing when the code is wrong: wrap
  the wait in `tokio::time::timeout`. A timer can be 1 ms late there: allow it in assertions on elapsed time.
- Don't `SIGSTOP` a background task's shell: the harness ends the task and signals its process group, and `m4.sh`'s
  EXIT trap unmounts.

**Scenarios and the fake**
- Run `pdmount` for a test profile through `pd` in `tests/scenarios/lib.sh` (it sets `XDG_*_HOME`): a bare
  `pdmount --profile fake-scenarios unmount` looks in `~/.local/share`, takes the live daemon for stale and unmounts it
  lazily. To inspect a fake profile by hand, source `lib.sh` with `BACKEND=fake` and use `pd`.
- Fake runs keep everything under `SCENARIO_ROOT` (tmpfs), the profile included, so the daemon log is
  `$SCENARIO_ROOT/xdg/state/pdmount/<profile>.log` and is gone after a reboot. A checkout's CI lane roots keep their
  profiles between full runs: remove them before rerunning after a run that failed halfway (Known gaps).
- The fake's change log is shared by all scenarios: temp-name checks look only at changes after `scenario_area`'s mark
  (`fake changes --after`). git's detached auto-maintenance is off in `git_env`. `status` exits 1 without a session
  (always on the fake): never pipe it under `pipefail`.
- `fake seed`/`create` run in their own process and pay a `fake profile`'s network costs too: seed before setting it.
- Notification tests talk only to private buses: `pdmount fake notifications serve`, the file-manager and `xdg-open`
  stubs (`tests/scenarios/stubs/`); `lib.sh` has `start_session_bus`, `start_notify_stub`, `notify_lines`.
- Property tests keep their state in `/dev/shm` (disk fsyncs made a case 1.4 s); restarts and crashes run each engine in
  its own tokio runtime and wait until the old store writer is gone (two writers on one SQLite file lose commits).
- Building and running pjdfstest and fsx, the keyring harness: `docs/testing.md`.

**Known flaky tests** (each passed on rerun; recurrences without load are worth a look)
- `mounted.rs` `fsync_of_a_remote_path_waits_for_the_upload`: about 1 in 40 under load, unmount ECONNABORTED (cause
  not found; the kernel's FUSE sources are not installed here).
- `poller/tests.rs` `a_running_poller_follows_the_volume_in_use` (once at load 5.5).
- `tests/service.rs` `openrc_a_failed_start_leaves_no_supervisor`: about 1 start in 3 hangs for 120 s and fails
  ("a supervisor is left") when it starts together with the other test binaries (observed): OpenRC's supervise-daemon
  does not reap the stand-in daemon that exits at once, and its stop waits. Alone it passed in every run (about 5.5 s).
  `scripts/ci.sh` therefore starts the `service` binary after the others have ended (`serial_tests`); running it
  beside them by hand has the same failure.
- Others seen once under load: Known gaps. (x16's `/d` race in the manifest is fixed by D150.)

**Benchmarks and the real account:** `docs/testing.md` (`scripts/bench/m4.sh`, D057; the real account's limits, load
and matrix, D028, D030, D036).

## Finish and report

- At the end: unmount the task's test daemons, stop its background loops, then one commit with the message the brief
  gives (`<ID>: <title>`), ending with the model's `Co-Authored-By` trailer.
- Report: branch and SHA; what changed; tests with the exact commands and results; deviations and open questions; a
  short handoff note; what later tasks or the user must do, including any new standing note.
