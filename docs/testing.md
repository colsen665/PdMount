# Test tools and their pitfalls

Reference for tasks that use a particular test tool, the benchmarks or the real account (D147). What every task agent
needs is in `docs/agent-brief.md`; the test layers and scenarios are specified in docs/design/15-testing-strategy.md §15.

## Commands

Tools of the test layers (docs/design/15-testing-strategy.md §15.1). `fake …` commands exist in builds with `--features fake-backend`. Scripts
that need a local location (`FSX`, `PJDFSTEST`, AGENTS.md "Local paths") source `scripts/local-env.sh`: the checkout's own
`.pdmount-local.env` over the main checkout's, per key, from any worktree; a variable set in the environment wins over both.

### Scenario scripts

`[BACKEND=fake] VERIFY_MODE=live|remount|crash|fresh tests/scenarios/<name>.sh` (modes: docs/design/15-testing-strategy.md §15.3.1; the helper
functions: the index at the top of `tests/scenarios/lib.sh`). Names: R1–R7 `r1`…`r7`, G1–G7 `g1`…`g7` plus `g6_read`, `n1`,
`a1`…`a6`, `e1`, `e2`, `m1`, `m3`…`m7`, `sha`, `queue`, `ops`, `svc`, `kill9`, `x1`…`x4`, `x6`, `x11`…`x20`, `m6desktop`.
- `tests/scenarios/run-all.sh [names]` runs a matrix (`MODES`, `SCENARIOS`; `STOP_ON`, default `429,fail` on the real
  account, none on the fake; `TRASH_MIN_FREE`, D036).
- The default backend is the real account. `BACKEND=fake` needs `cargo build -p pdmount --features fake-backend` and
  keeps its profile, mountpoint and fake drive in tmpfs under `SCENARIO_ROOT` (default `/dev/shm/pdmount-tests`).
  Writes go only to `<mount>/pdmount-test/<scenario>` (D028).
- `SCAN_INTERVAL` (default `10ms`) sets the fake profiles' `scan.interval` (D111). Sizes: `R_FILES`, `R_BIG_MIB`,
  `G3_COMMITS`, `G4_BLOBS`. `TARGET=share` (fake only, D114) runs a scenario in an editor share's tree instead of My Files,
  with profiles, mountpoints and a fake drive of its own; pjdfstest and fsx take it too.
- The scripts remove only their own output: a non-empty `DATASET` without `pdmount-m1/`, or a `FAKE_DIR` that is not a fake
  drive (`snapshot.json` or a `.seeded*` marker), is refused; `SCENARIO_ROOT` and the bench `FAKE_DIR`s are made 0700 and
  refused when they are a symlink or another user's (`tests/scenarios/selftest-lib.sh`, run by `scripts/ci.sh`).
- `tests/selftest-scripts.sh`: self-tests of `scripts/decision-index.sh`, `design-cite.sh`, `doc-index.sh`,
  `local-env.sh`, `seed-target.sh` and `ci.sh`'s locks, scenario lanes, options and temporary directory, each on a copy
  in a temporary directory (run by `scripts/ci.sh` with `selftest-lib.sh`, step "script self-tests").
- `scripts/testdata/make-m1-dataset.sh <dir>`: the deterministic M1 dataset (upload it with the official client).
- Mounted fake-backend tests (`crates/pdmount-fuse/tests/`) need `/dev/fuse` and `fusermount3`; they skip otherwise.

### pjdfstest, fsx, property tests

- `tests/pjdfstest.sh [<dir>/<nn>.t | <dir> ...]`: the pjdfstest subset on the fake (about 75 s); expected failures in
  `tests/pjdfstest.list`. `FSX_DURATION=<s> tests/fsx.sh`: fsx with mmap on the fake (default 6 h). Both use the scenario
  setup (`SCENARIO_ROOT`, `PROFILE`); a long fsx run gets its own `SCENARIO_ROOT` and `PROFILE` (see "pjdfstest and fsx"
  below). Fake backend only (docs/design/15-testing-strategy.md §15.1.3).
- Journal property tests: `PROPTEST_CASES=10000 cargo test -p pdmount-core proptests` (about 140 s; default 32 cases;
  docs/design/15-testing-strategy.md §15.1.2).

### Benchmarks

docs/design/15-testing-strategy.md §15.1.3 specifies them; pitfalls: "Benchmarks" below.
- `scripts/bench/m4.sh [git|untar|read|slo|gc|all]` (D057): about 15 min plus the first clone of git.git from kernel.org.
  State in `BENCH_ROOT` (default `~/.cache/pdmount-bench`), report in `target/bench/m4-<date>/report.md`; exit 1 if a
  row fails.
- `scripts/bench/read.sh [ram_mib ...]`: client-side read MiB/s and p50/p99 on a fake mount at several `cache.ram_bytes`
  (M3.19.1; release build with `--features fake-backend`).
- `scripts/bench/latency.sh [clients] [iterations]`: client-side p50/p99/max of namespace operations on a fake mount, for
  the docs/design/05-low-latency.md §5.7 SLOs (same build; `SCENARIO_ROOT` on disk to measure the disk).

### Fake drive commands

What the fake models and how each tool behaves: docs/design/15-testing-strategy.md §15.1.1. Commands only, with the scenario that uses each:
- `pdmount fake profile [--rtt <ms>] [--up <B/s>] [--down <B/s>] <dir>` / `fake profile clear <dir>`: the simulated
  network, picked up at the daemons' next call (docs/design/15-testing-strategy.md §15.1.1, "Network profile").
- `pdmount fake root --name <n> [--owner <user>] [--role viewer|editor|admin] [--from <local dir>] <dir>`: prints
  `<volume> <root> [<share>]` for a `[[roots.tree]]` of `kind = "test"` (D110; `x14.sh`).
- `pdmount fake share-file --name <n> --owner <user> [--role <role>] --from <file> <dir>`,
  `fake share-role --role viewer|editor|admin|none <share> <dir>`, `fake core-signal <dir>`: a `kind = "shared"` root
  (D112; `x15.sh`).
- `pdmount fake photo add --name <n> --from <file> --captured <unix s> [--tag <n>]... [--related-to <name>] <dir>`,
  `fake photo seed --count <n> [--years <n>] [--until <unix s>] <dir>`, `fake photo delete --name <n> <dir>`: the
  Photos volume of a `kind = "photos"` root (D113; `x17.sh`).
- `pdmount fake unverified --part name|key|content [--signer <address>] [--clear] --path <path> | --photo <name> <dir>`,
  `fake unverified --rekey [--quiet] --path <path> | --photo <name> <dir>`: signatures that do not verify (D132, D146;
  `x18.sh`).
- `pdmount fake logind serve --log <file> [--refuse]` / `fake logind prepare true|false`: a stub logind on the bus of
  `DBUS_SYSTEM_BUS_ADDRESS` (D091; `x11.sh`, docs/design/15-testing-strategy.md §15.3.7). The fake scenarios' daemons otherwise see no system bus (`lib.sh`).
- `pdmount fake notifications serve --log <file> [--bus <address>] [--no-actions] [--no-markup] [--delay-ms <n>]` /
  `fake notifications invoke --id <n> [--action <key> | --reason <n>] [--bus <address>]`: a stub notification server
  owning `org.freedesktop.Notifications` on `DBUS_SESSION_BUS_ADDRESS` (or `--bus`); every `Notify` and
  `CloseNotification` is a JSON line in the log (`op`, `bus`, `app`, `summary`, `body`, `actions`, `replaces_id`, `id`);
  `invoke` makes it send `ActionInvoked` (with `--action`) or `NotificationClosed` for an id. Scenarios start it on a
  private bus with `start_session_bus` and `start_notify_stub` (`lib.sh`, M6.1; `x4`, `x6`, `x11`, `x12`, `x13`,
  `x16`; docs/design/15-testing-strategy.md §15.3.8). `fake notifications file-manager --log <file> [--bus <address>]` owns `org.freedesktop.FileManager1`
  and logs each `ShowItems` (`start_file_manager_stub`; `x6`, M6.2), and `tests/scenarios/stubs/xdg-open` logs its
  argument to `$PDMOUNT_TEST_XDG_OPEN_LOG`.

### Probes (real account)

Ask the user first (D030).
- Q1/Q6 probe (M3.1, about a minute; writes only under `pdmount-test/q1/`): `PROBE_PROFILE_A=default
  PROBE_PROFILE_B=second PROBE_SECRETS=force-file cargo test -p pdmount probe -- --ignored --nocapture`
  (`PROBE_PROFILE_B=same`: A's session with another client UID).
- Parity probe (M6.0.4 checks of P2, P4, P21–P24, P27, P28; about 25 min; writes only under `pdmount-test/`):
  `PROBE_PROFILE=default PROBE_SECRETS=force-file [PROBE_ONLY=P28,P22,...] cargo test --release -p pdmount
  probe_parity -- --ignored --nocapture` (release build: the full walk decrypts every node).

### User-run checks

Run by the user under the user's own session; agents do not run them.
- `scripts/repro/session-end-probe.sh install openrc|systemd [--inhibit] | summary | uninstall`: the M5.0 probe of logout
  and shutdown, as a user service (checklist: `docs/plans/m5.md`, "Running the probe").
- `scripts/repro/m56.sh setup | run A<n> | check A<n> | report | keyring | cleanup`: M5.6 part A on a fake drive under
  the user service (`docs/plans/m5.md`, "Running M5.6"); `keyring` diagnoses a Secret Service that does not answer.
  Part B on the real account: `setup-b | run B<n> | check B<n> | cleanup-b`.
- `scripts/repro/m6-desktop.sh setup | conflict | missed | slow | settings | report | cleanup`: the M6 notification checks
  (X21) on a fake drive under the user's GNOME or KDE session (`docs/plans/m6.md`, "Running the M6
  checks"); `tests/scenarios/m6desktop.sh` tests its steps without a desktop (run by `scripts/ci.sh`).
- `scripts/repro/keyring-d024.sh [case ...]`: keyring tests (D024 hang, D029 modes) against gnome-keyring in a private
  D-Bus session (about 2 min). Not part of `scripts/ci.sh`.

## Pitfalls

### Profiling

`perf_event_open` fails with EACCES for the sandbox user and ptrace is blocked (no perf, strace, `eu-stack`). What
works: the daemon's histograms (`stats --json`), A/B builds from a `git archive` copy, sampling
`/proc/<pid>/task/*/{stat,wchan}`.

### Desktop and user services

- The Gentoo desktop runs its own session bus (SDDM, `dbus-launch`); never move it onto the OpenRC user bus
  (`~/.xprofile`): that broke udisks mounting in Thunar. `session attach` hands the desktop's bus to the service (D102).
  OpenRC 0.64 needs `-U` for a direct `supervise-daemon`.
- Flatpak apps copy the mount into their sandbox: the copies show ENOTCONN after an unmount until the app exits, and
  the unmount then takes the 10 s grace. The FUSE tests' mounts are copied too when an app starts during a test: its
  unmount then fails after 10 s with "the FUSE session did not end …"; rerun it.

### Keyring harness

`scripts/repro/keyring-d024.sh` uses `target/keyring-d024/`, since gnome-keyring's control socket must fit the
108-byte socket path limit (the scratchpad path fails with a misleading "Address already in use"). Set `HOME` and the
XDG variables before `dbus-run-session`. `secret-tool` cannot show the D024 hang (libsecret refuses instead).

### pjdfstest and fsx

- pjdfstest: `<tools dir>/pjdfstest`, upstream `85a8aea`, `autoreconf -ifs && ./configure && make pjdfstest`.
- fsx: `<tools dir>/fsx/fsx`, xfstests' `ltp/fsx.c` compiled alone with a hand-written `<tools dir>/fsx/config.h`.
- Long fsx run: `SCENARIO_ROOT=/dev/shm/pdmount-fsx PROFILE=fake-fsx PDMOUNT=<tools dir>/bin/pdmount-fsx
  tests/fsx.sh` (`tests/fsx.sh` never resets, so a frozen binary named `pdmount-fsx` works there; elsewhere it must be
  named `pdmount`, `docs/agent-brief.md`). It leaves the mount up, so unmount it (with the run's `XDG_*_HOME`) before
  deleting its root, or `rm -rf` deletes through the mount. Watch `state.db-wal` and `df /dev/shm`.

### Benchmarks

`scripts/bench/m4.sh` (D057):
- Its state stays under `BENCH_ROOT` (default `~/.cache/pdmount-bench`, on the btrfs disk), not in tmpfs: the SLOs are
  defined on SSD (docs/design/05-low-latency.md §5.7). Keep the fake drive on tmpfs (`FAKE_DIR`) when measuring the disk.
- A btrfs profile directory grows with the block cache across runs: compare runs from one session, and compare
  binaries by alternating runs (the untar row is noisy).
- A full `all` run writes 4–6 GB to the SSD, 1.5 GB of it in the gc row. The slo row needs 5 quiet rounds of 15 and
  often gets no verdict; rerun at a quiet moment. The git.git mirror stays in `~/.cache/pdmount-bench/git.git`.

### Real account

`<test account>`; D028, D030, D036. Task agents do not use it (`docs/agent-brief.md`, "Agent rules").
- Writes only under `pdmount-test/` (and in the editor test share's `pdmount-test/`). `pdmount-m1/` is the read-only
  R dataset (`scripts/testdata/make-m1-dataset.sh`; local copy `~/.cache/pdmount-scenarios/m1`); whether it is
  currently uploaded: `TODO.md`, "Current state".
- Load: about 3 uploads/s of small files with 4 at once (P7, M4.15); echo checks cost one `get_details` per 50 nodes
  (P13). The 60-run matrix met no 429.
- Rerun the real-account matrix after changes to the write or sync path (ask the user first, D030), from the
  repository root, in the background, after `scripts/ci.sh` (it builds `target/release/pdmount`), with nothing mounted
  at `~/ProtonDrive`:
  ```sh
  SCENARIOS="r1 r2 r3 r4 r5 r6 r7 g1 g2 g3 g4 g5 g6 g7 n1 a1 a2 a3 a4 a6" MODES="live remount fresh" \
    R_FILES=200 R_BIG_MIB=20 G3_COMMITS=50 LOG_DIR=target/m2.8/ra tests/scenarios/run-all.sh \
    > target/m2.8/ra.out 2>&1
  ```
  R4 (48 MiB) and G4 (about 45 MiB) must exceed 40 MiB. `STOP_ON=429,fail` stops after a run with a 429 in its own
  log lines or a failed run; restart from there with `SCENARIOS`/`MODES`. `TRASH_MIN_FREE` (1 GiB) empties the trash
  first (D036). About 3 h; G3 and G5 `fresh` take 15–17 min each.

### Interrupted runs and the service tests

- Interrupting `scripts/ci.sh` (Ctrl-C, SIGTERM) ends what it runs in the background, the release build, the test
  binaries and the scenario lanes, before it gives up its locks (exit 130 or 143 in the test step and the lanes; about
  10 s when a test hangs); an OpenRC supervisor of a `service` test can outlive it. The test binaries' mounts are detached; the scenarios' mounts and profiles may be left under
  the lane roots. A `mounted` or `bulk_read` test killed while its own mount has a request in flight can stay behind as
  an unkillable zombie (a thread in uninterruptible `fuse_check_timeout`, observed on kernel 6.18; without root only a
  reboot ends it); `ps -eo pid,stat,comm | awk '$2 ~ /^[ZD]/'` lists them. Interrupt the test step only when needed. A
  plain `cargo test` has the same problem on Ctrl-C.
- `tests/service.rs` `openrc_a_failed_start_leaves_no_supervisor`: about 1 start in 3 hangs for 120 s and fails
  ("a supervisor is left") when it starts together with the other test binaries (observed): OpenRC's supervise-daemon
  does not reap the stand-in daemon that exits at once, and its stop waits. Alone it passed in every run (about 5.5 s).
  `scripts/ci.sh` therefore starts the `service` binary after the others have ended (`serial_tests`); running it
  beside them by hand has the same failure.
