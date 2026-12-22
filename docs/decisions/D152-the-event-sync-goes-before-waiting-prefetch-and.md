# D152 — Background turns: the event sync goes before guesses, a turn is taken only for a request and never covers a download, and pins and local-only files list one block page per turn
- **Status:** accepted (user, 2026-12-19; the pins' turns 2026-12-22)
- **Decided by:** claude (choices of the user marked below, 2026-12-19 to 2026-12-21)
- **Date:** 2026-12-19; consolidated 2026-12-22
- **Context:** the session's gate (D027, D110) gives background work one turn at a time, 500 ms apart. The event sync
  and all guesses shared one queue: after an `rm -rf` of a repository, about 216 prefetch tasks, all for cached files,
  held a poll back for 108 s, against D037's bound of `poll_interval` + 10 s (`docs/reports/ci3-second-waits.md`).
  Small-file prefetch, thumbnails and the pending markers' reader also downloaded, or waited for a download permit, in
  their turn, so a hanging download could hold every tree's event sync for up to about 25 min (computed). Pins and
  local-only files did the opposite: their block pages were listed by the downloads, unpaced, 13 back to back for 1
  GiB.
- **Decision:**
  - **No turn without a request** (user). Prefetch checks before the wait and right before its turn starts whether it
    still needs one; not at each user request that sends it back to wait, as the check may read the store.
  - **The event sync's steps go before waiting guesses** (user; Photos' event pass too, with its search of the
    timeline, since the pass reads no further event until that ends). First come, first served within each kind; no
    rate goes up. Turns with a time limit queue with the event sync's steps, in the order asked.
  - **A turn covers metadata requests only,** never a download or the wait for a download permit, and work that holds
    a permit never waits for a turn. So the two cannot wait for each other. After the turn (user, 2026-12-20):
    - small-file prefetch waits until no user request is in flight, then downloads (D027 amended);
    - thumbnails: the URLs in the turn, then the wait for the prefetch slot;
    - pending markers: the block after the turn, one marker at a time over the session, with a permit of its own, so
      that hanging ones cannot take all block permits, nor wait behind pins.
  - **A read raises a queued prefetch download:** a user's read to interactive, a scan read to the scan class; each
    opened directory can now have one queued for the one prefetch permit.
  - **A thumbnail URL the storage refuses is no permanent failure:** its token may have expired during the wait.
  - **Pins and local-only files' content (D151): every metadata request in a turn, at most one block page each**
    (user, 2026-12-20), the manifest's walk included; no turn when the download would ask for nothing. A URL counts as
    fresh for 8 of its 10 min (user): the rest is left for the wait for the slot.
  - **Under user load** the turns before a file's first download wait for a gap in user requests, as between files;
    once its downloads have started, a turn waits at most 2 s and goes before the guesses (user, 2026-12-21): a pin
    downloads during user requests (D110, Q12) and would otherwise stop at every page.
- **Alternatives:**
  - Only the turn check, or only the order: a tree opened for the first time still holds up remote changes; or turns
    are still spent on nothing.
  - One prefetch task for all directories: other guesses still queue before the sync.
  - Limited turns behind the guesses: they would go ahead without a turn more often (tested).
  - A share of turns for guesses during a backlog: delays remote changes to speed up guesses.
  - Prefetch that downloads right after its turn, as pins do: starts downloads during a user's request (user: no).
  - A thumbnail batch that takes the slot first, then its turn: holds the only prefetch slot behind all guesses (user:
    no). The markers' reader left as a known gap (user: no).
  - Prefetch that looks for user requests again once it has the slot: the cache's downloads would have to know the
    gate; a user's read is served by the raise instead.
  - The manifest's walk in one turn: a burst. Block 1 downloaded beside the walk: it would hold the slot while waiting
    for turns.
  - A download that refuses to list and sends its caller back for a turn: users' reads join these downloads.
  - The full 10 min: a URL could expire during the wait for the slot.
  - 2 s for the turns before the first download too: every pinned file's walk would go between user requests.
- **Consequences:**
  - A step of the sync waits for the steps before it and at most one turn under way, or a limited turn asked for
    earlier. While a backlog lasts, guesses get only the gaps: only a stream that brings changes faster than they are
    applied would hold them back for good (inference).
  - A search of the whole Photos timeline holds guesses back about 50 s for 50 000 photos (computed), at most every 5
    min. A stop's trashing of the pending marker can run out of its grace behind a backlog; the next mount does it.
  - Prefetch no longer renews cached blocks' age: small files listed but not read are evicted earlier.
  - A 1 GiB pin takes 13 turns, about 6 s, before its first download.
- **Known gaps:**
  - Listed outside a turn, by the download: a URL that ages past 10 min during its wait (for a pin or local-only file,
    over 2 min in the slot's queue) or that the storage refuses, and the further pages of a prefetched file above 20
    blocks (only with a raised `prefetch_small_files`).
  - A download raised to the scan class waits behind a hanging scan download, also when the prefetch permit is free
    (inference). A hanging download still holds the prefetch slot, or the markers' permit.
  - Two readaheads, a prefetch, a scan and a marker download together leave a user's read waiting for one of the
    client's 5 block permits (from the code, not measured).
- **Refs:** D027, D060, D110, D111, D115 (amended); D033, D037, D076, D113, D119, D120, D135, D151;
  `crates/pdmount-core/src/gate.rs`, `engine/{prefetch,pins,ignore,marker}.rs`,
  `crates/pdmount-backend/src/block_lists.rs`.
  - Merged from: D152 (claude, 2026-12-19, accepted by user 2026-12-19: both fixes, Photos), D153 (user, 2026-12-20:
    the rule and the three downloads; details by claude), D155 (claude, 2026-12-20, accepted by user 2026-12-22; task
    and scope by user 2026-12-20, the 8 min and the 2 s by user 2026-12-21).
- **Specified in:** docs/design/05-low-latency.md §5.3, docs/design/06-read-path.md §6.1, §6.4,
  docs/design/07-write-path.md §7.7, docs/design/09-sync-engine.md §9.4, docs/design/14-cli-socket-operations.md
  §14.4.9, §14.5.4–§14.5.6.
