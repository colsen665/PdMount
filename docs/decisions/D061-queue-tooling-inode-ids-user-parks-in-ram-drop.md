# D061 — Queue tooling: inode ids, user parks in RAM, `drop` = back to the remote state
- **Status:** accepted
  Accepted by user 2026-10-31.
- **Decided by:** claude
- **Date:** 2026-10-30
- **Context:** M4.11 adds `pdmount queue` and `pdmount sync` (docs/design/08-namespace-operations.md §8.2, docs/design/05-low-latency.md §5.6). The journal is one entry per inode, not an
  operation log, so an entry has no id of its own, and it stays in RAM. The plan sends `drop` of a node with a remote counterpart
  through `resolve_keep_remote`, but that function uploads the local copy and then trashes the node (D045), the opposite of a drop.
- **Decision:**
  - Entries are named by inode number; exactly one of `--id`, `--all` or a path is given. A deleted file's entry counts at the place
    of its remote file, so `queue list <dir>` and `sync <dir>` include deletes under it and `drop <path>` can undo one.
  - `queue park` lives in RAM like an automatic park: `retry` or a remount resumes it. **Unlike an automatic park, a local change
    does not resume it:** a file that is being edited would otherwise never stay parked.
  - `queue drop --yes` has its own path, following the plan's description and not the function it names. A node with a remote
    counterpart goes back to its known revision, attributes and place (`adopt_remote_placement`, `revert_to_remote`), a tombstone
    is unbound, and the remote folder is listed again. A node never uploaded is removed with its subtree, `.pdignore`d files
    included; `drop` without `--yes` prints all of them. It does not go through `unlink`, so an `ro` rule does not refuse it: content
    accepted before the rule (§11.4) can still be discarded. Conflict records stay; `keep-both` dismisses them.
  - A running step refuses the whole `drop`. Selected entries are held under the journal lock first, and the executor rechecks at
    start, so a step planned before the hold cannot start. A node that cannot go back is reported and stays queued; undos repeat until
    none succeeds, since one can free the name another needs.
  - `sync` selects its entries again each round (50 ms), so new ones count, and forces each once, along with what it waits for: a file
    can wait for a folder or a name holder outside the path. It stops at once when all that is left is parked or held up by a parked entry. `unmount`'s
    drain stays as it was.
- **Alternatives:** Stored parks (a restart that resumes everything is the rule for parks, and a stale park would hide changes);
  ending a user park at the next local change (the plan is silent; see above); refusing `drop` for moved files (leaves no way out when
  a move can never succeed); `drop` through `unlink`/`rmdir` (D045; bottom-up, no invalidations from a CLI request, and refused
  under `ro`).
- **Consequences:** an open writer is not protected from `drop`: its next write stages the remote version again and queues that. The
  drop of a never-uploaded folder that holds `.pdignore`d files loses them, which is why the preview lists them. A folder made
  a moment ago usually has its remote node already (folders do not wait for the debounce), and then `drop` of it only drops
  what is pending inside. A delete dropped alone inside a deleted folder is refused, since the folder's trash would take the file along.
- **Refs:** docs/design/05-low-latency.md §5.6, docs/design/07-write-path.md §7.8, docs/design/08-namespace-operations.md §8.2, docs/design/14-cli-socket-operations.md §14.2; docs/plans/m4.md M4.11; `crates/pdmount-core/src/engine/queue.rs`.
