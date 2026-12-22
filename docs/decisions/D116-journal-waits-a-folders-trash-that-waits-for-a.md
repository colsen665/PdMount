# D116 — Journal waits: a folder's trash that waits for a child depends on the child's entry instead of a doubling back-off; a dependency made only by a wait that leaves at once wakes nothing; waits are counted apart from failed attempts and keep a change made meanwhile; a deleted folder whose child went into a local-only folder is kept; cycles of nodes waiting for each other's places are broken through `.pdmount-swap-<ino>`, a node found at its own swap name is its own move aside whose reply was lost (V-7); a moved-aside tombstone keeps its name in `queue`; a hold covers entries made while it lasts and keeps other park reasons
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-15; consolidated 2026-11-17
- **Context:** The trash pre-check of a folder (§8.4) waits while a child folder deleted inside it is not trashed yet, or a
  child moved out locally has not moved remotely yet. It waited by failing as a transient error, with a back-off that
  doubled per look; a folder is never trashed in the batch that trashes its child, so level n of an `rm -rf` waited about
  2^n seconds, and pjdfstest's PATH_MAX trees (`dirgen_max`, about 30 levels) showed "waiting for the folders deleted
  inside it" for many minutes. Recording that wait made visible cycles the back-off had hidden: the planner broke only a
  swap of two names, so other nodes waiting for each other's places (a child moved onto its deleted parent's name,
  `mv d/a b; rmdir d; mv b d`; three names rotated; a folder created at the old name of a node moved into it,
  `mv d b; mkdir d; mv b d/b`) waited until the next local change, and for good when changes queued together (offline,
  after a stop, a slow server) met in the executor. The M5.8 security review (V-7) found that a move aside whose reply was
  lost was adopted as the node's local name. The M5 cross-task review found that a deleted folder whose child went into a
  local-only folder looped (two API calls about once a second, outside the gate of D027, until HTTP 429); that waits
  counted as failed attempts and undid a `retry`, force or change made meanwhile; that a hold (D114) missed entries made
  while it lasted and replaced other park reasons; and that a moved-aside folder showed in `queue` under its temporary
  name.
- **Decision:**
  - A folder's trash waits on the child's entry, as a blocked entry waits, so a deep tree goes one level per executor
    turn.
  - A dependency made only by a wait, which leaves at once without a change or a step, wakes nothing; the waiting entry
    looks again after its own back-off.
  - Waits are not attempts: counted apart, they set the back-off of the next look (1 s to 5 min), and a wait found while
    the entry changed, or was retried or forced, changes nothing.
  - A deleted folder whose child went into a local-only folder is kept (`LocalDeleteRemoteChildren`), not asked about
    again.
  - Every cycle of nodes waiting for each other's places is broken by moving one node to `.pdmount-swap-<ino>` in its
    remote folder; a folder whose trash waits while a local node takes its remote name moves there first and is trashed
    under that name.
  - A node found at its own `.pdmount-swap-<ino>` is this device's move aside whose reply was lost: it counts as done,
    and a temporary name never becomes a local name (V-7).
  - A moved-aside tombstone keeps the name it had remotely; `queue` and the export show that.
  - A hold (D114) covers entries made while it lasts and keeps other park reasons.
- **Alternatives:**
  - Ordering the batch so that children are trashed first: the folder would still be checked before its child's trash
    call, unless each level got its own trash call, and the wait for a move out would stay.
  - Checking for deleted child folders locally in the planner (no server call): it needs an index by remote parent for
    tombstones; the server's listing is what the check must see anyway.
  - A shorter or flat back-off: the waits would still not follow the child, and every waiting folder would list itself
    again every few seconds.
  - The child moves out first under a temporary name: it covers the child and the grandchild, not a sibling's rename or a
    new folder in between, where the node waiting for the name is not the one the trash waits for.
  - Renaming the folder aside only when a cycle is proven: needs the children a tombstone waits for, which only a server
    listing tells; a name wanted locally is cheap to see.
  - Trashing the folder with the child in it and restoring the child: a restore is not atomic and a failure loses the
    child's place. Trashing a folder whose child went into a local-only folder along with the child: the child's content
    may be only remote, and goes when the trash is emptied.
  - Moving such a child out of the folder remotely first: it would show on other devices as a move nobody made, and needs
    a place the user never chose.
  - A journal-wide hold that parks new entries at once: a dependency with nothing to do would stay shown as held until
    the hold ends.
- **Consequences:**
  - A deep tree is trashed in about one executor turn per level. A folder whose child waits for long (offline, parked, a
    move that keeps failing) asks the server again only after its back-off.
  - One more rename per cycle. A folder deleted while something takes its name goes to the Proton trash as
    `.pdmount-swap-<ino>`, not under its old name; a restore from the trash brings it back under that name. An
    `rm -rf d; mkdir d` no longer waits for the old tree's trash before the new folder is created. `queue drop` of such a
    delete brings the folder back under the temporary name. The temporary name is not unique (V-18).
  - `rmdir` of a folder whose file was moved into a `.pdignore`d folder brings the folder back, with a
    `local_delete_remote_children` conflict; other devices keep seeing the file there.
  - A node blocked for good on a remote occupant of its name inside a local-only folder still waits (rechecks every 5 s,
    no API call); it is not resolved (open point).
  - Older tombstone rows have no name and show the remote name.
- **Refs:** docs/design/07-write-path.md §7.7, docs/design/08-namespace-operations.md §8.2, §8.3, §8.4, docs/design/14-cli-socket-operations.md §14.5; D027, D114; `docs/security/2026-11-15-review/verification.md` (V-7,
  V-18); `crates/pdmount-core/src/journal.rs` (`Entry`, `done`, `trash_check`, `TrashCheck::Wait`, `wait_on`,
  `Journal::block`, `unblock`, `waits_for_me`, `move_aside`, `name_wanted`, `moved_meanwhile`, `found_aside`,
  `hold_all`, `release_held`, `in_local_only_folder`), `engine/queue.rs` (`entry_path`), `vfs.rs` (`apply_listing_at`,
  `Tree::row`); tests: `journal.rs` (`a_dependency_that_leaves_at_once_…`, `waits_are_not_failed_attempts`,
  `a_wait_keeps_a_change_…`, `entries_made_after_a_hold_are_held`, `a_hold_keeps_other_park_reasons`,
  `an_entry_running_at_a_hold_…`), `engine/tests/journal.rs` (`a_deep_tree_removed_locally_is_trashed_level_after_level`,
  `a_deep_rm_rf_cut_off_by_a_stop_is_trashed_after_the_restart`,
  `a_folder_whose_child_went_into_a_local_only_folder_is_kept`, `a_folder_moved_aside_keeps_its_path_in_the_queue`),
  `engine/tests/swap.rs` (a lost reply in a swap of two and a rotation of three: retried, after an event pass, after a
  restart), `engine/proptests.rs` (`regression_cases`, `cycles_of_nodes_waiting_for_each_other`, `Op::Pause`); the
  fake's `lose_rename_reply`.
  - Merged from: D116 (claude, 2026-11-15, accepted by user 2026-11-15), D117 (claude, 2026-11-15, accepted by user
    2026-11-15; amended 2026-11-16 by claude for V-7, a fix the user chose), D121 (claude, 2026-11-15, accepted by user
    2026-11-15).
- **Specified in:** docs/design/08-namespace-operations.md §8.2 (dependencies and waits, name reservation and cycles, queue tooling), §8.3 (a node at
  its own `.pdmount-swap-<ino>`), §8.4 (trash pre-check), §7.7 (local-only folders), §14.5.3 (holds), §15.1.2 (property
  tests).
