# D106 — The keyring at start and in queries: a Secret Service's ownership is checked before calls ("none running", "starting"); read-only commands never open an unlock dialog; a daemon whose keyring does not answer mounts at once in `needs_login` with the disk cache closed and finishes its start later; a failed token write after a verified session fails nothing (M5.6 findings 6–8, M5.16, M5.17)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** M5.6 on Gentoo found three keyring problems. `dbus-secret-service` 4.1 gives every D-Bus method call a
  fixed 2 s timeout (`dbus-secret-service-4.1.0/src/proxy/mod.rs:17`; only the wait for an unlock prompt is longer).
  With no owner of `org.freedesktop.secrets` on the bus, each call started gnome-keyring by D-Bus activation, the helper
  waited for a daemon on another bus, and the call failed after 2 s with "Did not receive a reply", while PdMount's note
  pointed at an unlock dialog (D029's messages assume a slow keyring is a prompt). Finding 7: with the default
  collection locked, `status` without a daemon opened an unlock dialog for a query. Finding 6: a service daemon that
  found the keyring unavailable at its start exited, and `supervise-daemon` respawned it into a loop of unlock dialogs
  (finding 5). Finding 8: a restart's start read the session, Proton accepted it, and the token write that followed
  failed with `NoReply` (gnome-keyring rewrites its whole file in `SetSecret`/`CreateItem` within the 2 s), which counted
  as "keyring unavailable" and dropped the verified session.
  What the keyring holds: the session and the cache key, which encrypts the disk block cache (§6.2), the SDK's secret
  cache, `sdk-keys.db` and the entity cache (§12.4); a new key deletes all these caches (D029), which costs a new login.
  Not keyed: `state.db` (rusqlite is built with SQLCipher for the SDK, but the store sets no key), staging,
  `proton-root.json`, the device id and the log. So a daemon without the keyring can serve the stored tree, staged
  content and every local write (the queue waits), but no clean content: D042's `needs_login` mount minus the disk cache.
  Constraints on the start: no exit (a supervisor respawns it); the mountpoint must not stay unmounted for long, or
  applications write into the directory below it; the supervisor needs readiness. OpenRC's `supervise-daemon --notify`
  waits for the readiness newline with no time limit; systemd fails a `Type=notify` start after `TimeoutStartSec` (90 s
  by default) and `Restart=on-failure` loops.
- **Decision:**
  - Before a keyring call, a process asks whether a Secret Service owns `org.freedesktop.secrets` or can be activated,
    and says which: owned (an unlock dialog may be open), starting, or none (unavailable at once, no call made).
  - Queries open no unlock dialog: without a daemon, a command that only displays probes the collection's lock state
    first and reads nothing from a locked one. Commands that act may still prompt.
  - A daemon whose keyring is unavailable at the start, for a profile that has mounted before, mounts at once in
    `needs_login` with the disk cache closed (not replaced), signals readiness, and finishes its start when the keyring
    answers. A service daemon never exits for this. Under `--service` the start reads no locked keyring and spends at
    most 30 s on it.
  - Retries at `session attach`, at `pdmount login`, and by a timer chosen by what the wait is for (the keyring, the
    user, the backend).
  - When the keyring answers, the cache key is read, never made: a new key would delete the caches under the mount.
  - One WARN, a `status` reason and one notification.
  - Token writes do not make the keyring unavailable: a start writes only changed tokens; a write that fails after the
    server accepted the session fails nothing (the tokens are saved later); a timed-out write is read back before it
    counts as failed.
- **Alternatives:**
  - Retry a no-reply error until the 120 s deadline: slower and no clearer.
  - A longer per-call timeout: `dbus-secret-service` 4.1 has none (`connect_with_max_prompt_timeout` covers prompts
    only); forking it or writing an own Secret Service client on zbus adds a patched crate or new crypto and prompt code,
    for cases the ownership check and the token-write rules cover.
  - Read the keyring with a short timeout in queries: the dialog still opens, and closing it counts as unavailable.
  - Print `not logged in` when a locked read is skipped: wrong, and hides the lock.
  - Skip the query probe when a secrets file exists: the resume stores its tokens in the keyring again, which opens the
    dialog in allow-file mode all the same.
  - Wait for the keyring before mounting, readiness only then: blocks OpenRC's start and the login without limit, fails
    systemd's start after 90 s into its restart loop, and leaves the mountpoint unmounted meanwhile.
  - Mount an empty read-only placeholder until the key comes, then swap it: every listing is empty and the swap detaches
    what applications have open.
  - Exit and rely on the supervisor: the loop of finding 5.
  - Open the disk cache with a temporary key: every cached block would fail authentication and be dropped.
  - When the keyring answers without a cache key, make one and reset the disk cache: the SDK caches and `sdk-keys.db`
    would still be deleted under the running daemon, and a keyring without the key is more often the wrong keyring
    (another desktop attached) than a lost key.
  - A longer `TimeoutStartSec` in the systemd unit: only delays the restart loop; the unit keeps systemd's default.
- **Consequences:**
  - One or two extra D-Bus calls per process that reads secrets, and one lock probe per `status` without a daemon. The
    messages tell a missing or failed Secret Service apart from a pending prompt. D029's modes and flags are unchanged.
  - With the collection locked, `status` cannot tell whether a session is stored.
  - Until the keyring answers, clean content not in RAM (none after a start) reads as EIO, as uncached content in
    `needs_login`; directories never listed cannot be opened; writes are staged and upload once it answers.
  - If the keyring answers without a cache key, the daemon keeps waiting and deletes nothing; `status` says to attach
    the desktop whose keyring holds the key, or to restart the mount, whose start then makes a new key under D029's rule
    and deletes the encrypted caches (`sdk-keys.db` with them, so a sign-in may follow).
  - If the keyring answers without a session, the daemon keeps waiting; `pdmount login` cannot start a sign-in then
    (D042's sign-in needs a stored session to replace), so `status` and `login` say to stop the mount, run
    `pdmount login` and start it again.
  - A service that starts with the collection locked never shows the unlock dialog by itself; the next desktop login's
    attach, or a `pdmount login`, does.
  - If the daemon is killed while tokens are unsaved, the next start may need `pdmount login`.
- **Refs:** docs/design/14-cli-socket-operations.md §14.2, docs/design/15-testing-strategy.md §15.3.8 (X13); docs/plans/m5.md M5.6 (Results: Gentoo, B2), M5.16, M5.17;
  `crates/pdmount/src/session/keywait.rs` (`Deferred`, `Wait`, `Late`), `crates/pdmount/src/session/bus.rs`, `session/credentials.rs`
  (`read_would_prompt`, `limit_keyring_until`, `hold_keyring`, `caches_open`, `Credentials::save_changed`);
  `tests/scenarios/x13.sh`; `scripts/repro/keyring-d024.sh` cases `s1c`, `o1`–`o4`, `w1`; D024, D029, D042, D093, D102.
  - Merged from: D101 (claude, 2026-11-12, accepted by user 2026-11-13; amended as built in M5.16, approved by the user
    2026-11-14), D104 (claude, 2026-11-13, accepted by user 2026-11-13), D106 (claude, 2026-11-13, accepted by user
    2026-11-13; amended for finding 8, approved by the user 2026-11-14).
- **Specified in:** docs/design/12-authentication-session.md §12.3 (start without the keyring, storing the tokens), §12.4 (waiting, timed-out writes,
  queries, cache key), §6.2 (closed disk cache), §14.4.4.
