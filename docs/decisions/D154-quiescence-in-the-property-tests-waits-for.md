# D154 — Quiescence in the property tests waits for background listings and refreshes
- **Status:** accepted (user, 2026-12-22)
- **Decided by:** claude
- **Date:** 2026-12-20; consolidated 2026-12-22
- **Context:** `concurrent_regression_cases` failed under load (53 of 320 runs with 24 processes at once; 0 of 320
  after the change): one core lacked a node the drive had. The unlink of a local node that hid a remote one asks for a
  background listing, and `Engine::drain` waits for the journal's entries only, so the check could run before the
  listing was applied. The same gap existed for a refresh, which `sync_events` starts and does not wait for. A test
  defect: the listing always came a few milliseconds later.
- **Decision:**
  - The journal counts background listings from the request until they end, fail or are aborted: those of the relist
    queue, a merged folder's (D016) and that of a folder that received a node moved remotely.
  - Quiescence waits in each round until neither device has a background listing queued or running, nor a refresh
    under way or owed, and counts a round as idle only then.
  - Prefetch's listings are not counted: they list only folders never listed, which any lookup lists itself.
  - Two tests hold a listing and a refresh back and check that quiescence waits for each. Their engines have no event
    task of their own, so the app's change arrives where the test intends; the replays and the property test keep
    theirs, so a device's start can still meet a case's first steps.
- **Alternatives:**
  - `drain` waits for listings too: `sync` and `unmount --wait` would wait for listings that upload nothing, and one
    that keeps failing would hold them to their timeout.
  - Waiting until the store's relist set is empty: a failed listing keeps its folder there until the next start, and
    the other two kinds are not in it.
  - Waiting for the first event pass in every replay: removes the start meeting the first steps from what they test.
  - More rounds, or a pause before the checks: makes the failure rarer, not impossible.
- **Consequences:** product behaviour does not change (one counter). A listing or refresh that never ends fails the
  tests after 30 s.
- **Known gap** (inferred, not reproduced; user, 2026-12-20: recorded, not fixed): `keep_remote` (`engine/journal.rs`)
  marks its step done before it lists the parent folder, so a round that fits inside that listing can end too early.
  Counting that listing would close it.
- **Refs:** D016, D046, D054, D069; `crates/pdmount-core/src/engine/background.rs` (`CountedListing`),
  `crates/pdmount-core/src/engine/proptests.rs`.
- **Specified in:** docs/design/10-multi-device-conflicts.md §10.6, docs/design/15-testing-strategy.md §15.1.2.
