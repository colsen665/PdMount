# D069 — The relist queue is kept in the store until each listing succeeds
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-29
- **Context:** The 10 000-case run of `two_devices_and_an_app_converge` during M4.6.2 found a case that fails on master
  too (16 of 20 replays at `25f8118`): B creates `/a` while the app creates `/a` on the drive; B's event sync hides the
  app's node behind its own (a clash, D040); B unlinks its `/a` before it uploads, which queues a listing of the root
  (D046); B restarts before the executor runs it. The queue was memory only, and the unlinked node's row is gone, so
  nothing listed the root again: the app's `/a` stayed hidden on B for good. D046 had left persistence out because "a
  listing after a restart finds them anyway", which holds only while the occupant still exists.
- **Decision:**
  - `Engine::list_later` queues the listing and keeps the set of folders still to list in `meta` (`relist`), written
    through the same store queue as the change that asked for it, so the reply to that change waits for it too.
  - The journal counts the open requests per folder; a successful listing answers one, and the folder leaves the set
    when none is open (a request made while a listing is in flight needs a later one, D054). A failed listing keeps it.
  - At start, the folders in `relist` that are still listed folders are queued again, with those of D055.
  - `Node::clashed` stays memory only (D046).
- **Alternatives:**
  - A table of hidden remote nodes (D046's rejected alternative): more state for the same effect.
  - Keeping the unlinked node's row until the listing ran: a second kind of tombstone.
  - Marking the folder not listed: lookups in it would wait for the network until it is listed again.
- **Consequences:** one small `meta` write when the set changes: when a clashed node leaves its name, after the
  listing, and at a start that found the set non-empty. A folder whose listing keeps failing is retried at the next start,
  not sooner, as before.
- **Refs:** docs/design/10-multi-device-conflicts.md §10.6, docs/design/13-storage.md §13.2; D040; D046; D054; D055; `engine/proptests.rs` (`concurrent_regression_cases`). Accepted by user 2026-10-29.
