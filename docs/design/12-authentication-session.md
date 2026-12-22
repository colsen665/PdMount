# 12. Authentication and session

## 12.1 Login

- Login uses `ProtonAPISession::begin_via_web(app_version, options, on_sign_in)` (`rs2/session.rs:244`). It polls every 5 s for up to 10 minutes.
  A poll that fails in transport, takes over 30 s, or answers 408, 429 or 5xx is retried at the same interval (after
  `Retry-After` when longer) instead of ending the sign-in; any other error ends it. A sign-in that ends without a session
  invalidates the fork's selector on the server (`DELETE auth/v4/sessions/forks/<selector>`), best effort (P16, D071).
- The selector authorises collecting the session's tokens, so it never appears in an error text or the log: the fork's
  errors name the path template `auth/v4/sessions/forks/<selector>`, and PdMount redacts `/sessions/forks/<segment>` in the
  sign-in error before it logs it, keeps it for `status` (`sign_in_error`) or `login` prints it (D071).
- At login, PdMount prints: *"PdMount is a third-party application, not officially supported by Proton."*
- Credentials are stored with `to_stored_credentials_with_latest_tokens()` (`rs2/session.rs:223`) in the OS keyring (service
  `pdmount`, entries `<profile>:session` and `<profile>:cache-key`). Files are used only with a flag (§12.4, D029).
- If the new session cannot be stored, `login` ends it on the server and fails.
- `pdmount logout` revokes the session where possible and deletes the stored credentials and cache key. It reports keyring
  entries it could not delete and exits non-zero.

## 12.2 Presenting the sign-in link (RQ5)

This applies to `pdmount login` and to `pdmount mount` when there is no valid session.

- **`pdmount login` with a working session (D108):** without a daemon, `login` first resumes a stored session as
  `status` does (14-cli-socket-operations.md §14.2), but may prompt for a locked keyring (D104). A session that resumes is kept: `login` prints
  `Profile <p> is already signed in as <account>` and exits 0. One the server rejects (or whose keys cannot be
  unlocked, D085), or no stored session, leads to the web sign-in. Any other failure (Proton unreachable, keyring
  unavailable) is reported, exit 1, with a pointer to `--force`. `pdmount login --force` skips the check and signs in
  anew, replacing the stored session.
- The sign-in URL and user code from the `on_sign_in(url, code)` callback are **always printed** on the command line.
- The link is **also opened in the default browser** (`xdg-open`) according to `--browser` / `--no-browser`, or
  config `auth.browser = "auto" | "always" | "never"`.
  - `auto` (default): open the browser only when the process is interactive (stdin and stdout are TTYs) and `$DISPLAY` or `$WAYLAND_DISPLAY` is
    set. Otherwise (SSH, headless) the link is only printed.
  - If launching the browser fails, PdMount prints a warning; the printed link remains the fallback.
- **`mount` without a session:** `mount` runs the login flow before mounting (browser per `auth.browser`). With `--no-login`, it
  exits with an error instead (for scripts).
- **`pdmount login` while a daemon runs:** the command sends the control request `login` (`force` with `--force`). A daemon
  waiting for the keyring tries it first (D106). Then, without `force`, a daemon that is `online` or `offline` answers
  that no sign-in is needed, with the mount's account, and `login` prints that the profile is already signed in and
  exits 0 (D108); offline is a network state, not a rejected session. In `needs_login`, or with `force`, the daemon runs
  the sign-in and keeps its mount (D042): the command presents the link as above and polls `status` until the daemon's
  login is over; the new session replaces the old one there. A login as another account than the mounted one is refused.
  The fake backend has no sign-in: there `login` answers like a Proton daemon when no sign-in is needed, and fails
  otherwise.
- **From autostart or in the background:**
  - The daemon shows the link in `pdmount status` (`Sign-in:` and `Code:` under `Session:`), which reads it over the 0600 control
    socket. The log carries only the code and a hint to run `pdmount login` or `pdmount status`; the desktop notification
    (over D-Bus, only with a session bus and a notification server; at most one per 30 s) says "Sign-in needed for profile <p>: run `pdmount login`".
    A sign-in the user asked for (`login`, `login --force`) is announced instead as "PdMount: sign-in link ready", "Sign-in
    link ready for profile <p>: open it from `pdmount login` or `pdmount status`" (an INFO log line); a running sign-in
    keeps the reason it started with (D108).
    Neither carries the link: its fragment holds half of the fork secret, and a notification's text would be on screen (D071; since M6.1 nothing is
    passed in a process's arguments).
  - The mount stays up in `needs_login` and does not exit. The flow lasts 10 min; `pdmount login` starts a new one on demand.

```
$ pdmount login
Profile default is already signed in as <account>; the mount continues (`pdmount login --force` signs in anew).
```

```
$ pdmount login --no-browser
PdMount is a third-party application, not officially supported by Proton.
Open this link to sign in:  https://account.proton.me/…
Code: ABCD-EFGH
Waiting for sign-in… done. Logged in as <account>.
```

## 12.3 Token lifecycle

- **Rotation:** `token_credential.subscribe_tokens_refreshed()` (`rs2/auth.rs:99`) persists every rotation immediately, in a task of
  its own (a keyring prompt may take 120 s). A rotated refresh token that is lost would force a re-login. A 60 s timer stays as a
  fallback.
- **Storing the tokens (D106 amended, finding 8):** a resume writes the session only when the check changed its tokens
  (compared with the session as loaded). A write that fails after the server accepted the session does not fail the
  resume: the session is active with its tokens unsaved (`LoggedIn::unsaved`). The daemon goes online with it and its
  token saver writes them later (the 60 s timer, the next rotation, the shutdown's last save); while they are unsaved,
  the timer and a rotation first probe the collection without a prompt (`keyring_state`) and write only when it is
  unlocked (in allow mode also when the keyring is unavailable, since the write then goes to the file), so a retry
  never opens an unlock dialog. The log has one WARN per failure streak and an INFO when a save ends it; `status`
  prints `Tokens:     not yet saved to the keyring (<reason>)` (`StatusReply.tokens_unsaved` with a daemon). A one-off command (`status`, `login`, `trash empty`)
  goes on with the session; `login` warns that the next mount may need a sign-in, since the stored tokens are the
  ones the check replaced.
- **Reactive refresh (`with_reauth` around every `Backend` call):** when the adapter classifies a response as 401, it calls `token_credential.get_refreshed_access_token(rejected)`
  (`rs2/auth.rs:144`, single-flight; `token_credential` is public at `rs2/session.rs:37`) and retries once. Clones share token state
  (`rs2/auth.rs:22-73`), so the drive client never needs rebuilding.
- **Proactive refresh:** an auth task owning the session (`&mut`, behind a tokio Mutex) calls `ensure_authenticated()` (`rs2/session.rs:503`)
  every 30 min while online; an expired session sets `needs_login`, connection errors are left to the health state (09-sync-engine.md §9.6).
- **Refresh failure** (P9 surfaces it; `subscribe_refresh_token_expired()`) moves the daemon to `needs_login`:
  - local reads of cached data and all local writes continue;
  - network-bound requests return EIO;
  - the link presentation of §12.2 starts;
  - a login for the mounted account replaces the backend's session (`replace_session`), kicks the probe (09-sync-engine.md §9.6) and the queue drains.
    A mount can start in `needs_login` when it has local state and a known root (D042).
- **Start without the keyring (M5.17, D106):** when the session or the cache key cannot be read because the keyring is
  unavailable (no Secret Service on the bus, a dismissed unlock dialog; in allow mode too), a profile that has mounted
  before (a known root, and `state.db` made for it: `meta.root_link` equal) mounts at once in `needs_login` instead of
  exiting, which a supervisor would answer with a respawn loop. The engine runs on a stand-in backend
  (`keywait::Deferred`: the stored account, every other call `Unauthorized`) with the disk cache closed (06-read-path.md §6.2, its
  blocks are sealed with the cache key): the stored tree, staged content and all local writes work, clean content reads
  EIO, the queue waits. Readiness is signalled once the mount answers (14-cli-socket-operations.md §14.4). A profile without a stored root fails
  as before.
  - *Under a service* (`--service`): the start's keyring calls wait 30 s at most in all, and a profile that has mounted
    before first probes the default collection without a prompt (`keyring_state`); unless it is unlocked, every keyring
    call of the start fails at once as unavailable (`credentials::hold_keyring`), so the start reads nothing, shows no
    dialog and is ready in seconds. A foreground `mount` without `--service` reads and may prompt.
  - *Retries* (`keywait::Wait`): at `session attach` (D102) and at `pdmount login`, which read and may prompt (`login`
    then answers "already signed in" unless the mount came up in `needs_login` or `--force` is given, D108; an attempt still running after the keyring
    timeout plus 60 s is reported as running). The timer depends on what the last attempt waits for: the keyring
    (unavailable or locked) every 60 s, only when the collection is then unlocked (probe first, no prompt); the user (no
    session, no cache key, another account's session) never, `status` and `login` say what to do; the backend (the
    start's network failed) after an exponential back-off from 60 s up to 30 min and at least Proton's `Retry-After`,
    which an attach or a login within it respects too. `PDMOUNT_KEYRING_RETRY_SECS` shortens the interval for tests.
  - *When it answers:* the cache key is read but never made (a daemon with its caches open makes none,
    `credentials::caches_open`; a missing one waits for the user, and nothing is deleted); the backend is opened as at a
    start (`open_backend`) with the mount's root expected, so another account's root is refused before it is stored;
    the disk cache is unlocked; a Proton session's token watch starts before the backend replaces the stand-in; the
    state becomes the backend's; then the refresh and D042's sign-in start.
  - The wait's keyring calls run on threads of their own: a stop does not wait for one waiting for an unlock dialog;
    once the stop has finished (store committed, tokens saved), the runtime waits at most 2 s for work still running,
    not for a call's 120 s.
    One WARN in the log; `status` says `Session: needs login, run `pdmount login` (the daemon waits for the keyring:
    <reason>; …)` with `Connection: needs login`; one desktop notification, "keyring needed", once one can be delivered
    (a bus, the attached one or the own, with a notification server that owns or can start its name; chosen per
    service, 14-cli-socket-operations.md §14.4): it counts as sent only once the server took it (at most 10 s), so a name that is only activatable on
    the daemon's own bus before the attach does not use up the one notification.

## 12.4 Secrets at rest

- The SDK secret and entity cache is `EncryptedCacheRepository::new(SqliteCacheRepository::open_file(..), key)`
  (`sdk/cache/encrypted.rs:57`, `sdk/cache/sqlite.rs:52`), with a random 32-byte key in the keyring. The secret cache must persist,
  or keys cannot be decrypted after a resume.
- The secret cache holds at most 5000 entries and drops those read least recently. The account key passphrases (`account:passphrase:*`)
  stay out of it, in a key store with no limit and the same encryption (`sdk-keys.db`; D085). One stored by a version before D085 is not
  moved: that profile needs one new login (D088). Active keys that cannot be unlocked all the same count as `Unauthorized`, so the state is `needs_login` (§12.3) and nothing parks.
- The disk block cache is encrypted per block (06-read-path.md §6.2).
- **Secret storage modes (D029).** Two mutually exclusive global flags select the mode:

  | Mode | Flag | Secrets go to |
  |---|---|---|
  | keyring | none | the keyring only. An unavailable keyring fails the command, naming the cause and both flags |
  | allow-file | `--allow-file-secrets` | the keyring; 0600 files (13-storage.md §13.1) only when the keyring is unavailable |
  | force-file | `--force-file-secrets` | 0600 files only; the keyring is never called |

  - **Keyring answers:** found, missing, or unavailable. Unavailable covers no Secret Service, a dismissed prompt
    (Cancel), a timeout and any other error. Only "missing" counts as no entry.
  - **Waiting:** a locked collection waits for its unlock prompt; `dbus-secret-service` waits up to a year. Every other
    D-Bus call of `dbus-secret-service` 4.1 times out after 2 s ("Did not receive a reply"), which is what a Secret Service
    that is still starting, or never starts, produces. M5.16 (D101): before a call on the process's own bus or, without
    an attached bus, the service's (14-cli-socket-operations.md §14.4, D102 amended 2026-11-14), `bus::state_on` asks whether `org.freedesktop.secrets` is
    owned or activatable (`NameHasOwner`, `ListActivatableNames`; the 30 s cache of 14-cli-socket-operations.md §14.4; at most the call's own
    timeout, 6 s at most). Owned: the call goes ahead and the note after 2 s names an unlock dialog. Activatable only: it
    goes ahead, the note says that D-Bus is starting the Secret Service, and a failure is reported as "the Secret
    Service did not start" with the bus address and the `Exec` line of the activation file (found in `$XDG_DATA_HOME`
    and `$XDG_DATA_DIRS`, `dbus-1/services`; on the service's bus the message says "the service's session bus"), without
    a prompt of its own. Neither bus: fail at once with "no Secret Service on the session bus", naming the own bus and,
    when it was asked, the service's, no call made; likewise "no session bus" (no `DBUS_SESSION_BUS_ADDRESS` and no
    `$XDG_RUNTIME_DIR/bus`, which counts as the session bus without the variable, as libdbus's fallback does; X11
    autolaunch is not considered) and a bus that does not answer. The failure counts as the keyring being unavailable (the
    flag below). Each keyring
    call runs on a helper thread and is abandoned after 120 s (`PDMOUNT_KEYRING_TIMEOUT_SECS` overrides it for tests). After 2 s, a note on stderr says that an unlock dialog may
    be open, possibly behind other windows. Once a read, a delete or a probe finds the keyring unavailable, the
    process does not call it again until a probe (`keyring_state`, which clears this) or the daemon's last token save
    at shutdown.
    A failed write does not stop later calls (D106 amended): it comes after a read worked, so the keyring is there.
  - **Timed-out writes (D106 amended):** gnome-keyring rewrites its whole file in `SetSecret`/`CreateItem`, which can
    take longer than the 2 s per call. A write that fails with `org.freedesktop.DBus.Error.NoReply` (found in the
    error's chain as a `dbus-secret-service` D-Bus error) is read back after 500 ms and compared (equality only, never
    logged); if the value differs or cannot be read, it is written once more, and a second time-out is read back too.
    Only then does it fail; any other error fails at once. This runs inside the call's timeout, in the process or in
    the keyring helper, so moving a file into the keyring gets it too.
  - **Reads:** a secrets file, if present, is the newest copy, because every successful keyring write deletes it. It is
    read first, in every mode. Outside force mode it is then moved into the keyring and deleted, unless another daemon of
    the profile is running (the pid file, 13-storage.md §13.1), in which case it is left in place.
  - **Queries do not prompt (D104):** a command that reads secrets only to display something must not open an unlock
    dialog. `status` without a daemon asks the Secret Service whether the default collection is locked (as `doctor`
    does, without a prompt) before it resumes the session; when it is, it reads nothing and prints
    `Session:    unknown (keyring locked; unlock it or run `pdmount login`)`, still showing device and mount state,
    and exits 1. An unavailable keyring is not locked: the read fails at once with its own message. With a daemon,
    `status` takes everything from the control socket and reads no secret. Force mode never makes the probe. Commands
    that act (`mount`, `login`, `logout`, `trash empty`) may still prompt: the user asked at the terminal. `stats`, `queue`, `conflicts`, `cache`, `sync`, `access`, `pin` and `doctor` need no secret from
    the keyring or, for `doctor`, probe first.
  - **Cache key:** creating a new cache key deletes the SDK caches and the block cache, which the old key encrypted.
    The SDK secret cache goes with them, so in force mode the session and the cache key must both be in files. In
    allow-file mode, an unavailable keyring with no key file creates a key only when none of these caches exist;
    otherwise the command fails, because the key that encrypted them may be in the keyring. A daemon that has opened
    its caches makes no key at all (`credentials::caches_open`, D106): a missing key is an error there (`NoCacheKey`),
    not a new key that would delete the caches under its mount.
  - **Daemon:** `mount` reads the stored session in the foreground process before it starts the daemon, so an unlock
    dialog appears while the user waits at the terminal. The daemon gets the same flag. It stores tokens only when they
    have changed (§12.3). A daemon whose keyring does not answer at its start mounts and waits for it (§12.3, D106).
  - **The desktop's bus (M5.17, D102):** `keyring` and `dbus-secret-service` take the bus from the environment only, and
    the daemon never changes its own. While `session attach` has handed it a bus other than its own (14-cli-socket-operations.md §14.4), each keyring
    call (get, set, delete and the lock probe `keyring_state`, which `doctor`, D104's `read_would_prompt` and the
    waiting daemon use) first chooses its bus by the per-service order of 14-cli-socket-operations.md §14.4 (D102 amended: `org.freedesktop.secrets`
    owned on the attached bus, else owned on the own bus, else activatable on the attached, else on the own; with none,
    unavailable at once without a call). On the own bus the call runs in the process as without an attach; on the
    attached bus it runs in a child, `pdmount keyring-helper` (hidden; `/proc/self/exe`), with that bus in the
    child's environment. One JSON request goes to its stdin and one JSON reply comes from its stdout
    (`found`/`missing`/`done`/`state`/`failed`); key and value never go into argv (D071), the child writes no log and no
    stderr, and the replies' `Debug` hides values. The call runs under the same 120 s timeout and the child is killed at
    it; the request is written to its stdin from a thread of its own, so the timeout covers the write too. Before each
    run the kept address is checked (`bus::route`: it answers `GetId` and its socket's peer has the daemon's uid,
    14-cli-socket-operations.md §14.4) and dropped if not. A failed call, on either bus, clears the cached choice; on the attached bus it also checks
    the bus (`GetId`, 2 s) and drops the address when it does not answer (logout); later calls use the daemon's own bus
    until the next attach. A keyring on the own bus opens its unlock dialog on the desktop once an attach has passed the
    desktop's display to that bus (14-cli-socket-operations.md §14.4, D102 amended).
  - **Tests:** tests use force mode, except the keyring tests (`scripts/repro/keyring-d024.sh`).
- Staging is plaintext with mode 0700 (17-risks.md §17).
- The SDK fork never logs secrets or response bodies (P16, `docs/sdk-patches.md`). Upstream 0.5.1 logs the key passphrase
  (`rs2/account.rs:226`), the cached address keys (`rs2/api/cache.rs:249`), the serialized passphrase (`rs2/secret.rs:63`, `:67`),
  the `/users` body (`rs2/users.rs:83`) and the session probe body at debug; the drive SDK logs share, thumbnail-block, link-move,
  copy, link-details and trash bodies.
- Defence in depth: the log filter (`main.rs` `log_filter`) drops every `proton_sdk_rs2` record above WARN after the `RUST_LOG`
  or `-v` directives, so no directive, however specific, shows its debug records.

## 12.5 Identification

- `x-pm-appversion`: `external-drive-pdmount@<semver>-alpha` via `AppVersionConfiguration` (`rs2/utils.rs:47`).
- No Proton logos or branding.
- One session per profile. Two profiles never share a refresh token.
