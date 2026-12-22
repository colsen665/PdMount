# D140 — Conflicts missed while no desktop ran (M6.3): `conflicts.notified_at` (store schema 6, old rows migrate as notified), set when the service took the notification; unshown `open` conflicts of every tree go out when the daemon starts or the notification service or its bus appears (`NameOwnerChanged`, a bus tried again every 60 s), up to three on their own, more in one summary; with `notify.conflicts = false` they are marked without a notification
- **Status:** accepted (user, 2026-11-20)
- **Decided by:** claude (the plan's M6.3; the choices below)
- **Date:** 2026-11-20
- **Context:** D077 wants a conflict recorded while nobody was logged in (or no notification service ran) to be shown
  later, once. M6.2 (D139) left the point where a conflict counts as notified, `notify::conflicts::notified`.
- **Decision:**
  - A conflict's row records when its notification was taken (`notified_at`, store schema 6); the migration marks every
    existing row, so nothing old pops up after the upgrade. The row's upsert never unmarks it (the plain
    `INSERT OR REPLACE` would unmark a conflict whenever its other copy turned up).
  - Marked when the `Notify` call was answered, for its own notification and for the ones a summary names. At most once
    is the rule for a clean run, not a guarantee against `kill -9` within the commit window.
  - Shown when a notification service is there: at the daemon's start and whenever a service appears on the bus
    notifications are routed to, the `open`, unshown conflicts of every tree go out.
  - **How many:** up to three on their own; more than three as one notification at once, counted as one of the window's
    three. Not "3 now and the rest after 30 s", which would make a user who comes back to five conflicts wait half a
    minute for the fourth.
  - A send the server did not take does not use up the window and is tried again 60 s later, whether or not the
    service is seen to restart (a timeout or an error while it runs sends no `NameOwnerChanged`; review of M6,
    2026-11-20).
  - **`notify.conflicts = false`:** nothing is sent, and the conflicts are marked notified without a notification. The
    plan said "nothing is marked", but also that turning the setting on later must show nothing old; the two cannot both
    hold, and the second is what a user who turned them off expects (a notification weeks later about a conflict they
    chose not to hear of is noise). The conflicts stay in `conflicts list` and `status`. With the setting off no watcher
    runs.
- **Alternatives:** a timestamp compared with the daemon's start (misses a conflict made while the daemon ran without a
  service, and shows one twice after a restart); a `notified` boolean (no time to look at when debugging); showing the
  missed ones as three plus a delayed sum; leaving the unmarked ones pending forever with the setting off (they all
  appear on the day it is turned on).
- **Consequences:** a downgrade to a binary that knows schema 5 refuses the database (the existing rule, `reset
  --keep-login`). A service that is started and stopped repeatedly shows nothing twice. A conflict counted unseen by a
  lagging receiver (D139) is shown, on its own, at the next start or appearance, since it was never marked.
- **Refs:** docs/plans/m6.md M6.3; docs/design/10-multi-device-conflicts.md §10.8, docs/design/13-storage.md §13.2, docs/design/15-testing-strategy.md §15.3 (X6); D077, D102, D105, D138, D139;
  `store/0006.sql`, `store_conflict`, `store_notified`, `crates/pdmount/src/notify/watch.rs`, `session::bus::attach_changes`,
  `Engine::unnotified_conflicts`, `Burst::retract`. Accepted by user 2026-11-20; on the `notify.conflicts = false` choice
  the user noted that old conflicts not notified after the setting is turned on again is acceptable, since `pdmount
  conflicts list` shows them.
- **Specified in:** docs/design/10-multi-device-conflicts.md §10.8 ("Notified", "Missed conflicts"), docs/design/13-storage.md §13.2 (`conflicts.notified_at`, migration 6),
  docs/design/15-testing-strategy.md §15.3.8 (X6).
