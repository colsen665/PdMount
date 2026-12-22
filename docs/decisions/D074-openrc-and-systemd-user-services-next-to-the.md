# D074 — OpenRC and systemd user services, next to the autostart entry (supersedes part of D059)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** D059 chose an autostart entry because the machine has no systemd, and rejected service units. Flushing at
  logout and shutdown is now required, which needs a reliable stop signal, supervision is wanted, and the user has a Debian
  machine to test systemd by hand. An autostart entry gets SIGTERM only if the session manager sends one.
- **Decision:** `pdmount service [install|uninstall]` installs a user service for the profile: an OpenRC user service or a
  systemd user unit. M4.13's autostart entry stays, for desktops with neither; it has no flush guarantee, and the
  documentation says so. A profile uses one of them; each refuses while the other is set.
- **Alternatives:** Services replacing the autostart entry (two integrations instead of three; the user chose to keep it).
- **Consequences:** Three integrations to keep. systemd is tested by hand on Debian (the sandbox has neither session); units
  are golden-file tested in CI. Supersedes D059's "no systemd unit" and its rejection of an OpenRC service; the rest stands.
  D020's systemd part (`ExecStopPost=fusermount3 -uz`) applies again to the systemd unit.
- **Refs:** docs/design/14-cli-socket-operations.md §14.2, §14.4, docs/design/16-milestones.md §16; docs/plans/m5.md; D020, D059.
