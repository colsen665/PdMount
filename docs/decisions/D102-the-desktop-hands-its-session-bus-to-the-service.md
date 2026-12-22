# D102 — The desktop hands its session bus to the service (`session attach` at each login, saved across restarts and before the daemon starts); the bus chosen per service, owned before activatable; the desktop's display for the daemon's own bus; `doctor` warns when the buses differ (M5.16, M5.17)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** In M5.6 on Gentoo with SDDM, the desktop session had a session bus of its own: SDDM's `Xsession` runs
  `/etc/X11/xinit/xinitrc.d/80-dbus`, which wraps the session in `dbus-launch` when no bus address is set. The OpenRC user
  `dbus` service runs another bus at `$XDG_RUNTIME_DIR/bus`, which the PdMount service uses. The service then reached
  neither the keyring nor the notification server (D091, D075, the sign-in notification of B2; M5.0's `notif=no` on Gentoo
  had the same cause), and nothing reported it. A `~/.xprofile` snippet that moved the desktop onto the OpenRC bus broke
  USB mounting (Thunar: "not permitted"; most likely gvfs's D-Bus-activated UDisks2 volume monitor then runs outside the
  elogind session and polkit refuses it), so a bus that the desktop shares with the service is not an option. The Gentoo
  checks of M5.17 and M5.16 then showed that the keyring and the notification server need not be on the same bus (with
  i3, the PAM-started gnome-keyring owns `org.freedesktop.secrets` on the service's bus, while the desktop's bus has only an
  activation file whose gnome-keyring never answers; M5.6 saw the opposite split), that the service's bus cannot open an
  unlock dialog without the desktop's display (`pdmount login` failed with "unlock prompt was dismissed"), that a restart
  lost the hand-over, and that an attach at login can run before the daemon is up.
- **Decision:**
  - `service install` also writes an XDG autostart entry that runs `pdmount session attach` at each login; for i3, sway or
    an unset `XDG_CURRENT_DESKTOP` it prints the line for the window manager's configuration, which it never edits.
  - `session attach` sends the desktop's bus address (and display variables) to the daemon, which keeps it when its bus
    ID differs from its own bus's.
  - Every connection to a kept address checks that the bus is the user's own (peer uid), at the attach and before each
    use: a freed abstract name or `/tmp` path of an ended desktop bus could be taken by another local user, who would get
    the session JSON of the next token save or answer the cache key read. `guid=` is not enough: libdbus and zbus refuse a
    server with another GUID, GDBus does not, and the systemd user bus's address has none.
  - Keyring calls on a kept bus run in a child with that address; the daemon never changes its own environment.
  - The bus is chosen per service (keyring, notifications): owned before activatable, the attached bus before the own
    one, because an activatable service on the wrong bus may never answer. Without an attached bus, the keyring's bus is
    chosen between the process's own bus and the service's bus in the same way.
  - The desktop's display goes into the daemon's own bus's activation environment when a service is routed there, so
    activated programs (the unlock prompter) open on the desktop.
  - The attach is saved in the runtime directory and survives a daemon restart; an attach that finds no daemon saves it
    for the next start.
  - A service daemon without a keyring waits for an attach, a `login` or a retry (D106).
  - `doctor` compares the terminal's bus with the service's by bus ID and says whether it is attached.
- **Alternatives:**
  - Move the desktop onto the service's bus (`~/.xprofile` or the session script): breaks udisks mounting.
  - Let the service use the desktop's bus from its start: the address is not known before the graphical session and
    changes at every login.
  - One bus for both services, the attached one: on Gentoo with i3 the keyring was then unreachable after every login.
  - Owned or activatable in one step, without an order: picks the desktop's activatable gnome-keyring that never answers.
  - Detect the window manager's own autostart and edit its configuration: intrusive; the configuration is the user's.
  - Start the service from the desktop session (autostart): loses the supervisor and the stop at logout and shutdown (D074).
  - Set the address in the daemon's own environment: unsound in a multithreaded process.
  - Pass the secrets from `session attach` to the daemon: the daemon also writes the keyring (token refresh), long after
    attach has exited.
  - `--allow-file-secrets` only: secrets in files, and still no notifications; it stays a workaround.
  - A documented second line for the window manager's configuration that runs `dbus-update-activation-environment`
    against the service's bus: works, but every such user must add it by hand.
  - Keep the attach in memory only: every restart waits for a login. Save it in the state or data directory: it would
    outlive the session; the runtime directory ends with it.
- **Consequences:** one more file per service; a child process per keyring call while a bus other than the process's own
  is used (keyring calls are rare: start, token refresh, stop). The service shows notifications on the desktop. Between
  the service's start and the login, keyring and notifications use the service's own bus, unless a saved attach applies.
  On systemd systems where the desktop uses the user bus, the attach is a no-op. `doctor` makes a few D-Bus calls on two
  buses (zbus, since D092), each with a short timeout. The user guide warns against moving the desktop onto the
  service's bus and has a troubleshooting row.
- **Refs:** docs/design/12-authentication-session.md §12.3, docs/design/13-storage.md §13.1 (`<profile>.attach`); docs/plans/m5.md M5.6 (Results: Gentoo), M5.16, M5.17;
  `crates/pdmount/src/session/bus.rs`, `crates/pdmount/src/service/autostart.rs`; `scripts/repro/m56.sh keyring`; D029, D059, D071, D074,
  D075, D091, D092, D093, D094, D106.
  - Merged from: D100 (claude, 2026-11-12, accepted by user 2026-11-13; amended as built in M5.16, approved by the user
    2026-11-14), D102 (claude, approach chosen by the user, 2026-11-13, accepted by user 2026-11-13; own-user bullet
    confirmed by the user; amendments of 2026-11-13 and 2026-11-14 approved by the user).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.4.2, docs/design/12-authentication-session.md §12.4 (keyring helper), docs/design/14-cli-socket-operations.md §14.2.3 (`doctor`, `session attach`, `status`).
