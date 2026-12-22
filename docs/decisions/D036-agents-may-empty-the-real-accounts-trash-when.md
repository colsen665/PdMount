# D036 — Agents may empty the real account's trash when storage runs low during real-account tests
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-21
- **Context:** Every real-account scenario run deletes the previous run's area under `pdmount-test/`, and deleted nodes
  go to the trash, which presumably counts against the quota (the dataset about
  2.3 GiB). The full real-account matrix (60 runs) may fill it. Emptying the trash is account-wide, outside what D028
  allows.
- **Decision:** An exception to D028: during real-account tests, agents may empty the account's whole trash when storage
  is low: less than 1 GiB free before a run, or a run failed because the quota was full. Nothing else changes: writes
  stay under `pdmount-test/`, `pdmount-m1/` stays read-only.
- **Alternatives:** Delete from the trash only nodes that came from `pdmount-test/` (safer for other trashed items, but
  needs their origin; not asked for). Stop the matrix and ask the user each time.
- **Consequences:**
  - Anything else in the account's trash is deleted for good as well.
  - `pdmount trash empty --yes` (docs/design/14-cli-socket-operations.md §14.2) calls the SDK's `empty_trash`; it is refused while the profile is
    mounted. `tests/scenarios/run-all.sh` checks `pdmount status` before each real-account run and, below
    `TRASH_MIN_FREE` (1 GiB), unmounts and empties the trash. A run that fails on the quota stops the matrix
    (`STOP_ON=fail`); the agent empties the trash by hand then.
  - Each emptying is printed in the matrix output, with the storage before and after.
- **Refs:** D028, D030; TODO.md (M2.8 real-account matrix).
