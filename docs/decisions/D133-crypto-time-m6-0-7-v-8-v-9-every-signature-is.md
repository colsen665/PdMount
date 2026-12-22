# D133 — Crypto time (M6.0.7, V-8, V-9): every signature is verified at server time, as keys and signatures are made (fork P29); the offset comes from the Drive API host only, the first within a day, a change of more than a minute after a second answer (P19 amended); `doctor`'s clock line shows the mount's offset
- **Status:** accepted (user, 2026-11-19), with the known gaps below
- **Decided by:** claude (the design of the bounds, V-9, by the user in `docs/plans/m6.md`)
- **Date:** 2026-11-19
- **Context:** Security review findings V-8 and V-9 (`docs/security/2026-11-18-review/verification.md`). V-8: the fork
  dates keys and signatures at server time (the device clock plus the offset from the API's `Date`, P19) but verified
  them at the device clock, and rPGP refuses a signature dated after the verification time. On a device whose clock is
  slow, anything signed in its last seconds failed: a manifest with EIO, node metadata as an unverified author, which
  M6.0.6 refuses (D132). V-9: any answer of any client (API, block storage, Photos, public links) set the offset, without
  a bound; once verification takes server time, a wrong offset also makes fresh signatures fail or future-dated ones
  pass. The user added M6.0.7 (`docs/plans/m6.md`) with the design of the bounds; this entry records how both were
  built and the choices the plan left open.
- **Decision:**
  - Every signature verification in the fork, and the address key tokens in `proton-sdk-rs2`, take server time (P29).
    `proton-srp`'s modulus signature check stays at the device clock: a third-party crate without a date parameter, over
    a signature years old.
  - The offset comes only from answers of the Drive API's scheme, host and port (P19 amended): not block storage, not
    the public-link clients (the account's own clients suffice and the plan excludes them).
  - The first offset after a start is adopted within a day of the device clock, else refused with a WARN; later, a change
    of more than 60 s waits for a second answer that confirms it.
  - `doctor`'s clock line shows the SDK's offset, the running daemon's or its own, with a WARN when it is more than a
    minute from what doctor measured.
- **Alternatives:**
  - Verify at the device clock with a tolerance: rPGP has none, and a tolerance would also accept signatures dated
    ahead of the server.
  - Move the server clock into `proton-sdk-rs2`: a larger upstream change for one check of old signatures.
  - Bound every adopted offset to a day, not only the first: a device clock stepped wrongly by more than a day after
    the start could then not be corrected; the plan bounds the first only.
  - Confirm by the same answer's `x-pm-date` and `Date`: both come from one server answer, so they do not confirm each
    other.
  - A `status` line for the offset: `doctor` is where the clock is checked; `status --json` carries the field.
- **Consequences:**
  - The official clients verify at server time too (C# through its PGP library's process-wide time provider, JS
    through its CryptoProxy), so the fork now agrees with them; it still differs in which server time (P19's offset,
    bounded, where C# takes the latest `Date` seen without a bound).
  - A device more than a day off the server's clock signs and verifies at its own clock; when it is ahead, the API
    rejects its new keys, as before upstream's offset existed. The WARN in the log and `doctor` say so.
  - A real correction of more than a minute takes effect at the second answer after it; one answer's worth of keys
    and signatures is dated with the old offset.
  - Two agreeing wrong answers still move the offset after the start; `doctor` shows it.
  - PdMount's code only reads the offset (`pdmount-backend`'s `server_time_offset`, `observe_server_time` for
    `doctor`); V-8's EIO window closes with the pin move. On the fake backend the daemon adopts no offset, which the
    `ops` scenario checks in `doctor`'s line.
- **Known gaps (accepted by the user, 2026-11-19; recommendation by claude):**
  - *Two agreeing wrong answers move the offset after the start.* Only the Drive API host, over TLS, sets it, and that
    host is trusted for the time anyway; `doctor` shows the offset. Recommendation: no fix; reconsider if a wrong
    offset is ever seen.
  - *A device clock more than a day off signs and verifies at its own time,* and if it is ahead the API rejects its new
    keys. A misset clock; the WARN and `doctor` say so. Recommendation: no fix.
- **Refs:** docs/design/06-read-path.md §6.3, docs/design/14-cli-socket-operations.md §14.2; docs/sdk-patches.md P19, P29; docs/plans/m6.md M6.0.7; docs/security/2026-11-18-review/
  verification.md V-8, V-9; `server_time::check_now()`, `crypto_time::set_source`, `ProtonDriveClient`,
  `create_client_with_timeout`.
- **Specified in:** docs/design/06-read-path.md §6.3.5 (server time, the offset's bounds), docs/design/14-cli-socket-operations.md §14.2.3 (`doctor`'s clock line); the fork's
  side in docs/sdk-patches.md P19 (amended M6.0.7: the verification sites, the thresholds, the pending value) and P29.
