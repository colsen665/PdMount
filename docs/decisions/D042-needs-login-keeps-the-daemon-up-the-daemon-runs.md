# D042 — `needs_login` keeps the daemon up; the daemon runs the web login; `notify-send` notifications
- **Status:** accepted (link-in-log part superseded by D071)
  Accepted by user 2026-10-26.
- **Decided by:** claude
- **Date:** 2026-10-22
- **Context:** A rejected session (expired refresh token, revoked session) used to end the daemon or, at mount, refuse to
  start, and an expired access token was never refreshed: the drive client sends the token but does not renew it. Work
  queued offline (D041) must not be lost to a login prompt, and a service has no terminal to run `pdmount login` in.
- **Decision:**
  - **Reactive refresh in the adapter.** Every `Backend` call runs through `with_reauth`: on `Unauthorized` (HTTP 401, the
    body `Code` 401 of M3.2, a block transfer's 401) it asks the credential for a new token once (single-flight, keyed by the
    rejected token) and repeats the call. A second rejection is `Unauthorized`; a failed refresh is classified like any SDK
    error (refresh token expired: `Unauthorized`, anything else `Transient`). Uploads reopen their source on the repeat.
  - **Rotation stored at once.** The daemon subscribes to the credential's token and expiry channels: each rotation is
    stored in a task of its own (a keyring prompt can take 120 s); an expired refresh token sets `NeedsLogin`. Every 30
    minutes while online it also checks the session. The 60 s timer stays as a fallback.
  - **`needs_login` keeps the mount.** A mount whose profile has local state and a known root starts with the stored
    (rejected) credentials in `NeedsLogin`; local reads of cached data and all writes work, the queue waits (D041). Without
    local state it fails as before.
  - **The daemon runs the login.** When the state becomes `NeedsLogin`, and on `pdmount login` while a daemon answers, it
    starts the web login once at a time: link and code go to the log (WARN), `pdmount status` and a desktop notification.
    The link lasts 10 minutes; `pdmount login` starts a new one. The new session replaces the backend's connection
    (`replace_session`) only for the account that is mounted; another account is ended again and reported. `pdmount login`
    with a daemon prints the link and polls `status` until the daemon's login is over.
  - **`mount` without a session** runs the foreground login first; `--no-login` fails instead.
  - **Notifications** are `notify-send --app-name=PdMount`, spawned without waiting, only with a session bus and the tool on
    `PATH`; at most one per 30 s, conflict notices in between are announced together ("N new conflicts").
- **Alternatives:** Exiting the daemon on a rejected session (loses the offline queue's context, forces a restart);
  the login only through the CLI (useless for services); a notification library over D-Bus (a dependency for one message).
- **Consequences:** A session is stored under the same D029 modes as `pdmount login`. A second 401 right after a refresh is
  taken as a rejected session, so a server that revokes tokens without a refresh token error ends in `needs_login` too. A
  login that is never completed leaves the mount in `needs_login` with no further notifications until `pdmount login`.
- **Refs:** docs/design/12-authentication-session.md §12.2, §12.3, docs/design/13-storage.md §13.1, docs/design/14-cli-socket-operations.md §14.2; docs/plans/m3.md M3.16; `crates/pdmount-backend/src/proton.rs`
  (`with_reauth`), `crates/pdmount/src/{auth,notify,daemon,session}.rs`.
