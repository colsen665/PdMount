# D081 — Browsing many images: folders in stages, Proton's thumbnails in the local cache, and a bulk-read guard on all trees
- **Status:** accepted (thumbnail format amended by D107)
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** The user asked what happens when a file manager opens a mapped folder and reads thousands of images. The plan had no answer.
  The timeline gives only ID, capture time and tags, 500 per page, so names and sizes need node lookups. A thumbnailer is expected to read
  each original (not yet measured). Those reads count as interactive, so they get the top download priority and escape the
  pacing of background work (D027), and each fetches whole blocks of about 4 MiB. Roughly, 2,000 photos at 4 MiB each is 8 GB, about 7
  minutes at 20 MB/s, with a risk of HTTP 429 on the session all mounts share and of emptying the block cache.
- **Decision:**
  - **Bulk-read guard (M5.10), every tree:** many different files opened in quick succession become a scan: below interactive
    priority, paced, no readahead, a limited share of the block cache. Opening a single file stays interactive.
  - **Folders in stages (M5.13):** year and month folders from timeline pages; names and sizes when a month is opened, in paced
    batches, kept in the store and updated from events.
  - **Stored thumbnails (M5.13):** Proton's thumbnails are fetched in the background at prefetch priority, and written to
    `~/.cache/thumbnails` under the freedesktop rules, so a file manager need not open the originals. `photos.thumbnail_cache`
    turns this off.
  - M5.9 first measures what a file manager and thumbnailer read, whether they accept the pre-filled cache, and the format and size of
    Proton's thumbnails (assumed JPEG, about 512 px).
- **Alternatives:** Only the guard (safe for the API, but thumbnails come slowly and the originals are still downloaded); asking users to
  turn thumbnails off (the mount looks local to the file manager, so a default desktop would still hit the problem); a shared thumbnail
  repository per folder (unclear file manager support; can be looked at in M5.9).
- **Consequences:**
  - The daemon gains an image decoder, since the cache requires PNG: new attack surface for the M5.8 security review.
  - Decrypted thumbnails sit in `~/.cache/thumbnails`, as they do with any thumbnailer, but for everything browsed in Photos.
  - A file manager that ignores the cache relies on the guard alone: safe, but slow thumbnails.
  - The guard also sees `rsync` and `git`, which open many files, so it is checked against the M4 benchmarks.
- **Refs:** docs/design/14-cli-socket-operations.md §14.5, docs/design/15-testing-strategy.md §15.3 (X10), docs/design/16-milestones.md §16; docs/plans/m5.md M5.9, M5.10, M5.13; D027, D080.
