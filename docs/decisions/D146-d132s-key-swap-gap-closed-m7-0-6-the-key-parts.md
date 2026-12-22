# D146 — D132's key-swap gap closed (M7.0.6): the `key` part's digest covers the link, the claimed signer and the hex of the fork's digest of the link's key material (P27 amended again: node key, passphrase signature and signature email, a file's content key and its signature, a folder's hash key and extended attributes; not the encrypted passphrase, which a move rewrites; scope chosen by the user, 2026-12-15), so an accept holds for that key material only; `name` and `content` unchanged; no store migration, an accept of the old `key:` form asks again once; an all-zero digest hashed as it is; the fake swaps key material with `fake unverified --rekey`. Amended (M7.0.7b): every write passes the key material the tree knows of the nodes it encrypts to (kept in the store since schema 7), a changed one is decoded again and the write refused (EACCES, parked) if the node now is, else retried once; a node whose accept stops covering it is logged at WARN and counted in the notification; known gap: the `content` token covers the link and revision id only. Amended (M7.0.7c, user's choice): an accept retries the parked writes its node refused (the link kept with the park, in memory) and lifts the EACCES their refusal left, and the notification counts nodes newly found or no longer covered by their accept
- **Status:** accepted (user, 2026-12-15)
- **Decided by:** claude (the scope, all of the node's key material, and the encrypted passphrase left out for moves,
  chosen by the user on 2026-12-15)
- **Date:** 2026-12-15; amended 2026-12-15 (M7.0.7b, the write side; the review of M7.0.5 and M7.0.6, findings 1,
  3, 4 and 5, all chosen for fixing by the user, finding 4 as a known gap); amended 2026-12-15 (M7.0.7c: the user's
  answers to M7.0.7b's open questions, an accept that retries the writes it refused and the notification's wording)
- **Context:** D132's first known gap (from D134): the `key` part's digest covered the link and the claimed signer only,
  so an accept survived a server that swapped a node's key or a file's content key, with new signatures, under the same
  claimed signer. The node key is what children's names and keys are encrypted to. The fork had no way to tell; P27's
  amendment in M7.0.6a gives every decoded node `key_material_digest` (`node::KeyMaterialDigest`, 32 bytes, hex through
  `Display`/`to_hex()`): a SHA-256, in a fixed length-prefixed layout, of the link's key material as the API sent it,
  before anything is decrypted (`docs/sdk-patches.md` P27, "Amended again (M7.0.6a)").
- **Decision:**
  - The `key` token is SHA-256 over `pdmount-signature-1`, `key`, the claimed signer, the link and the 64 hex digits of
    the node's `key_material_digest`, each followed by a zero byte; its first 16 hex digits after `key:` as before. So
    an accept of `key` holds for that key material only: a swap of the node key, the passphrase's signature or
    signature email, a file's content key packet or its signature, or a folder's hash key or extended attributes asks
    again, even under the same signer. The `name` and `content` tokens are unchanged.
  - Scope (user, 2026-12-15): all of the link's key material the fork hashes; the encrypted node passphrase is left
    out, because a move re-encrypts it to the new parent's key, and a passphrase changed alone no longer unlocks the
    node key, so the node does not decrypt (P26) and there is nothing to accept.
  - *All-zero digest:* the fork gives all zeros only for a node it did not build from a link or a creation request (a
    test literal, or an entity cache entry written before the field existed). It is hashed as it is, like any other
    value, not treated as absent with the token of the old form. PdMount's conversions all read the link fresh (folder
    listings, P13's batch, the My Files root through a fresh fetch; the one cached `get_node`, for a revision's block
    sizes, is not converted), so none is expected; if one came, an accept bound to it covers no real key material and
    an accept bound to real key material does not cover it: the node is asked about again, never let through on
    unknown key material. The old form for it would have let an accept from before D146 cover a node whose key material
    is unknown.
  - No store migration: the part bits and the token's form stay. A stored row keeps its digest until the node is
    decoded again; an accept of the old `key:` form covers its stored row and asks again once the node is decoded
    with the same failure.
  - The fake gets the same model: each node has a key generation, and its digest of the key material is a SHA-256 over
    a domain, the link, the kind and that generation; `FakeBackend::rekey` and `pdmount fake unverified --rekey --path
    <path>|--photo <name> <dir>` swap it, keeping the marks and signers, with an `UpdateMetadata` event. A rename, a
    move or a new revision leaves it as it is.
  - *Amended (M7.0.7b): writes bound to the key material.* The `key` token bound only the accept: the SDK encrypts to
    keys it decodes itself, and on a secrets-cache miss it decoded the link fresh without PdMount seeing it, so a server
    that swapped an accepted folder's key or a file's content key without an event got the next create or revision
    encrypted to the swapped key (review finding 1). Now:
    - *Where the digests live:* `RemoteNode::key_material` (`KeyMaterial`, opaque to the core: the fork's
      `key_material_digest` in hex, all zeros as `None`; the fake's own digest) and the tree's
      `RemoteState::key_material`, from the node's last decode (a listing, an event's node, `check`, a fresh decode
      after a write). The store keeps it in the `remote` row's new `key_material` column (schema 7, an `ALTER TABLE ...
      ADD COLUMN`, no rewrite), so it holds across a restart. A row from before schema 7 has none until the node is
      decoded again; a folder or file made here has none until its event's echo, which fills it in without a listing
      (or the next listing of its folder). A node without one is not checked; the fork then reads its secrets as
      before.
    - *The write check:* every write the executor sends passes what the tree knows of the nodes it encrypts to
      (`KnownKeys`, through the `_with_keys` form of `upload_new`, `upload_revision`, `create_folder` and `rename`, which
      every backend and wrapper implements; the plain form expects nothing): a new file's or folder's parent, a
      revision's file, a rename's or move's node and the folder it ends up in, a move aside's node and folder, and the
      pending marker's folder and file. The adapter makes one checked clone of the fork client per write
      (`with_expected_key_material`, P27 amended a third time, M7.0.7a), maps the fork's `KeyMaterialChanged` to
      `BackendError::KeyMaterialChanged { node, fresh }` and decodes the node again (P13's fresh batch) for `fresh`;
      the fake checks the same nodes and answers the same way. The tree's refusal (D132) is asked before each write,
      so a change queued before its node or folder was refused is not sent either.
    - *On a changed key material:* nothing was sent. The fresh node gives the tree its key material and failures,
      through its row, as a listing would (the `signatures` table, the counts and the notification follow); the write
      then fails with EACCES if the tree now refuses that node (in `refuse` mode: a parent whose `key` part, or the
      changed node whose any part, is not covered by an accept), or else is sent once more with the new key material.
      A second change, or a node that could not be read again, fails the step as an error that is neither retryable
      nor unreachable: it backs off and parks after the usual attempts. A refused write is parked with its reason, and
      the node's next `close` or `fsync` answers EACCES; an accept of the node that refused it (M7.0.7c, below),
      `queue retry`, a new change or the next mount sends it.
    - *Refused again, warned (review finding 3):* a node whose accept covered its failures and no longer does (other
      key material, a new part, another signer) is counted with the newly found nodes of the notification and logged
      at WARN once, with its link and what changed: "key material or its signer changed since the accept", "`<part>`
      changed since the accept" or "`<part>` failed since the accept" (`Signatures::observe`). Before, only nodes not
      found before were counted.
  - *Amended (M7.0.7c): an accept retries the writes it refused; the notification's wording* (user, 2026-12-15, the
    answers to M7.0.7b's open questions):
    - *The retry:* a write the tree refuses carries the link of the node that refused it (`WriteRefused { reason, link
      }`, the first of the write's nodes that refuses); the executor parks the entry with that link
      (`UploadError::Refused`, `Journal::park_refused`, the entry's `refused_by`). `pdmount signatures accept <id>`,
      after storing and noting the accept, retries the entries parked for that link (`Journal::retry_refused_by`):
      the same as `queue retry` for them (park, attempts and back-off cleared, forced); other parked entries stay
      parked. It also clears the EACCES the refusal left for those files' next `close` or `fsync` (user,
      2026-12-15): the refusal it reported no longer holds, and an application that closes the file after the
      accept would otherwise be told its write failed although it is sent. It is cleared before the retry, so a step
      refused again (by a second node) sets it anew. `queue retry` alone keeps it, as before. The command prints how many ("N changes parked because of its signatures are sent again"; the reply's
      `retried`, 0 from an older daemon). The link goes with the park: a new park (another reason, `queue park`, a
      hold under which the entry is parked with the hold's reason), a change or a retry drops it, so the accept
      touches only entries parked by its node's refusal now. An entry refused by two nodes is parked with the first;
      its accept retries it and the second parks it again with its own link. A step refused while an accept runs
      parks and then asks the tree again: when the node no longer refuses, it retries the entry itself, so an accept
      between the refusal and the park leaves nothing behind (and lifts its EACCES the same way).
    - *Kept in memory, with the park:* parked state lives in the journal's memory (§8.2) and every parked entry is
      retried at the next mount, so after a restart there is nothing parked to bind; the entry's next step finds the
      refusal again, if it still holds, and parks with the link again. No store change.
    - *The notification's text:* "N files or folders newly found with signatures that do not verify, or no longer
      covered by their accept; see `pdmount signatures list`" (one: "1 file or folder … by its accept"), the same
      count as before (newly found and refused again), still without names. It does not say "refused": in `warn`
      mode the nodes counted are reported, not refused.
  - Implementation: `Unverified::of` takes the key material's hex (`crates/pdmount-backend/src/lib.rs`), the adapter
    passes `key_material_digest.to_hex()` (`proton.rs`, `unverified_of`), the fake its own (`fake/mod.rs`). The core's
    signatures code compares tokens only and is unchanged.
- **Alternatives:**
  - The node key alone: a swapped content key or hash key under the same node key would keep the accept; the user
    chose all of the key material.
  - The encrypted passphrase included: every move of an accepted node (by this device or another) would ask again.
  - (M7.0.7b) Expected digests only for nodes with an accepted `key` failure: a verified node's swapped key does not
    verify, but the SDK encrypts to it on a cache miss all the same, and the tree would not see the failure before the
    write; passing every known digest costs a fresh decode only where the secrets cache has another or none.
  - (M7.0.7b) New parameters on the four writes instead of `_with_keys` forms: the same check, but every test and tool
    call site changes; with the plain form provided by the trait, a wrapper still has to forward the `_with_keys`
    form, which the compiler enforces (it is the one without a default).
  - (M7.0.7b) The core decoding the node after the error (`get_nodes_checked`): the same request; the plan put it
    in the adapter, where the error then carries all the core needs and a fake or test backend shows the same.
  - (M7.0.7b) Key material in memory only: after a restart an accepted folder's writes would go unchecked until its
    next listing; the column is one `ALTER TABLE`.
  - (M7.0.7c) Selecting the entries by their park reason's text ("refused: the signatures of …"): it names no node,
    so an accept would retry every refused entry, and a reworded reason would break the selection.
  - (M7.0.7c) The refusing link in the store: parked state is not stored, and the next mount retries every parked
    entry, so a stored link would have nothing to select after a restart.
  - (M7.0.7c) The EACCES kept after the accept, as `queue retry` keeps it: the next `close` or `fsync` would report
    a failure for a write the accept sends; the user chose to clear it.
  - (M7.0.7c) An accept that retries every refused entry: an entry refused by another node is sent once more and
    parked again, at no gain; the user chose those of the accepted node.
  - (M7.0.7b) A retry without limit, or none: one retry covers a key material that changed legitimately (a verified
    node re-encoded, an anonymous node moved here, a folder made here that the tree knew no digest of) without
    looping on a server that keeps changing it.
  - An all-zero digest treated as absent, with the old token: an old accept would cover such a node whatever its key
    material, and the token would change between a cached and a fresh decode in any case.
  - A store migration rewriting `key` tokens: the new token needs the key material, which only a decode gives; and the
    test account has no unverified node (P27).
  - A new part bit or token prefix (`key2:`): a store change for no gain; an old token simply no longer matches.
- **Consequences:**
  - An accepted `key` failure is asked again after a key swap under the same signer; X18 shows it with the fake's
    `--rekey`. A refused folder's key covers what is created in it (D132), so a swapped folder key stops new entries
    again until accepted.
  - A move of an anonymous node changes its digest (the fork writes a new passphrase signature and signature email);
    its `key` part then most likely verifies, since the move signs it anew, so the accept is no longer needed; if it
    still fails, it asks again. A move of a node that is not anonymous, a rename or a new revision keeps the digest.
  - (M7.0.7b) A write whose node's key material changed is refused or retried once; a write into a folder this device
    made is not checked until the folder's echo or next listing gives its key material. (M7.0.7c) An accept made after a
    swap sends the writes its node refused; an entry refused by a node that later verifies again, with no accept,
    stays parked until `queue retry`, a change or the next mount. The state
    database is at schema 7: an older PdMount refuses it (`reset --keep-login`), as with every migration.
  - Accepts of `key` given before D146 ask again once, at the node's next decode; none exist on the test account (no
    unverified node, P27).
  - The fork's digest is computed from the response as sent: a server that re-encodes the same key material (other
    armor line breaks, for example) asks again too. Acceptable: it fails toward asking.
  - Tests: `a_key_digest_follows_the_key_material` (lib, including the old form), the adapter's
    `the_key_digest_follows_the_key_material_digest`, the fake's `a_rekey_changes_the_key_digest_and_nothing_else`,
    the engine's `an_accept_of_a_key_failure_holds_for_its_key_material` and
    `an_accept_of_the_old_key_form_asks_again_once`; X18's rekey step. M7.0.7b: the fake's
    `writes_expecting_old_key_material_fail_before_anything_is_written`, the adapter's
    `a_changed_key_material_is_read_again_and_reported`, the engine's
    `a_quiet_key_swap_of_an_accepted_folder_refuses_the_next_create_in_it` (EACCES, parked, WARN, the notification's
    count) and `a_quiet_key_swap_of_a_verified_folder_is_taken_over_and_the_write_tried_again` (retry once, the
    echo, the store), the core's `a_node_whose_accept_stops_covering_it_counts_again`,
    `what_an_accept_no_longer_covers_is_named` and `migration_0007_keeps_remote_rows_without_key_material`; X18's quiet
    rekey step (`fake unverified --rekey --quiet`). M7.0.7c: the journal's
    `an_accept_retries_only_the_entries_its_node_refused`, the engine's
    `an_accept_retries_the_writes_its_node_refused_and_no_other` (also: the `fsync` after the accept's retry gets no
    EACCES, after `queue retry` alone it does) and the quiet-swap test above with the accept alone,
    the daemon's `the_notification_gives_the_count_and_the_command_never_names` (the new text) and the accept's line
    of retried changes; X18's quiet-swap step without `queue retry`.
- **Known gaps (recommendation by claude):**
  - *The `content` token covers the link and the active revision id only* (D144; review finding 4): a server that
    rewrites a revision's extended attributes (mtime, size, digests) under the same revision id, with a signature that
    fails the same way, keeps a `content` accept. The content itself stays checked against the manifest (P2, P17); what
    such a server could change unseen is the metadata the extended attributes carry. No fix chosen (user,
    2026-12-15). A fix would need a digest of the revision's extended attributes as sent, from the fork (a P27
    amendment like M7.0.6a's).
- **Refs:** D132 (its first known gap), D134, D144; `docs/sdk-patches.md` P27 ("Amended again (M7.0.6a)");
  docs/design/03-architecture.md §3, docs/design/06-read-path.md §6.3, docs/design/13-storage.md §13.2, docs/design/15-testing-strategy.md §15.1 (fake), §15.3 (X18), docs/design/appendix-a-error-mapping.md; `docs/user-guide.md`; `docs/plans/m7.md`, M7.0.6, M7.0.7;
  `docs/sdk-patches.md` P27 ("Amended a third time (M7.0.7a)").
