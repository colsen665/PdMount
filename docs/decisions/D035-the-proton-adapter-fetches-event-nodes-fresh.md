# D035 — The Proton adapter fetches event nodes fresh, bypassing the SDK's entity cache
- **Status:** accepted
  Accepted by user 2026-10-21 (as amended: batched, P13).
- **Decided by:** claude
- **Date:** 2026-10-20
- **Context:** The real-account check of M2.10 showed `get_nodes` returning a file's previous revision a few seconds after
  PdMount committed a new one. The adapter used the SDK's `enumerate_nodes`, which answers from the SDK's entity cache;
  revision commits and other devices' changes do not update that cache (docs/design/02-background-findings.md F14). Own revisions therefore cost a
  listing each (not recognized as echoes), and, worse, another device's change to a node in that cache would match the
  tree's stale remote state and be skipped as an echo. The fake has no such cache, so the tests could not show it.
- **Decision:** `get_nodes` calls the fork's `get_nodes_uncached` (P13, amended 2026-10-21): it evicts the links' cache
  entries and fetches them again from the API with one `get_details` request per 50 links, one batch after the other, as
  the C# SDK's batch loader does (the JS SDK sends up to 100). The fresh nodes also refresh the cache for later SDK calls.
- **Amendment (2026-10-21):** the first version called `get_node_uncached` once per link: one request per node, 437
  during the calibration slice, most of them for our own creations. A check against the official SDK's operational
  requirements (`cs/README.md:38-47`: caching, event-based sync, parallelism limits, backoff) found no rule broken (the
  calls follow events, run one at a time and go through P12's backoff; evicting an entry an event names is what the JS
  SDK does, which marks it stale, `cs/client/js/src/internal/nodes/events.ts:31-46`), but the requirement to match the
  SDK's safety guarantees covers request volume, and both official SDKs batch these requests. The user asked for the
  batched patch before the real-account matrix.
- **Alternatives:**
  - `get_node_uncached` per link (the first version): correct, but one request per node.
  - `NodeBatchLoader` (50 links per call): it decrypts with the parent folder key from the secret cache (degraded when
    that is missing) and leaves the stale cache entries in place for later SDK calls.
  - Fetch lazily, when a node is next read, as the JS SDK does: a mount must know at once whether a change touches its
    tree.
  - Keep `enumerate_nodes`: misses other devices' changes.
- **Consequences:**
  - One API request per 50 changed nodes that the tree knows or that are in a listed directory, per page (30 s).
  - Not yet measured on the real account: the batched requests have only offline tests in the fork; the real-account
    matrix exercises them.
  - Verified on the real account: an overwrite's event is an echo again (no listing). Event kinds seen there: Create for
    new nodes, UpdateMetadata for a new revision, UpdateContent for a rename and for a trash (docs/design/09-sync-engine.md §9.3).
  - The journal's conflict check (`same_content`) reads fresh state as well.
- **Refs:** docs/design/02-background-findings.md F14, docs/design/09-sync-engine.md §9.3; docs/sdk-patches.md P13; crates/pdmount-backend/src/proton.rs (`get_nodes`); D033, D034.
