# D055 — A yielded name is recorded before the listing; open conflicts with a missing other copy relist their folder at start
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-26
- **Context:** The 10 000-case run of `two_devices_and_an_app_converge` during fix group G3 failed: device B did not
  show the app's `/b` although the drive had it. It reproduces on the code before G3 (the M3.21 run's lost failure was
  probably this). B's own `/b` yielded its name (`yield_to_remote`, §10.6); the rename was persisted, then the listing
  that shows the remote node ran. A restart aborted the step during that listing, before the conflict was recorded.
  The event that announced the app's `/b` had been applied while the name was taken, and a mount with a cursor does not
  list folders again at start, so nothing showed `/b` until a refresh. A failed listing after a yield was not retried
  either.
- **Decision:**
  - `yield_to_remote` records the conflict right after the rename and before the listing; once the listing shows the
    remote node, the record names it as the other copy (`Conflicts::set_other_ino`).
  - At start (`Engine::start_background`), every open `CreateCreate` or `NameTaken` conflict whose other copy is not in
    the tree (`other_copy_in` finds neither `other_ino` nor the link) has its folder listed again, if that folder is
    listed (`Journal::list_later`).
  - A listing after a yield that fails goes to the relist queue.
- **Alternatives:**
  - Persisting the pending relists in a table: a second durable trace of what the open conflict already says.
  - Listing every listed folder at start: the D027 budget for one rare case.
- **Consequences:**
  - A start costs one listing per folder holding such a conflict; once a listing has shown the other copy, the record
    names it and the folder is not listed again.
  - A crash before the group commit still loses the record (§17), and with it this trace.
  - Regression case in `concurrent_regression_cases`.
- **Refs:** docs/design/10-multi-device-conflicts.md §10.6; `crates/pdmount-core/src/{journal,engine,engine/surface,conflicts}.rs`;
  `target/g3/proptests.out` (the failing run).
