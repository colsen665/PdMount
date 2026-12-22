# D152 — The event sync goes before waiting prefetch, and prefetch takes a turn only for a request
- **Status:** accepted; amended by D153 (no download and no wait for a download permit in a turn: the open limit is closed)
- **Decided by:** claude
- **Date:** 2026-12-19
- **Context:** CI.3 (`docs/reports/ci3-second-waits.md`) measured a device that applied 29 pages of events in 322 s, one
  poll after 108 s, against D037's bound of `poll_interval` + 10 s. The event sync's steps and all guesses shared the
  gate's one queue (D110), and every opened directory's prefetch task takes a turn of 500 ms per small file. An `rm -rf`
  of a repository queued about 216 such tasks. All of their files were already in the block cache: prefetch took its
  turn before it looked. D120's patience limits the wait for user requests, not for the queue. Photos polls its volume
  itself (D113), with plain turns, so its changes waited in the same way (from the code, not measured).
- **Decision:**
  - **No turn without a request.** Small-file prefetch takes a turn only if the node is still there with the same link
    and revision as its content, and its block list or a block is not here. Listing prefetch takes one only for a
    folder that is there and not listed; a listed one does not count towards the 32 listings, and the walk goes on
    below it. Both are checked once before the wait and once right before the turn would start (`Gate::background_if`),
    not at each user request that sends a guess back to wait: the check may read the store. A guess not needed any more
    leaves without spending the spacing.
  - **The event sync's steps go first.** Guesses wait in a queue of their own, and only its front queues for the next
    start, where the steps of the event sync queue directly. The front guess gives way while a step waits there and
    keeps its place. Within each kind the order is first come, first served. Spacing (500 ms), one turn at a time and
    the patience of 2 s are unchanged; no request rate goes up (D027, D033).
  - **Photos' event pass too:** its polls, the node reads of changed and new photos, and the search for new photos in
    the timeline, all pages of it. The pass reads no further event until that search ends, so a search behind the
    guesses would hold up every later change. The whole timeline read (also one a `refresh` starts), names, thumbnails
    and `signatures check` stay guesses.
  - **A turn with a time limit** (`background_within`: scan reads on their own gate; in Photos, the first timeline read
    and a name batch a user waits for) queues for the next start as before, not behind the guesses, and does not give
    way. When its limit passes it goes ahead without a turn, or, if it is next, before the spacing ends, so a longer
    wait would mean more requests beside the turns.
  - **Turn before download permit.** A Photos thumbnail batch takes its turn, then the prefetch download slot, then
    gives the turn back; it took the slot first. Small-file prefetch asks for that slot in its turn, so the two could
    wait for each other for good, and every tree's background work with them (found in this change's deadlock analysis,
    reproduced by a test; the fault is older than this change). The wait for the slot can outlast the spacing, so the
    next turn starts 500 ms after the batch's request, not after its turn's start (`Turn::end_at_request`). [Since D153:
    the batch asks for its URLs in the turn and waits for the slot after it; `Turn::end_at_request` is gone.]
- **Alternatives:**
  - Only the first fix: prefetch that does need requests (a large tree opened for the first time) would still hold up
    remote changes by its whole queue.
  - Only the second: the gate would still spend turns on nothing, and pins, refresh and listings wait behind them.
  - One prefetch task for all directories: bounds the delay to a turn or two, but changes the order in which opened
    directories are fetched, and other guesses (pins, Photos, a refresh) still queue before the sync.
  - `background_within` as a plain turn behind the guesses: with a sync's steps following each other, the front guess
    gives way throughout and the limited turn always goes ahead without one, up to one more request per 2 s (tested).
  - A share of turns for guesses during a backlog: delays remote changes to speed up guesses; nothing found needs it.
  - A thumbnail batch that checks for user requests again once it has the slot, and starts over if there is one: each
    try would hold the turn behind the slot's queue again, and every tree's event sync with it, to spare users one
    metadata request.
- **Consequences:**
  - A step of an event sync waits for the steps asked for before it and at most one turn under way, or a limited turn
    asked for earlier.
  - While a backlog of events lasts, guesses start only in the gaps between two steps: prefetch, pins' block lists,
    refresh listings, `signatures check`, the pending markers, Photos' timeline, names and thumbnails. Nothing the event
    sync waits for needs a guess's turn, and a pass ends once the stream is read, after which the gate is free until the
    next poll. Only a stream that for good brings changes faster than the sync applies them (about two changed, listed
    folders per second) would hold them back for good; a refresh owed then stays owed, and no cursor is stored
    (inference).
  - A search of the whole Photos timeline holds the guesses back for a turn per 500 photos, about 50 s for 50 000
    (except in gaps between two pages), at most once in 5 min after the last one ended (D119), and only when a new photo
    is not on the first page; an engine's event sync takes turns with it (computed, not measured).
  - The connectivity probe waits for its turn only while offline, when the pollers wait too, so it is not held back.
  - A stop's trashing of this device's pending marker can run out of its grace behind a backlog; the next mount does it,
    as before.
  - Prefetch no longer touches cached blocks. They are not read from disk into RAM, so the first read of such a file
    comes from the disk cache (under 5 ms by §5.7's budget). Opening a directory no longer renews their age in the
    cache's LRU, so small files that are listed but not read are evicted earlier than before. A damaged cached block is
    found by the read, not by prefetch.
  - A Photos `refresh` reads the whole timeline in the event pass, with a guess's turns. Behind many waiting guesses
    each page waits for all of them, and no Photos event is read until the read ends. Nothing is lost: the cursor is
    taken before the read (inference).
  - **Open limit: two guesses wait for a download in their turn,** and every event sync waits with them. Small-file
    prefetch, as before this change, takes the prefetch slot and downloads its file in its turn. A thumbnail batch now
    waits for that slot in its turn. Each waits for the downloads queued before it there (a pin's block, blocks of
    local-only files that any tree fetches, D151, a thumbnail batch's downloads), then for one of the 5 permits of all
    downloads. Computed, not measured: 3.5 s per 4 MiB block at 10 Mbit/s, minutes on a very slow line, up to about
    25 min for a download that hangs (5 attempts of 300 s). D037's bound does not hold then. Downloading after the
    turn, as pins do, would end this and make the order of turn and slot simple again, but prefetch would then download
    during a user's request, against D027. A task of its own (user, 2026-12-20). [Closed by D153. A third one was missing
    here: the pending markers' reader downloaded a marker's block in its turn.]
  - A user's request that starts while a thumbnail batch waits for the slot does not stop the batch's URL request. [Since
    D153 the request comes before that wait.]
- **Refs:** docs/reports/ci3-second-waits.md; D027, D033, D037, D110 (amended; D120's gate), D111, D113, D115, D119,
  D151; `crates/pdmount-core/src/gate.rs`, `crates/pdmount-core/src/engine/prefetch.rs`,
  `crates/pdmount-core/src/photos/{sync,thumbnails}.rs`. Accepted by user 2026-12-19 (both fixes; Photos).
- **Specified in:** docs/design/05-low-latency.md §5.3, docs/design/06-read-path.md §6.4 ("Per session"),
  docs/design/09-sync-engine.md §9.4, docs/design/14-cli-socket-operations.md §14.5.4–14.5.6.
