# D146 — D132's key-swap gap closed (M7.0.6, M7.0.7): an accept of `key` and every write are bound to the node's key material, and an accept retries the writes its node refused
- **Status:** accepted (user, 2026-12-15)
- **Decided by:** claude (chosen by the user, 2026-12-15: the digest's scope, the review findings to fix, what an
  accept retries and clears, the notification's wording)
- **Date:** 2026-12-15; consolidated 2026-12-22
- **Context:** D132's digest of the `key` part covered the link and the claimed signer, so an accept survived a server
  that swapped the node's key (which children's names and keys are encrypted to) under the same signer. The SDK also
  decodes the keys it encrypts to itself: after a quiet swap the next write went to the swapped key.
- **Decision:**
  - **Accept:** the `key` token also covers the fork's digest of the link's key material as the server sent it (P27),
    all of it (user) but the encrypted passphrase, which a move rewrites; a passphrase changed alone does not unlock
    the key, so there is nothing to accept. An all-zero digest is hashed as it is: treated as absent, it would let an
    old accept cover unknown key material.
  - **Writes:** the tree keeps each node's digest from its last decode (store schema 7), and every write passes those
    of the nodes it encrypts to. On a difference nothing is sent: the node is decoded again, and the write is refused
    (EACCES, parked) if the tree now refuses the node, else sent once more.
  - A node whose accept stops covering it is logged at WARN and counted in the notification, which does not say
    "refused": in `warn` mode the nodes are only reported.
  - **An accept retries the writes parked for its node's refusal,** no others, and clears the EACCES they left (user):
    the next `close` or `fsync` would else report a failure for a write that is sent. The link is kept in memory with
    the park: after a restart nothing is parked.
- **Alternatives:**
  - The node key alone: a swapped content key or hash key would keep the accept.
  - Expected digests only for accepted nodes: a verified node's swapped key would get the write before the tree sees
    it.
  - Key material in memory only: writes unchecked after a restart until the next listing.
  - No retry, or no limit: one covers a legitimate change without looping on a server that keeps changing it.
  - Selecting parked entries by the reason's text, or retrying all: the text names no node; others would park again.
  - New parameters on the four writes instead of `_with_keys` forms: the same check, with every test and tool call
    changed.
  - A new part bit or token prefix: a store change for no gain; an old token simply no longer matches.
  - A migration of old tokens: the new one needs a decode; an old accept asks again once.
- **Consequences:** a server that re-encodes the same key material (armor line breaks) asks again: it fails toward
  asking. A node without known key material (made here until its echo or listing, a row from before schema 7) is not
  checked. A refusing node that later verifies without an accept leaves its writes parked until `queue retry`, a
  change or a remount. The Photos client's writes are not bound (P27).
- **Known gap** (user, 2026-12-15: no fix): the `content` token covers the link and revision id, so rewritten extended
  attributes (mtime, size, digests) under the same revision id keep an accept; the content stays checked (P2, P17). A
  fix needs a digest of the attributes from the fork.
- **Refs:** D132, D144; `docs/sdk-patches.md` P27; `docs/plans/m7.md`, M7.0.6, M7.0.7; X18.
- **Specified in:** docs/design/06-read-path.md §6.3.2–§6.3.4, docs/design/13-storage.md §13.2,
  docs/design/appendix-a-error-mapping.md.
