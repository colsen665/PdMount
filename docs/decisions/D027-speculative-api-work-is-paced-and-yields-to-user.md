# D027 — Speculative API work is paced and yields to user requests
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-19
- **Context:** In the first real-account run of M1, a `find` over 60 freshly mounted folders started listing and
  small-file prefetch for each folder (§5.3) at a concurrency of 4. Proton answered HTTP 429. The SDK retries with back-off
  longer than the 20 s metadata deadline, so four user-visible `opendir` calls returned EIO.
- **Decision:** All speculative API work goes through one gate: listing prefetch, small-file prefetch and startup
  revalidation (D025). It runs one request at a time, at most one start every 500 ms, and only while no foreground request
  is in flight (a listing or read that a FUSE request waits on). Readahead is not gated: it downloads from storage with
  a block map that is already known.
- **Alternatives:** Disable prefetch: loses §5.3's benefit for small files. A token bucket shared with foreground work:
  foreground would still queue behind background bursts.
- **Consequences:**
  - Prefetch finishes later. A folder of 1000 small files takes about 8 minutes to prefetch.
  - Revalidation of N listed folders takes about N/2 seconds.
  - Foreground requests are not paced at all. A cold `rsync` of 1000 small files still costs about 2 API calls per file
    (6 minutes in the M1 run). Q7 tracks the rate limits.
- **Refs:** docs/design/05-low-latency.md §5.3; crates/pdmount-core/src/gate.rs; TODO.md Q7. Accepted by user 2026-10-20.
