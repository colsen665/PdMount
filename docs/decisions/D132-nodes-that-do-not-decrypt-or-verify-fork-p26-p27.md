# D132 — Nodes that do not decrypt or verify (fork P26, P27, M6.0.6): a listing names its degraded children apart; a known one keeps its entry, an unknown one is not shown, and a folder deleted locally whose remote copy holds one is kept; a node whose signatures do not verify is found when decoded, kept in a `signatures` table (schema 5) with a digest per failed part, and refused (EACCES for opening, changing, renaming, moving, deleting; nothing created or moved into a folder whose key failed) in My Files, Photos and own test roots until `pdmount signatures accept <id>`, only reported in shares (`signatures = "refuse" | "warn"` per root); `signatures list`, `signatures check`, a notification per tree at most every 10 min, a `status` line
- **Status:** accepted; amended by D144 (the part `content`) and D146 (the `key` token bound to the key material)
- **Decided by:** user
- **Date:** 2026-11-19; consolidated 2026-11-20
- **Context:** Parity finding R1 (`docs/sdk-parity.md`): a node that failed to decrypt by itself (its passphrase, key,
  name, hash key or content key) was an error in the SDK's converter, so one such child failed the listing of its whole
  folder, and every event page and refresh that named it (D130 covered only a node under an undecryptable parent). The
  fork's P26 (M6.0.4.9) returns such a node degraded in folder listings, the trash listing and P13's batch, as the
  official SDKs do. PdMount's adapter then dropped degraded children from a listing, and the engine takes a known child
  missing from a listing for one removed remotely: it would delete the local entry (or, with local changes inside,
  upload it again), and the trash pre-check of a folder deleted locally would not see the child.
  Parity finding R8: the fork's P27 (M6.0.4.10) keeps signature verification failures of a node's name, key and content
  key on the node, as the official SDKs do, where before nothing reported them. PdMount needed to choose what to do
  with such a node; the official clients show it with a warning and still open it. The first proposal did the same and
  only logged it; the user chose instead to make such nodes visible and, on the user's own volumes, refused until
  accepted, of three options (only a mount flag `--accept-invalid-signatures`; commands `list`, `accept` and `delete`;
  a mode per root with `list` and `accept`): the third, without `delete`, and added `check`. M6.0.6 built it.
- **Decision:**
  - **Degraded nodes:** a listing names the children that do not decrypt apart (`list_children_checked`); a known one
    keeps its entry as it was, an unknown one is not shown, and a folder deleted locally that holds one is kept
    (`LocalDeleteRemoteChildren`).
  - **Unverified signatures, mode per root:** `signatures = "refuse" | "warn"`, `refuse` by default for My Files, Photos
    and a `test` root on the user's own volume (the signer is the user, with keys unlocked by the user's own password),
    `warn` for shared roots and a `test` root on another user's volume (other members' keys come from the server, and
    former members' deleted keys make harmless failures likely).
  - Found whenever the adapter decodes a node; kept in the tree's store with the claimed signer, the failed parts, a
    digest per part and the first-seen time; logged at WARN once per node and process.
  - A refused node is listed and `stat` works; opening, renaming, moving and deleting it, and changing its mode, size or
    mtime answer EACCES. Hiding it would make `rsync --delete` from the mount remove it from a backup. Renames and moves
    are refused because PdMount signs a name it changes with the user's key, which would make a name nobody could verify
    look valid to every client. Nothing is created in, moved into or renamed within a folder whose key did not verify,
    since what is written there is encrypted to a key not proven to be the owner's.
  - `pdmount signatures list`, `accept <id>` (this device and profile, while every failed part's token is accepted) and
    `check [<path>]` (added by the user: lists every folder through the tree's own listings, paced as a refresh). No
    `delete`: after an accept, `rm` works.
  - Reported by a desktop notification per tree at most every 10 minutes with a count and the command, never node names
    (unverified remote text), and a `status` line.
  - The digest covers what PdMount sees of what each signature covers (the name; the link for the key and the content
    key): the SDK does not give the signed packets or the signatures, so this is what an accept can be bound to without a
    fork change. Ids are the first 8 hex digits of the link's BLAKE3 hash: stable across remounts and trees, short to
    type. [Since D144: the part `content-key` is `content`, a file's active revision whose extended attributes did not
    verify, its digest over the link and the revision id; `key` also covers the content key and a folder's extended
    attributes. Since D146: the `key` token also covers the node's key material.]
- **Alternatives:**
  - Keep dropping degraded children: a node that stops decrypting would be deleted locally at the next listing.
  - A `degraded` flag on `RemoteNode`: every consumer of a listing would have to filter it; a separate list keeps the
    readable children as they were.
  - Show an unknown degraded child under a placeholder name: no name hash or size to build a stable entry from, and
    nothing could be read from it.
  - Show and read every unverified node with a WARN only, as the official clients (the first proposal): not what the
    user chose for the user's own volumes, where the signer is the user; it stays the `warn` mode of shares.
  - Hide a refused node, or answer EIO: `rsync --delete` from the mount would remove it from a backup, and a key lookup
    that fails for a while would hide the author's files.
  - Only a mount flag `--accept-invalid-signatures`, or a `delete` command: not chosen by the user; a delete by id acts
    on the server without the file being looked at.
  - A `user.pdmount.*` xattr per node: more surface; `signatures list` names them.
  - A digest over the signatures themselves: needs a fork change to expose them; the name and signer cover the cases an
    accept should not survive.
  - One digest for all parts, accepted only when equal: PdMount's own rename of an accepted node would ask again.
  - Numeric ids per tree: they collide across trees and change with a reset.
  - `check` over the backend without the tree: it would find nodes the tree does not place, with nowhere to show them
    and nothing to refuse.
- **Consequences:**
  - A child that stops decrypting stays visible with its last known name and attributes; reading it fails at the block
    level as before. One that never decrypted is invisible on this device, as before P26.
  - A folder holding a degraded child cannot be deleted from this device (it comes back, with the conflict recorded).
  - Not covered: a create that finds its name taken looks for the occupant by name (`journal.rs`, the name is free
    again); a degraded occupant is not found, so the create is retried until the occupant is readable or gone.
  - A wrong verification rule in the fork would show as refused nodes in My Files and Photos, which `accept` recovers,
    and as warnings in shares; on the test account no node fails (0 of 3,720).
  - A server that swaps a node's key and its signature without changing the claimed signer is not asked about again
    after an accept; the content's own signatures (the manifest, P2, P17) still fail on read.
  - A store from before schema 5 has no found nodes until its nodes are decoded again (a listing, a refresh, `check`).
  - `check` makes every folder of the tree listed in memory and in the store, as browsing all of it would.
  - Tests: no scenario for degraded nodes (the fake marks a node degraded only in its own process, `set_degraded`); the
    fork's `a_listed_child_that_does_not_decrypt_is_degraded_and_the_listing_goes_on` and
    `a_fresh_link_that_does_not_decrypt_by_itself_is_degraded`, the tree's `a_degraded_child_stays_and_a_missing_one_goes`,
    the poller's `a_refresh_with_a_degraded_child_finishes_and_keeps_it` and the engine's
    `a_local_folder_delete_keeps_a_remote_child_that_does_not_decrypt`; the adapter's logging by
    `an_unverified_node_is_logged_once_and_shown`; the refusals, `list`, `accept` and `check` by X18 (`x18.sh`, with
    `pdmount fake unverified`).
- **Known gaps (accepted by the user, 2026-11-19; recommendation by claude):**
  - *An accept survives a later swap of the node's key or content key* that keeps the claimed signer: their digest
    covers the link and signer only. The content stays protected (a swapped content key fails the manifest, P2, P17,
    which the server cannot re-sign), so the exposure is the node's key, which children's names and keys are encrypted
    to. Recommendation: fix in M7, as a fork change that exposes a digest of the signed packets (a P27 amendment), with
    the upstream work; low priority while no node fails (0 of 3,720 on the test account). Fixed by D146 (M7.0.6;
    the writes bound to it too in M7.0.7b).
  - *A node seen only in an event of a folder never listed is found when the folder is listed.* No gap in protection:
    the node cannot be opened before its folder is listed, and that listing finds and refuses it; only `list`, `status`
    and the notification learn of it later. Recommendation: no fix.
  - *A full `check` lists every folder of the tree*, as browsing all of it would, and stays listed afterwards; on the
    real account it is a long-running test (D030). Recommendation: no fix; the pacing is a refresh's.
  - *If My Files' root folder fails, the whole mount is refused* (its `opendir`) until it is accepted; the CLI still
    works, so `signatures list` and `accept` recover it. Recommendation: no fix; one sentence in the user guide's
    section when it is next edited.
- **Refs:** docs/design/03-architecture.md §3, docs/design/06-read-path.md §6.3, docs/design/08-namespace-operations.md §8, docs/design/09-sync-engine.md §9.2, docs/design/13-storage.md §13.2, docs/design/14-cli-socket-operations.md §14.2, docs/design/appendix-a-error-mapping.md, docs/design/appendix-b-configuration.md, docs/design/15-testing-strategy.md §15.3 (X18); docs/sdk-patches.md P26,
  P27; docs/sdk-parity.md R1, R8; docs/user-guide.md; D027, D030, D110, D113 (D119), D130, D139;
  `Backend::list_children_checked` (`Listing`), `Engine::list_now`, `Engine::list`, `notify::clean_name`.
  - Merged from: D132 (claude, 2026-11-19, accepted by user 2026-11-19; the handling of unverified signatures amended
    by the user 2026-11-19, `check` added by the user), D134 (claude, 2026-11-19, accepted by user 2026-11-19, with its
    known gaps).
- **Specified in:** docs/design/06-read-path.md §6.3.2 (found, mode per root, refusals, accept, ids), §6.3.4 (reports, `signatures check`),
  docs/design/09-sync-engine.md §9.2 (degraded children in listings), docs/design/03-architecture.md §3.2 (`list_children_checked`), docs/design/08-namespace-operations.md §8.4 (trash pre-check), docs/design/13-storage.md §13.2 (`signatures`
  table), App. A, App. B (`signatures`).
