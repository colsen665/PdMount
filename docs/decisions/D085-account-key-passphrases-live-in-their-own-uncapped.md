# D085 — Account key passphrases live in their own uncapped store; keys that cannot be unlocked mean `needs_login`
- **Status:** accepted (migration part superseded by D088)
- **Decided by:** claude
- **Date:** 2026-10-31
- **Context:** M4.15: `sdk-secrets.db` is capped at 5000 entries and drops the 25 % read least recently when full. Each new file or
  folder adds an entry. `account:passphrase:<key id>` is written at login and read only when the cached user keys are gone, so it
  goes first, and only a new login restores it. On profile `default` this parked 12 trash steps and made `status` fail.
- **Decision:**
  - A wrapper (`crates/pdmount/src/session/secret_cache.rs`) sends `account:passphrase:*` to `sdk-keys.db`, which has no cap, and the rest to
    the capped cache. Same encryption and cache key. Opening the caches moves passphrases still in `sdk-secrets.db`, as sealed values,
    by SQL on the SDK's `Entries` table: the repository trait cannot list keys, and waiting for a read could lose them first.
  - `clear()` on the wrapper keeps the passphrases. Logout and a new cache key delete the file.
  - `map_error` turns the SDK's "none could be unlocked" into `Unauthorized`: `needs_login`, no parking. `status` reports it, and `mount`
    comes up waiting for the sign-in when the session resumes but the keys do not open (D042).
- **Alternatives:** No cap on the secret cache (it grows by an entry per file for good). A fork patch exempting the prefix from eviction,
  or a typed error for locked keys (one more patch and a rev bump, for what the wrapper and one message check do; a test runs the
  SDK's own path, so a changed message fails there). Keeping passphrases with the credentials (a keyring write and dialogs for what
  already has a sealed store).
- **Consequences:**
  - A passphrase cannot be evicted, on any account. A profile that already lost it still needs one login.
  - The move relies on the SDK's table layout, and the wrapper on its key prefix; a test goes through the SDK's own passphrase cache.
  - One more refresh per concurrent call before `needs_login` stops requests (`with_reauth`), so a handful at most.
- **Refs:** docs/design/12-authentication-session.md §12.4, docs/design/13-storage.md §13, docs/design/appendix-a-error-mapping.md; `docs/handoff-log.md` M4.15; D029, D042, D088. Accepted by user 2026-11-01, with the
  migration removed by D088.
