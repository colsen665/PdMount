# D144 — Extended-attribute signatures count (M7.0.4, parity U8): fork P27 amended as the official SDKs (a file's revision extended attributes in `content_author`, a folder's and the content key in `author`); PdMount's part `content-key` becomes `content`, the active revision's extended attributes, with a digest over the link and the revision; `key` also covers the content key and a folder's extended attributes; D132's refusal unchanged in kind, wider in reach
- **Status:** accepted (user, 2026-12-05; the fix chosen as "Fix U8 as suggested", the details accepted after)
- **Decided by:** claude
- **Date:** 2026-12-05
- **Context:** M7.0.3's U8 (`docs/sdk-parity.md`): at `cs/v0.34.0` both official SDKs keep a failed signature of a
  node's extended attributes on the node: a file's revision attributes give its content author, a folder's go into the
  node author, and the content key's signature also goes into the node author. The fork (P27) only logged a failure of
  the extended attributes, so D132 neither listed nor refused such a node, and PdMount served its mtime and size as
  given. The content itself is checked against the manifest (P17), so what a forger could change unseen is metadata.
- **Decision:**
  - Fork: P27 amended to the official SDKs' behaviour (M7.0.4a, `docs/sdk-patches.md` P27).
  - PdMount: the part `content-key` becomes `content`: a file's active revision whose extended attributes did not
    verify against the revision's signer. `key` also covers the content key and a folder's extended attributes. The
    `content` digest covers the link and the active revision id, so an accept holds for one revision; the others stay
    as D132 says.
  - D132's refusal and listing apply unchanged to the wider set. No store migration: the part bit stays; a stored row
    refuses until the node is decoded again; an accept of an old `content-key` failure asks again.
- **Alternatives:**
  - A fourth part for the extended attributes, keeping `content-key`: departs from what the SDK reports (the content
    key's failure is in `author`), so the fork would need fields the official SDKs do not have.
  - The `content` digest over the link only: an accept would cover every later revision's attributes, forged or not.
  - A store migration rewriting old rows: nothing to migrate on the real account (P27's check found no unverified node),
    and a row is rewritten at the next decode anyway.
- **Consequences:** more nodes can be refused in My Files and Photos, for example files whose extended attributes a
  client signed with a key the server no longer lists. P27's real-account check should be repeated before the pin
  moves. `fake unverified --part` takes `content`.
- **Refs:** `docs/sdk-parity.md` U8; `docs/sdk-patches.md` P27; D132; `docs/plans/m7.md`, M7.0.4. Accepted by user 2026-12-05.
