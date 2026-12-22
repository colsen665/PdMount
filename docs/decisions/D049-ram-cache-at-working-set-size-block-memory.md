# D049 — RAM cache at working-set size; block memory reserved at startup in a pool, used by the RAM cache, `seed` and reads
- **Status:** accepted
- **Decided by:** user (the three points); the sizes, classes and fallback rules are Claude's (docs/plans/m3.md M3.19.1–M3.19.3)
- **Date:** 2026-10-24
- **Context:** The M3.19 soak failed its RSS check (c). heaptrack found no leak and little live-heap growth. The growth
  is freed memory that glibc malloc keeps: with `glibc.malloc.mmap_threshold=1048576:glibc.malloc.arena_max=4`, RSS
  halved and device B stayed flat.
  - The churn comes from 4 MiB block buffers: one per `BlockCache::seed` (even for tiny files), two per disk-cache hit,
    and one per assembled reply.
  - The 256 MiB RAM cache also duplicated what the kernel page cache already holds.
- **Decision:**
  1. The RAM cache is sized to the working set of blocks being read (default 32 MiB, was 256 MiB). Long-term caching
     is left to the kernel page cache. This is also gentler on workstations with less memory.
  2. RAM-cache block memory is reserved at startup in a pool of fixed size classes and stays resident. The RAM cache and
     the `seed` buffer use it, and after startup no block-sized allocation is made for them. How many allocations happen
     at startup does not matter; that they all happen there, deterministically, does.
  3. Reads use the pool too, where possible: disk hits are read and decrypted in place in a slot, downloads are copied
     into a slot, and replies are sent from the slot without assembling.
- **Alternatives:**
  - Tune glibc malloc only (`mallopt` at startup): it halves RSS, but the allocations stay, and every reused block
    costs page faults.
  - jemalloc or mimalloc: a new dependency, and it does not bound the cache's memory.
  - Change check (c) to measure live heap: it would hide the problem instead of fixing it.
  - Keep 256 MiB: duplicates the page cache and costs fixed memory.
- **Consequences:**
  - The daemon's RSS includes `ram_bytes` from the start, and a smaller default lowers it.
  - A hot-path read whose class has no free slot falls back to a heap allocation, counted in `cache_pool_fallbacks`.
  - Proton downloads still allocate inside the SDK; avoiding that needs a fork patch (M4 option).
  - Reads of dirty inodes from staging are unchanged.
- **Refs:** docs/design/03-architecture.md §3.4, docs/design/06-read-path.md §6.2, App. B (updated by the tasks); docs/plans/m3.md (M3.19 outcome, M3.19.1–M3.19.3);
  TODO.md M3.19.
