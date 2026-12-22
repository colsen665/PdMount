# D155 — Pins and local-only files ask for their block pages in background turns, one page a turn
- **Status:** accepted (user, 2026-12-22)
- **Decided by:** claude
- **Date:** 2026-12-20
- **Context:** D153 left pins and local-only files' content (D151) with their block pages outside the turn. Their turn
  covered `Backend::blocks` only, which on the Proton backend takes the sizes from the node, usually without a request.
  The pages with the storage URLs were then listed by the downloads, unpaced. So was the manifest: on a revision's first
  read the download's `verified` lists every other page in order, back to back (13 pages for a 1 GiB file). A target
  that expired behind slow downloads (10 min) was listed again by its download too. The user chose the task and its
  scope on 2026-12-20: every metadata request a pin or a local-only file's fetch makes runs inside a background turn of
  the session's gate, at most one block page per turn; the downloads stay outside any turn, in the prefetch slot,
  during user requests too (D120); no turn without a request. The review found that plain turns, which wait for a gap
  in user requests, stopped a pin under steady user reads at every page it listed (13 for 1 GiB, plus each page whose
  URLs passed 8 min), against D110's accepted consequence (Q12): a pin downloads during user requests and only between
  files waits for the foreground. The user chose on 2026-12-21 that a file's page turns, once its downloads have
  started, wait for users at most 2 s.
- **Decision:**
  - **`Backend::locate_block` is one step**, at most one block page: the block's own page when it was never listed, or
    when its target is older than the located TTL (8 min) and the manifest lacks no page (verified, or not after a
    failed verification); else
    the first page the manifest still lacks, however old the block's own target (listed again for its age first, it
    would keep a walk whose steps come more than 8 min apart from ending); once every hash is known, the manifest's
    verification in the same step. A listing of one page takes one step, as D153's prefetch and markers use it; one of `n` pages takes `n`,
    plus one when the block's own target is older than 8 min by the end of the walk. Verified hashes stay, so a page
    listed again after its TTL needs no new verification. Besides its page, a step may ask for the signer's keys (the
    verifying one) and, on the Proton backend while the block count is not known, for the node (`get_node`, for its
    claimed sizes); a step may also list nothing: a verification with the keys cached, or a page another listing
    brought meanwhile.
  - **`Backend::block_located`**, new, without a default body (as `locate_block`, so a wrapper cannot leave it out
    unnoticed): whether a download of the block would make no metadata request, answered without a request, a wait or a
    page lock. Forwarded by `ShareTree`, `Monitored`, `TimedBackend` (not timed or counted: no request) and `Deferred`
    (`false` without a session); implemented for Proton and the fake by `BlockLists::located`.
  - **Located** means: the manifest verified and the target listed less than 8 min ago, the 10 min TTL less a fifth. The
    fifth is left for the wait of the download for its slot after the check, so a target the check passed is still
    fresh when the download starts, unless that wait is longer (a slot held by a hanging download). `locate_block` lists
    the block's page again by the same 8 min once the manifest lacks no page, so a step after a `false` makes progress:
    a page, the verification, or nothing when another listing did it meanwhile.
  - **Pins and local-only files** (`Engine::located_layout`, `Engine::locate_paced`): a file without its layout takes
    turns (`Gate::background_if`, none when the layout is here) that each make one step for block 1; the turn whose step
    verifies the manifest also takes the layout, which then needs no listing even without claimed block sizes (on the
    Proton backend it still asks for the node and the listed revision's sizes, `listed_block_sizes`, a revision listing
    when the answer carries none). Before each block's download the task asks `block_located`: no turn if so, else
    turns of one step until it is. The turn ends before the download, which waits for the prefetch slot holding none
    (D153).
  - **Under user load** (user 2026-12-21; D110, Q12): the turns before a file's first download (its layout, the
    manifest's walk, the first missing block with a layout from the store) are guesses (`Gate::background_if`): they
    wait for a gap in user requests, as between files. Once a download of the file has started in this fetch, its later
    turns (pages listed again for their age, or a walk again after the block list was dropped as idle) wait for user
    requests at most 2 s (`STARTED_PATIENCE`, the event sync's `EVENT_PATIENCE`), then queue like the event sync's
    steps, ahead of the waiting guesses (`Gate::background_patient_if`: still no turn when the block became located
    meanwhile). The spacing stays; every request is still in a turn.
  - **Local-only files' content** downloads the revision's blocks of each staging block into the cache one after the
    other, each located right before its download, and then materializes the staging block from the cache. It used to
    let the materialization download them, all of a staging block's blocks after one check. Once its staging is
    dropped (the file deleted or replaced, and no longer known to the kernel), the fetch stops before the next block's
    turns and before its download, and a turn it waits for is not taken: as before, where the materialization stopped
    at the next staging block. Its materialization writes into its own staging only: a staging that replaced it (a
    new base) is fetched by the next fetch, in its turns, not by this one's materialization outside them.
  - Without a claimed count, a page shorter than asked for now marks the end of the listing, so the manifest asks for
    no page past it.
- **Alternatives:**
  - The manifest's walk in one turn (13 pages back to back for 1 GiB): one turn, but a burst of requests, against the
    goal of one page a turn.
  - Downloading block 1 beside the manifest's walk in turns: its bytes count only once the manifest verified, so the
    download would have to wait for turns, or hold the slot while waiting, against D153's lock order.
  - A download that refuses to list and sends the caller back for a turn: the block cache's downloads are shared with
    users' reads that join them, which would then fail or wait for a background turn while their own request holds the
    gate's foreground.
  - Checking with the full 10 min instead of 8: a target with seconds left would pass the check and expire during the
    wait for the slot, and the download would list it.
  - Plain turns (`background_if`) for every page of a started file: under a steady load of user reads the pin stops at
    every page it lists again, which D110 rejected for per-block waits ("would stop the pin under any load").
  - The 2 s patience for the turns before the first download too: the walk of every pinned file would then go between
    user requests, ahead of the waiting guesses, where D110 has a pin wait for the foreground between files.
- **Consequences:**
  - A 1 GiB pin (256 blocks of 4 MiB, 13 pages) takes 13 turns, at least 0.5 s apart (about 6 s from the first to the
    13th), before its first download; turn 13 also verifies the manifest and takes the layout. The 256 downloads follow,
    one at a time in the prefetch slot, with no turn while their targets are fresh. A block reached 8 min or more after
    its page's last listing takes one turn to list that page again. Before, the first download listed its page and the
    other 12 back to back beside it, and a later one listed its expired page itself. With a claimed count a pinned file
    of up to 20 blocks takes one turn, as before; without one the end shows only as a page shorter than 20, so a file of
    a multiple of 20 blocks takes one turn more, for the empty page past its end (two for exactly 20). With a layout
    from the store (after a restart) the manifest is not verified in the session: the first missing block takes the
    walk's turns before its download.
  - Requests: each page is listed once for the manifest, by a step instead of by the download, as before. A page is
    listed again, in a turn, each time one of its blocks is about to download 8 min or more after the page's last
    listing, where the download listed it again after 10 min. So each listing again comes at least 8 min after the one
    before, at the start of a block: a page whose last block starts `m` minutes after its first listing is listed again
    at most ⌊`m`/8⌋ times, and at least once when `m` ≥ 8 unless another listing (a user's read, a download's own
    refresh) listed it again in between (twice or more is possible once its blocks take over 16 min). Backend calls: one
    `locate_block` per step, so `n` for a file of `n` pages (one more for the empty page above, one more when the
    block's own target aged past 8 min by the end of the walk) plus one per listing again; the page listings moved into
    them from the downloads. The layout's `blocks` call stays one per file.
  - Under a steady load of user reads a started file's page turns come about 2 s after they are needed, a turn each,
    so such a pin finishes during the load; its turns go ahead of the waiting guesses, as the event sync's do (D152),
    and no rate goes up: the spacing is the gate's, and a file needs no more turns than without the load.
  - Left to the download: a target that ages past its 10 min during a wait for the slot longer than 2 min, and a
    target the storage refuses as expired, which the SDK's downloader refreshes with a one-block listing (P2). A server
    that answers fewer blocks than asked for can make one step list two pages (`BlockLists::target`'s follow-up),
    and with a count makes the walk take a step per answer: more than `n` steps for `n` pages (about `2n` for a
    server that answers 10).
  - D153's small-file prefetch and the markers' reader use the same step: for them nothing changes but the 8 min,
    which lists a page between 8 and 10 min old again in their turn instead of using it.
  - Local-only base blocks go into the block cache before the staging, as before through the materialization.
  - A manifest walk in progress (a block located, the manifest not verified) stays in the backend's block-list cache
    beyond its 256 revisions whatever its targets' age, so steps that a user's load pushes more than 10 min apart do
    not start the walk again; at most 16 such walks, those stepped last, so walks abandoned halfway (an error, a file
    deleted or unpinned) cannot hold entries for good. Clearing the mark on an error alone would not cover walks
    abandoned without one (a file deleted or unpinned).
- **Refs:** D027, D033, D060, D110, D120, D135, D151, D152, D153 (D060, D110, D151, D153 amended); `crates/pdmount-backend/src/
  {lib,block_lists,proton,shared}.rs`, `crates/pdmount-backend/src/fake/mod.rs`, `crates/pdmount-core/src/
  {health,metrics}.rs`, `crates/pdmount-core/src/cache/block_cache.rs`,
  `crates/pdmount-core/src/{gate,engine/pins,engine/ignore}.rs`, `crates/pdmount/src/session/keywait.rs`. Task and
  scope chosen by user 2026-12-20; the 8 min margin and the 2 s patience for started files by user 2026-12-21.
- **Specified in:** docs/design/05-low-latency.md §5.3, docs/design/06-read-path.md §6.1, §6.4,
  docs/design/07-write-path.md §7.7.
