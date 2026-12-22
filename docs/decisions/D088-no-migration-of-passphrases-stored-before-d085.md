# D088 — No migration of passphrases stored before D085; such a profile logs in once (amends D085)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-01
- **Context:** D085 moved passphrases from `sdk-secrets.db` to `sdk-keys.db` by SQL on the SDK's `Entries` table at every open. PdMount
  has no users beyond this project's own profiles, and one login restores what the move would save.
- **Decision:**
  - The move (`move_passphrases`) is removed, and with it the dependence on the SDK's table layout. The rest of D085 stands.
  - A profile with its passphrase only in `sdk-secrets.db` goes to `needs_login` once its cached keys are gone, and a login stores the
    passphrase in `sdk-keys.db`. Nothing is lost: the state and the queue stay. The old sealed copy is never read again and leaves by
    eviction or at logout.
  - The sandbox profiles `default` and `second` are cleared and start with a clean login.
- **Alternatives:** Keeping the move (code and tests for one login saved, on no one's behalf).
- **Consequences:** No profile is left with a passphrase in the old place: the user unmounted and wiped their own mount's state the same day.
- **Refs:** D085; docs/design/12-authentication-session.md §12.4.
