# D113 — Photos: a read-only tree that is not an engine (`ReadOnlyTree`, `RoFs`) on the session's gate and bulk-read guard; folders in stages (timeline in PdMount's own types, read to its real end; names when a month is opened, in batches of 50, a user's request fetching its batch; events with a cursor that always moves and `pending`); its own `photos` table; Live Photos' videos beside their photo. Backends: degraded is not absent (`get_nodes_checked`, `shared_listing`), one session per Photos call, tasks restarted after a panic
- **Status:** accepted; amended by D152 (the event pass's turns go before waiting guesses)
- **Decided by:** user
- **Date:** 2026-11-15; consolidated 2026-11-17
- **Context:** M5.13 (`docs/plans/m5.md`, "M5.11–M5.13") mounts Photos read-only (D080) as a virtual tree with folders in
  stages (D081); the stored thumbnails are M5.13b (D115). M5.9 (Outcome, item 4) gives the API: a volume and an event
  stream of its own, the timeline (500 per page, newest first; link, capture time, name hash, content hash, related
  photos, tags), photo nodes as files under the Photos root. The M5 cross-task review (group P1) then found that the
  Photos tree and the backends could lose or stop showing a library for causes that pass or that an untrusted party
  controls:
  - The SDK's timeline types refuse a whole page for one tag above 9 or a capture time chrono cannot hold, so the read
    restarted from page 1 forever, and an event poll whose new photo needed the timeline replayed the same events forever.
  - The server answers an empty page when the page's anchor went meanwhile; ending the read there removed every photo
    after it. Any page error restarted the read from page 1.
  - Background turns, which a sustained foreground load in My Files never gives, made names, the first timeline page and
    lookups answer EIO at the 20 s deadline; a panicked stage task never ran again.
  - A node the SDK returns as `Degraded` came back as "not found": a share's root that does was removed from the mount
    and its state purged (its owner can cause this), and a photo was removed until a refresh.
  - A re-login replaced the drive client and the Photos clients in two writes, and a Photos call read the clients and the
    credential separately, so a call could run on My Files' client or on a session whose Photos share key was not ready.
  - A draft set aside as a "stranger" was never looked at again, and each such event cost a read of the whole timeline.
- **Decision:**
  - Photos is a read-only tree beside the engines, behind a trait the FUSE layer serves in a mount of its own (`ro`,
    every change EROFS), with the session's gate and bulk-read guard.
  - Stages: the timeline once from the mount on (years and months), names when a month is opened (50 per request), then
    the Photos volume's events in a poll loop of the tree's own. Requests a user waits on fetch what they need without
    waiting for the gate's ordinary turns; stage tasks restart after a panic.
  - The timeline is read into PdMount's own types (no SDK fork change), and a read ends only at the timeline's end,
    keeping its progress across failures. The event cursor always moves on (`photos.pending`); searches for new photos are
    bounded; a stranger is looked at again at its next event.
  - Degraded is not absent, in every backend (`get_nodes_checked`). One session per call for Photos.
  - Live Photos and Motion Photos show their related photos as files beside the main photo.
- **Alternatives:**
  - The engine over a virtual backend (years and months as folders): the engine lists a folder whole, so a month's names
    could not come in stages, and its store and journal would hold a tree no server keeps.
  - The trait inside `PdFs`, the engine implementing it: one adapter for both, but `PdFs` is built around the engine's
    write path and commit-before-reply, and every callback of its hot path would be rewritten for a tree that is always
    alone in its mount.
  - Joining the volume pollers: they need an engine per tree; a second kind of tree in them would touch the cursor and
    refresh logic of every tree for a volume no other tree shares.
  - Names for the whole timeline at the mount: one request per 50 photos for every photo, the load D081 avoids.
  - A related video folded into its photo or hidden: it is a file of its own on the server, with its own name; a file
    manager shows them side by side as the official clients' downloads do.
  - Patching the SDK fork's `PhotoTag` and `epoch_seconds`: a fork change needs a push, and the user's agreement for it;
    PdMount needs three fields of the page.
  - Treating an empty page as the end and leaving removals to a later refresh: the library stays partly gone until the
    server asks for one, which may never happen.
  - Skipping a link whose search fails: the photo would not show until a refresh.
  - Reading the whole timeline for each new link, or only ever its first page: the first costs a full read per poll
    during an upload; the second never finds a new photo with an old capture time.
  - Making all names batches user work while someone waits: one user lookup in a large month would send its batches
    without any pacing; the patient turn keeps the 500 ms spacing when the gate is free.
  - Changing `get_nodes` to return the three-way answer: every caller and test of the engine would change.
- **Consequences:**
  - A month is listed in stages: the first listing of a large month shows its first batch; tools that need every name
    list it again, or look a name up (which waits).
  - A lookup of a year or month during the first timeline read waits for the read, and a lookup of a name in an unopened
    month for that month's names: within the metadata deadline, or EIO. Under a sustained My Files load, a Photos `ls`
    waits up to about 2 s per page or batch it needs.
  - A photo with an old capture time uploaded during a sustained upload may take up to 5 min to show.
  - A photo or share root that cannot be decrypted stays as it was known, possibly stale, until it can be read.
  - Capture times are the uploader's claims; a change of the local time zone moves photos near a month's edge.
  - Real-account checks: that the Photos client's drive client reads nodes and blocks of the Photos volume after
    `get_photos_root_folder`; the timeline's `Tags` and `RelatedPhotos`; the Photos volume's events for an upload and a
    trash; that a refresh and the event cursor behave as on other volumes.
- **Refs:** docs/design/14-cli-socket-operations.md §14.5 ("Photos, as built", "Revocation"), docs/design/15-testing-strategy.md §15.1 (fake), App. B; docs/plans/m5.md M5.9 (Outcome),
  M5.11–M5.13; D027, D070, D072, D080, D081, D110, D111, D112, D115, D118; `crates/pdmount-core/src/photos.rs`
  (`PhotosTree`, `names_flight`), `crates/pdmount-core/src/photos/{sync,model,rows}.rs`,
  `crates/pdmount-core/src/readonly.rs` (`ReadOnlyTree`), `crates/pdmount-fuse/src/readonly.rs` (`RoFs`,
  `mount_read_only`), `crates/pdmount-backend/src/photos.rs`, `crates/pdmount-backend/src/{lib,proton,shared,fake}.rs`
  (`NodeLookup`, `TimelineClient`, `PhotosClients`, `photos_ready`, `replace_session`), `crates/pdmount/src/session/auth.rs`;
  `cs/client/js/src/internal/photos/`.
  - Merged from: D113 (claude, 2026-11-15, accepted by user 2026-11-15), D119 (claude, 2026-11-15, accepted by user
    2026-11-15).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.5.4 (the tree, volume, stages 1–3, names), §14.5.5 (tasks, sessions, store, reads,
  the session's limits and guard, Live Photos, thumbnail hook, `status`), §3.2 (`get_nodes_checked`, degraded nodes),
  §15.1.1 (fake Photos volume).
