# D114 — Writes in shares: the gate follows the listing's role; a lost right or a refusal holds the queue; a share takes only the profile's `.pdignore`, never its own `/.pdignore`; a gone share's queued changes and staged content not uploaded (local-only files, edits in a local-only folder) go to `orphaned/`, its state purged only when all were exported; the marker per root, nameless in shares; `TARGET=share` for the scenarios
- **Status:** accepted (amended 2026-11-18); amended by D150 (the export lists the folders the device created)
- **Decided by:** user
- **Date:** 2026-11-15; consolidated 2026-11-17; amended 2026-11-18
- **Context:** M5.14 (`docs/plans/m5.md`) opens the write gate of shares and Computers (D080); the user split it, and
  M5.14a covers shares only. D080 fixes the rule (`Editor`, `Admin` writable; `Viewer` and shared single files EROFS; a
  lost right parks; staged data to `orphaned/<tree>/` once the share is gone) and D076 the marker per tree, opt-in per
  root and nameless in a share. Left open: when the role is applied, what "parks" means for entries a local change would
  otherwise resume, what a refusal of the server does when the listing still allows writing, what `orphaned/` holds and
  when, how the marker of a further tree is written at a stop, and how the existing scenarios run in a share. The M5.8
  security review (`docs/security/2026-11-15-review/verification.md`) found two faults in the rules a share took from
  its root's `/.pdignore`, a file the owner and every editor write: V-1 (High, from C1-1), a `*` there made everything
  the member wrote local-only, and at the revocation only the journal's entries were counted, which never hold a
  local-only file, so `trees/<key>/` was deleted with the only copy (the same loss followed without malice for files the
  user's own rules keep local-only); V-2 (Medium), the share's file came after the user's, so a `!*` line there uploaded
  the user's local-only files into the other user's volume.
- **Decision:**
  - A folder share's write gate follows the listing's role (`Editor`, `Admin`), applied in place at each listing.
  - A lost right (a role that does not allow writing, or a server refusal in a share) closes the gate and holds every
    queued entry, also those queued later, so that no local change resumes one; only a role change seen in a listing, or
    the next mount, opens it again.
  - A tree on another user's volume takes its rules from the profile's `.pdignore` only; the share's `/.pdignore` is an
    ordinary file. This is the one exception in a share to D080's "no second write path".
  - A share that goes with changes to keep exports them to `orphaned/<share> (<time>)/` with a manifest: queued changes
    and every staged file not uploaded, local-only ones included. The tree's raw state is kept when anything could not be
    exported; nothing staged is deleted (RQ3); nothing is uploaded from there.
  - A share stays in the mount, readable, after losing the right; only a gone share leaves it.
  - The marker per `[[roots]]` (`pending_marker`), nameless on another user's volume; further trees drain concurrently
    at the stop. Further trees' conflicts and markers are logged, notified and shown with the tree's name.
  - **D076 in shares** (user, option (a)): an owner's PdMount reads `.pdmount` only in its My Files root, so it does not
    see a member's marker inside a folder it shared, where the folder is an ordinary subfolder. Every member with write
    access whose PdMount mounts the share reads every member's markers (D126). Option (b), the owner's daemon also
    reading `.pdmount` at the root of each folder it shares, is left as a later improvement.
  - Tests: `TARGET=share` runs the existing scenarios in a share of a fake drive of its own; `x16.sh` covers the rest.
- **Alternatives:**
  - Plain automatic parks for a lost right: a close of a file still open would resume the entry and send a request the
    server refuses, once per change.
  - Reopening the gate when a refusal's listing still says `Editor`: a loop of refused requests against a server that
    disagrees with its own listing.
  - Applying the share's rules but the user's last, or ignoring `!` lines from a share: closes V-2 only; the owner still
    decides what of the member's stays local-only and so never reaches the share (V-1's malicious half).
  - An opt-in per root for the share's rules: a setting whose safe value is the default; nobody asked for it.
  - Moving the raw `trees/<key>/` into `orphaned/` every time: the user would get a store and sparse staging files, not
    their files; it is kept only when some content could not be exported.
  - Exporting every staged inode, clean ones included: a staging kept for a file already uploaded (a removal waiting for
    its store commit) would be exported and announced as a change.
  - Counting local-only folders: an empty local-only folder has no content to lose; folders come with the files exported
    into them.
  - Making `access`, `conflicts`, `queue` and `sync` take paths in further roots: a protocol change across many requests,
    and not needed for writing; left for later (the A scenarios on a share wait for it).
  - Draining further trees one after the other at the stop: the first tree with a large queue used the whole grace, and
    the others got neither uploads nor a marker.
- **Consequences:**
  - A refused change while the listing allows writing leaves the share read-only until a role change or the next mount.
  - A member's rules for a share are the profile's `~/.config/pdmount/<profile>.pdignore`, which applies in every tree;
    a share's team cannot keep build output local-only for its members through the share. The user guide says so.
  - A share's `/.pdignore` shows and syncs as an ordinary file; editing it changes nothing in any member's PdMount, nor
    in the owner's, whose My Files holds the shared folder as a subfolder (§7.7 reads only the root's file).
  - `orphaned/<share> (<time>)/` can hold local-only files: the notification counts them among the "changes".
  - `df` on the Shared mount shows the user's own quota; a full share shows only as ENOSPC (§7.8).
  - `hot_path_network_calls` and `pdmount stats` count My Files' engine only, so the scenarios' hot-path check in a share
    covers My Files.
  - A daemon killed with a Shared root mounted leaves that mount dead; `pdmount unmount --force <shared mountpoint>`
    removes it (the share harness does so in crash mode), and the root's next mount detaches it (D118, D127).
  - Real-account check (X9, with the user's D028 exception for `pdmount-test/` in an editor share): a small rsync and git
    run in the share; whether a write as a viewer is refused with code 2011 or HTTP 403 (the refusal path) or another
    code; that the role change shows at the next `DriveShareRefresh`; the uploads' signature address (the fork's
    `get_membership_address`) and the owner seeing the content and author in the official client; that a revoked share's
    queued changes land in `orphaned/`. The rules and local-only export need none: the change is local; x16 covers it on
    the fake.
- **Amended (claude, 2026-11-18, for M6.0.3 V-1, a fix the user chose):** the M6.0.3 review
  (`docs/security/2026-11-18-review/verification.md`, V-1, High; area4.md C4-1) found a third class of staged content the
  export missed: an uploaded file moved into a local-only folder and edited there. Its edit is staged but never queued
  (D121), and the node is not `local_only` because it has a remote, so the count was 0 and `trees/<key>/` was purged with
  the edit, or, with other changes queued, the export skipped it. The export no longer depends on why a staged file is
  not queued: every staged, attached file not in the journal that is local-only or has content not uploaded counts and
  is exported (`not-uploaded` in the manifest when it has a remote). The planner is not changed (the review's third
  point, not adopted): such a file keeps its old remote place and its edits stay local (docs/design/07-write-path.md §7.7).
- **Refs:** docs/design/07-write-path.md §7.7, docs/design/11-access-control.md §11.2, docs/design/13-storage.md §13.1, docs/design/14-cli-socket-operations.md §14.5, docs/design/15-testing-strategy.md §15.3 (X8, X16), App. B; docs/plans/m5.md M5.14; docs/user-guide.md;
  docs/security/2026-11-15-review/verification.md (V-1, V-2), area1.md (C1-1);
  docs/security/2026-11-18-review/verification.md (V-1), area4.md (C4-1); D019, D028, D061, D070, D076, D080, D096,
  D110, D112, D118, D121, D126; `crates/pdmount-core/src/engine/rights.rs`, `crates/pdmount-core/src/engine/orphan.rs`
  (`Engine::unqueued_staged`, `Engine::changes_to_keep`, `export_queued`), `crates/pdmount-core/src/engine/ignore.rs`
  (`EngineOptions::remote_ignore`), `crates/pdmount/src/roots.rs` (`TreeSpec::own`), `crates/pdmount/src/roots/shared.rs`
  (`SharedRoot::remove`), `tests/scenarios/x16.sh`; tests in `engine/tests/orphan.rs`
  (`an_edit_in_a_local_only_folder_is_exported_as_not_uploaded`, `an_edit_in_a_local_only_folder_counts_as_a_change_to_keep`,
  `a_queued_staged_file_is_exported_once`).
  - Merged from: D114 (claude, 2026-11-15, accepted by user 2026-11-15; D076 in shares, option (a), decided by user
    2026-11-15), D124 (claude, 2026-11-16, fix chosen by the user 2026-11-15, accepted by user 2026-11-17).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.5.3 (gate, losing the right, revocation with changes queued, across trees, quota,
  conflicts, marker), §7.7 ("Whose rules", "When a share goes"), §15.3.9 (X16, `TARGET=share`).
