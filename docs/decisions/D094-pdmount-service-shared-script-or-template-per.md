# D094 — `pdmount service`: shared script or template, per-profile settings beside it, install starts the service; a start that fails before readiness is final (OpenRC stops its supervisor, systemd exit 78), a crash after readiness is restarted (M5.4, M5.5, finding 5)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** M5.4 and M5.5 (docs/plans/m5.md) name one shared file per manager, an OpenRC script with a link per profile and
  a systemd template `pdmount@.service`, and put profile-specific things in it (the stop timeout from `shutdown_grace`, the
  mountpoint for `ExecStopPost`, the secret-storage flag), so a second profile's install would rewrite the first's settings.
  The plan also does not say where an OpenRC service's output goes, or whether `install` starts the service. Finding 5 of
  M5.6 (Gentoo, A9 and B2): OpenRC 0.63's `supervise-daemon --start` waits for the readiness newline without a timeout; when
  the daemon exits first, the start fails and the service reads stopped, but the supervisor keeps respawning the daemon
  after any exit (`respawn_max`/`respawn_period` only bound a burst; exit codes are ignored). A respawn that succeeds runs
  while the service reads "stopped" (`rc-service stop` says "already stopped", logout skips its flush, a new start fails with
  "already running"), and it got its log file as descriptor 3, so the readiness newline overwrote the log's first byte. On
  systemd, `Restart=on-failure` with `RestartSec=5` retried a start that fails permanently every 5 s, without end. Start
  failures remain after D106 (a broken config, a profile never signed in or never mounted, preflight refusals, a FUSE mount
  failure, offline on a profile never mounted).
- **Decision:**
  - One shared file per manager with the binary and the command line; the per-profile settings in a file beside it that
    the manager reads first (OpenRC `conf.d`, a systemd drop-in). Names and values are quoted for the target or refused.
  - `ExecStopPost=` clears only a stale mount (`unmount --if-stale`, D093's rule), since systemd runs it after a failed start
    too, and a bare `fusermount3 -uz` would detach a hand-started daemon's live mount without a flush.
  - `install` starts the service; next to a daemon that no service runs it only enables it, and says so.
  - A start that fails before readiness is final for both managers; a crash after readiness is restarted. OpenRC's script
    stops the supervisor of a failed start; systemd gets exit 78 and `RestartPreventExitStatus=78`; the readiness
    descriptor is written only when it is a pipe. A stray supervisor that runs before a start is left, and `status` and
    `doctor` name the command that stops it.
  - OpenRC's output goes to the profile's own log.
  - Root's files (elogind's drop-in) are printed, never written; `doctor` reads the limits without root.
  - Test builds take a hidden `service install --backend fake:<dir>` for M5.6's manual runs.
- **Alternatives:**
  - One service file per profile (no shared file): no cross-profile rewrite, but every profile repeats the command line, and
    D093's checks and the plan name the shared file.
  - Settings in the shared file from the last `install`: wrong for the other profiles.
  - Refusing the install next to a daemon no service runs: it would leave nothing written for a mere timing issue.
  - `install` only enables and leaves starting to the user: two commands for what systemd's `--now` does in one, and an
    enabled but stopped service is the surprise.
  - The daemon rotating its own log under a supervisor: not done in `mount --foreground`; left as a known gap.
  - The daemon never exits under `--service`, always reports ready and waits in an error state (D106's pattern): the service
    reads "started" with nothing mounted for a broken config or a profile never signed in; a large change.
  - A `start_pre` preflight only: catches permanent errors before the supervisor exists, not failures during the start
    (network, FUSE, the engine), and duplicates checks that can race. `start_post`: does not run when the start fails. Exit
    codes for `supervise-daemon`: ignored by it.
  - Stopping a stray supervisor at the next start and starting afresh: the user preferred to leave it and say how.
- **Consequences:**
  - A binary that moves needs `service install` again (as autostart), and the next install of any profile points all
    profiles at the new binary; until then the unit's `ExecStopPost` clean-up fails harmlessly (`-`).
  - Under OpenRC the log grows without a limit (no rotation in `--foreground`), known gap.
  - `service install` looks up `rc-update`, `rc-service` and `systemctl` on `$PATH`, with no shell.
  - A first start that fails for a transient reason (offline on a profile never mounted) is not retried by the manager; the
    user starts the service again (the error is in the log and `rc-service`'s output). Profiles that have mounted before
    start offline or wait (D106), so this is rare. A failed OpenRC start takes about 5 s longer (the supervisor's
    `respawn_delay` sleep). Reinstalling the service rewrites the script and unit.
  - `systemd-analyze verify` runs on the template in the unit tests where it is installed; it has not run on the Gentoo
    machine, which has no systemd.
- **Refs:** docs/design/14-cli-socket-operations.md §14.2; docs/plans/m5.md M5.4, M5.5, M5.6 (Results: Gentoo, A9, B2); D074, D091, D093, D106;
  `crates/pdmount/src/service/install.rs`, `crates/pdmount/src/service/supervise.rs` (`START_FAILED_EXIT`, `notify_fd_ready`);
  `tests/scenarios/svc.sh`.
  - Merged from: D094 (claude, 2026-11-12), D109 (user, options proposed by claude after an investigation, 2026-11-14).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.4.1 (`pdmount service`), §14.4.4 (failed starts, elogind, quoting), §14.4.5 (readiness,
  `unmount --if-stale`), §14.2.3 (`service`).
