# D154 — Quiescence in the property tests waits for background listings
- **Status:** accepted (user, 2026-12-22)
- **Decided by:** claude
- **Date:** 2026-12-20
- **Context:** `concurrent_regression_cases` failed under load (first seen 2026-11-12): 53 of 320 runs, 24 processes
  at once, each running only this test, where core B showed `[]` and the drive `/a`. The failing replays are
  D069's case (B unlinks the local `/a` that hid the app's `/a`, then restarts) and the case after D046's (A unlinks the
  local file `/d` that hid B's folder). In both, the unlink asks for a listing of the root in the background; after a
  restart, `start_tasks` asks for it again from the store. The tests' `Fleet::quiesce` ended when both journals had
  nothing pending and the drive's change log stood still, but `Engine::drain` waits for the journal's entries only and the journal's
  counts do not include listings. Logs of failing runs show quiescence ending before that listing started or applied;
  the listing then succeeded and B showed `/a` a few milliseconds later. A test defect, not a product one: no run
  showed a device that kept a tree without a node the drive has. A review found the same gap for a refresh
  (docs/design/09-sync-engine.md §9.4), which `sync_events` starts and does not wait for: a change from before the
  refresh's cursor reaches the device only through the refresh's listings. A refresh listing under way holds a
  background turn, which the next event sync waits for; the gap is before the refresh's first turn and between its
  turns (seen while writing the test: holding that listing at the fake made the check hang, not end early).
- **Decision:**
  - The journal counts background listings, from the request until the listing ends, fails or is aborted: those of the
    relist queue (counted under the queue's lock when the executor takes them, so no moment shows one neither queued nor
    running), a merged folder's (D016) and a folder's that received a node moved remotely (§10.5). Each spawned task holds
    an `engine::CountedListing`, whose drop ends the count.
  - Not counted: prefetch's listings (docs/design/05-low-latency.md §5.3). They list only folders never listed, which
    any lookup, the tests' tree walk included, lists itself, so they cannot hide a node from a check; the property tests
    open no directory and never start them.
  - The property tests' quiescence waits, in each round after the drains, until neither device has a background listing
    queued or running (`Journal::listings_idle`, test builds only) nor a refresh under way or owed
    (`Engine::events_refreshing`), and counts a round as idle only if both hold.
  - `quiet_waits_for_a_listing_in_the_background` holds B's relist listing at the fake (`FakePoint::ListBeforeRead`) and
    releases it once quiescence waits for it. `quiet_waits_for_a_refresh` keeps a user's request in flight on B while
    B's poll is answered with a refresh, so the refresh waits for its first turn, and ends the request once quiescence
    waits for the refresh (about 6 s: B's sync waits the event sync's 2 s patience at each of its three turns). Both
    run a fleet whose engines have no event task of their own (`Fleet::with_events`, `start_background_polled`): they
    read the stream only when the test syncs them, after a first pass and its refresh (`Fleet::first_passes`), so the
    app's change reaches B where the test intends. With the event tasks, the listing test failed 4 of 600 runs at 24
    processes ("the listing after the unlink starts"), and 1 of 600 after waiting for the first pass: the poller's
    first `add` leaves a `Notify` permit, so a second pass follows the first at once, at any moment under load, and
    applied the app's `/a` before B created its own (that second pass is gone since M7.0.8). The replays and the property test keep their event tasks, so
    their start can still meet their first steps, as before.
  - How the tests fail without each part (checked): without the wait and the idle condition, or without the count, the
    listing test fails as the replays did ("names of core B against the fake", `[]` against `["/a"]`); without the wait
    alone, the held listing is never released, a round is never idle, and it fails with "no quiescence after 20 rounds".
    Without the refresh condition, the refresh test fails with `[]` against `["/x"]`.
  - Measured on the change, at the load above: 0 of 320 runs failed (53 of 320 before).
- **Alternatives:**
  - `drain` waits for background listings too: `sync` and `unmount --wait` would wait for listings that upload nothing,
    and a listing that keeps failing would hold them to their timeout.
  - The tests wait until the store's relist set is empty: a failed listing keeps its folder there until the next start,
    and the merged folder's and moved node's listings are not in it.
  - Counting prefetch's listings too: bookkeeping for listings that no check can observe.
  - Waiting for the first event pass in `Fleet::new`, for every replay and the property test: it would remove the start
    meeting a case's first steps from what they exercise, and the second pass that follows at once would still meet
    them (M7.0.8 removed that second pass).
  - More quiescence rounds, or a pause before the checks: it would make the failure rarer, not remove it.
- **Consequences:** product behaviour does not change: one counter under the relist queue's lock, raised and lowered per
  background listing. Listings started by a user's request or the event sync are awaited by their callers; the
  refresh's run in its own task, which the tests see through `events_refreshing`. A listing or refresh that never ends
  (a request that hangs) makes the tests' quiescence fail after 30 s instead of checking too early.
  - **Known gap (second review round, older than D154; inferred, not reproduced):** `keep_remote` (`engine/journal.rs`)
    marks its step done before it lists the parent folder, so in a local delete against a remote change the journal
    counts nothing while that listing runs, and a quiescence round that fits inside it can end before the kept node
    shows. Counting that listing too would close it (user, 2026-12-20: recorded, not fixed).
- **Refs:** D016, D046, D054, D069; `crates/pdmount-core/src/engine/{background,journal,listing}.rs`,
  `crates/pdmount-core/src/engine/journal/store.rs`, `crates/pdmount-core/src/engine/proptests.rs`.
- **Specified in:** docs/design/10-multi-device-conflicts.md §10.6, docs/design/15-testing-strategy.md §15.1.2.
