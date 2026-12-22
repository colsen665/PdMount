# D046 — Fixes from the two-device property test: trashed folders, freed clash names, renames into deleted folders
- **Status:** accepted
  Accepted by user 2026-10-26. Superseded in part by D054 (the second bullet and the generation alternative).
- **Decided by:** claude
- **Date:** 2026-10-22
- **Context:** `two_devices_and_an_app_converge` (M3.17, docs/design/15-testing-strategy.md §15.1) found five faults of the M3 engine within 2000
  cases. All five are in paths the scenario tests do not reach because they need a second device and a particular order.
- **Decision:**
  - **A trashed folder is not a failed event page.** The fake (and the server) answer a listing of a trashed folder with
    NotFound. `apply_events` treated `Backend(NotFound)` as an error, so the page failed, the cursor stayed, and the same
    page failed again for good. It now skips that directory; the pass after the listings (§10.5) settles what it held.
  - **A shared listing is not fresh.** `yield_to_remote` frees a name and lists the folder to show the remote node. The
    listing that found the clash wakes this upload while it is still in flight, so the new request joined it and got a
    result fetched before the name was free. It now lists again (at most three times) until the remote node shows.
  - **A hidden remote node comes back when its occupant leaves.** A local node that holds the name of a remote one keeps it
    out of the tree (D040). When that node is unlinked or renamed away before it uploads, nothing listed the folder again.
    `Node::clashed` (memory only; after a restart it is set for every created, not yet uploaded node) makes
    `remove_entry` and `rename` queue a listing of the folder (`Tree::take_relist`, `Journal::list_later`, run by
    `run_journal`).
  - **A rename into a deleted folder loses, not the node.** `resurrect_minimal` removed every clean node below the deleted
    folder, including a node that was only renamed into it and still lives at its old place on the drive; the local tree
    then lacked a node the drive had. Such nodes (remote parent outside the removed folder, placement pending) first go
    back to their remote placement. A `move_node` step whose call answers NotFound settles the destination folder when the
    moved node is still live, instead of the node.
  - **No hot replan loop.** The step above looped without delay: `vanished` returned `Replan`, the same step was planned
    again at once, with no state change. After 16 `Replan`s in a row an entry backs off like a failing step
    (1 s doubling up to 300 s; `Journal::replanned`; a flat second until the M3.21 review).
- **Alternatives:** Persisting hidden clashes (a table for a rare case; a listing after a restart finds them anyway);
  listing the folder after every unlink of a created file (an API call per temp file of rsync or git, too many); making the
  single-flight listing take a generation (every caller would need one; only this caller needs a fresh result).
- **Consequences:** An unlink of a clashed node costs one extra listing, in the background. After a restart, unlinking a
  created, not yet uploaded node in a listed folder also costs one listing. The replan guard only slows a wrong state down;
  it does not make a wrong state right.
- **Refs:** `crates/pdmount-core/src/{events,journal,vfs,engine}.rs`; `engine/proptests.rs` (`concurrent_regression_cases`).
