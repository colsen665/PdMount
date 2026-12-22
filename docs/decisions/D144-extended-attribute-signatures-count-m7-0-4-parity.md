# D144 — Extended-attribute signatures count (M7.0.4, parity U8): the part `content` covers a file's active revision's, `key` also the content key and a folder's; D132's refusal reaches these nodes
- **Status:** accepted (user, 2026-12-05)
- **Decided by:** claude (the fix chosen by the user, 2026-12-05: "Fix U8 as suggested"; the details accepted after)
- **Date:** 2026-12-05; consolidated 2026-12-22
- **Context:** both official SDKs (`cs/v0.34.0`) keep a failed signature of a node's extended attributes on the node:
  a file's revision attributes give its content author; a folder's, and the content key's signature, go into the node
  author (`docs/sdk-parity.md`, U8). The fork (P27) only logged such a failure, so D132 neither listed nor refused the
  node, and PdMount served its mtime and size as given. The content itself is checked against the manifest (P17), so
  what a forger could change unseen is metadata.
- **Decision:**
  - Fork: P27 follows the official SDKs.
  - PdMount: the part `content-key` becomes `content`: a file's active revision whose extended attributes did not
    verify against the revision's signer. `key` also covers the content key and a folder's extended attributes.
  - The `content` digest covers the link and the active revision id, so an accept holds for one revision.
  - D132's refusal and listing apply unchanged to the wider set.
  - No store migration: the part's bit stays. A stored row refuses until the node is decoded again; an accept of an
    old `content-key` failure asks again.
- **Alternatives:**
  - A fourth part for the extended attributes, keeping `content-key`: the SDK reports the content key's failure in the
    node author, so the fork would need fields the official SDKs do not have.
  - The `content` digest over the link only: an accept would cover every later revision's attributes, forged or not.
  - A migration rewriting old rows: a row is rewritten at the next decode anyway, and the test account has no
    unverified node.
- **Consequences:** more nodes can be refused in My Files and Photos, for example files whose extended attributes a
  client signed with a key the server no longer lists. P27's check on the real account (2026-12-06) found none. The
  digest does not see attributes rewritten under the same revision id: D146, known gaps.
- **Refs:** `docs/sdk-parity.md` U8; `docs/sdk-patches.md` P27; `docs/plans/m7.md`, M7.0.4; D132, D146.
- **Specified in:** docs/design/06-read-path.md §6.3.2, docs/design/13-storage.md §13.2 (`signatures`).
