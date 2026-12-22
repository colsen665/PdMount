# D072 — Directory pages stay in the kernel cache while the entries are unchanged
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-30
- **Context:** After M4.6 the git row failed at 3.10–3.47× (limit 2.0, D057). Per warm `git status` on git.git the
  daemon answered about 233 opendir, 233 releasedir, 467 readdir/readdirplus and 234 getattr requests, each a few µs,
  but each a FUSE round trip. The opendir reply set `FOPEN_CACHE_DIR` without `FOPEN_KEEP_CACHE`, so the kernel dropped
  the directory's cached pages at every open (Linux 6.18 `fs/fuse/dir.c` `fuse_dir_open`) and listed it again; each
  uncached listing also invalidates the directory's atime, so the next `lstat` asks for its attributes.
- **Decision:**
  - `Engine::opendir` hashes the snapshot it takes (inode, kind and name of each entry) and keeps, per directory, the
    hash given to the kernel at its last open. The reply adds `FOPEN_KEEP_CACHE` when the new hash equals it and no other
    handle of the directory is open.
  - The kernel drops its cache itself on local changes through the mount (`fuse_dir_changed`) and on `inval_entry` and
    `inval_inode` (§9.5); the hash catches any change the daemon made without telling the kernel, at the next open.
  - The second condition guards against a handle opened before a change filling the cache from its older snapshot
    after the change. An open next to another handle also forgets the stored hash, since the pages may then come from
    either snapshot; the next open alone fills them again.
- **Alternatives:**
  - `FOPEN_KEEP_CACHE` on every opendir: relies on every change to a directory sending an invalidation; a missed one
    leaves a listing stale with no expiry.
  - An epoch per directory, bumped where the tree changes entries: about ten places in `vfs.rs`, each a chance to miss
    one.
  - No `opendir` at all (ENOSYS, `no_opendir`): saves the opendir and releasedir round trips too, but readdir would
    have no snapshot, so offsets would shift under concurrent changes.
- **Consequences:** measured in M4.8 (22 alternating `git status` runs per variant, no network profile): the mount
  went from 55 to 32 ms, the ratio from 2.53–2.75 to 1.39–1.41; readdir/readdirplus fell from about 5100 to 0 and
  getattr from 2580 to 11 per 11 runs. The `m4.sh` git row with the network profile: 1.48 (limit 2.0). opendir and
  releasedir still reach the daemon. Each opendir hashes its entries, about as much work as the snapshot it already
  copies. The readdir and readdirplus SLO checks now have no samples, so slo counts 13 checks instead of 15.
- **Refs:** docs/design/05-low-latency.md §5.4, docs/design/09-sync-engine.md §9.5; D057; docs/plans/m4.md M4.8. Accepted by user 2026-11-01.
