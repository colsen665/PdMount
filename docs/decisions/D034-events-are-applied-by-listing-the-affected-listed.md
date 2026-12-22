# D034 — Events are applied by listing the affected listed directories again
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-20
- **Context:** D033 brings event-based sync (§9) forward. Events carry only ids. docs/design/09-sync-engine.md §9.3 planned to fetch each node
  with `get_nodes` and apply it to the tree directly, with its own rules per event kind and inode state. The tree already
  has one reconciliation for remote state, `Tree::apply_listing_at`, which handles moves between directories, pending local
  changes (placement, content, mode and mtime), stale data (`remote_stamp`), own trashes, name collisions and resurrection,
  and which the journal property tests have hardened (four bugs found and fixed there). A second rule set for events would
  have to reproduce all of it.
- **Decision:**
  - Resolve the links of a page with batched `get_nodes`, only for links the tree knows or whose parent is listed.
  - Skip echoes: nodes whose parent, name and active revision equal the tree's remote state. The executor records every
    remote change it makes there, so the client's own changes cost no listing.
  - For the rest, list again each listed directory the node is in now and was in before, a directory a node left after the
    one it entered (so moves keep inodes and listed subtrees).
  - Mounts resume from the stored cursor, so startup revalidation (D025) is gone. A `refresh` lists every listed directory
    in the background while events keep flowing from the fresh cursor; the cursor is stored again only after that pass
    succeeds.
- **Alternatives:**
  - Per-node application (§9.3's plan): fewer API calls when a busy directory changes often, but a second set of rules.
  - Refresh in the foreground of the event loop (the first version): simple, but a refresh of a large tree, paced at two
    listings a second, stopped every remote change from showing for minutes (seen in the scenario matrix: 499
    directories, 4.3 min).
- **Consequences:**
  - A real remote change costs one `get_nodes` per page and one listing per touched directory, at most once per poll
    (30 s) and paced (D027). A directory with many children that changes remotely at every poll costs a full listing each
    time; per-node application can replace this later if M4 measures it as a problem.
  - Tested by event tests on the fake (every kind, moves, echoes, local changes, pages, cursor durability, refresh with
    events during it), by the property tests with another device's changes, and by scenario E1.
  - The property tests found two bugs on the way, both fixed: a staging file left over from an upload revived old content
    after a crash once the remote revision had moved on; and that fix at first dropped staging of files written after an
    upload, because stored rows do not say `Content::Staged` (the generations decide).
- **Refs:** docs/design/05-low-latency.md §5.1, docs/design/07-write-path.md §7.5, docs/design/09-sync-engine.md §9.1–§9.4, docs/design/15-testing-strategy.md §15.1, §15.3 (E1), docs/design/16-milestones.md §16; crates/pdmount-core/src/events.rs; D025, D027, D033.
  Accepted by user 2026-10-20.
