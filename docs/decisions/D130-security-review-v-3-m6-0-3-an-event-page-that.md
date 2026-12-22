# D130 — Security review V-3 (M6.0.3): an event page that every tree fails with a non-transient error is given up at its third failure, every tree of the volume refreshing from a fresh cursor; in the fork's P13 batch a node under an undecryptable parent is degraded, not a failure of the batch
- **Status:** accepted (user, 2026-11-19)
- **Decided by:** claude, accepted by user
- **Date:** 2026-11-18
- **Context:** The M6.0.3 security review (V-3, `docs/security/2026-11-18-review/verification.md`) found that one node
  whose parent folder cannot be decrypted failed the whole P13 batch (`get_fresh_nodes_metadata` resolved each link's
  parent key with `?`), so `get_nodes` failed for every link of the request. The poller retried a page that every tree
  failed with back-off and without limit (§9.2), and the stored cursor stayed before the page, so the tree stopped
  following remote changes for good, across restarts. A share member can cause this with a client of their own; it also
  happens without malice whenever a known node's parent becomes undecryptable. The user chose the proposed fix on
  2026-11-18.
- **Decision:**
  - **Fork (P13 amended):** a link whose parent key cannot be had because the parent, or a folder above it, does not
    decrypt is returned degraded ("Parent folder key is degraded") and the batch goes on; PdMount sees it as
    `NodeLookup::Degraded` (D113). A failed request or an API error still fails the call. The two are told apart by type
    (`UndecryptableNodeError`), not by message text.
  - **Poller:** a page that every tree fails to read or apply is counted by its cursor when the error is the page's
    (`BackendError::is_permanent`). At the third such failure the pass logs a warning naming the volume, takes a fresh
    cursor, refreshes every tree of the volume from it (§9.4) and goes on, as for a server's `refresh`. Transport
    failures, 429 and 5xx (`Transient`, `RateLimited`), `Offline`, `Unauthorized` and errors that are not the backend's
    neither count nor reset the count.
- **Alternatives:**
  - Skip only the failing page (cursor to its `next`) and refresh the trees: the same refresh, but a later page that names
    the same node fails three more times; a fresh cursor skips them all.
  - Give up after the first failure: a page error that a second try would not see (a node read in the middle of a move)
    would cost a full refresh.
  - Count transient failures too, or let them reset the count: either refreshes during an outage, or lets a broken page
    that alternates with 5xx answers stay for ever.
  - The fork fix alone: other page errors (a node that fails to decrypt by itself, R1's remainder) would still stall.
- **Consequences:**
  - A broken page costs three polls (about a minute and a half at 30 s) and a refresh of every tree of its volume; the
    changes between the old and the fresh cursor reach the trees through the refresh's listings. The cursor is stored
    once the refresh succeeds, so a restart before that meets the page again.
  - A folder listing with a child that fails to decrypt still fails through `NodeBatchLoader` (upstream code), and so does
    a refresh that lists it; that is `docs/sdk-parity.md` R1's remainder (P26), not covered here.
  - Tested by the fork's `a_link_under_a_degraded_parent_is_degraded_and_the_batch_goes_on`, the poller's
    `a_page_that_keeps_failing_is_given_up_for_a_refresh` and `transient_failures_do_not_give_a_page_up`, and E1's live
    step with `pdmount fake fault broken-nodes`.
- **Refs:** docs/design/09-sync-engine.md §9.2, §9.4; docs/sdk-patches.md P13; docs/sdk-parity.md R1; D034, D035, D110, D113.
