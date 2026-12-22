# D029 — Secrets in files only with `--allow-file-secrets` or `--force-file-secrets`
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-20
- **Context:** D024 fell back to 0600 files silently, whenever the keyring did not answer. The D024 reproduction
  (D024 Refs) also showed that any keyring error counted as "no entry". After a cancelled unlock dialog, PdMount reported
  "not logged in" and created a new cache key, which made the existing caches unreadable. The user decided that secrets
  may go to files in the user directory only when a command-line flag says so.
- **Decision:**
  - Three modes, from two mutually exclusive global flags:
    - no flag: keyring only;
    - `--allow-file-secrets`: the keyring, and 0600 files only when it is unavailable;
    - `--force-file-secrets`: files only, without touching the keyring.
  - A keyring answer is one of three: found, missing, or unavailable (no Secret Service, prompt dismissed, timed out,
    any other error). Only "missing" counts as no entry. Without a flag, "unavailable" fails the command and names the
    cause and the two flags.
  - A secrets file, if present, is the newest copy: every successful keyring write deletes it. It is read first, in
    every mode. Outside force mode it is then moved into the keyring and deleted, unless another daemon of the profile is
    running, in which case it is left in place.
  - Creating a new cache key deletes the profile's SDK caches and block cache, which the old key encrypted.
  - Keyring calls wait up to 120 s. After 2 s, a note on the terminal says an unlock dialog may be open behind
    other windows. After the keyring is unavailable once, the process stops calling it, except for one last token save
    when the daemon stops.
  - `login` ends the new server session if it cannot store it. `logout` reports keyring entries it could not delete.
    The daemon stores tokens only when they have changed. `mount` reads the stored session before it starts the
    daemon, so an unlock dialog appears while the terminal is waiting. The daemon is started with the same flag.
  - Tests use force mode, except tests that check keyring behaviour.
- **Alternatives:**
  - D024's silent fallback: puts secrets on disk without the user's consent, and hides cancelled dialogs.
  - A single flag: no way to keep agents and tests off a keyring that works.
  - An environment variable or config option: easier to leave on by accident (the user chose flags only).
- **Consequences:**
  - Without a session bus (the agent user, headless machines), every command that reads secrets needs a flag.
    The systemd unit and the scenario scripts pass one.
  - Switching between modes can create a new cache key, which costs a cache rebuild. In force mode, the session and
    the cache key must both be in files; otherwise a new login is needed.
  - After `logout --force-file-secrets`, keyring entries from earlier runs may remain until a `logout` without a flag.
- **Refs:** docs/design/12-authentication-session.md §12.1, §12.4, docs/design/13-storage.md §13.1, docs/design/14-cli-socket-operations.md §14.1, §14.2; crates/pdmount/src/session/credentials.rs; scripts/repro/keyring-d024.sh;
  TODO.md M2.0b. Supersedes D024.
