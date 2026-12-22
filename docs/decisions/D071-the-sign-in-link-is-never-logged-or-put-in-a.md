# D071 — The sign-in link is never logged or put in a notification (supersedes part of D042); amended (M6.0.3 V-2): nor is the session-fork selector, failed polls are retried and an abandoned selector is invalidated
- **Status:** accepted (amended 2026-11-18)
- **Decided by:** claude
- **Date:** 2026-10-27, 2026-11-18
- **Context:** D042 sends the daemon's sign-in link to the log (WARN) and to the desktop notification. The link's fragment
  carries the fork key, half of the secret that completes the sign-in; the log was world-readable (S-3) and
  `notify-send`'s argv is readable by every local user in `/proc/<pid>/cmdline`. The 2026-10-27 review rated this
  Medium (S-2).
- **Decision:**
  - The log names the code only, with a hint: "sign-in needed: run `pdmount login` or `pdmount status` for the link".
  - The notification body is "Sign-in needed for profile <p>: run `pdmount login`", with no link and no code.
  - The link stays available over the 0600 control socket, to `pdmount status` and `pdmount login`, as before.
  - The rest of D042 is unchanged.
- **Alternatives:** Keeping the link in the 0600 log (still in argv for the notification, and logs get copied into bug
  reports); a D-Bus notification library to keep the link out of argv (a dependency, and the log question remains).
- **Consequences:** A user who sees the notification runs one command to get the link; a headless service user reads
  `pdmount status` instead of the log.
- **Amended 2026-11-18 by claude for M6.0.3 V-2, a fix the user chose:** the session-fork selector, which alone collects
  a completed sign-in's tokens, is kept out of logs and error texts as the link is. A failed poll's error named the
  request URL, which ends with the selector, and the daemon logged it, kept it as `sign_in_error` and `login` printed it.
  - The SDK fork (P16) names the path template `auth/v4/sessions/forks/<selector>` in a poll's errors, never the URL.
  - A poll that fails in transport, takes over 30 s, or answers 408, 429 or 5xx is retried at the 5 s interval (after
    `Retry-After` when longer) until the 10 min limit, instead of ending the sign-in.
  - A sign-in that ends without a session (timeout, any other error) invalidates the selector on the server
    (`DELETE auth/v4/sessions/forks/<selector>`), best effort, so no abandoned fork stays collectable.
  - PdMount redacts `/sessions/forks/<segment>` to `/sessions/forks/<redacted>` in the sign-in error before it is
    logged, kept for `status` or printed by `login`.
- **Refs:** docs/design/12-authentication-session.md §12.2; docs/security/2026-10-27-review/verification.md S-2; docs/plans/m4.md M4.0.2.1; D042. Accepted by user 2026-11-01.
  Amendment: docs/security/2026-11-18-review/verification.md V-2; docs/sdk-patches.md P16; M6.0.4.2.
