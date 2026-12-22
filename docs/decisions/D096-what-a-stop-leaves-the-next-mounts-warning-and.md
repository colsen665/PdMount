# D096 — What a stop leaves: the next mount's warning and notifications count unparked leftovers; the pending marker written 10 s before the deadline, trashed at any empty queue, JSON v1 with bounds; other devices' markers read only in writable trees, at most 16 per pass, one notification per tree and pass; `.pdmount` reserved (M5.2, M5.7, V-4, V-8)
- **Status:** accepted; amended by D138 (what "went out" means)
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** M5.2 and M5.7 build D075's warning at the next mount and D076's marker. D075 does not say what counts as "N
  changes from the last session", how a crash is told from a clean stop, or what "went out" means; parked entries do not
  upload by themselves. The plan (docs/plans/m5.md, M5.7) leaves open how a flush can know before the deadline that entries
  will be left, what counts as a drain, the JSON and its bounds as untrusted input (D070), what "once" means across
  remounts, and how far the read-only `.pdmount` reaches. The M5.8 security review (V-4 Medium from C1-3 with C4-5's note,
  V-8 Low from C4-3) found markers read in every tree, viewer shares included, without a count cap, each announced with its
  own notification carrying a device name chosen by whoever wrote the file; a `time` above `i64::MAX` panicked the reader
  task for good in that tree; and an adopted own marker was trashed without checking its name and folder.
- **Decision:**
  - The journal's content when the engine opens is what the last session left, clean stop or crash alike: the next mount has
    the same duty either way.
  - The next mount's WARN counts all entries; the "still uploading" notification counts only those not parked, because only
    those upload. A second notification follows when they are gone, only if the first went out (checked, unlike D091's).
    [Since D138: "went out" means the notification server took the first one within 10 s, over D-Bus, not that
    `notify-send` exited 0 (docs/design/14-cli-socket-operations.md §14.4.8).]
  - With `sync.pending_marker`, the marker is written when the barrier is still moving 10 s before the deadline, and trashed
    whenever the engine's queue is empty, after a check that the link is still the marker.
  - Format: JSON version 1 with bounds; the marker is untrusted input (D070).
  - Other devices' markers are read only in a tree whose write gate is open: My Files, and a share where the user is editor
    or admin. This narrows D076's "reading is always on" and D114's markers of further trees.
  - At most 16 markers per pass, devices already shown and devices known from earlier runs first; the rest only counted.
  - Each marker revision is announced once, across remounts; one notification per tree and pass.
  - `.pdmount` in the root is reserved and read-only even before it exists.
  - Amended (M6.0.4.17, security review V-12; D126's cap): "already shown" lived only in memory, so sixteen planted markers
    with low ids kept the user's other devices out after every start; the known devices are now kept in the store.
- **Alternatives:**
  - Counting parked entries in the "still uploading" notification: it would say "uploading" about changes that wait for the
    user.
  - A marker file for "unclean stop": a second source of truth, and the WARN is the same either way.
  - Forcing the leftovers at mount: a flush at start is a behaviour change nobody asked for.
  - Writing the marker at the deadline itself: the stop would run past the grace, and D062's wait already ends there.
  - Writing only if the remaining 10 s cannot finish (an estimate from the bytes left and the rate): needs a rate model the
    daemon does not have; the next drain trashes a marker that turned out unnecessary.
  - Trashing only at the next mount: a device that finishes in the last 10 s, or keeps running after a PrepareForShutdown
    flush, would announce changes that have arrived.
  - A notification at every mount while a marker exists: repeats old news on every remount of the reader.
  - Reserving `.pdmount` only once it exists: a local `mkdir .pdmount` before the first marker would be uploaded and then
    clash with the marker folder.
  - Not reading markers in any tree on another user's volume (the review's suggestion): an editor member's own other devices
    would lose the warning D076 and D114 give them; the gate rule keeps it where the user writes.
  - Announcing only device ids known from My Files' markers: a member's devices write nameless markers in shares, and a
    device that never left one in My Files would never be announced.
  - A time-based coalescer (one notification per 30 s): a pass already gathers the markers that arrived together, and comes
    at most once per event pass.
  - Choosing the 16 by name alone: names (device ids) are the writer's choice, so planted markers sorted first would hide the
    devices already shown.
- **Consequences:**
  - An entry held up by a parked one (a child of a parked folder) stays counted as uploading, so the second notification does
    not come while it is held up. Each mount gets at most these two notifications.
  - A marker can name changes that arrived in the last 10 s; it is trashed at the next drain. Parked entries keep a marker
    until they are resolved. A user's own `.pdmount` folder in the root, made with another client, becomes read-only in the
    mount. Each reader makes one listing of `.pdmount` and two calls per new marker revision, at most 16 per pass.
  - In a share where the user is an editor, any member can still make it show up to 16 markers and one notification per pass
    with new revisions; the text is cleaned. A member's markers reach every member with write access, not only the member's
    own devices (D114's wording described the intent, not the reading side). A viewer whose own other device writes in the
    share does not see its markers; it cannot have written there either.
  - With more than 16 devices of the account leaving markers in My Files at once, some are only counted. A share member
    who was known before the user's other device still comes first.
  - The marker's file name still carries the device id in shares (V-4, Info). The other long-lived engine tasks are still not
    supervised (C5-5); only the marker reader catches its panics.
- **Refs:** docs/design/13-storage.md §13.2, App. B; docs/plans/m5.md M5.2, M5.7;
  docs/security/2026-11-15-review/verification.md (V-4, V-8), area1.md (C1-3), area4.md (C4-3, C4-5);
  docs/security/2026-11-18-review/verification.md (V-12);
  docs/security/threat-model.md; `crates/pdmount-core/src/engine/marker.rs`, `crates/pdmount/src/service/flush.rs`,
  `crates/pdmount/src/notify/incoming.rs`, `crates/pdmount/src/commands/status.rs`; `tests/scenarios/x12.sh`, `tests/scenarios/x16.sh`;
  D019, D027, D062, D070, D075, D076, D091, D114.
  - Merged from: D095 (claude, 2026-11-12), D096 (claude, 2026-11-12), D126 (claude, fix chosen by the user 2026-11-15,
    2026-11-16, accepted by user 2026-11-17).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.4.8 (warning), §14.4.9 (marker), §14.5.3 (markers in shares), docs/design/15-testing-strategy.md §15.3.7 and §15.3.9 (X4,
  X12, X16).
