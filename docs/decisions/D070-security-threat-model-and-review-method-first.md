# D070 — Security threat model and review method (first review, M4.0.1)
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-27
- **Context:** The user asked for a first security review of the whole codebase before the M4 work, and for a second
  review of the M4 changes at the M4 exit (docs/plans/m4.md M4.0.1, M4.16). Reviewers need one shared threat model
  and rating scale, so that findings from different areas can be compared.
- **Decision:**
  - **Assets:**
    - the Proton session (tokens, key passphrase, the SDK secret cache and its key);
    - the cache master key and the encrypted block cache;
    - plaintext local data (staging, the SQLite store, logs);
    - the integrity and confidentiality of the user's files on the drive;
    - the user's local system outside the mount.
  - **Actors:**
    - T1: other local users (sockets, file modes, shared paths, races);
    - T2: untrusted remote content (names, sizes, modes, block lists, events written by other clients, devices or shares);
    - T3: the network (TLS, retry behaviour);
    - T4: same-uid processes, only where the design promises more (secrets never logged, D029 file modes, the sign-in link shown only to the user);
    - T5: the user's own config and CLI input (no panics into undefined states, no writes outside intended places).
  - **Out of scope:** root, a compromised Proton server or Proton's crypto design, upstream crates (the fork's own
    patches are in scope), and dependency advisories (`cargo audit` needs GitHub, D023). Access rules are a safety
    feature, not a security boundary.
  - **Ratings:**
    - Critical: account compromise, or arbitrary file write or exec outside PdMount's directories.
    - High: other-user read or write of secrets or local data, secrets in logs or world-readable files, remote-triggered writes outside the mount, or silent corruption of user data.
    - Medium: DoS from remote input, integrity-check gaps without a shown exploit, weak modes on non-secret data.
    - Low / Info: hardening.
  - **Method:**
    - Five reviewers (Fable), one per area, read-only, given this model.
    - Then one verifier (Fable) checks each finding against the code, merges duplicates and sets the final rating.
    - High and Critical findings must be fixed before the next milestone work; the user may add Mediums (done for M4.0.1).
    - The M4.16 review reuses this model for the M4 diff.
- **Alternatives:** `/security-review` alone (it covers a branch diff only, not a first review); one reviewer for the
  whole codebase (about 40k lines: too much for one pass).
- **Consequences:** M4.0.1 found 1 High (S-1: the SDK fork logs the key passphrase and unlocked keys at debug), 5
  Mediums and 20 Lows/Infos (one more finding rejected) (docs/plans/m4.md "M4.0.1 outcomes"); fixes M4.0.2.1–M4.0.2.4; the rest in TODO Known
  gaps. The full threat model text is `docs/security/threat-model.md`; the reports are in `docs/security/2026-10-27-review/`.
- **Refs:** docs/security/threat-model.md; docs/security/2026-10-27-review/; docs/plans/m4.md M4.0.1, M4.16, "M4.0.1
  outcomes"; docs/design/12-authentication-session.md §12, docs/design/13-storage.md §13; D023, D029, D042. Accepted by user 2026-11-01.
