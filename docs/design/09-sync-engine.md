# 9. Sync engine

## 9.1 Cursor

On first mount, the engine calls `latest_event_id()` (`sdk/client.rs:1236`) and persists the cursor **before** the initial root
listing, so no change can fall into a gap. The cursor is stored in `event_cursor`. It is queued to the store after the rows a
page changed, so a crash never stores it without them, and is not stored at all while a refresh runs (§9.4). Every mount
resumes the stream from the stored cursor, so changes made while unmounted arrive as events; a profile without a cursor
refreshes. Every tree (14-cli-socket-operations.md §14.5) keeps its volume's cursor in its own store; trees on one volume share its poller (§9.2).

## 9.2 Loop

```
loop {
    page = poll_events(cursor)                    // sdk/client.rs:1247
    if page.refresh { cursor = start_refresh(); continue }   // §9.4, in the background
    apply(page.events)                            // §9.3; invalidations sent
    cursor = page.next; store(cursor) unless refreshing
    if page.more { continue }                     // drain immediately
    sleep(sync.poll_interval)                     // 30 s, as the official clients (D033)
}
```

**One poller per volume (D080, D110).** The loop runs in `pdmount_core::poller`: a `Poller` reads one volume's
stream once per pass and hands each page to every tree on that volume, each applying it as below. A pass locks the
cursors of all its trees in tree order and polls from the first tree's; a tree whose cursor differs (added later, a
crash between two stores) refreshes from it (§9.4), as does a tree that failed to apply a page while others succeeded;
only a page every tree failed is retried. An engine without a daemon's pollers (no `[[roots]]`, tests) runs a poller
with itself as the only tree, which is the loop above. Intervals (D112): the user's own volume (My Files', devices')
every `sync.poll_interval`; other users' volumes every 10 min, except the one whose tree was used last through a
mount (a lookup, an open or an opendir in it), which polls at `sync.poll_interval` until 5 min pass without such a use
(`QUIET_PERIOD`, the official `setBackground`; parity E2) and then goes back to 10 min. When the volume in use changes,
or is used again after the quiet period, its poller recomputes its wait at once, so it polls at once if its last pass
is older than `sync.poll_interval`; a poller whose wait ends after its volume went quiet waits on to the 10 min.
Every poller polls once at its start, and at once when a tree is added (a tree the pass already has asks for no second one).
The Rust SDK has the official clients' cadence since 0.5.0 as `EventScheduler` (`sdk/event_scheduler.rs:17-19`: the own
volume every 30 s, other scopes every 10 min, up to 1 s of jitter, one shared scope in the foreground at a time, the next
poll after the callback has finished). PdMount keeps its own pollers, whose intervals match it (D107); `docs/sdk-parity.md`
§5 compares the details (E1–E8).
While a Shared mount is mounted, one more task polls the core event stream every `sync.poll_interval`
(`Pollers::watch_core`, M5.12, D112); a `DriveShareRefresh` calls `Pollers::share_refresh`, which reads the listing again (14-cli-socket-operations.md §14.5).

Every API call of the loop (poll, `get_nodes`, listings) takes a background turn (D027), so user requests go first.
The interval runs from the end of a pass, not from its start, as in the official event manager
(`cs/client/js/src/internal/events/eventManager.ts:114-123`), so polls start `poll_interval` plus the length of the previous
pass apart. A remote change therefore shows after up to `poll_interval` plus two passes; the SLO is timed from the writer's
commit (D037, D050).

Every wait of a volume poller, after a successful pass too, adds up to 1 s at random, as the official `EventScheduler`
does (`cs/client/js/src/internal/events/eventScheduler.ts:3`, `:107-108`), so a daemon's pollers do not stay in step
(parity E1). The draw is made once a pass, so a wait recomputed for the volume in use keeps it. Under an interval of 30 s,
which only tests set (the configuration's floor is 30 s), it is at most a thirtieth of the interval.

Errors never end the loop. After a failed poll the next one waits `poll_interval` times 1, 1, 2, 3, 5, 8, 13 (then 13 again,
6.5 min at 30 s), the steps of the official event manager (`cs/client/js/src/internal/events/eventManager.ts:4`), plus the
same jitter, which the event manager does not add (its "FIXME jitter", `eventManager.ts:131`);
a 429's `Retry-After` is honoured when longer. A successful poll resets the sequence. For another
user's volume the steps multiply its current interval (10 min, or `poll_interval` while in use): a touch during such a wait
shortens it, never below a `Retry-After`, and a volume gone quiet by its end waits on for the long interval's step (M7.0.8). Connection failures are counted
with those of every other caller in the shared health state (§9.6); once it is not `online`, the loop waits for `online`
instead of backing off and polls at once when it returns.

A page that every tree fails to read or apply is not retried for ever (D130). Its failures are counted by its cursor; a
failure counts when the error is the page's, a backend error that waiting does not change (`BackendError::is_permanent`:
`Other`, `NotFound`, `Integrity` and the like). Transport failures, 429 and 5xx (`Transient`, `RateLimited`), no
connection and no session (`Offline`, `Unauthorized`), and errors that are not the backend's (the store, a deadline)
neither count nor reset the count. At the third failure (`STUCK_PAGE_LIMIT`) the pass gives the page up: it logs a
warning naming the volume, takes a fresh cursor and refreshes every tree of the volume from it (§9.4), as for a server's
`refresh`, and goes on. The pages between the old and the fresh cursor are skipped; the refresh's listings cover them.
Before the fix a node whose parent folder could not be decrypted failed every `get_nodes` that named it (P13), so the
page came back at every poll and the tree stopped following remote changes, across restarts (M6.0.3 V-3).

A node that does not decrypt by itself is degraded too, not an error, in `get_nodes` and in folder listings (fork P26,
D132), so neither a page nor a refresh's listings fail on it. A listing names such children apart
(`Backend::list_children_checked`): a known child named there keeps its entry as it was, since degraded is not absent
(D119), and an unknown one is not shown (it has no name to show; the adapter logs it at WARN at each listing). A folder deleted locally whose remote copy holds one is kept (08-namespace-operations.md §8).

## 9.3 Applying events

Events carry only ids (F12). Applying a page (D034):

1. Keep the events whose link the tree knows, or whose parent is a listed directory. Others are dropped: a later listing
   fetches fresh state.
2. Resolve those links with `get_nodes`, fresh from the API, 50 links per request as in the official SDKs (F14, D035, P13).
3. A node whose parent, name and (for files) active revision equal the tree's remote state is an **echo** (07-write-path.md §7.5) and needs
   nothing.
4. For every other node, list again the listed directories it is in now and was in before (its local parent and the directory
   of its known remote parent). A directory a node left is listed after the one it moved into, so a node moved between two
   listed directories keeps its inode and its listed subtree; a cycle (two nodes swapped) is broken in event order. A
   directory the server no longer lists (it is trashed) is skipped: the page must still complete and advance the cursor, and
   the pass after the listings settles what the folder held locally (10-multi-device-conflicts.md §10.5). Concurrent listings of a directory are
   shared, but a request is answered by a listing that started after it (D054): one already in flight may have been
   fetched before the event. Only the first listing of a directory (`ensure_listed`) takes whatever listing runs. A remote
   state the executor wrote or just read is stamped (`Tree::set_remote_at`), so a listing fetched before the stamp leaves
   that node alone.

So remote changes take the same path as listings (`Tree::apply_listing_at`, 08-namespace-operations.md §8.2), whose rules the property tests check:

| Change (event kind on the real API, M2.10) | Clean inode | Dirty / pending inode (D040) |
|---|---|---|
| Create (Create) | Inserted. `inval_entry(parent, name)` drops any cached negative dentry | A local node holds the name: the remote node is not shown and the occupant is a clash, settled when the journal next looks at it (10-multi-device-conflicts.md §10.6). A `.pdignore`d occupant is renamed to a conflict name at once (`NameTaken`) |
| Rename, move (UpdateContent) | Applied. `inval_entry` on the old and new names, `inval_inode` on the directories. Onto a name a local node holds: the clean node is detached and returns when the name is free | A pending local rename loses against a remote one: the inode takes the remote placement (`RenameRename`, the first committer wins). Onto a used name, a node with local changes becomes a new local node under its old name or a conflict name (`NameTaken`); a folder keeps only its pending items and the folders that lead to them, and nodes moved into it from outside keep their pending move (with their subtree), while its clean contents stay in the remote folder and return with it; renames inside it that are the only pending change lose (`RenameRename`) (D052) |
| New revision (UpdateMetadata) | Rev, size, mtime and mode updated, the content epoch bumped (no `FOPEN_KEEP_CACHE` at the next open), `inval_inode` | Local content kept, `remote_newer` set and a notice sent (layer 1, 10-multi-device-conflicts.md §10.4); the upload settles it |
| Trash (UpdateContent) | Subtree removed, `notifier.delete(parent, ino, name)` (`fuser/notify.rs:102`); a file still open that is written afterwards comes back (10-multi-device-conflicts.md §10.5, D128) | Reported as *vanished*; the engine asks the server and resurrects the minimal chain (10-multi-device-conflicts.md §10.5). A tombstone (local delete) whose file got a new revision is revived instead |

A listing never decides a vanished node itself: it keeps the old remote state and returns the node in `Changes::vanished`.
`Engine::resolve_vanished` then fetches the node and its remote ancestors fresh (children of a trashed folder are not
reported trashed), resurrects below the highest removed ancestor that holds the node locally, or, when nothing is gone,
lists the folder the node moved to. Events also resolve known nodes reported trashed or missing, and the nodes whose known
remote parent is such a node (moved out of it locally).

## 9.4 Refresh

When `refresh = true`, the engine keeps serving the current state. It takes a fresh `latest_event_id` and follows the event
stream from it at once, while a background task lists every listed directory again (one at a time, paced, D027) through the same
rules as §9.3. Only when that pass succeeds is a cursor stored again, so a crash during a refresh finds the old cursor and the
next mount refreshes again. A refresh asked for while one runs makes it run once more, because listings made before the newer
cursor may have missed changes. A failed pass is retried after 30 s. A pass whose listing of the tree's root fails with
`NotFound` or `PermissionDenied` (a revoked share) ends the task instead, with no cursor stored (`events_refreshing` stays
true); the daemon removes such a tree. The task is one of the engine's background tasks: a stop ends it, and none starts
after one (D120). The refresh listings take plain background turns; the sync's own steps take patient ones, which go
first (05-low-latency.md §5.3, D152), so a refresh waits while a backlog of events is applied.

## 9.5 Kernel invalidation

- The messages are `Invalidation::{Entry, Inode, Delete}` (`vfs.rs`), for every change that did **not** originate from a kernel
  request. `Engine::apply_changes` sends them on an unbounded mpsc channel after it has queued the rows; `Engine::open` returns
  the receiver. `pdmount_fuse::mount` hands it to `notify_loop`, which runs on a thread named `pdmount-notify` and owns a
  clone of `fuser::Notifier` (`Clone`, `fuser/notify.rs:52-53`). The store writer sends nothing.
- The tree derives the messages; no mutation lists them by hand. Mutations record which directory entries they touch
  (`place`/`unplace` in `vfs.rs`, a listing records all entries of its directory) and which nodes' attributes changed.
  One pass at the end (`Effects::finish`) compares each touched entry with its state before the first change. For each
  directory that was listed before the change and is still attached, it sends one message per changed name, then
  `inval_inode` on the directory (its pages are cached, `FOPEN_CACHE_DIR`). The message is `delete` when the node that
  held the name has left the namespace, and `inval_entry` otherwise (a moved node must not be marked dead). Entries
  inside a removed subtree get nothing: the `delete` of its top covers them. Then `inval_inode` goes to each node whose
  attributes changed.
- ENOENT from the kernel (nothing cached) is ignored.
- The notify thread is not a FUSE thread and holds no core locks while calling into the kernel.

## 9.6 Offline mode

One `Health` per session holds the state `online`, `offline` or `needs_login` (My Files' engine makes it; further trees
share it through `EngineOptions::health` and do not probe it themselves, D110) (`crates/pdmount-core/src/health.rs`, D041).
The backend the engine uses is wrapped in `Monitored`, which shows every result to `Health`:

- `Offline` (a connection failure, appendix-a-error-mapping.md): the shared failure count goes up; at 3 in a row the state becomes `offline`.
- `Unauthorized`: `needs_login` (12-authentication-session.md §12.3). The wrapper then answers `Unauthorized` itself, with no request, until a login
  sets `online`.
- Any other answer, an error included, proves the server is reachable: the count is 0 and an `offline` state becomes `online`.

| Aspect | Behaviour |
|---|---|
| Entered | 3 consecutive `Offline` results from any caller (reads, event task, executor, probe) |
| Left | Any successful answer; in practice the probe |
| Probe | While `offline`: `storage_info` every `sync.probe_interval` (30 s), in a background turn. `needs_login` is probed only after a login (`Health::kick`, 12-authentication-session.md §12.3): the first answer ends it |
| Cached reads | Served |
| Uncached reads | Fail fast with EIO after `timeouts.offline_read` (2 s), instead of the 20 s / 60 s deadlines |
| Metadata of listed directories | Served |
| First listing of an unlisted directory | EIO (same 2 s) |
| Writes and namespace operations | Accepted and queued; local `fsync` keeps its normal deadline |
| Executor | Waits for `online`; failures from `Offline` / `Unauthorized` do not count as attempts, so nothing parks. On `online` every entry that is not parked retries at once |
| Event task | Waits for `online` and polls at once on the transition |
| Visibility | `pdmount status` shows `Connection: offline since <time> (N pending)`, or `needs login` |

**Mounting offline.** After every online mount the daemon keeps the volume, root and account name in `proton-root.json`
(13-storage.md §13.1). If the session check cannot connect, the daemon builds the session from the stored tokens (unchecked), creates the
backend from that file, opens the engine on the stored state (which makes no request once the profile was mounted online),
and starts in `offline`. A profile that was never mounted online cannot be mounted offline.
The fake backend does the same (M5.6 finding 4): an online start stores the drive's account and root in the same file
(volume `fake`); when the fake's `account` call fails with `Offline` the daemon starts in `offline` from it, and with
`Unauthorized` in `needs_login` (D042); the handle then answers `account` from the stored value without a request, as
`ProtonBackend::with_root` does. Without a stored account, or with any other error, the start fails.
