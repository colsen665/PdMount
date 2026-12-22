# D153 — A background turn never covers a download: prefetch, thumbnails and markers download after it
- **Status:** accepted; amended by D155 (pins and local-only files' content ask for their block pages in turns, one page a turn)
- **Decided by:** user
- **Date:** 2026-12-20
- **Context:** D152 left an open limit: small-file prefetch downloaded its file in its turn of the session's gate, and a
  Photos thumbnail batch waited in its turn for the prefetch download slot. Every tree's event sync waits behind a turn
  under way: seconds normally, up to about 25 min for a download that hangs (5 attempts of 300 s; computed, not
  measured). The pending markers' reader (D076) did the same with its one block, which neither D152 nor the design
  named.
- **Decision:**
  - **Rule:** a turn of the session's gate covers metadata requests only, never a download from storage nor a wait for a
    download permit; work that holds a download permit never waits for a turn. So the two are never held together, and
    their order no longer matters.
  - **Small-file prefetch (user):** the block list, with the storage URLs, in the turn; the turn ends; then the file
    waits until no request of a user is in flight, holding neither a turn nor a download slot; then it downloads at
    prefetch priority. Only a user's request that starts later may overlap with the download. This amends D027.
  - **Thumbnails (user):** the backend call is split. `Photos::locate_thumbnails` asks for a batch's URLs in the turn;
    the batch then waits for the prefetch slot without a turn, and `Photos::fetch_thumbnails` downloads.
  - **Pending markers (user):** the block list stays in the turn, the block is fetched after it.
  - Details chosen by claude, open for review:
    - **The block's page is listed in the turn** (`Backend::locate_block`). `Backend::blocks` takes a file's sizes from
      the node, usually without a request; the request is the page of the block listing with the storage URLs, which a
      download makes itself when it has no fresh target (D135). So prefetch (for the first missing block) and the
      markers' reader ask for it in the turn, and the download uses the target kept for 10 minutes. When that page is
      the whole listing, the manifest is verified there too. The list of a block located but not downloaded yet is not
      among the idle ones dropped beyond 256 revisions, until its target expires. The method has no default body, so a
      wrapper cannot leave it out unnoticed.
    - After the wait for quiet, prefetch checks again that the file is there with the same revision and lacks a block.
      A file of several blocks (`cache.prefetch_small_files` raised) waits and checks before each.
    - **A user's read raises a queued prefetch download** to interactive priority, as it does a scan download (D120).
      Until now one small-file download existed at a time; now each opened directory can have one queued for the one
      prefetch permit, behind pins' 4 MiB blocks, and a read that joined it would wait for that queue. It holds for
      every download at prefetch priority: pins' and local-only files' (D151) too.
    - **A scan read raises a queued prefetch download** to the scan class, for the same reason: a program waits on it,
      and behind a slow download it would run into `timeouts.block` (60 s, EIO). It then waits for the scan permit, so
      D111's one scan download at a time holds, and a user's read can raise it once more. The block counts against the
      scan share, as it was downloaded in that class (a pinned one never does): D111's share bounds what scans bring in,
      and a user's read of it takes it out again.
    - **One marker block downloads at a time over the session** (`SessionLimits::markers`), as while the turn covered the
      download. Markers take none of the five download permits, so without it the hanging markers of five trees could
      hold all of the client's block permits. Taken after the turn, held for the download only. Not the prefetch slot: a
      marker would wait behind pins and prefetch.
    - **A thumbnail's URL that the storage refuses is not a permanent failure.** Its token expires 30 minutes after it was
      issued, and the wait for the slot can be that long. A storage 404 mapped to a permanent error, which refused
      the photo for the session. Now the photo is tried again at the month's next open. Which status an expired token
      gets is not known from a run (`docs/sdk-patches.md`, P2), so every refusal that was permanent by its status counts.
      A wrong digest, a thumbnail too large and one the server lists no URL for stay permanent.
    - `Turn::end_at_request` (D152) is gone: a turn covers metadata only, its own requests or the wait for the same one
      already under way (a listing, a month's names).
- **Alternatives:**
  - Prefetch downloads at once after its turn, as pins do (turned down by the user): simpler, but prefetch would start
    downloads during a user's request, against D027.
  - A thumbnail batch takes the slot first, then its turn (turned down by the user): no split, but the only prefetch
    slot would be held behind all queued guesses, and a slot's holder would wait for a turn.
  - The marker read left as a known gap (turned down by the user): the same fault, if for at most 4 KiB.
  - Looking for users' requests again once prefetch has the slot: the cache's downloads would have to know the gate, and
    a queued download give its place up; a user's read is served by the raise instead.
  - The block page left to the download, outside the turn, as a documented limit: files that queued behind a busy
    prefetch slot would ask for their pages without the 500 ms between them, against D027 and D033.
  - Asking for new URLs when a batch waited long: one more request per batch, for a case that the next open covers.
- **Consequences:**
  - An event sync waits for no download of these three. D152's bound holds: the steps asked for before it and at most
    one turn under way. What is left in a turn is a metadata request with its own retries.
  - A small file's download can start during a user's request if that began while the download queued for the prefetch
    slot. Readahead and prefetch leave interactive reads two of the five permits (D033), one while a scan download runs
    too (D111). The client counts its own 5 block permits, and a pending marker's block takes one there: two readaheads, a
    prefetch, a scan and a marker download at once leave a user's read waiting for one of them to end (from the code, not
    measured; possible before with a pin's block as the prefetch download).
  - **Limit of the raise to the scan class:** a raised download gives up its place in the prefetch queue. If a scan
    download hangs, a small file's or a pin's block that a scan read raised waits for that one, also when the prefetch
    permit is free: the scan read can time out, and the pins' task waits with it, until the scan permit frees or a user's
    read raises the block (inference; found in the second review round). Other scan reads that download wait in the same
    way, as before.
  - A download that hangs still holds the prefetch slot: other small files, pins, local-only files' content and
    thumbnails wait for it, as before. A marker's download that hangs holds up the session's other markers, also as
    before; the event sync does not await the marker reader.
  - **What metadata is still asked for outside a turn** by prefetch and the markers' reader: the block's page again when
    its target is older than 10 minutes at the download (a long wait for users or for the slot), a target the storage
    refuses as expired (a one-block listing, P2), and, for a file of more than 20 blocks (only with
    `cache.prefetch_small_files` raised above 80 MiB), the pages after the first missing block's and the manifest's
    verification. A verification can ask for the signer's public keys; the SDK keeps them 30 minutes per address. For a
    listing of one page it runs in the turn.
  - **Pins and local-only files' content list outside their turn, as before:** their turn covers `Backend::blocks`,
    which takes the sizes from the node, usually without a request; the block pages are listed by the downloads, one
    download at a time in the prefetch slot. Not changed here. [Since D155: every metadata request of theirs runs in a
    turn, one block page per turn, the manifest's walk included; a block whose target is older than 8 minutes is
    located again in a turn before its download. Left to the download: a target that ages past 10 minutes during a
    wait for the slot longer than 2 minutes, and one the storage refuses (P2).]
  - A readahead that joins a queued small-file download waits for the prefetch queue and raises nothing: nobody waits on
    it, it holds no permit meanwhile, and a user's read that needs the block joins the download itself and raises it.
  - A thumbnail whose URL expired costs one request for its reference and a place in a batch at the next open.
- **Refs:** D027, D152, D110, D111, D115 (amended); D033, D076, D120, D126, D135, D151; `crates/pdmount-core/src/gate.rs`,
  `crates/pdmount-core/src/engine/{prefetch,marker}.rs`, `crates/pdmount-core/src/cache/{block_cache,layout}.rs`,
  `crates/pdmount-core/src/limits.rs`, `crates/pdmount-core/src/photos/thumbnails.rs`,
  `crates/pdmount-backend/src/{block_lists,photos}.rs`. The three choices by user 2026-12-20.
- **Specified in:** docs/design/05-low-latency.md §5.3, docs/design/06-read-path.md §6.1, §6.4,
  docs/design/14-cli-socket-operations.md §14.4.9, §14.5.6.
