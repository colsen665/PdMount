# 14. CLI, control socket, operations

## 14.1 Argument convention

Options come first, then verb or mode arguments, then **the path last**, with at most one positional path. `--profile <name>` is a global option
(`pdmount --profile work status`; also accepted after the subcommand), as is `-v/--verbose`. The global options `--allow-file-secrets` and
`--force-file-secrets` (mutually exclusive) select the secret storage mode (12-authentication-session.md §12.4).

## 14.2 Commands

### 14.2.1 Sign-in, mounting and status

| Command | Purpose |
|---|---|
| `login [--browser\|--no-browser] [--force]` | Web sign-in (12-authentication-session.md §12.2); with a running daemon, the daemon runs it (D042). A working session is kept: with a daemon that is not in `needs_login`, or without one when the stored session resumes, `login` says the profile is already signed in as <account> and exits 0; without a daemon, a check that fails for another reason than a rejected session exits 1. `--force` signs in anew all the same (D108) |
| `logout` | Remove the session and keys |
| `mount [--foreground] [--browser\|--no-browser] [--no-login] [-o ro] [--backend proton\|fake:<dir>] [<mountpoint>]` | Start the daemon and mount (mountpoint overrides config). `--backend fake:<dir>` and `pdmount fake seed\|changes\|rename\|trash\|write\|create\|mkdir\|unverified\|fault\|profile` exist only in test builds (feature `fake-backend`, 15-testing-strategy.md §15.1). `--no-login` fails instead of signing in (M3.16). Only with `--foreground`, for a supervisor (M5.3, D093, §14.4): `--service openrc\|systemd`, `--notify-fd <n>` (n ≥ 3), `--clear-stale`; `$NOTIFY_SOCKET` needs no option. `-o ro`: every write path answers EROFS, as a root `ro` rule would, without changing the rules (D019); pending work still uploads |
| `unmount [--wait\|--force\|--if-stale] [<mountpoint>]` | `--wait` (the default): upload what is pending first, up to 10 minutes, and list parked items (08-namespace-operations.md §8.2). `--force`: see §14.4. Under a service (`--service`) the plain form refuses, exit 1, and names the service's stop command; `--force` still works and says what the supervisor then does (OpenRC restarts the daemon, the systemd unit stays stopped; D093). `--if-stale`: detach the mountpoint only if it is a stale pdmount mount, else do nothing, exit 0; the systemd unit's `ExecStopPost=` (D094). Another profile's live mount at the mountpoint is never detached: `--if-stale` and the plain form refuse it (exit 1), `--force` refuses one whose source names another profile (D127) |
| `status` | Online/offline/needs_login, queue depth, oldest pending, parked items, conflicts, cache use, sign-in link if pending. M2: session, quota, mount, `Queue: N pending, M parked`, inodes, cache. M3.14: `Conflicts:  N open` when N > 0. M4.12: `Queue: N pending (oldest 3m), M parked` (the oldest counts from when the entry was queued, also across a restart, D105), `Events: last poll 12 s ago[, refreshing]`, `read-only` on the mount line. `Tokens:     not yet saved to the keyring (<reason>)` while the session's current tokens are not stored (12-authentication-session.md §12.3, D106 amended). M6.0.6: `Signatures: N unverified, M refused (pdmount signatures list)` when My Files has found nodes, and `    Signatures: …` under each further tree that has any (06-read-path.md §6.3, D132). Without a mount it resumes the session itself, but not while the daemon is still shutting down (a resume could rotate the tokens the daemon is about to save). It never opens a keyring unlock dialog (D104): with a daemon it reads no secret; without one, a locked default collection gives `Session:    unknown (keyring locked; unlock it or run `pdmount login`)` and exit 1 (12-authentication-session.md §12.4) |
| `sync [--timeout <s>] [<path>]` | Remote barrier (05-low-latency.md §5.6): upload now and wait until nothing under `<path>` is pending. Exit 1 with parked entries or at the timeout (default 600 s) |

### 14.2.2 Paths, cache and local state

| Command | Purpose |
|---|---|
| `access set ro\|rw <path>` / `access unset <path>` / `access list [<path>]` / `access effective <path>` | 11-access-control.md §11.5 |
| `pin <path>` / `unpin <path>` / `pin list` | Keep offline (05-low-latency.md §5.3), through the daemon. `list`: path, files, bytes fetched of known total, state (`fetching`, `complete`, `waiting-offline`, `waiting-space`). `unpin` takes the path of the pin itself and names it when given a path inside. `status` adds `Pinned: N paths, X of Y fetched` when N > 0 |
| `queue list [<path>]` / `queue show [--id <ino>] [<path>]` / `queue retry\|park\|drop [--id <ino>] [--all] [<path>]` | Inspect and control the journal (08-namespace-operations.md §8.2, D061). Ids are inode numbers; a path selects its entry or, for a folder, every entry under it. `drop` prints what it would discard and changes nothing without `--yes` (exit 1) |
| `conflicts list [--all] [<path>]` / `conflicts show <id\|path>` / `conflicts resolve keep-both\|keep-local\|keep-remote <id\|path>` | 10-multi-device-conflicts.md §10.8 |
| `signatures list [--json]` / `signatures accept <id>` / `signatures check [<path>]` | Nodes whose signatures do not verify, in every tree of the daemon (06-read-path.md §6.3, D132): `list` shows each with its id, state (`refused`, `accepted`, `warned`), path (`[name unverified]` after a name whose own signature failed), root, failed parts, claimed signer and first sighting; `--json` prints them as one array. `accept`: handled as verified on this device while its failures stay as they are; the parked writes it refused are retried, as `queue retry` would, and their EACCES for the next `close` or `fsync` cleared (M7.0.7c); the command says how many. `check`: every folder under the path in My Files, or of every tree, listed from the server and its nodes checked, paced as a refresh; progress every 10 s, then a summary; one check runs at a time, a second command follows the running one |
| `cache stats` / `cache gc [--target <bytes>]` / `cache wipe [<path>]` | Block cache maintenance, through the daemon. `stats`: disk bytes against the cap, blocks, pinned bytes, protected revisions, pool slots; with further trees, My Files' bytes and blocks and the profile's total against the cap (§14.5). `gc`: evicts My Files' oldest blocks down to the target (default: as far as takes the profile's total to 80 % of `cache.max_bytes`, which without further trees is 80 % of the cap) and prints what it freed. `wipe`: evicts every block that may go, also from RAM, in the cache of every mounted tree (My Files, Photos, each share), or with a path only the blocks of files at or below it, in the tree of the mount the path is in (M6.0.10, D136). A relative path is My Files'; an absolute one may be in any mount: below a Photos mount `<year>`, `<year>/<month>` or `<year>/<month>/<name>` (a year or month wipes every named photo below it), below a Shared mount `<share>/<path>` (the files folder and a shared file below it wipe the shared files' trees; the mount root all its trees). A path outside every mount, or one that names nothing, is refused. The reply gives the total, what each tree freed (named as `signatures list` names its root) and what is left of the profile's cache. Pinned and protected blocks stay (06-read-path.md §6.2) |
| `stats [--json] [--reset]` | Counters, gauges and latency histograms (05-low-latency.md §5.8) |
| `reset --keep-login [--orphan-trees]` | Rebuild local state (refused while the queue is non-empty, while mounted, and while the daemon is still shutting down). `--orphan-trees`: further trees with changes not uploaded have their state moved to `orphaned/` instead of refusing (13-storage.md §13.1, D118) |
| `trash empty --yes` | Delete everything in the account's trash for good (Proton only; refused while the profile is mounted or its daemon is still shutting down, since the daemon holds the session). Real-account test runs use it when storage runs low (D036) |

### 14.2.3 Diagnosis, autostart and services

| Command | Purpose |
|---|---|
| `doctor` | Check `/dev/fuse`, fusermount3, `/etc/fuse.conf`, keyring (reachable, default collection locked or not, read without prompting; the effective secret storage mode), config, login, clock skew, disk space, pdmount and app version; the clock line (M6.0.7, D133) gives the device clock's difference to the Proton API's `Date` (`WARN` beyond a minute) and the SDK's server time offset (06-read-path.md §6.3): the running daemon's (`status` reply field `server_time_offset`; "the mount has adopted no server time offset" before its first Drive API answer, on the fake backend and from older daemons), `WARN` when it is more than a minute from what the check measured, or, without a daemon, the one the SDK adopts from the check's own answer ("refused" beyond a day); says whether autostart is enabled for the profile and whether a user service is installed, and warns when both are (M5.3, D093); for an installed service it warns when the stop timeout in its settings (or, on systemd, its mountpoint) differs from the config and when logind (elogind's `InhibitDelayMaxSec`) or `user@.service` would cut the flush short (M5.4, M5.5, D091, D094). M5.16 (D100, D101): for an installed service and a terminal with a session bus, the `desktop bus` line compares the terminal's bus with the service's (`unix:path=$XDG_RUNTIME_DIR/bus`) by bus ID (`GetId`): `ok` "same as the service's"; `ok` "attached" when the daemon (`status` reply field `attached_bus`) has this terminal's bus; `WARN` "not attached" (with the hint to log in again or run `pdmount session attach`) when it has none, has another one, has one that no longer answers, or no daemon runs; `WARN` when either bus cannot be asked. While a daemon runs and the buses differ, the line adds whether the Secret Service and the notification server are owned, activatable only or absent on the service's bus. No line without a service or without `DBUS_SESSION_BUS_ADDRESS` in the terminal. The keyring line names the bus it used when there was a choice ("on the service's session bus (…)" or "on this terminal's session bus", D102 amended 2026-11-14: the bus of §14.4 for a process without an attached bus, which the probe uses too) and tells a Secret Service that runs from one that D-Bus started for the probe (`NameHasOwner` first, so that it is known) and from none ("no Secret Service on the session bus", FAIL without a flag) or one that did not start ("the Secret Service did not start"), and a locked collection from an unlocked one, without a prompt. D127: a `mountpoint` line, `WARN` when another profile's config puts My Files or a root at one of this profile's mountpoints (§14.4, *Profiles and mountpoints*). M5.8: one `root` line per `[[roots]]` entry (none without roots), "<kind> at <mountpoint>: …": `ok` for an empty directory, this profile's live PdMount mount, or a missing folder whose nearest existing parent is writable (the mount creates it); `WARN` for a non-empty directory (its files are hidden while mounted) and a dead PdMount mount (cleared at the next start); `FAIL` for a file, a folder that cannot be read or created, another mount, another profile's live mount, or a mountpoint that overlaps My Files' or another root's. For a `photos` root with `photos.thumbnail_cache` on, the same line checks the thumbnail folder (`$XDG_CACHE_HOME/thumbnails`, else `~/.cache/thumbnails`; D115): `ok` when it is a writable directory or can be made, `WARN` when it is not writable or not a directory, or when it or a size folder (`normal`, `large`, `x-large`) has any group or other permission bit (thumbnails are decrypted pictures); a thumbnail problem is never worse than `WARN`, since the mount works without them. M6.1: a `notifications` line asks this terminal's session bus (3 s) whether `org.freedesktop.Notifications` is owned (`ok`), activatable (`ok`, D-Bus starts it at the first notification) or absent (`WARN`: sign-in prompts are only logged; conflicts are shown once a server appears, 10-multi-device-conflicts.md §10.8), and `WARN`s without a bus or when the bus does not answer; no `notify-send` is needed |
| `autostart [enable\|disable]` | XDG autostart entry `$XDG_CONFIG_HOME/autostart/pdmount-<profile>.desktop` that runs `pdmount --profile <p> [<secret-storage flag>] mount` at desktop login; without an argument, shows whether it is enabled (D059). The `Exec` line names the running binary, quoted by the Desktop Entry spec. Refused while a user service is installed for the profile (§14.4) |
| `service [install\|uninstall] [--manager openrc\|systemd]` | M5: user service for the profile, OpenRC (M5.4) or systemd (M5.5), with the profile's secret-storage flag as `autostart` does; without an argument, shows its state (D074, D094). The manager is the one found running (`/run/systemd/system`, then `/run/openrc`) unless `--manager` names it. `install` writes the unit files, enables the service and starts it; `uninstall` stops it, disables it and removes the files. Refused while `autostart` is enabled for the profile or a service of the other manager is installed (§14.4) |
| `session attach` | M5.17 (D102): run at login by the service's attach entry; sends `DBUS_SESSION_BUS_ADDRESS` (only `unix:path=` or `unix:abstract=`, checked here and in the daemon) to the profile's daemon for notifications and keyring calls. It also sends `DISPLAY`, `XAUTHORITY` and `WAYLAND_DISPLAY` when set, for the daemon's own bus (D102 amended). It prints one line: kept (with the bus the keyring and notifications now use, D102 amended, and a second line when the daemon set the display on its own bus), already the daemon's own bus (compared by bus ID; an address kept before is cleared), or no daemon running (exit 0). Without a daemon it saves the attach for the daemon's next start and says so ("its next start takes this session's bus"), unless the desktop's bus is the service's or there is no runtime directory (D102 amended 2026-11-14). An unreachable bus is refused (exit 1). Every attach makes a daemon that waits for the keyring try it again (D106). A kept bus is saved, so a restarted daemon uses it without a new attach (D102 amended) (§14.4, "`pdmount service`") |

## 14.3 Control socket

JSON-lines request/response over a Unix socket at `$XDG_RUNTIME_DIR/pdmount/<profile>.sock` (0600, peer uid checked). `access`, `conflicts`, `pin`, `unpin`,
`queue`, `sync`, `cache`, `signatures`, `stats`, `session attach` (`AttachBus`) and `unmount` work through it; `login` and `status` use it when a daemon answers, and `mount` to see
that one is ready or already runs. `logout`, `doctor`, `autostart`, `reset` and `trash empty` do their work without it; the last two use it only to refuse while a daemon runs.

## 14.4 Unmount and hang safety

- No `AutoUnmount` unless `user_allow_other` is present (`fuser/session.rs:163-171`). `doctor` explains the `/etc/fuse.conf` change.

### 14.4.1 Autostart and user services (D059, D074, D094)

- **Autostart (D059):** no service manager supervises the daemon. A crashed daemon is not restarted; its stale mount is
  cleared with `unmount --force` (below). At logout the daemon ends with the session's SIGTERM if the session manager
  sends one, and otherwise keeps running until `unmount`.
- **User service (M5, D074):** an OpenRC user service or a systemd user unit supervises `-v mount --foreground --service <manager> --clear-stale` (M5.4: with `--notify-fd 3` on OpenRC; `-v` logs at INFO as a background `mount` does, so the flush at logout and shutdown is in the log), restarts it after a
  crash, clears a stale mount at start, and stops it with SIGTERM at session end or shutdown, with a stop timeout of
  `shutdown_grace` + 30 s. The systemd unit is ordered `After=dbus.service`, so the session bus outlives the daemon (D091).
  What the systems allow (M5.0): OpenRC gives the full time at logout, but a shutdown kills user services about 16 s after
  their SIGTERM; systemd caps user units at the stop timeout of `user@.service` (120 s), and on the Debian machine a logout
  did not stop the user manager.
- **`pdmount service` (M5.4, M5.5, D094):** the files are written under `$XDG_CONFIG_HOME`.
  - *Shared and per profile:* the shared file (script or template) holds the binary (absolute, from the running executable,
    as `autostart` does) and the command line, and takes the profile from the service name (`RC_SVCNAME` after `pdmount.`,
    or `%i`). What differs per profile is in a file beside it that the manager reads before the unit (OpenRC sources
    `conf.d` before the script, so the script uses its variables; systemd reads the drop-in). `service install` rewrites
    both files, so the shared one follows the latest binary; `uninstall` removes the shared file with the last profile.
  - *OpenRC:* `rc/init.d/pdmount` (shared: `supervise-daemon`, `notify="fd:3"`, `need dbus`,
    `DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus`, `respawn_delay=5 respawn_max=3 respawn_period=60`, the command line
    of M5.3, with `$pdmount_mount_args` after `mount`), the link `rc/init.d/pdmount.<profile>` to it, and `rc/conf.d/pdmount.<profile>` with `pdmount_secrets`,
    `pdmount_mount_args` (empty, see below),
    `retry="TERM/<grace+30>/KILL/5"` and `output_log`/`error_log` set to the profile's log file (created 0600). Then
    `rc-update --user add pdmount.<profile> default` (skipped when the runlevel link exists) and `rc-service --user
    pdmount.<profile> start`. The script refuses to start
    under a name that is not `pdmount.<profile>`, or without the profile's settings, and defines `start()` for failed starts
    (below, D109).
  - *systemd (M5.5):* the template `systemd/user/pdmount@.service` (shared: `Type=notify`, `Restart=on-failure`, `RestartSec=5`,
    `RestartPreventExitStatus=78` (D109, below), `After=dbus.socket dbus.service`, `WantedBy=default.target`, `ExecStart=<binary> --profile %i $PDMOUNT_SECRETS mount $PDMOUNT_MOUNT_ARGS --foreground
    --service systemd --clear-stale`; `%i`, not `%I`, which would turn a `-` in the profile into `/`) and the drop-in
    `pdmount@<profile>.service.d/pdmount.conf` with `Environment=PDMOUNT_SECRETS=<flag>` (when the profile uses one),
    `TimeoutStopSec=<grace+30>` and `ExecStopPost=-<binary> --profile %i unmount --if-stale <mountpoint>` (the configured mountpoint;
    it detaches the mount only by M5.3's stale rule, see below). Then
    `systemctl --user enable --now pdmount@<profile>`; when a daemon that no service runs is running, `enable` without `--now` (OpenRC: no
    `start`), with a note, because the unit's start would fail over that daemon's mount (the service takes over at the next
    login, or after `pdmount unmount` and its start command). `uninstall` runs `disable --now`, removes the enable links, the drop-in and, when no
    other profile is enabled, the template, then `daemon-reload`. A running daemon keeps its old unit until `systemctl --user restart`.
    `doctor` warns when the drop-in's stop timeout or mountpoint differs from the config, and when `shutdown_grace` + 30 s exceeds
    `user@.service`'s `TimeoutStopSec` (read from the unit and its drop-ins in `/lib`, `/usr/lib`, `/usr/local/lib`, `/run` and `/etc`;
    120 s, said to be assumed, when none sets it; `DefaultTimeoutStopSec` is not read). For the mountpoint it compares the
    end of the `ExecStopPost=` line (`unmount --if-stale <mountpoint>`, not the binary), and so also reports an older form
    of the line.
  - *Install and uninstall:* a tool that fails ends the command with an error and leaves the files, so `service uninstall`
    can clean up. `uninstall` stops the service first, which runs the flush and can take the grace plus 30 s; a failing stop
    is only a warning, and the files are removed anyway. `supervise-daemon` discards a service's output unless it is given a
    file, and the foreground daemon logs to stderr, hence OpenRC's `output_log` and `error_log` (the log is created 0600 in a
    0700 directory at install); systemd's output goes to the journal.
  - *Test builds (feature `fake-backend`, D094 amended for M5.6):* `service install --backend fake:<dir>` (hidden; `<dir>` must exist, no
    quote or backslash in it) runs the unit's daemon on a fake drive, for M5.6's manual runs: `pdmount_mount_args=--backend=fake:<dir>`
    in `conf.d` or `Environment=PDMOUNT_MOUNT_ARGS=…` in the drop-in, both quoted for the target; `pdmount service` shows it,
    `doctor` does not read it. Release builds do not have the option. `<dir>` goes through `mount --backend`'s parser and
    reaches `mount` as the one word `--backend=fake:<dir>`: in `conf.d` as backslash-escaped eval words, since the script's
    `command_args` is split at spaces and evaluated again, which single quotes would not survive for a path with two spaces
    in a row; in the drop-in double-quoted for the split in `ExecStart=`, then for `Environment=`, `%` doubled. The shared
    script and template expand the variable after `mount`, empty or unset giving no argument.

### 14.4.2 Desktop bus (D102)

  - *Desktop bus (M5.17, D102):* `install` also writes `$XDG_CONFIG_HOME/autostart/pdmount-<profile>-attach.desktop`
    (`<binary> --profile <p> session attach`, no secret flag; written by `service/autostart.rs`'s entry writer), `uninstall` removes it,
    and `service` shows it. It is not an autostart entry for D059/D093: `autostart`'s state, `autostart enable`'s refusal and
    `doctor`'s "both" check count only a `pdmount-<profile>.desktop` whose `Exec` does not end in `session attach` (the
    profile `p-attach`'s autostart entry has the name of `p`'s attach entry; neither replaces nor counts as the other). At
    each login it sends the desktop's `DBUS_SESSION_BUS_ADDRESS` to the daemon (control request `AttachBus`). The daemon
    accepts only `unix:path=` and `unix:abstract=` addresses, connects (zbus, 2 s), checks that the bus is its own user's
    (the socket's peer uid, `SO_PEERCRED`; D102 amended) and compares the bus ID
    (`org.freedesktop.DBus.GetId`) with its own bus's: equal, it keeps nothing (and clears an address kept before); different,
    it keeps the address (process-wide, `session/bus.rs`) and logs it at INFO; unreachable or another user's, it refuses with the
    error.
    *Per service (D102 amended after the Gentoo check):* the keyring and the notification server need not share a bus
    (on a Gentoo system with i3, PAM's gnome-keyring runs on the service's bus and the notification server on the
    desktop's; M5.6 had the opposite). With an address kept, `bus::route` picks the bus for each service, by its name
    (`org.freedesktop.secrets`, `org.freedesktop.Notifications`): (1) the attached bus if the name is owned there,
    (2) else the own bus if owned there, (3) else the attached bus if activatable there, (4) else the own bus if
    activatable, (5) else none (keyring unavailable at once, no notification sent). Owned beats activatable, since an
    activatable service on the wrong bus may never answer (D101). The checks are `NameHasOwner`, then
    `ListActivatableNames` only for a name without owner (zbus, 2 s, on connections that pass the user check; the own
    bus is asked only when the attached one does not own the name), cached per bus and name for 30 s; an attach, a
    dropped address, a failed keyring call and a failed notification call clear the cache. A change is logged at INFO
    (`the keyring: using the daemon's own session bus`, `notifications: using the desktop's session bus`); the attach
    reply and `session attach` name each service's bus, and `status` shows them as `Bus: desktop's bus attached;
    keyring: …, notifications: …` while an address is kept (from the last choice, no D-Bus call). Without an address
    kept, notifications use the process's own bus; the keyring's bus is chosen between the own bus and the service's
    (next paragraph); on the own bus its calls are gated by the same owned/activatable check (D101, 12-authentication-session.md §12.4).
    *Without an attached bus (D102 amended 2026-11-14, after the M5.16 check):* a command run in the desktop's
    terminal without a daemon (`doctor`, `status`, `login`, `trash`), or one that reads the keyring itself, has the
    desktop's bus as its own, where on the Gentoo system with i3 gnome-keyring is only activatable and never answers,
    while PAM's keyring runs on the service's bus. Such a process (the daemon too, without an attach) chooses the
    keyring's bus with `bus::keyring_buses`: its own bus (`session_address`) and, unless the own bus owns
    `org.freedesktop.secrets`, the service's bus `unix:path=$XDG_RUNTIME_DIR/bus` when its socket exists and its bus ID
    (cached 30 s with the name states) differs from the own bus's or the own bus cannot be asked. Order
    (`bus::choose_without_attach`): (1) own bus owned, (2) service's bus owned, (3) own bus activatable, (4) service's
    bus activatable, (5) none, unavailable at once with both buses named. The service's bus is used like an attached
    one: its keyring calls run in the keyring helper with that address, the bus checked (`GetId`, the peer's uid) just
    before each; a failure clears the cache, nothing is dropped. For a daemon run by the service the two buses are one,
    so nothing changes there. The choice is logged at INFO when it changes (`the keyring: using the service's session
    bus`).
    Notifications are sent by the daemon itself, over D-Bus (M6.1, D138): one zbus connection per bus address, kept on a
    runtime of its own and made again after a failure, opened through the same user check as every connection here (the
    peer's uid). On the attached bus the keyring calls run in the helper child of 12-authentication-session.md §12.4; a chosen attached bus is
    checked again just before (a bus that fails it is dropped: once the desktop's bus has exited, another local user
    could listen at its address). On the own bus the keyring calls run as without an attach. A failed call on the kept bus drops the address when the bus no longer
    answers `GetId` within 2 s (logout); a bus that answers but has no Secret Service or notification server stays
    attached. Every attach resets the keyring's unavailable flag (`retry_keyring`) and asks a waiting
    daemon to try the keyring (D106). The desktop must not be moved onto the service's bus: on Gentoo with SDDM that
    broke udisks mounting (polkit "not permitted", M5.6).
    *The desktop's display (D102 amended after the second Gentoo check):* a service on the daemon's own bus may start
    programs by D-Bus activation that need the display, above all gnome-keyring's unlock dialog (`gcr-prompter`), and
    the OpenRC user bus's activation environment has no `DISPLAY`. `session attach` therefore also sends those of
    `DISPLAY`, `XAUTHORITY` and `WAYLAND_DISPLAY` that are set and non-empty (field `display`, absent from older
    clients). The daemon keeps only these names with a value of at most 4096 bytes without control characters, and
    logs the others at WARN without failing the attach (`bus::checked_display`). When the attach kept the address and
    the keyring or notifications go to the own bus (its choice is the own bus; a route that fell back to the own bus
    because the attached one was dropped meanwhile counts too), it calls `org.freedesktop.DBus.UpdateActivationEnvironment`
    on its own bus with them (zbus, 2 s, the user check above), before the keyring retry, so that the prompter and an
    activatable notification server open on the desktop. Its own environment is not changed, and variables missing at
    the attach are not removed from the bus; the last attach wins. Success is logged at INFO with the values, a
    failure at WARN; neither changes the attach's result. The reply lists the names set (`display`, absent from older
    daemons), and `session attach` adds a line when there are any.
    *Across restarts (D102 amended after the third Gentoo check):* an attach that keeps an address also saves it, with
    the checked display variables, as `{"address": …, "display": {…}}` in `$XDG_RUNTIME_DIR/pdmount/<profile>.attach`
    (`ProfilePaths::attach_file`; mode 0600, a temporary file renamed over it, written under the lock of the kept
    address, `bus::keep`); without a runtime directory nothing is saved. Every place that clears the kept address
    removes the file: an attach of the daemon's own bus, and a drop of an address whose bus is gone or fails the user
    check (`bus::forget`). A daemon's start (`keywait::restore_saved_attach`, in `run_foreground` before the start's
    keyring guard and first keyring call) reads it: opened with `O_NOFOLLOW | O_NONBLOCK`, then on the open file a
    regular file of the daemon's uid of at most 16 KiB holding that JSON. The address then passes the attach's checks
    (`bus::validate`; connect with the peer uid check; a bus ID different from the own bus's), and the display the
    same check and the same rule for the own bus; the address is kept without a keyring retry (nothing has tried the
    keyring yet), logged at INFO ("using the desktop's session bus saved by the last attach"). A file that fails any
    check is removed (a symlink itself, never its target) and logged at INFO with the reason. The file stays while it
    is used, so a later restart uses it too; the runtime directory ends with the user's last session.
    *An attach before the daemon is up (D102 amended 2026-11-14):* at a login the OpenRC service and the window
    manager's `session attach` start together, and the attach may find no daemon. `session attach` then saves the
    attach itself (`keywait::save_for_next_start`: the same file, writer and display check), unless there is no
    runtime directory or the desktop's bus is the service's (`$XDG_RUNTIME_DIR/bus` with the same bus ID; a service's
    bus that does not answer counts as another, the daemon checks at its start); a desktop's bus that does not answer
    is refused (exit 1). It then asks the daemon once more and, if one answers now, sends the attach as usual. A daemon
    that starts meanwhile reads the file at its start as above, and once more just after its control socket listens
    (`keywait::restore_late_attach`: an address not yet kept is taken, with the same checks, logged at INFO, and the
    keyring is tried again), so an attach saved after the start's read and before the socket listens is not lost.
    *Desktops without XDG autostart (D102 amended):* i3, sway and other plain window managers do not run the attach
    entry. When `XDG_CURRENT_DESKTOP` names `i3` or `sway` (`service/install.rs` `NO_XDG_AUTOSTART`), or is unset, `install` and
    `service` print a note with the line for its configuration: `exec --no-startup-id <binary> --profile <p> session
    attach` (i3, `~/.config/i3/config`) or `exec <binary> --profile <p> session attach` (sway), the binary and profile
    quoted for `sh -c`; unset, both lines as examples. The entry is still written (for `dex -a`); the window manager's
    configuration is never edited.

### 14.4.3 Desktop notifications (D137, D138, D148)

  - **The notification client (M6.1, D138; `crates/pdmount/src/notify/client.rs`).** `org.freedesktop.Notifications` through zbus,
    on the bus the route above picks (`notify::client::target()`: the attached bus or the process's own); `notify-send` is gone, so no text
    of a notification is in a process's arguments. One connection per bus address, on a runtime of its own (the callers'
    runtimes are short-lived), reused, made again after a call on it got no answer (an I/O error, the socket closed, a
    timeout; review round 6): a send or a close that fails so on an old connection is retried once on a new one, unless
    its `Notify` or `CloseNotification` timed out, and a send only within its limits, below; a `GetCapabilities` that
    timed out on an old connection is asked again on a new one, so a server that D-Bus starts slowly still gets the
    notification; on a new connection it fails the send. A connection that zbus knows to be closed (the bus
    disconnected the client, or zbus's reader stopped) is made again before a call on it (review round 7): a `Notify`
    on it would fail unwritten yet count as its server's try. An error answer (the server's or the bus's) and a `Notify`
    the send's limits do not let go out fail the send or the close and keep the connection, and with it the listener
    of the notifications already shown on it (D148). A timeout drops both, so the actions of notifications shown on
    that connection before are lost. After every failed send the next one chooses its bus's route afresh, and a failure
    on the attached bus checks whether that bus is gone. Connections are made outside the lock of the
    table of connections, so a bus that does not answer holds up no call on another. Every call waits 2 s for its answer
    (`BUS_TIMEOUT`, the connection's method timeout, as the other bus calls) and 2.5 s in all (`BUS_TIMEOUT` and 0.5 s, which
    also bounds a call whose sending stalls). Every timeout counts as one: these two and the timeout errors `Timeout` and
    `TimedOut`. A `Notify` or `CloseNotification` that timed out is not made again, to any server or on any connection (a
    `Notify` may have been shown): the send fails (`send` gives `None`, `desktop_sent` false), a close is false. The server
    has gone when the bus answers `ServiceUnknown` or `NameHasNoOwner`, or `NoReply` (it disconnected without answering:
    the method timeout ends every wait long before the bus gives up on an answer itself; D148). `GetCapabilities` is asked once per connection,
    and again after the service's `NameOwnerChanged` (another server, or one restarted with another configuration, M6.5 V-4):
    buttons are offered only with `actions`, and the body is escaped (`&`, `<`, `>`) only with `body-markup` (names come from
    other devices, D070). A new connection is subscribed to `ActionInvoked`, `NotificationClosed` and the owner change
    before its first call, the three within one call's 2.5 s (failing that, the call fails), so a server that replaces another
    right after the first call is asked again (D148). The capabilities belong to the server that answered: `GetCapabilities`
    goes to the well-known name (D-Bus starts a server that is not running), and `Notify` goes to the answer's sender, the
    server's unique name, which no other server takes while the bus runs; so a body escaped for one server never reaches
    another, whenever the owner changes (D148). An answer from a server other than the owner the listener saw last is used
    for its own server and not kept. A `Notify` that cannot have been shown (the server has gone, also while the call
    waited, or refused it) asks the owner once more and, if another server answers, is sent once more to that one (whose
    unique name fails the call if it has gone too); if the same server answers, the send fails without another call.
    A `Notify` that failed with the connection (an I/O error) is not followed by an ask on it: the send goes on on a new
    connection, where the same server is not sent to again, and reports that `Notify`'s error. *One send* (`send`,
    `send_to`, `desktop_sent`, each of `desktop`'s) is bounded as a whole, across its connections and hand-overs (D148,
    review round 5): two `Notify` calls at most; never two to one server (the bus's GUID and the unique name); none
    after a `Notify` that may have been shown: one that timed out, or got an answer other than a refusal or the bus's
    word that the server has gone (a success, an answer that cannot be read, an error answer such as `Failed`). A
    refusal is an error answer that says the call was not carried out (`AccessDenied`, `LimitsExceeded`,
    `UnknownMethod`, `UnknownInterface`, `UnknownObject`, `InvalidArgs`, `InvalidSignature`, `NotSupported`). A send
    ends 10 s after it started (`SENT_TIMEOUT`), on the notification runtime too, and starts a `Notify` only while that
    call's 2.5 s end before then (the call's wait ends at the time computed then), so no `Notify` is cut off by the
    deadline and nothing of the send goes out after it.
    What a `false` from `desktop_sent` (or `None` from `send`) means: no server shows the notification, except after a
    `Notify` that got no answer in time (its server may show it, also later), whose server left without answering
    (shown there until it left), or that failed by an I/O error (it may have reached a server that keeps running). A handle names the server (the bus's GUID and the unique name):
    `CloseNotification` goes to it, `replaces_id` is used only there, a server that has gone (also during the call, or with
    its bus) has nothing to close, and signals are passed on only from the server a notification went to (D148). Every name in a notification (a file's, a tree's or share's, a device's) is first cleaned by one
    rule, `notify::client::clean_name`: control characters (Cc), U+2028 and U+2029, the bidirectional formatting characters (U+061C,
    U+200E, U+200F, U+202A–U+202E, U+2066–U+2069), the invisible ones (U+00AD, U+034F, U+180B–U+180E, U+200B–U+200D,
    U+2060–U+206F, U+FEFF, U+FFF9–U+FFFB, the tag characters U+E0000–U+E007F, the variation selectors U+E0100–U+E01EF), the
    blanks that are letters (U+115F, U+1160, U+3164, U+FFA0, U+2800) and the slash look-alikes (U+2044, U+2215, U+29F8,
    U+FF0F) become U+FFFD, so a name cannot split the text, reorder it ("invoice", U+202E, "fdp.exe" would read
    "invoiceexe.pdf"), hide its end or read as a path (M6.5 V-3); emoji's variation selectors (U+FE00–U+FE0F) stay. U+FFFD
    rather than nothing or a space, so the reader sees that something was there. What a server does with plain text is its
    own: GNOME Shell and dunst make links of address-like text in a body (M6.5 V-5, accepted: 17-risks.md §17). Its
    callers: conflicts (10-multi-device-conflicts.md §10.8), slow downloads (below), pending markers of other devices
    (below) and the
    notices about a further root's share (§14.5). No bus, or no server that owns or can start its name: nothing fails or
    waits, and the first failure is logged once at INFO (later ones at debug level, until a notification goes out). The API for the tasks that act on a
    notification: `send(&Notification) -> Option<Handle>` (summary, body, actions, `replaces`, expiry; the handle is the
    bus, the server and the id, since ids belong to one server), `close(&Handle)`, `capabilities()`, `subscribe()` (a broadcast of
    `Event::Action` for `ActionInvoked` and `Event::Closed` for `NotificationClosed`, only for ids this process sent),
    and the callers' `desktop` (queued, sent in order), `desktop_sent` (waits for the send, which ends after 10 s, and 1 s
    more; true when the server took it) and `deliverable` (the server owns or can start its name). That a server appeared is learned by
    `notify/watch.rs` (`NameOwnerChanged`, 10-multi-device-conflicts.md §10.8, M6.3).
  - **The slow-download notification (M6.4, D137; `crates/pdmount/src/notify/downloads.rs`).** The engine measures (06-read-path.md §6.4), the
    daemon notifies. With `notify.downloads` (default `true`) the daemon subscribes to the session's slow reads at the
    mount; with `false` it does not, and no timer runs. A file whose read waited 5 s gets "PdMount: downloading", "<name>
    (633 MiB) is downloading; it opens as its blocks arrive.": the name, not the path (cleaned by `notify::client::clean_name`,
    above, and escaped for `body-markup`, as names come from other devices, D070), and the size (one decimal under 10).
    At most one per file per 10 minutes (a second slow read of it inside them sends nothing, also when the first
    notification was summed), and three per 30 s through `notify::client::Burst`, as conflicts (10-multi-device-conflicts.md §10.8): beyond three, files wait
    and go out in one sum when the window has room, "N more files downloading; they open as their blocks arrive.", which
    counts as one of the three; once one waits, later ones wait with it. The sum counts the held files whose waits have
    not ended (none left: nothing is sent, and the window keeps its place) and replaces the sum still open. A send the
    server did not take neither names the file nor uses up the window. A notification is closed (`CloseNotification`)
    when its wait ends, the sum when all of its waits have; a server that dropped it already is no error. When reports
    were missed (the broadcast lagged), the notifications still open are closed and the held files dropped, as their
    ends may be among the missed. At the daemon's stop a shutdown signal makes the announcer close what is open, beside
    the stop's other work and waited for at most 3 s.

### 14.4.4 Start without the keyring, failed starts, elogind (D091, D106, D109)

  - *Start without the keyring (D106):* a service daemon of a profile mounted before mounts at once when the keyring does
    not answer, signals readiness and finishes its start when the keyring answers (12-authentication-session.md §12.3). Waiting before the mount was
    rejected: OpenRC's `supervise-daemon --notify` waits for readiness without a limit, so the service's start and the user
    runlevel would block, systemd fails a `Type=notify` start after 90 s and restarts it, and the empty mountpoint would take
    applications' writes. For the same reason the start under `--service` probes the collection first and reads nothing
    from a locked one, and spends 30 s at most on the keyring (12-authentication-session.md §12.3), so the units keep systemd's default start timeout.
  - *Failed starts (D109):* a start that fails before the daemon reports ready is final for both managers; a daemon that
    exits after readiness (a crash) is restarted. Causes left after D106: a broken config, a profile never signed in or
    never mounted, preflight refusals, a FUSE mount failure, offline on a profile never mounted. The user starts the
    service again once the cause is fixed; the error is in the log and in `rc-service`'s output or the journal.
    - *Exit code:* under `--service`, a failure before readiness (from the command line that does not parse, through
      the config, to the mount) exits 78 (`EX_CONFIG`) instead of 1 and says so on stderr (`supervise::failure_exit`);
      after readiness a failure exits 1. The systemd unit's `RestartPreventExitStatus=78` keeps `Restart=on-failure` from
      retrying a failed start every 5 s without end. OpenRC ignores the code.
    - *OpenRC:* `supervise-daemon --start` waits for the readiness newline; when the daemon exits first, the start fails,
      but the supervisor it forked keeps respawning the daemon (exit codes are ignored; `respawn_max` only bounds a
      burst), and a respawn that succeeds runs while the service reads "stopped" (M5.6 finding 5). The script's
      `start()` runs `default_start`; when that fails, it waits up to 2 s for the supervisor's pid file
      (`$XDG_RUNTIME_DIR/supervise-<service>.pid` for a user service, `/var/run/` otherwise, as `supervise-daemon` picks
      it) and stops that supervisor with `supervise-daemon <service> --stop`, then returns 1. A failed start takes
      about 5 s (the supervisor's `respawn_delay` sleep). A supervisor whose pid file names a live process before the
      start (a stray of a failure before D109) is not stopped: the start fails with "already running" as before.
    - *A stray:* `status` (on stderr, also when the daemon does not answer) and `doctor` (the `service` check) warn when
      the profile's daemon runs under `--service openrc` (its pid file) while OpenRC holds `pdmount.<profile>` as stopped:
      no entry for it in `started`, `starting`, `stopping` or `inactive` of `$XDG_RUNTIME_DIR/openrc` (file lookups, not
      `rc-service … status`, which runs the script and may rebuild the dependency cache). The warning names the recovery:
      `RC_USER_SERVICES=yes RC_SVCNAME=pdmount.<profile> supervise-daemon pdmount.<profile> -U --stop` (the daemon
      flushes and unmounts as at any stop), then `rc-service --user pdmount.<profile> start`. `-U` selects user mode:
      OpenRC 0.64 no longer takes it from `RC_USER_SERVICES` in `supervise-daemon`; 0.62 takes either.
    - *Tests:* the goldens and the `the_template_uses_…` unit test; `service/supervise.rs` unit tests for the exit code, the
      stray check and the descriptor; `openrc_a_failed_start_leaves_no_supervisor` in `crates/pdmount/tests/service.rs`
      runs the generated script on the installed OpenRC in a sandbox (temporary `XDG_CONFIG_HOME` and `XDG_RUNTIME_DIR`, a
      stand-in daemon and `dbus` service; skipped without OpenRC): a failed start leaves no supervisor and reads stopped,
      the next start and a stop work, a stray (made with `zap`) survives a start and draws `status`'s warning, and the
      named command stops it. `svc.sh` checks exit 78 and a descriptor that is not a pipe.
  - *elogind (D091):* `install` prints the root file `/etc/elogind/logind.conf.d/pdmount.conf` (`[Login]`,
    `InhibitDelayMaxSec=<grace>`) unless the effective limit already reaches the grace; nothing under `/etc` is written. `doctor`
    reads elogind's configuration (the main file and the `logind.conf.d` directories, layered by file name) and warns when the
    limit is below the grace.
  - `doctor` also warns when the stop timeout in the profile's settings differs from `timeouts.shutdown_grace` + 30 s; `service install`
    rewrites it.
  - Profile names are validated (13-storage.md §13.1; `a-z0-9-_`, 1 to 64 characters), so they need no quoting; the binary, the mountpoint
    and the log path are quoted for the target syntax (POSIX shell, applied twice where `supervise-daemon.sh` evaluates a
    value again; systemd's command-line quoting with `%` and `$` doubled) and refused with a control character or when they
    are not UTF-8. The tools (`rc-update`, `rc-service`, `systemctl`) run without a shell,
    found on `$PATH`.

### 14.4.5 Under a supervisor (D093)

- **Under a supervisor (M5.3, D093):** the options of `mount --foreground` that unit files pass.
  - *Readiness:* once the mount answers (the control socket serves), the daemon sends `READY=1` as one datagram to
    `$NOTIFY_SOCKET` (a path, or `@name` for an abstract socket; systemd's `Type=notify`, OpenRC's `notify="socket:ready"`),
    and with `--notify-fd <n>` writes a newline to descriptor `n` and closes it (OpenRC's `notify="fd:3"`). Only a pipe
    is written and closed (D109): a daemon that `supervise-daemon` respawns has no pipe, and descriptor 3 may then be its
    log, which is left as it is. A failure is logged and never stops the daemon. A background `mount` removes `NOTIFY_SOCKET` from its daemon's environment.
  - *Stale mount:* `--clear-stale` runs the stale-mount check and the lazy unmount of `unmount --force` before anything else,
    only for a pdmount mount, only when no daemon of the profile answers on its control socket and none runs (pid
    file), and only when the mount is dead (D127): `statfs` of the mountpoint answers ENOTCONN (or ECONNABORTED after an
    abort), because no process holds its FUSE connection any more. `statfs` always reaches the daemon (`stat` may answer from
    the kernel's attribute cache); a mount that answers, fails otherwise or does not answer within 2 s (a hung daemon) is
    live. A mount held by a live daemon, slow or shutting down, is never touched; the start then fails as without the option.
    Another profile's live mount there fails the start: see *Profiles and mountpoints* below.
    The further roots' mountpoints (§14.5) get the same rule, since a crashed daemon leaves them mounted too (D118).
  - *`unmount`:* `--service <openrc|systemd>` says that a service manager runs the daemon; the daemon records it as a third
    line of its pid file (`service openrc`). `supervise-daemon` restarts a daemon after exit 0 as well as after a crash,
    and systemd's `Restart=on-failure` does not, so exit codes cannot keep it stopped on OpenRC. A plain `unmount` therefore
    refuses (exit 1) and names `rc-service --user pdmount.<profile> stop` or `systemctl --user stop pdmount@<profile>`.
    `unmount --force` is the recovery path: it detaches and stops the daemon. What follows differs by manager, and so do the
    refusal and the note: OpenRC restarts the daemon (`stop` keeps it stopped); the systemd unit stays stopped, since a daemon
    that exits 0 is not restarted by `Restart=on-failure` (one that had to be killed is), until `systemctl --user start
    pdmount@<profile>`, and stays enabled. The refusal of a plain `unmount` stays for both: it is uniform, it keeps the
    unit's state and the daemon's in step, and it holds when a user's drop-in sets another `Restart=`.
    A dead daemon's stale pid file names no service, so a plain `unmount` removes a stale mount as before.
  - *`unmount --if-stale`:* applies the stale rule above and nothing else: a dead pdmount mount that no daemon of the
    profile answers for and none runs behind is detached with `fusermount3 -uz`; a live daemon's mount, a mount of another
    kind and no mount are left alone, exit 0. Another profile's live mount is left alone with an error, exit 1 (D127; the
    unit's `ExecStopPost=-` ignores the code). The systemd drop-in runs it as `ExecStopPost=`, which systemd also runs
    after a failed start (a hand-started daemon holds the profile; the unit's daemon fails in `preflight`), so a bare
    `fusermount3 -uz` there would detach that live daemon's mount. At `ExecStopPost=` the unit's own daemon is gone, so a mount
    left by its crash is still cleared. The further roots' mountpoints get the same rule (D118). Excludes `--force` and `--wait`.
  - *Double start:* an autostart entry and a user service for one profile would both start the daemon. `autostart enable`
    refuses while a service is installed (OpenRC: `$XDG_CONFIG_HOME/rc/init.d/pdmount.<profile>`; systemd:
    `pdmount@.service` in `$XDG_CONFIG_HOME/systemd/user` enabled for the profile, a link in any `*.wants` directory
    there); `service install` refuses while the autostart entry exists; `doctor` warns when both are set.

### 14.4.6 Profiles and mountpoints (D127)

- **Profiles and mountpoints (D127):** every profile defaults to `~/ProtonDrive`, so two profiles can name one mountpoint.
  - *Whose a mount is:* the daemon mounts My Files and its further roots with `fsname=pdmount:<profile>` and, as before,
    `subtype=pdmount`: the type in `/proc/self/mountinfo` stays `fuse.pdmount`, and its source field (and the first column
    of `df`, the first field of `/proc/mounts`) is `pdmount:<profile>` instead of `pdmount`. Profile names need no escaping
    there (§14.4.4). A mount of an earlier version has the plain source and names nobody.
  - *Never another profile's live mount:* a live pdmount mount at the mountpoint is this profile's when its source names the
    profile (a plain source: when a daemon of the profile answers or runs). Any other live one is another profile's and is
    never detached: `--clear-stale` fails the start (`preflight` too; under a service before readiness, exit 78, D109),
    `mount`, `unmount --if-stale` and a plain `unmount` without a daemon refuse with "another PdMount mount (profile
    <owner>) is at <path>; give profile <p> its own `mountpoint` in its config (D127)", exit 1; `unmount --force` refuses
    one whose source names another profile and names `pdmount --profile <owner> unmount --force` (a plain source stays the
    recovery path). `unmount --if-stale` still clears the dead mounts among the profile's other mountpoints. A further
    root's mountpoint (§14.5) and `unmount <root mountpoint>` follow the same rule. `status`
    without a daemon shows "Mount: not mounted; another PdMount mount (profile <owner>) is at the mountpoint". A dead mount
    of any profile is stale for every profile and is cleared as above.
  - *Before it happens:* `service install` refuses while another profile's config puts My Files or a root at one of this
    profile's mountpoints (a service would fail every start), and `doctor`'s `mountpoint` line warns about it. Profiles
    counted are those with a config file (`$XDG_CONFIG_HOME/pdmount/<p>.toml`) or a data directory
    (`$XDG_DATA_HOME/pdmount/<p>/`); a config that does not load is skipped.

### 14.4.7 Flush and shutdown through logind (D075, D091, D092)

- **Flush (M5.1, D075, D092):** SIGTERM, SIGINT or SIGHUP uploads what is queued at that moment before the stop below
  (`crates/pdmount/src/service/flush.rs`):
  1. `syncfs` on the mount, on a thread of its own with a 5 s limit: pages dirtied through a shared writable mmap reach the
     daemon (`write()` already has, D083).
  2. A barrier: the journal entries that are not parked. They are forced without the debounce (`Engine::flush_barrier`,
     `flush_to`), but an entry in its back-off after a failure, HTTP 429 included, waits for its end; a change to the entry
     ends its back-off, as at any time. What they wait for (a parent folder, a name holder) is forced too, as in `sync`.
  3. Wait until none of them can finish any more (uploaded, or parked or held up by a parked entry), the drive cannot be
     reached (offline or `needs_login`: no wait at all), or `timeouts.shutdown_grace` (90 s) has passed. New writes are
     accepted and uploaded as usual, but the wait does not include them.
  4. The log says "flushed N entries in T s", or that the grace ran out ("1 entry" for one); a signal that comes after the
     grace ran out at PrepareForShutdown starts a flush with no grace and says "no grace left: it was used at
     PrepareForShutdown; stopping with N entries left", not "ran out" a second time. The last line of the stop says
     "N entries left for the next mount" when the queue is not empty.

  The grace counts from the first trigger and covers the flush and the wait for running steps below, so a stop takes at most
  the grace, the session's 10 s and the commit. A second signal ends the wait at once, and the stop below waits for nothing:
  the logind lock is released, the session gets at most 0.3 s, running steps are cut off (retried at the next mount), and the
  store is committed, well inside the second that OpenRC's shutdown leaves between its second TERM and KILL. A signal that comes
  during the stop itself (after the flush, an `unmount` request or an external unmount) ends its waits the same way.
  `unmount` and an external unmount do not flush (`unmount` drains first, for up to 10 minutes). The next mount warns if entries were left (M5.2, D095). With D076, a flush
  that runs out of time leaves `.pdmount/<device.id>.pending` in the root of each tree (§14.5) that has entries left and has the
  marker turned on, and other devices and members with that tree mounted show it.
- **Shutdown through logind (M5.1, D091, D092):** while mounted, the daemon holds a logind delay lock for `shutdown`
  (`Inhibit("shutdown", …, "delay")` on the system bus, through `zbus`; the lock is the returned descriptor, close-on-exec) and
  watches PrepareForShutdown, counting only signals from the owner of `org.freedesktop.login1` (`crates/pdmount/src/service/logind.rs`).
  PrepareForShutdown(true) starts the flush above, and the lock is released when the flush ends, at the end of the grace, at
  a second signal, or at once with an empty queue, offline or in `needs_login`. After an `unmount` request or an external
  unmount during the flush it is held until the stop's wait for running steps ends, within the same grace. The daemon stays mounted after it, until the SIGTERM of the
  shutdown; a SIGTERM during the flush continues it and the daemon stops at its end. PrepareForShutdown(false) forgets the
  shutdown, ends a running flush's wait and takes a new lock. logind sends it whenever a delayed shutdown does not go ahead
  (cancelled, or its job failed); without it the start of the shutdown would stay set, and a later stop would find its grace
  used up. The grace counts from the first of PrepareForShutdown and
  SIGTERM. A non-empty barrier gets the notification "PdMount: uploading N changes before shutdown" (over D-Bus, never
  waited for). logind holds a shutdown for at most `InhibitDelayMaxSec` (5 s by default; root can raise it): `pdmount service
  install` prints the drop-in that raises it to the grace, and `doctor` warns when it is lower, or on systemd when
  `shutdown_grace` + 30 s exceeds the stop timeout of `user@.service`. Without a system bus or logind, with the lock refused, or
  for root's `poweroff` on OpenRC, SIGTERM alone starts the flush; the daemon logs which once.

### 14.4.8 Warning at the next mount (D095)

- **Warning at the next mount (M5.2, D095; `crates/pdmount/src/service/resume.rs`):** the journal is read when the engine opens, before
  any step runs, so a clean stop and a crash look the same. A non-empty queue gets a WARN, "N changes from the last session were
  not uploaded", and, for the entries that are not parked, the notification "PdMount: N changes from the last session are still
  uploading" (as above). When none of those entries is left to upload, the log says so and a second
  notification, "the N changes from the last session are uploaded", goes out, but only if the notification server took
  the first one within 10 s (`notify::client::desktop_sent`; none without a session bus or a server). Entries that were parked meanwhile are counted out: "K of N … uploaded",
  with the rest named for `queue list`. Parked entries do not upload by themselves, so they are in the WARN's count and in
  `status`, but make no "still uploading" notification; a queue with only parked entries sends none. An empty queue gives no
  line and no notification. Entries made after the mount are not watched. The watch looks at the queue every 2 s and changes
  nothing about what uploads or when.

### 14.4.9 Pending marker (D076, D096)

- **Pending marker (M5.7, D076, D096):** per tree, in the engine (`crates/pdmount-core/src/engine/marker.rs`); `<root>` is the
  tree's root and the counts are that engine's.
  - *Writing* (opt-in, `sync.pending_marker`, default off): a flush whose barrier is still moving 10 s before the end of the
    grace writes `<root>/.pdmount/<device id>.pending` then, straight through the backend, not the journal, bounded by the
    deadline, and goes on flushing until the deadline; a grace of 10 s or less writes it at the start. When the barrier is
    then reached and the queue is empty, the flush trashes the marker before it ends, within the grace (not after a second
    signal), since the drain watcher below stops with the daemon; the two never trash at once. The folder is created when missing; an existing marker gets a new
    revision. The content is JSON, `{"version":1,"device":"<device name>","time":<unix s>,"entries":<n>,"bytes":<n>}`: the
    queue's entries (pending and parked) and the content bytes still to upload when it is written, no file names (mode 0444,
    `application/json`); `device` is optional (left out in a share, §14.5.3). Nothing is written when the barrier is reached or parked before that point, offline, in
    `needs_login`, or after a second signal. The marker's link is kept in the store (`meta.pending_marker`).
  - *Trash:* once the engine's queue is empty, in the same run (the rest of the grace, or after a PrepareForShutdown flush)
    or the next, the marker is trashed (`Backend::trash`; a marker that is gone counts as trashed), also when
    `sync.pending_marker` was turned off since. Parked entries keep it.
    A store that lost the link (`reset`) finds the marker in the listing of `.pdmount`. Before the trash the link is
    checked to be still a file named `<device id>.pending` whose parent is the root's `.pdmount`; a link adopted from a
    listing that was renamed or moved since is forgotten, not trashed (D126).
  - *Reading* (on in every tree whose write gate is open, D126): after each event pass, and at least every 2 min, once
    the root is listed (it never lists the root itself), the engine lists `.pdmount` once (events keep it
    current after that, in background turns, D027) and reads each `<id>.pending` of another device that is new or changed,
    at most 16 per pass (`MAX_MARKERS_READ`): devices already shown first, then devices whose markers were read before,
    also in an earlier run, oldest known first (`meta.incoming_devices`, at most 64; when full, a new device takes the
    place of the newest known one not read in that pass; V-12), then by id; the rest are counted (`+N more` in
    `status`, a WARN when their number changes) and not fetched. A tree whose gate is closed (a viewer's share, a tree
    whose write was refused, a retired one) reads none and shows none; what was announced stays remembered.
    The marker is untrusted (D070): its size in the listing must be at most 4 KiB, it must be one block, fetched into a
    4 KiB buffer after the background turn that covers its block list and storage URL, one marker at a time over the
    session (D153; a slow block holds up the session's other markers, not the event sync, which does not wait for this
    reader); the JSON must be version 1 with typed fields (others are ignored) and a `time` a clock can hold (at most
    `i64::MAX` seconds; ages are computed with checked arithmetic, V-8); the device name loses control and formatting
    characters (bidirectional overrides, zero-width marks; each becomes `?`) and is cut to 64 characters. A marker that fails
    is logged with its device id and ignored until it changes; one whose fetch fails is read again at the next pass, and
    is not announced again if this revision was. Only canonical `<uuid>.pending` names count, and this
    device's own marker is not shown. A pass that panics is logged and the next pass runs.
  - *Shown:* `status` prints `Incoming:   <device>: N changes (<size>), since <time> (<age> ago)`, one line per device,
    `, stale` after 7 days, at most 5 lines per tree and then `+N more` (the rest and the markers not read). Each marker
    revision is announced once (remembered in `meta.incoming_notified`, pruned to the markers present, so a remount does not repeat it; none for a stale
    one), and a pass sends one notification per tree for all it announces (D126): for one marker "PdMount: changes on
    their way from <device>", for several "… from <n> devices: <a>, <b>, <c>, <k> more" (at most three names, each a
    cleaned device name or `device <id prefix>`); a further tree adds " in <tree>" (the tree name without control
    characters). The control protocol's `incoming_not_read` carries the markers not read (absent from older daemons). The body holds only numbers and a time: the summed changes and size, the oldest marker's
    time, and how many markers were not read.
  - *Read-only in the mount:* `.pdmount` in the root, and everything below it, answer EROFS (D019) whatever the access rules
    say: creating, removing or renaming the name in the root (even before the folder exists), and any create, unlink, rmdir,
    rename into or out of it, setattr, open for writing or `access(W_OK)` inside it. Its attributes show no write bits and
    `user.pdmount.access` says `ro`. So `rsync --delete` on the root cannot remove it and the journal never holds a local change
    there; remote changes there apply as anywhere.

### 14.4.10 Stopping, starting and unmounting (D062)

- Shutdown after the flush, on `unmount` or an external unmount (D062):
  1. The journal stops starting steps. New opens are not refused.
  2. Unmount.
  3. Wait for running uploads and inline steps until the grace ends (from the flush's start, or from now for `unmount`), or
     until a second signal.
  4. Commit the store.

  Pending work persists and resumes at the next mount, also an upload the grace cut off.
- **Starting:** `pdmount mount` re-executes itself as `pdmount mount --foreground` in its own process group, with stdout and
  stderr appended to the log file (D026), and returns once the control socket answers `ping` (90 s limit). It refuses to
  start while the profile's daemon answers or while the mountpoint is a mount (a dead pdmount mount is reported as stale,
  another profile's live one as a conflict, D127).
- **Unmounting:** `pdmount unmount` asks the daemon, which runs `fusermount3 -u`. A busy mount stays mounted and the error is
  reported. On SIGTERM/SIGINT the daemon unmounts lazily if needed. Refreshed session tokens are saved every 60 s and at
  exit, even when the store commit at exit fails.
- After `kill -9`: `pdmount unmount --force`:
  1. Runs `fusermount3 -uz`.
  2. Stops a still-running daemon (pid file, checked against `/proc/<pid>/cmdline`): SIGTERM, then SIGKILL after `shutdown_grace` + 30 s,
     which outlasts the daemon's own 10 s wait for the session, its grace, its store commit and its last token save. Its exit
     closes `/dev/fuse` and so ends the connection.
  3. If `/sys/fs/fuse/connections/<minor>` still exists, writes to its `abort`. That file is root-owned on most systems; the
     command then prints the root command instead.

  The connection id is the minor device number from `/proc/self/mountinfo`, which never touches the dead mount. A reboot is
  never required (exit criterion of M1).

### 14.4.11 Copies in other mount namespaces

- **Copies of the mount in other mount namespaces:** a sandbox that starts while mounted (Flatpak's bubblewrap, `unshare -m`)
  copies the mount. An unmount in the daemon's namespace does not end the FUSE connection then, and the session threads
  keep running. The daemon therefore treats "gone from its own mount table" as unmounted; a table it cannot read (EMFILE,
  say) is read again, never taken as unmounted. It waits at most 10 s for the session, then exits; closing `/dev/fuse` ends the connection. The copies then report ENOTCONN until their sandbox exits.
  `unmount` returns only after the daemon process is gone (pid file), and `mount` refuses to start while it still runs.

## 14.5 Further roots (M5, D078–D081)

One daemon and one session serve several mountpoints, one per root: My Files stays on its mountpoint with its paths, store and
behaviour unchanged, and `shared`, `computers` and `photos` are each configured with their own.

What the API allows in practice is settled by M5.9 (`docs/plans/m5.md`).

### 14.5.1 Trees and the router (D110)

- **Trees:** a device and a share are each a tree (volume, root link, write gate) with its own engine, store, journal and staging,
  the same code as My Files. A mount with several trees has a virtual read-only top level, with one folder per tree. All trees share
  the session, the transfer and rate limits, and one event poller per volume: other users' volumes every 10 min, the one volume whose share was used last through the mount every 30 s until 5 min without a use (D112, as the current official client's `EventScheduler`); share membership, roles and revocations come from the 30 s core event stream.
- **As built (M5.10a, D110):**
  - *Tree:* a backend value for (volume, root): `ProtonBackend::tree` over the session (03-architecture.md §3.2). Its engine keeps its state
    under `trees/<key>/` (13-storage.md §13.1), shares My Files' connectivity (09-sync-engine.md §9.6) and gets the profile's config without `[access]`
    rules, `fsync.remote_paths` and `sync.pending_marker`, with the same cache key and the profile's `.pdignore`; the
    engine does not know the tree's kind. Each tree has a 16 MiB RAM pool; `cache.max_bytes` is one disk cap for the profile, My Files and every further tree together
    (D110 amended): a tree that takes the shared total over the cap evicts its own least recently used blocks, and My
    Files keeps at least half of the cap. The trees share the session's download and upload permits and background
    turns (`EngineOptions::limits`, 06-read-path.md §6.4 "Per session").
  - *Shared disk cap* (`pdmount_core::cache::DiskBudget`): every open tree's cache reports its unpinned bytes to the
    daemon's one budget and evicts only its own blocks. Shares: My Files half the cap, the further trees the other half
    evenly; they only decide who evicts, and free room is anyone's. When a cache's bytes grow (a block stored, a pin
    let go, the open) and the total is above 90 % of the cap, it makes room down to 80 %: over its share, it evicts its
    own blocks first; then each other tree over its share, the furthest over first, evicts down to its share at most;
    last its own blocks. No other tree takes My Files below half. Pinned blocks stay outside the cap (06-read-path.md §6.2). One
    enforcement runs at a time; its lock comes before every cache's index lock and is never taken while one is held.
    A tree's cache counts from its mount to its unmount; an unmounted tree's blocks stay on disk, uncounted, until it
    mounts again. `status` adds `Cache cap:` (the profile's total against the cap) and each tree's own bytes on its
    line; `cache stats` shows My Files' figures and the same total; `cache gc` evicts My Files' blocks (§14.2).
    Without `[[roots]]` My Files' cache is alone on the budget, as before.
  - *Write gate:* 11-access-control.md §11.2; closed for every further tree (the `test` kind's `writable` opens it).
  - *Router* (`pdmount-fuse`, `Router`): only for a mount with several trees, and always for a Shared mount (below). The top level is inode 1, mode 0555, its
    changes EROFS; inode `n` of tree `i` is `(i + 1) << 48 | n`, so a tree's root is its folder in the top level and the
    `..` of that root is 1. A rename between trees is EXDEV (each tree counts as a file system of its own). A lookup,
    open or opendir in a tree marks its volume as the one in use for the pollers (09-sync-engine.md §9.2). A mount with one tree maps
    nothing.
  - *Pollers:* 09-sync-engine.md §9.2. With `[[roots]]`, My Files joins its volume's poller; without, the daemon runs as before.
  - *Daemon* (`crates/pdmount/src/roots.rs`): the further roots mount in the background once the daemon has reported
    ready with My Files, so a slow or failing root never delays or fails the start (D109). A tree that does not open is
    left out of its mount (and named in `status`); a mount whose trees all fail, or that cannot mount, is reported
    failed in `status` and the log; My Files and the other mounts go on. A pdmount mount left at a root's mountpoint by
    a daemon that crashed or was killed (its connection answers ENOTCONN to `statfs`, D127) is detached when the root
    mounts; anything else mounted there fails the root (D118), a live PdMount mount with "a live PdMount mount (profile
    <owner>) is already at <path>".
  - *Stop* (D118): after My Files' flush, the further mounts upload all at once until the flush's deadline, then each is
    unmounted (`fusermount3 -u`, `-uz` when busy) and its trees stopped, all at once: sessions get 5 s, running steps
    the flush's deadline, then the stores are committed. A command still running on a mount ends its step: an
    `unmount`'s drain ends and its mount is stopped the same way, never put back as mounted; a mount still opening
    stops opening further trees and is unmounted and stopped likewise. The stop waits for them until 5 s after the
    deadline, and takes any mount a command left mounted. A gone share's cleanup (below) is waited for within the
    deadline. A second stop signal (D092) ends the drains at once, and the sessions, commands and cleanups get 0.3 s
    and running steps none, so My Files' commit and the tokens' save come well before the supervisor's kill (D092's
    margin of 30 s past the grace). While the start waits for the keyring (D106) the roots
    show as `waits for the keyring` and `mount <mountpoint>` is refused; when the wait ends they mount by themselves in
    the background, as after the readiness report (D110 amended). After such a wait My Files keeps its own event task
    and the further trees get their volumes' pollers. Mountpoints may not overlap My Files' or each other.
  - *Per mount:* `status` adds a `Root:` line per further mount, with its state (`waits for the keyring`, `mounting`,
    `mounted`, `unmounting: uploading first`, `stopping`, `not mounted`, `not mounted (unmounted from outside)`,
    `failed: <why>`) and `read-only`, and a line per tree (gate, queue, last poll, or why it did not open). While a root
    is `mounting`, the lines of the trees opened so far follow its `Root:` line in the same format (D150): a Shared
    root's shares as each opens (each takes writes once open), a `test` root's trees as each opens; a share that did
    not open is named only when the first listing ends. `pdmount unmount <mountpoint>` of
    a further root uploads its pending work (up to 10 min; the command says how many changes first and waits for it, up
    to 11 min),
    unmounts it and stops its trees (running steps get 10 s, then the stores are committed); the daemon and My Files
    go on, also under a service. A busy mount stays mounted; `--force` detaches it (`fusermount3 -uz`) and the daemon
    stops its trees: a mount no longer in the mount table counts as ended, although open files keep its FUSE session,
    whose trees are then retired (closed gate, a change committed later answered EIO; D118). `pdmount mount [-o ro] <mountpoint>` mounts it again through the running daemon; `-o ro` holds
    until the next plain `mount`, and `read_only` in `[[roots]]` and the daemon's `-o ro` always hold (`UnmountRoot`,
    `MountRoot` on the control socket). The long steps (opening the trees, the drain, the stop) run without the lock
    over the mounts, so `status` always answers; a second command on a mount while one runs is refused (`is being
    mounted`, `is being unmounted`). A mount whose FUSE session ends from outside (`fusermount3 -u`) is noticed within
    a second, or by the next `mount` or `unmount` of it: its trees are stopped as above and a new `mount` works.
    Path commands (`access`, `pin`, `queue`, `conflicts`, `sync`) reach My Files only; `cache wipe` reaches every
    mount's cache (§14.2, D136). Scenarios X14 and X19; the
    mount after a keyring wait in X13.
  - *Kinds:* `shared` (M5.12, below; at most one per profile), `photos` (M5.13, below; at most one per profile) and
    `test` (test builds with a fake drive): trees named in the config. `computers` is refused (Computers are out of M5's scope, D122).

### 14.5.2 Shared with me (D107, D112, D125)

- **Shared, as built (M5.12, D112):** `[[roots]] kind = "shared"` mounts the shared-with-me listing.
  - *Listing* (`SharedWithMe` in `pdmount-backend`): the shared-with-me pages (at most 64, by `More` and `AnchorID`), each
    share's creator and creation time once (`get_share`, kept), and the roots fresh, one batch per volume, for their
    names, kinds and the user's role (`direct_role`; `Inherited` counts as viewer). A share whose root is not returned is
    left out. The pages are read into PdMount's own types with the share target
    type as a number (`SharedApi`, as the timeline, D113), not the SDK's closed enum, which failed the whole listing
    for one link of a type it did not know: folders (1) and files (2) are mounted, the other known types (root, album,
    photo, Proton documents) are left out, and a type nobody knows yet is left out with a warning once per type and
    process, as the official clients skip it (M6.0.9, parity F1); a page without `Links` is an error, never an empty
    listing. Read at the mount, on each `DriveShareRefresh` (or `refresh`) of the core event stream,
    and at the next core poll after a listing that failed. The core stream is polled by one task of the daemon
    (`Pollers::watch_core`) every `sync.poll_interval` (30 s, the official client's) while a Shared mount is mounted,
    with the volume pollers' back-off; it starts from the position read before the first listing.
  - *One tree per share*, each with its engine and state as any further tree (`trees/<key>/`, key from volume and root),
    its write gate open while the role allows writing (below, M5.14a), its volume's poller shared with the other shares on that volume (other
    users' volumes every 10 min, the one in use every `sync.poll_interval`, D107). At most 32 shares are opened, oldest
    first (each tree has a 16 MiB RAM pool); the rest show in `status` as not opened.
  - *Names* (D107, D125): a share keeps its name. Folders are named in the top level, files in the files folder, each on
    its own. A shown name stays with its share for as long as the share is in the listing and its own name is the one
    the shown name was given for: a share that arrives later, or that its owner renames, never takes a name another
    share is shown under (a suffixed one such as `Team (alice@…)` included); it gets the suffix instead. Shares new to
    the mount or renamed are named in the order they were created: a share keeps its own name when no other share has
    it (shown, or among them); when two or more of them have the same name, or one has a name already shown or the
    taken one, each of them becomes `<name> (<owner>)`, and where that is taken too `<name> (<owner>, 2)`, `(…, 3)`.
    The top level's `Shared files` counts as taken. The shown names are kept in
    `~/.local/share/pdmount/<profile>/shared-names.json` (per share key: its own name and the shown name; written
    after each listing that changes them, a file that cannot be read names the shares anew), so a remount or a
    restart shows the same names whatever the listing's order. A name that could not be a file name (empty, `.`, `..`, `/`, NUL,
    over 255 bytes) is left out, except that a name over 255 bytes is cut to fit and a share already shown keeps its
    last name when its new one cannot be a file name (D118); the owner (the share's creator, untrusted) has control characters and `/` replaced and is
    cut to 64 bytes, and a suffixed name is cut to fit 255 bytes. A name changes in place only when its owner renames
    the share; a suffix that comes stays while the share is listed, also after the share it was added for has gone.
  - *Shared single files* sit in the virtual folder `Shared files` of the top level (inode 2, mode 0555, shown while one
    exists). A file's tree has a virtual root folder holding only the file under a fixed name (`ShareTree`), so the
    engine is the same; only the file's own events pass, and a rename by its owner shows at the next listing.
  - *Trees that change while mounted* (`pdmount_fuse::mount_dynamic`, `TreeSet`): a tree's number is its slot,
    `(slot + 1) << 48 | n`, kept for the mount's life and never reused (65 534 slots), so the inodes of a tree that stays
    never change and an inode of a removed tree never leads into another. Adding, removing or renaming a tree
    invalidates the kernel's entry of its name, and the folder's pages and attributes (a cached absence included);
    removing one also drops the kernel's cached pages of its inodes, after its name's entry, so paths through it end at
    once however many inodes the kernel holds (D118). A tree's notify thread starts before it is added, so a tree whose
    thread cannot start never shows. The virtual folders' times are those of the last change.
  - *Revocation:* a share goes when the listing no longer has it, or at the first "not found" of its root (a listing of
    the root, its `get_nodes`, or a refused event stream that finds the root gone), whichever comes first; one gone by
    "not found" is not opened again while the listing still has it. Its tree leaves the mount at once (D118): a request
    on a name in it answers ENOENT, as for a deleted folder (`lookup`, `stat` and `fstat`, which the kernel sends
    without the handle, `open`, `opendir`, `access`, xattrs, the changes), and one on a handle opened before EIO
    (`read`, `write`, `fsync`, `readdir`, the `close` of any handle); releasing a handle succeeds. Its engine is retired
    first: its write gate closes, and a change whose store commit ends after that is answered EIO, so nothing is
    acknowledged and then left out of the export. Its poller stops (its volume's poller with its last tree); a poll
    pass that took the tree before is waited for, and later passes skip it. Then changes still queued and local-only
    files are exported to `orphaned/` (below, D124), its store is committed, and its state and cached blocks are deleted. This cleanup runs in the
    background, kept by the tree's key: a share that comes back while it runs waits for it up to 20 s (two engines on
    one store would lose changes) or is left for a later listing, and the unmount and the daemon's stop wait for it
    within their deadline. A tree that would fail every event page is so dropped instead of listing itself again at
    each poll. A root the server returns but cannot decrypt is not "not found" (D119): the backend tells it apart
    (`Backend::get_nodes_checked` answers `NodeLookup::Degraded`; `ShareTree` never reports it gone, and a shared file's
    tree answers `Transient` for it), and the listing names such shares apart (`SharedWithMe::shared_listing`:
    `SharedListing::degraded`, not in `entries`), so that the mount keeps them as they were: a share already shown keeps its
    tree, name and role, and one not shown yet waits until it can be read.
  - *Not covered yet:* a listing that cannot be read at the mount (offline) leaves the mount empty until it can; the RAM
    pool per tree bounds the number of shares; path commands (`access`, `conflicts`, `queue`, `pin`, `sync`) reach My
    Files only (D110).
  - `status` shows each share's line with its role and its volume's interval, e.g.
    `Team (alice): read-only (viewer), 0 pending, 0 parked, last poll 3 s ago, every 600 s, cache 0 B`. Control
    characters in the `Root:`, tree and `Orphaned:` lines (share names, errors quoting them) print as `?` (D118).
    Scenario X15.

### 14.5.3 Writes in shares (D114)

- **Writes (M5.14):** shares where the node's role is `Editor` or `Admin`, go through the My Files write path. `Viewer`
  shares and shared single files return EROFS (D019). Losing the right with changes pending parks them and closes the gate; staged
  data is kept, under `orphaned/<tree>/` once the share is gone. Rename between trees returns EXDEV.
- **Writes in shares, as built (M5.14a, D114).** Computers (M5.11, M5.14b) are out of M5's scope (D122).
  - *Gate:* a folder share's write gate is open while the listing's role is `Editor` or `Admin` (`may_write`), at the
    open and at each listing (a `DriveShareRefresh`, §14.5 above); `Viewer` and shared single files keep it closed
    (EROFS). No second write path: journal, staging, conflicts, fsync modes, `.pdignore` and the flush are My Files',
    except that only the profile's own `.pdignore` applies in a share, never the share's `/.pdignore` (07-write-path.md §7.7, D124).
    `read_only` and `-o ro` still hold over an open gate.
  - *Losing the right* (`pdmount_core::engine::rights`): a role that does not allow writing, read from the listing, or
    a change the server refuses (`PermissionDenied`: code 2011 or HTTP 403) on a tree that follows the server (every
    share's; My Files' never, where a refusal parks only its entry as before) closes the gate and holds every queued
    entry, and every entry queued while the hold lasts, with the reason `no write access …`, the way `queue park` holds
    one: nothing staged is deleted (RQ3), the files stay readable in the mount, and a local change (closing a file
    still open) does not lift the hold. An entry parked for another reason keeps it, and an entry whose step runs is
    parked only if it needs another step (D121). A refusal
    also reads the listing again, logs, and sends one notification (`PdMount: N changes to <share> wait`); `status`
    shows the share `read-only (<role>)` with its parked entries and, after a refusal, a line `the server refused a
    change; …`. A later listing with a role that allows writing opens the gate and forces the held entries (only those the hold parked); a refusal
    whose listing still says `Editor` keeps the gate closed until the role changes or the next mount, so a server that
    refuses while the listing allows is not retried in a loop. Parked state lives in RAM (08-namespace-operations.md §8.2): at the next mount the
    entries are tried again, held at once when the role still does not allow writing.
  - *Revocation with changes queued* (`pdmount_core::engine::orphan`): before a gone share's engine stops, its queue is
    held and every queued change exported to `~/.local/share/pdmount/<profile>/orphaned/<share name> (<YYYYMMDD-HHMMSS>)/`:
    each queued file's whole content, read as an upload reads it (staging, then the base blocks from the cache or the
    server), at `files/<path in the share>` with its mode and mtime; folders queued for creation as folders; and
    `pdmount-orphaned.json` (version 1: tree, reason, time, and per entry its path, change, `file` or `error`), with
    renames and deletions listed only. Every folder on the path of an attached entry (any change, with content or
    not) that this device created on the drive since the tree was opened (its create-folder step succeeded, not a merge
    into a folder already there; `Engine::created_folders`, in memory, recorded only in a tree on another user's volume
    and pruned of folders that left the tree when a record brings it to max(64, twice the count the last pruning kept))
    is listed as `create-folder` too, once, in inode order with the rest, and so is such a folder whose own queued
    change is a move or rename, at its current place instead of as `move` (its copy on the drive is in the gone share)
    (D150): an event pass that finds such a folder gone with a queued change in it brings it back as a folder to
    create, and the listing or a refresh that notices the share's going first leaves it a folder with no queued change,
    so without the rule the manifest depended on which came first. A file that event pass keeps whose content is still
    the drive's revision (its change was to its attributes only, 10-multi-device-conflicts.md §10.5) is listed as
    `metadata` with no content, as the listing's order lists it, not as an upload, unless its upload or an earlier
    export staged all of that revision (D151, review round 3: then as the upload, with that content; since review
    round 4 the file is staged from then on, so it is listed so as any staged file). What holds whichever mechanism notices the revocation first: every exported file's content is under `files/` at its
    path in the share. The manifest describes the queued changes as that mechanism saw them, and is not the same in
    both orders: the listing or a refresh lists each change as queued, at the node's current path; an event pass that
    finds a folder of the share gone (created by this device or the share's own) applies
    10-multi-device-conflicts.md §10.5's `keep_pending(send_home=true)` to the nodes in it (a moved node is sent home or
    kept in place, its move gone, and listed as `upload` or `metadata` when it has another kept change, or not at all;
    a trashed node is detached and listed at `(inode <n>)`; the folder is brought back and listed as `create-folder`
    when kept changes hold it). So a queued move, rename or trash, alone or combined with other changes, may be listed
    differently or be missing, and in the event pass's order a `create-folder` entry can be a folder of the share. The
    differences are left so by the user's choice (D150). Otherwise (and in every case by the listing's order) folders the device did not create, local-only folders, and created folders now
    local-only or below a local-only folder (not at that place on the drive) are not listed as `create-folder`. To restore, `files/` is enough: every
    exported file sits at its path in the share, so its parent folders are all there; a `create-folder` entry marks a folder
    this device made, or, in the event pass's order, also a folder of the share that it brought back. Staged content no journal entry uploads is exported the same way, whatever the
    reason it is not queued (D114, M6.0.3 V-1): a local-only file (07-write-path.md §7.7) with the change `local-only`, and the edit of an
    uploaded file in a local-only folder (07-write-path.md §7.7) with `not-uploaded`. The count that decides on an export
    (`Engine::changes_to_keep`) adds these files (`Engine::unqueued_staged`: attached files not in the journal that are
    staged and local-only or with content not uploaded, or that never upload, staged or not; a file the conflict rule
    kept whose content is still the drive's revision is exported with that content, or with the error, D151) to the
    queued and parked entries, as `reset`'s count adds the staged
    inodes; a file both queued and staged is exported once, as its queued change. A file whose content cannot be
    written (its base can no longer be read because the share is gone and the blocks were not cached, or it has no
    plain path) is listed with the error, and the tree's raw
    state (`state.db`, `staging/`) moves to `state/` beside it; otherwise the state is deleted as for any gone share. If the export cannot be written, the state stays under
    `trees/<key>/`. One notification (`PdMount: N changes to <share> kept`), a log line, and `status` prints an
    `Orphaned:` line per directory with a manifest (read by the client, so also without a daemon) until the user
    deletes it. PdMount never uploads from `orphaned/`.
  - *Across trees:* a rename between two shares, or between a share and the top level, is EXDEV (the router, D110), so
    `mv`, `rsync` and `git` copy; between a share and My Files the kernel answers EXDEV (two mounts).
  - *Quota:* an upload to a share counts against its owner's storage; the server's quota error maps to ENOSPC as in My
    Files (07-write-path.md §7.8, deferred to the next `flush`/`fsync` of the file). `df` (statfs) on the Shared mount shows the user's
    own quota, so a full share shows only as that error.
  - *Conflicts:* conflict copies made in a share are visible to all its members and its owner. A further tree's new
    conflicts are logged (`conflict recorded in a further tree`, with tree, kind and path) and notified as My Files'
    are, the body naming the tree (10-multi-device-conflicts.md §10.8); while its gate is open, its other devices' markers are notified as My Files' are (one
    notification per pass, naming the tree) and shown under the tree's line in `status` (`Incoming: …`); a viewer's
    share reads none (D126).
  - *Marker (D076):* `pending_marker = true` under `[[roots]]` turns it on for that mount's trees (the profile's
    `sync.pending_marker` stays My Files' own). At the daemon's stop the further trees drain all at once, after My
    Files' flush, to the same deadline; a tree with the marker on, an open gate and entries still pending
    `MARKER_WINDOW` (10 s) before the deadline writes `.pdmount/<device id>.pending` in its root, counting only its own
    entries, and trashes it again if the rest uploads before the deadline (D096); the next drain trashes it otherwise.
    A tree on another user's volume (every share) writes it without the device name. Trees share the last 10 s of the
    grace, and My Files' flush comes first, so some may get no marker. An owner's PdMount reads `.pdmount` only in its
    My Files root (D114, option (a)), so it does not see a member's marker; the reading side does not filter by device,
    so every member with write access whose PdMount mounts the share reads every member's markers, at most 16 (D126).
    The file name carries the device id in shares too (V-4, Info).
  - Scenario X16; the R, G and N scenarios and M1, M3 run in a share's tree with `TARGET=share` (15-testing-strategy.md §15.3).

### 14.5.4 Photos: the tree and its stages (D080, D113)

- **Photos:** a read-only virtual tree over the timeline and albums, not an engine tree: it has no folder operations (D080). Year and
  month folders come from timeline pages; names and sizes are fetched when a month is opened. Proton's stored thumbnails go to
  `~/.cache/thumbnails` in the background, so a file manager need not open the originals (D081; `photos.thumbnail_cache` turns it off).
- **Photos, as built (M5.13a, D113):** `[[roots]] kind = "photos"` mounts `<mountpoint>/<year>/<month>/<name>`.
  - *A read-only tree that is not an engine* (`pdmount_core::photos::PhotosTree`): it implements
    `pdmount_core::readonly::ReadOnlyTree` (lookup, getattr, opendir and the listing's snapshot, open, read, and
    `resolve`, the slow path of a folder whose entries are still arriving), and `pdmount_fuse::mount_read_only` serves it
    with an adapter of its own (`RoFs`), alone in its mount: no router, a kernel `ro` mount, and every change answered
    EROFS without asking the tree. The engine does not implement the trait. `mount_read_only` returns the same
    `Mounted` as an engine mount, so a Photos root has the states, the outside-unmount watch, `unmount` and `mount` of
    every further root. Folders are mode 0555, photos 0444; a photo's times are its capture time.
  - *Volume:* the Photos share's volume and root (`photos_volume`: on Proton the SDK's Photos client finds the share, which
    gives its drive client the share's key). The tree's backend is a tree backend of that volume and root
    (`ProtonBackend::photos_tree`, through the Photos client's drive client and its link endpoints, as the official Photos
    client reads photos). An account without Photos fails the mount with that reason.
  - *Stage 1, years and months:* the timeline (`drive/volumes/{id}/photos`, 500 per page, newest first,
    `PreviousPageLastLinkID`), read once from the mount on, a page per background turn (the session's gate, D027, D110);
    each item's link, capture time, tags and related photos. The volume's event cursor is taken before the first page. A
    photo's month is that of its capture time in the local time zone. Until the read has its first page, the top
    folder's listing waits for it; a lookup of a year or month not read yet waits until it appears or the read ends.
    While the tree shows nothing yet, a page waits for the gate at most 2 s, so a load in another tree slows the first
    `ls` of Photos, never fails it (D119). The pages are read into PdMount's own types (a tag any number, a capture
    time any number of seconds, one beyond a four-digit year placed at the epoch's month), never the SDK's, which
    refuse a whole page for one tag above 9 or a time chrono cannot hold (`proton::TimelineClient`: the SDK's
    `get_timeline_photos` request, the query escaped; tags over 255 dropped; capture times beyond `i64` saturated, a
    fraction cut, none the epoch; a non-2xx status or a `Code` other than 1000 is the API's error, and a body without
    `Photos` is an error, never an empty page). An empty page after a link means that link
    went since its page (the server answers so), not the end: the read asks for the page after the link before it
    (the last 8 of the page), then from the first page again (at most 3 times per attempt). A read that fails goes on
    from its last page at the next attempt, with the cursor it took (its progress: links seen, anchors; a refresh drops
    it); photos it did not list go only after a read that
    finished (D119).
  - *Stage 2, names and sizes:* when a month is opened (`opendir`, or a lookup of a name it does not have yet), its photos'
    nodes in batches of 50 (`get_nodes_checked`, one request each), one background turn per batch, the month opened last
    first. The first `opendir` of a month without names waits for the first batch; later ones show what has arrived. A
    request a user waits on fetches the batch itself (D119): the first batch of a month without names as the user's
    work, outside the gate, as the engine lists a folder; a later batch (a lookup of a name not there yet) with a turn
    of the gate waited for at most 2 s; a lock keeps it and the names task from fetching the same batch. A node the
    server returns but cannot decrypt (`NodeLookup::Degraded`) is not gone: a photo with a name keeps it, one without
    is not waited for (its month counts as named, `status` counts it) until an event of it reads it again. The
    kernel keeps a folder's pages only while its entries hash the same as at its last open, no other handle of it being
    open (D072's rule), so a month whose names arrive in stages is listed again at each open until they are all there; each
    batch also drops the kernel's view of the month and any absence it cached of the new names. A lookup of a name not
    there yet waits for the rest of the month, except a hidden name (`.hidden`, `.directory`), answered at once. A month
    opened once also gets the names of its new photos. Names the server gives that cannot be file names are left out;
    two equal names in a month (only a related photo or a bad name can clash: the server keeps names unique in the
    Photos root) become `name (2).ext`, in link order (`unique_name`, which cuts the extension too when it leaves no room
    for ` (n)` within 255 bytes).
  - *Stage 3, events:* the Photos volume's event stream, polled by the tree itself every `sync.poll_interval` (the user's
    own volume, D107), with the pollers' back-off and the session's connectivity. Photos is the only tree on its
    volume, and the `Poller`s of 09-sync-engine.md §9.2 serve engines, whose cursors live in engine stores; a poll of its own reads the
    stream once all the same. A link the tree does not know is read with its node (a file in the Photos root, not
    trashed, is a candidate) and found in the timeline for its capture time: the first page at every poll, further
    pages only when the last search beyond the first page is 5 min old (a photo with an old capture time waits that
    long under a sustained upload); it shows at once with the name its node gave. A candidate the whole timeline does
    not list (a draft still uploading), or anything else (an album, a node that cannot be decrypted), is set aside
    until its next event, which looks at it again (its commit). A trashed or deleted photo goes, with its related
    photos; a changed one whose name is shown has its node read again. The cursor always moves past a page: a link
    whose node or timeline place cannot be read now goes to `pending` (stored in `meta` before the cursor moves,
    counted in `status`) and is tried again at each poll (D119). The pass's requests (polls, node reads, the search in
    the timeline) take the event sync's patient turns: they wait for users at most 2 s and go before the waiting guesses
    (05-low-latency.md §5.3, D152). The search beyond the first page (a page per turn, at most every 5 min) does so too,
    because the pass reads no further event until it ends. A `refresh` reads the whole timeline again, keeping the
    names, as background work behind the event sync; photos it no longer lists go.

### 14.5.5 Photos: tasks, sessions, store and reads (D113, D119)

  - *Background tasks:* the timeline and events task, the names task and the thumbnails task run again 5 s after a
    panic, logged and counted in `status` (`PhotosStatus::restarts`, D119).
  - *Sessions:* a new login replaces My Files' drive client, its credential and the Photos clients in one write
    (`ProtonBackend::replace_session`); a Photos call uses the drive client and credential of the Photos clients it
    found ready for the whole call, its token refresh included, and fails without them instead of using My Files'
    client (D119). `PhotosClients`, made per session, hold the SDK's Photos client (whose drive client reads through
    the Photos link endpoints once `get_photos_root_folder` has given it the share's key) and the Photos API client for
    the timeline, whose `RelatedPhotos` the SDK's `get_timeline_page` drops; they keep their session's credential.
  - *Store* (`trees/<key>/state.db`, key from the Photos volume and root): a `photos` table of its own (link, capture
    time, tags, main photo, name, size, revision) beside the store's usual tables, and in `meta` the volume and root, a
    marker that a whole timeline read finished, the event cursor, written after the rows of its page, and the links
    whose events wait (`photos.pending`). A remount loads
    it and reads neither the timeline nor the names again (the log says `timeline and names loaded from the store`); a
    store for another volume or root is emptied.
  - *Reads:* the tree's own `BlockCache` (16 MiB RAM pool, blocks under `trees/<key>/blocks/`, on the profile's disk cap
    with the share of a further tree, D110), the backend's block lists and manifest verification, as an engine's reads;
    the engine's sequential readahead (05-low-latency.md §5.3) with the session's readahead permits, none for scan reads (M6.0.11, D135).
    Without it a video read one block per round trip: 4 MiB per (RTT + transfer), below a phone video's bitrate at
    5 MB/s.
  - *The session's limits and guard:* the daemon passes the tree My Files' `SessionLimits` and `ScanGuard`
    (`PhotosOptions::limits`, `PhotosOptions::scan`, as `EngineOptions`'), so it takes part as an engine tree does
    (06-read-path.md §6.4): its download permits are the session's; its stages, event polls and thumbnails take turns of
    the session's background gate (its event passes before the guesses, D152), held back by a request a user waits on in
    any tree; a read that downloads holds back every tree's background work and scan reads. Every open counts for the
    guard (the mount refuses any other than read-only), so a thumbnailer or `grep -r` over the mount begins a scan,
    alone or with opens in other trees; a photo opened during one reads its first `scan.first_bytes` as scan reads (a
    turn of the guard, scan priority, the scan share of the cache), and an interactive read of a scan block takes it out
    of the scan blocks.
  - *Live Photos and Motion Photos* (tags 3 and 4): the timeline item's related photos (a Live Photo's video) show
    beside their main photo, in its month, under their own names, and go with it. A related photo the timeline also
    lists as a main photo stays one.
  - *Thumbnail hook:* `ThumbnailHook::month_opened` gets a month's named photos (link, revision, path, size, mtime)
    when a month whose names are all there is opened, and when its names are complete. It runs on the FUSE thread and
    only queues; the tree's own hook is its `Thumbnailer` (`PhotosTree::set_thumbnail_hook` replaces it in tests).
  - `status` shows the mount read-only and the tree's line with its stages, e.g.
    `Photos: read-only, 0 pending, 0 parked, last poll 3 s ago, every 30 s, cache 1.2 MiB, 302 photos, 7 named, timeline read`.
    Scenario X17 (15-testing-strategy.md §15.3); on the fake, `pdmount fake photo add|seed|delete` (15-testing-strategy.md §15.1), each photo with a thumbnail.

### 14.5.6 Photos: stored thumbnails (D081, D115)

  - *Stored thumbnails (M5.13b, D115):* when a month is opened, Proton's thumbnails of its photos go to the freedesktop
    thumbnail cache, `$XDG_CACHE_HOME/thumbnails/{normal,large,x-large}/<md5 of the URI>.png` (lower-case hex), so a file manager shows
    them without opening the originals (D081). `photos.thumbnail_cache = false` turns this off.
    - *Order and pacing:* a task of the tree takes the queued months, the one opened last first, in batches of at most
      30 photos, on the session's gate (D027, D110): one background turn per photo's reference, one more per batch for
      the request of the thumbnails' URLs (`get_thumbnail_blocks`). The batch then waits for the prefetch download slot
      without a turn and downloads in it, 8 at a time (D153). A URL that the storage refuses, because it expired (30 min)
      during that wait for instance, is no failure of the photo: it is tried again at the month's next open. Only
      Proton's 512 px thumbnail (type 1), never the 1920 px preview (D107). A failed batch is
      tried again with the pollers' back-off. The task asks for one turn at a time and holds it for one request; plain
      turns are granted in the order asked, so the thumbnails and the other trees' background work take turns, and none
      of them waits for more than the plain turns queued before it and the event syncs' steps (the engines' and
      Photos'), which go first (D152); like all background work, they wait while a user's request is in flight in any
      tree.
    - *Verification:* a photo's reference comes from the first page of its revision's block listing, without the
      blocks' URLs (`NoBlockUrls`, 20 blocks), one request per photo (D135). When that page is the whole listing (a
      photo: fewer than 20 blocks, 80 MiB), its manifest signature (the SHA-256 of each encrypted thumbnail, then of
      each block) is verified with the keys a block read uses (the node key, or the signer's address keys), and the download's SHA-256 must be the listed digest
      before it is decrypted. A larger revision (a video) is not listed further for its thumbnail: the manifest needs
      every block's hash, which took a video's whole listing per thumbnail. Its thumbnail is checked as the official
      clients check every thumbnail, by decrypting with the file's content key, whose signature is checked (D132); the
      JS SDK's `thumbnailDownloader.ts` checks no digest. The SDK's `enumerate_thumbnails` checks nothing but
      decryption either, so PdMount does this itself (`Photos::thumbnail_ref`, `Photos::fetch_thumbnails`).
      What is wrong with the thumbnail itself (the manifest, the digest, the size, no URL listed) refuses it for the
      session.
    - *Untrusted bytes:* at most 1 MiB encrypted (the listed size before the download, then the stream) and decrypted.
      Before the decoder sees the WebP, PdMount walks its RIFF chunks (`thumbnails/frames.rs`; at most 1024 chunks,
      each length checked against what is left, nothing after the RIFF's end, no nesting below an `ANMF`) and reads
      every image frame's size from the frame's own header: the `VP8 ` key frame header (start code `9d 01 2a`,
      14-bit width and height) and the `VP8L` header (14-bit width − 1 and height − 1); an `ALPH` chunk takes its
      frame's size. The layout must be one of WebP's: a simple `VP8 ` or `VP8L` file, a `VP8X` still with one image
      (an `ALPH` only before a `VP8 `) the size of the canvas, or a `VP8X` animation (`ANIM`, `ANMF` frames inside
      the canvas, each with one image the size of its rectangle); other chunks (ICCP, EXIF, XMP, unknown) are
      skipped. The canvas and every frame are at most 1024 px a side and all frames together at most 1024 × 1024
      pixels; the decoder's own size must then be the canvas. This is needed because `image-webp` decodes a `VP8X`
      file's inner frame at the size that frame declares (up to 16383 × 16383) before comparing it with the canvas,
      and its memory limit covers only the metadata chunks (V-5). Decoding and scaling run in a blocking task under
      `catch_unwind`. A photo that fails any of this, or has no thumbnail, is noted for the session with a warning
      and gets none.
    - *The PNGs:* `normal` 128 px, `large` 256 px, `x-large` 512 px on the long side, scaled down from the WebP, never
      up, aspect ratio kept; RGB, or RGBA when the WebP has alpha. Text chunks before the pixels: `Thumb::URI`, the
      `file://` URI of the photo's path in the mount (the mountpoint as configured, absolute, symlinks not resolved),
      escaped as GLib's `g_filename_to_uri` (every byte but ASCII letters, digits and `-._~!$&'()*+,:=@/` as upper-case
      `%XX`); `Thumb::MTime`, the capture time in seconds the mount reports; `Thumb::Size`; `Software`;
      `X-PdMount::Revision`. Each is written as a temporary file of mode 0600 in its folder, then renamed; folders are
      made 0700.
    - *Done work:* a size whose file has the same URI and mtime (and size and revision where it has them) is kept,
      whoever wrote it, and only missing sizes are written. The session notes the photos done and those without a
      usable thumbnail, per revision, and does not look at them again; a new session reads the files' text chunks.

### 14.5.7 Bulk-read guard (D081, D111)

- **Bulk-read guard (all trees, D081, D111):** many different files opened in quick succession become a scan: below interactive priority,
  paced, no readahead, a limited share of the block cache. Opening a single file stays interactive. One guard per session, shared by
  every tree's engine (`EngineOptions::scan`) and the Photos tree (`PhotosOptions::scan`); detection, classes and defaults in 06-read-path.md §6.4.
