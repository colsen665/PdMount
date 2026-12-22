# D108 — `pdmount login` with a working session says so and changes nothing; `login --force` signs in anew; a sign-in the user asked for is announced as "sign-in link ready" (amends D042)
- **Status:** accepted
- **Decided by:** user (option proposed by claude, 2026-11-14)
- **Date:** 2026-11-14
- **Context:** finding 9 of the M5.17 checks: on Gentoo, `pdmount login` against a daemon that was online and signed in
  started a new web sign-in, opened the browser, and the daemon sent the notification "sign in needed". `login` always
  meant "sign in again" (D042); a user who runs it to unlock the keyring or to check the session gets a new session
  they did not need, and the notification's wording says something is wrong when nothing is.
- **Decision:**
  - With a daemon: when it waits for the keyring, `login` lets it try first, as before (D106). Then, unless the daemon
    is in `needs_login`, `login` prints that profile <p> is already signed in as <account> and exits 0; nothing changes.
    Online and offline both count as signed in: offline is a network state, not a rejected session.
  - Without a daemon: when a session is stored, `login` resumes it first (the same resume `status` uses, with D104's
    rule: a locked keyring is read, since `login` may prompt). A session that resumes is reported as above and kept;
    one that the server rejects leads to the web sign-in as before; any other failure (no network, keyring
    unavailable) is reported, exit 1, with a pointer to `--force`.
  - `pdmount login --force` skips these checks and starts a new web sign-in, as `login` did before; with a daemon,
    the new session replaces the old one there (D042, `adopt`).
  - A sign-in the user asked for (`login`, `login --force`) is announced, if at all, as "PdMount: sign-in link ready"
    ("open it from `pdmount login` or `pdmount status`"); "sign in needed" stays for a sign-in the daemon found
    necessary (a rejected session). The link stays out of logs and notifications (D071).
- **Alternatives:** keep `login` as "sign in again" and change only the wording: still a new session, and a browser
  window, for a user who only wanted to unlock the keyring. Keep as is.
- **Consequences:** scripts that relied on `login` forcing a new session need `--force`. `login` without a daemon
  makes a network call to check the stored session.
- **Refs:** docs/design/12-authentication-session.md §12, docs/design/14-cli-socket-operations.md §14.2; D042, D071, D104, D106; TODO findings (M5.17 checks).
