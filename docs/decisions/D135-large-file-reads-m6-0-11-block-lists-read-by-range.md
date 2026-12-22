# D135 — Large-file reads (M6.0.11): block lists read by range, in pages of 20 (the JS SDK's), the layout from the claimed block sizes, a listed target kept 10 min and listed again with its page alone; the manifest still verified before a block is given, its other pages listed beside the first download; a video's thumbnail checked as the official clients check one; readahead only once reads in order cross into the next block, and for Photos too, on the session's readahead permits
- **Status:** accepted (user, 2026-11-19), with the manifest verified before the first byte and video thumbnails
  checked by decryption only
- **Decided by:** claude (block lists by range chosen by the user in `docs/plans/m6.md`)
- **Date:** 2026-11-19
- **Context:** the user's large phone video took minutes to appear from the Photos mount. The fake reproduced 1–12 s
  (the rate, not the size) and found, among other causes, that the adapter lists every block of a revision in pages of
  10 before its first byte (17 requests for 650 MiB, 126 for 4.9 GiB), again after the map's 10 min mid-read while its
  lock holds the file's other downloads, and that the thumbnail task lists every block of every video. The user chose
  "block lists by range" (`docs/plans/m6.md`, M6.0.11).
- **Decision:**
  - A read lists only its block's page, with the layout from the node's claimed block sizes (fork P4), as the JS SDK's
    seekable stream does; pages of 20, the official JS SDK's `BLOCKS_PAGE_SIZE`, the larger of the official clients'
    (C# uses 10). A listed target expires per page.
  - The manifest still comes first: the first read of a revision lists the other pages in order, one at a time, beside
    its own download, and gives its bytes only once the manifest verified. S-4 (P17) stays closed.
  - Thumbnails: one request per photo; the manifest is verified when the first page is the whole listing, and a larger
    revision's thumbnail is checked by decryption, as the official clients check every thumbnail.
  - The fake uses the adapter's listing logic, so it measures it. The Photos tree's reads get the engine's readahead.
  - Readahead is held until the pattern is known: it starts once a handle's reads in order cross into the next block.
    Before, two adjacent reads started it, which the kernel's 128 KiB reads make at once, so blocks 1–2 competed with a
    player's jump to the index in the last block.
- **Alternatives:**
  - Readahead after N bytes in order (1 MiB, say): a player's probe of the head can read that much before its jump;
    a block boundary is what readahead fetches by anyway.
  - The official clients' order, the manifest last: C# and JS write a download's blocks out and verify the manifest at
    the end (`RevisionReader.cs`, `fileDownloader.ts` `internalDownloadToStream`); the JS seekable stream never
    verifies it and skips the block hash too. For a mount this would give, and cache, bytes the manifest may later
    reject, reopening S-4; the gain is the listing's time on a large file's first read only.
  - The other pages in parallel: fewer seconds for a 4.9 GiB file's first read, but the official clients list pages
    one at a time, and the session's request rate is shared with first-party clients (`cs/README.md`).
  - The pages without URLs for the manifest (`NoBlockUrls`): cheaper for the server, but a sequential read then lists
    its pages a second time.
  - A video's thumbnail with its whole listing, as before: one request per 20 blocks per video in the background,
    which D115 (§14.5) meant to be one per photo.
- **Consequences:**
  - A revision's first read waits for max(its page and its download, the whole listing at one request per 20 blocks);
    later reads, and reads of a revision whose listing expired, wait for one page at most.
  - The verified hashes of up to 256 revisions stay in RAM (32 bytes per block).
  - A video's thumbnail is no longer tied to its revision by the manifest: a server could give the thumbnail of
    another revision of the same file (the same content key). It is a picture in the file manager's cache, not file
    content.
  - A copy waits for its second block without readahead (it is fetched by the read that crosses into it, with the
    readahead of the two after it); measured on the fake: `scripts/bench/read.sh` the same within noise.
  - Measured on the fake (80 ms, a 633 MiB 34 Mbit/s video, mpv): first frame at 20 MB/s 2.2–2.7 s before, 1.5–2.0 s
    after; at 5 MB/s 4.2–6.0 s, 3.4–4.0 s; at 2 MB/s, where the transfer dominates, within noise (7–9 s); 10 s of
    playback 0.4–1.2 s sooner at 20 and 5 MB/s; a 256 MiB copy from Photos 21.7 → 15.8 s at 20 MB/s.
  - Real account (2026-11-19): a ~633 MiB MP4 with its index at the end, uploaded to `pdmount-test/` and read from My
    Files, its blocks wiped and the daemon fresh before each run: every page of 20 answered 20 blocks, 73–400 ms per
    page; first frame (mpv) 1.5–4.0 s, median 2.6 (7 runs), against 2.4–7.3 s, median 4.5 (9 runs) on `10a4471`; 10 s of
    playback 12.3 s against 14.1 s; a full copy 43–44 s against 36–51 s; no 429. The test account's Photos holds no
    video, so neither a Photos video nor a video thumbnail of 20 blocks or more was checked; the three photos'
    thumbnails, made again, were byte-identical.
- **Refs:** docs/design/05-low-latency.md §5.3, docs/design/06-read-path.md §6.1, docs/design/14-cli-socket-operations.md §14.5, docs/design/15-testing-strategy.md §15.1; docs/sdk-patches.md P30 (`get_block_page`, `check_block_page`,
  `verify_block_hashes`, `verify_listed_block_hashes`, `listed_block_sizes`; branch `0.5/feat/block-list-range`); D115;
  S-4 (P17); `crates/pdmount-backend/src/block_lists.rs`, `crates/pdmount-core/src/readahead.rs`;
  `cs/client/js/src/internal/download/apiService.ts:7`, `fileDownloader.ts` (`getSeekableStream`), `blockIndex.ts`,
  `thumbnailDownloader.ts`.
- **Specified in:** docs/design/06-read-path.md §6.1 ("Block lists by range", "The manifest still comes first"), docs/design/05-low-latency.md §5.3 (sequential
  readahead), §14.5.5 (Photos reads), §14.5.6 (verification of thumbnails), §15.1.1 (the fake's round trips).
