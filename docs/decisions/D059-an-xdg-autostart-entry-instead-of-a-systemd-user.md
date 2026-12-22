# D059 — An XDG autostart entry instead of a systemd user unit
- **Status:** accepted (no-services part superseded by D074)
- **Decided by:** user
- **Date:** 2026-10-27
- **Context:** docs/design/14-cli-socket-operations.md §14 planned `pdmount service install|uninstall` as a systemd user unit (`ExecStopPost=fusermount3
  -uz`, `Restart=on-failure`; D020). The machine PdMount runs on has no systemd (PID 1 is `init`, no `systemctl`).
- **Decision:**
  - `pdmount autostart enable|disable` writes or removes `$XDG_CONFIG_HOME/autostart/pdmount-<profile>.desktop`, which
    runs `pdmount --profile <p> [<secret-storage flag>] mount` at desktop login. `pdmount autostart` shows the state.
  - No systemd unit. This supersedes the systemd part of D020; its AutoUnmount part stands.
- **Alternatives:**
  - The systemd unit as designed: cannot run or be tested here.
  - An OpenRC user service: supervision and restart, but tied to OpenRC's user services.
  - A systemd unit where systemd runs plus the autostart entry: two integrations to keep.
- **Consequences:**
  - No supervision: a crashed daemon is not restarted, and a stale mount after a crash is still cleared with
    `pdmount unmount --force` (§14.4).
  - At logout the daemon ends with the session's SIGTERM if the session manager sends one; otherwise it keeps running
    until `unmount`.
  - A daemon in `needs_login` shows the sign-in link through its desktop notification (D042).
- **Refs:** docs/design/14-cli-socket-operations.md §14.2, §14.4, docs/design/16-milestones.md §16, docs/design/17-risks.md §17; docs/plans/m4.md M4.13; D020, D042.
