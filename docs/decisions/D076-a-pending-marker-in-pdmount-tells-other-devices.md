# D076 — A pending marker in `.pdmount/` tells other devices that changes are on their way
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** The user asked whether a flush can leave an entry such as `.pdmount/<device_id>.pending` in the mount, so that
  other devices know changes are coming. It can: drafts of other clients are not visible, and folder XAttrs cannot be updated
  (Q2), so a small file is the available signal, and the event engine delivers it with no extra polling.
- **Decision:**
  - Only when the grace ends with entries left, the daemon uploads `<root>/.pdmount/<device.id>.pending` in the last 10 s of the
    grace, directly through the backend (not the journal). JSON: device name, time, entries left, bytes left; no file names.
    A flush that finishes writes nothing, so a normal logout costs no extra API calls.
  - The next mount trashes it once the queue has drained (`Backend` has only `trash`), or the marker gets a new revision if it
    is still there at the next unfinished flush.
  - Other PdMount devices show `Incoming: <device>, N changes, since <time>` in `status` and a notification; a marker older than
    7 days is shown as stale. One file per device, so markers never conflict.
  - Writing is opt-in (`sync.pending_marker`, default off), as it adds a visible folder to the Drive. Reading is always on.
    In the mount, `.pdmount` is read-only (EROFS, D019), so `rsync --delete` on the root cannot remove it.
  - **Per tree (D080, user's correction, 2026-10-30):** a marker goes in the root of each writable tree that has entries left, and
    counts only that tree's entries, because only those who can read the tree are waiting for its changes. A marker in My Files
    means nothing to the other members of a share. `<root>` above is the tree's root, for My Files, a device or a share.
  - Opt-in is per root (`pending_marker` under `[[roots]]`), so writing into shares is its own choice. In a share the marker leaves out the
    device name, since a hostname is no business of the other members.
- **Alternatives:** Writing at the start of every flush, as first asked (covers a kill during the flush, but costs API calls and
  flush time on each logout with pending data, and the daemon already ends itself before the stop timeout). One marker in My
  Files for all trees (reaches only the account's own devices, not a share's other members).
- **Consequences:** Best effort: nothing is written when the machine is offline, loses power or crashes, which is when
  changes are most often left behind, so absence of a marker proves nothing. The official apps show `.pdmount` as a normal
  folder and ignore its meaning. A marker that reaches the trash stays there until it is emptied. D028 forbids writing it on the
  real account outside `pdmount-test/`, so tests stay on the fake unless the user grants an exception. In a share, the folder is
  visible to all members and its owner, a member using only the official apps just sees a file, and a marker can only be written
  while the account still has write access. Several trees with entries left share the last 10 s, so some may get no marker.
- **Refs:** docs/design/14-cli-socket-operations.md §14.4; docs/plans/m5.md M5.7, M5.14; D019, D028, D080.
- **Amended by D126 (security review V-4):** "Reading is always on" now means: in every tree whose write gate is open
  (My Files, an editor's or admin's share), at most 16 markers per pass, one notification per tree and pass. A viewer's
  share reads none. In My Files nothing else changes.
