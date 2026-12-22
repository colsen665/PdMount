# D105 — `status` counts the oldest entry's age from when it was queued, kept in the store (`queued`, migration 4) (M5.6 finding 3)
- **Status:** accepted
- **Decided by:** claude (schema change approved by the user, 2026-11-13)
- **Date:** 2026-11-13
- **Context:** M5.6 finding 3: `status` showed "oldest 1m" a minute after the start for an entry queued five minutes
  before the last session ended. The journal is derived from the inode rows at mount (§8.2) and nothing stored when an
  entry was queued, so `Entry::dirty_since` (a monotonic `Instant`) started at the daemon's start. Pending work is more
  than a gen difference (a rename or a create has none), so the time cannot be a column of the inode that follows the
  gens.
- **Decision:**
  - Migration 4 adds `queued(ino PRIMARY KEY, queued_at_ms)`. The journal writes a row when it makes an entry, deletes it
    when the entry leaves, both through the store's write queue under the journal lock, so the rows follow the entries.
  - At mount the rows are read. An entry made for a restored inode carries `now - queued_at_ms` (the wall clock),
    clamped to 0 .. 365 days, so a clock that went back or jumped gives neither a negative nor an absurd age. Rows of
    inodes that get no entry are deleted.
  - The age shown (`status`, `queue list`, the `queue_oldest_secs` gauge) is that carried age plus the monotonic time since
    the entry was made in this process. `dirty_since` stays an `Instant` for `upload.max_dirty_age`, which still counts
    from this process's start of the entry; the debounce and the back-offs are unchanged.
- **Alternatives:**
  - Restore `dirty_since` itself: an old entry would then be past `max_dirty_age` at once and skip its debounce at the
    start. Not a display fix, a behaviour change.
  - A column on `inodes`: set at many places (gens, placements, tombstones); the journal is the one place that knows an
    entry is new.
  - Reuse the unused `journal` table: its columns (`state`, `attempts`, ...) promise a persisted journal that the design
    does not have (§8.2).
- **Consequences:** one extra small write per entry at creation and at removal, batched with the store's other writes (a
  file that is written, uploaded and written again does it each time). A downgrade is refused as for any migration.
  The age counts time the daemon was not running, which is what "queued for" means to the user.
- **Refs:** docs/design/13-storage.md §13.2, docs/design/14-cli-socket-operations.md §14.2; docs/plans/m5.md M5.6 (Results: Gentoo); D095.
