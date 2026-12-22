# D093 — Under a service a plain `unmount` is refused; readiness; a mount is stale only when dead (`statfs` ENOTCONN) and another profile's live mount is never detached; `fsname=pdmount:<profile>`; profiles sharing a mountpoint refused by `service install`; double-start checks (M5.3, V-6)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** M5.0's respawn result (docs/plans/m5.md): Gentoo's `supervise-daemon` restarts a daemon 5 to 6 s after exit 0
  as well as after exit 1, while systemd's `Restart=on-failure` does not restart after exit 0, so on OpenRC no exit code
  keeps the daemon stopped after `pdmount unmount`. M5.3 also needs readiness for both managers, a way to clear a stale mount
  at a restart, and no double start between D059's autostart entry and D074's services. The M5.8 security review's V-6
  (C4-1, Medium) found that every profile defaulted to `~/ProtonDrive` with `fsname=pdmount`, and a mount counted as stale
  when only *this profile's* daemon was absent: a second profile's `--clear-stale` or `unmount --if-stale` detached the first
  profile's live mount (stopping it without a flush), and writes by path then went to the other account.
- **Decision:**
  - `mount --foreground --service openrc|systemd` marks a daemon run by a service manager; such a daemon makes a plain
    `unmount` refuse and name the service's stop command. `unmount --force` stays the recovery path and says what the
    manager does next.
  - Readiness for both managers: `READY=1` to `$NOTIFY_SOCKET` and `--notify-fd <n>`, without a library.
  - A mount is stale only when dead: no daemon of the profile answers or runs, and `statfs` of the mountpoint answers
    ENOTCONN within 2 s. Only a stale mount is cleared, by `--clear-stale`, `unmount --if-stale` or a further root's mount.
  - Another profile's live mount is never detached; a mount names its profile (`fsname=pdmount:<profile>`).
  - `service install` refuses profiles that share a mountpoint; `doctor` warns.
  - Double start: `autostart enable` and `service install` refuse each other, seen from the files.
- **Alternatives:**
  - Exit codes only (exit 0 after `unmount`): fails on OpenRC, which restarts after exit 0 too.
  - `unmount` runs the stop command itself: it would have to execute `rc-service` or `systemctl` and be sure of the unit's
    name and state; refusing with the command is simple and leaves the decision with the user.
  - `unmount --force` refuses too: it would leave no way out of a hung daemon that holds a mount.
  - No refusal on systemd, where exit 0 is not restarted: one rule for both managers is simpler to document and test,
    `systemctl stop` is the same path as logout and shutdown and keeps the unit's state consistent, and a drop-in with
    `Restart=always` would restart the daemon after a plain unmount.
  - An environment variable instead of `--service`: invisible in `ps` and in the unit's command line. `NOTIFY_SOCKET` is the
    exception, since it is the standard name.
  - Detecting a service by asking the manager (`rc-service status`, `systemctl is-active`): needs the manager's tools and a
    session; the files are enough to see a conflict.
  - Only the profile in `fsname` (the review's fix) with pid-file checks across profiles: still detaches a live mount whose
    daemon runs under another `XDG_RUNTIME_DIR` or of an earlier version, and keeps "no daemon here" as the test for stale.
  - Refusing two profiles with the same default mountpoint at config load: breaks profiles that are never mounted at the
    same time. `service install` warning only: the service would fail its start at every login with a final exit 78.
  - Probing `/sys/fs/fuse/connections/<minor>/`: has no "connected" file; the directory lives until the unmount.
  - `stat` instead of `statfs`: may answer from the kernel's attribute cache; `statfs` always reaches the daemon.
- **Consequences:**
  - A daemon started by hand with `--service` but without a manager behind it refuses `unmount` for no reason; `unmount
    --force` or a signal ends it.
  - An external `fusermount3 -u` makes the daemon exit 0 ("unmounted"), and OpenRC restarts it; documented, not prevented.
  - A systemd unit enabled in a way other than a `*.wants` link (a `systemctl link`, say) is not seen by the double-start
    checks.
  - A mount whose daemon hangs is not cleared by `--clear-stale` or `--if-stale`, also when its process is gone but something
    else holds `/dev/fuse`: `unmount --force` is the recovery path. The check costs one `statfs` (at most 2 s, and a thread
    left behind when it hangs) where a pdmount mount is found without a daemon.
  - A profile without config or data directory (never signed in) is not seen by `install` and `doctor`; the runtime refusal
    still holds. Scripts that match the mount's source `pdmount` exactly must match `pdmount:*`; the type is unchanged.
- **Refs:** docs/design/14-cli-socket-operations.md §14.2, §14.5; docs/plans/m5.md M5.0 results, M5.3;
  `docs/security/2026-11-15-review/verification.md` V-6, `area4.md` C4-1; D059, D062, D074, D091, D094, D110, D118;
  `crates/pdmount/src/mounts.rs` (`is_dead`, `profile`), `crates/pdmount/src/daemon/launch.rs` (`stale_action`,
  `foreign_mount`), `crates/pdmount/src/service/supervise.rs` (`refuse_service_over_autostart`), `pdmount_fuse::set_profile`;
  `tests/scenarios/svc.sh`.
  - Merged from: D093 (claude, 2026-11-12), D127 (claude, 2026-11-16, accepted by user 2026-11-17).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.4.5, §14.4.6, §14.2.1 (`unmount`).
