# 13. Storage

## 13.1 Directories

| Path | Content |
|---|---|
| `~/.config/pdmount/<profile>.toml` | configuration |
| `~/.config/pdmount/<profile>.pdignore` | local ignore rules |
| `~/.local/share/pdmount/<profile>/state.db` | SQLite store (WAL) |
| `~/.local/share/pdmount/<profile>/staging/` | staging files and snapshots (0700) |
| `~/.local/share/pdmount/<profile>/staging/<ino>.state` | staging sidecar: base revision and materialized blocks (07-write-path.md §7.1) |
| `~/.cache/pdmount/<profile>/blocks/` | encrypted block cache |
| `~/.local/share/pdmount/<profile>/sdk-secrets.db` | SDK secret cache (encrypted, capped) |
| `~/.local/share/pdmount/<profile>/sdk-keys.db` | account key passphrases (encrypted, 12-authentication-session.md §12.4). Losing it forces a new login, so it is not in the cache directory |
| `~/.local/share/pdmount/<profile>/credentials.json`, `cache.key` | session and cache key in the file modes of 12-authentication-session.md §12.4 (0600) |
| `~/.local/share/pdmount/<profile>/proton-root.json` | volume, root folder and account name from the last online mount, for mounting offline (09-sync-engine.md §9.6) or waiting for a login (12-authentication-session.md §12.3) |
| `~/.local/share/pdmount/<profile>/device-id` | device identity (10-multi-device-conflicts.md §10.2). Stays a file so `reset --keep-login` keeps it |
| `~/.cache/pdmount/<profile>/sdk-entities.db` | SDK entity cache (encrypted, rebuildable) |
| `~/.local/share/pdmount/<profile>/trees/<key>/` | a further tree's `state.db` and `staging/` (14-cli-socket-operations.md §14.5, D110); `<key>`: 32 hex digits of a BLAKE3 hash of its volume and root link. My Files' paths above are unchanged |
| `~/.local/share/pdmount/<profile>/orphaned/<share> (<time>)/` | the queued changes and staged content not uploaded (local-only files, edits in local-only folders) of a share that went away with them: `files/`, `pdmount-orphaned.json`, and `state/` when some content could not be written (14-cli-socket-operations.md §14.5, D114, D124); the user deletes it |
| `~/.local/share/pdmount/<profile>/shared-names.json` | the names the Shared mount shows its shares under, by share key, so a remount keeps them (14-cli-socket-operations.md §14.5, D125); kept by `reset` |
| `~/.cache/pdmount/<profile>/trees/<key>/blocks/` | a further tree's block cache (16 MiB RAM pool; counted against the profile's `cache.max_bytes` with My Files', D110 amended, 14-cli-socket-operations.md §14.5) |
| `$XDG_RUNTIME_DIR/pdmount/<profile>.sock` | control socket (0600); `~/.local/share/pdmount/<profile>/control.sock` when the session has no runtime directory |
| `<profile>.pid` beside the control socket (`control.pid` in the fallback) | process id and mountpoint of the mount daemon, for `unmount --force` and for `status` after a crash |
| `$XDG_RUNTIME_DIR/pdmount/<profile>.attach` | the desktop's bus and display kept by the last `session attach`, JSON (0600), read at the next daemon start (14-cli-socket-operations.md §14.4, D102 amended); none without a runtime directory |
| `$XDG_STATE_HOME/pdmount/<profile>.log` | log; a background `mount` moves one above 16 MiB to `<profile>.log.1`, replacing that; 0600 in a 0700 directory, set again at every background `mount` |

## 13.2 Schema

```sql
meta(key TEXT PRIMARY KEY, value BLOB)
  -- root_link, ino_reserved (inode numbers up to it are handed out; reserved 16 384 at a time, durably),
  -- access_version, access_config_imported:/<path>, relist (folders to list again, space-separated inode numbers, D069),
  -- pending_marker (link of this device's marker on the drive, D076), incoming_notified (marker revisions announced, JSON),
  -- incoming_devices (other devices whose markers were read, oldest first, at most 64, JSON; V-12).
  -- The schema version is `PRAGMA user_version`.

inodes(ino INTEGER PRIMARY KEY, kind INTEGER, parent_ino INTEGER NULL, name TEXT NULL,
       link_id TEXT UNIQUE NULL, mode INTEGER, mtime_ns INTEGER, ctime_ns INTEGER, atime_ns INTEGER,
       size INTEGER, listed INTEGER, local_only INTEGER, deleted INTEGER, nlookup_persist INTEGER,
       content_gen INTEGER, meta_gen INTEGER, uploaded_content_gen INTEGER, uploaded_meta_gen INTEGER,
       state INTEGER, remote_newer INTEGER, deferred_error INTEGER NULL, content_link TEXT NULL, content_rev TEXT NULL)
  -- remote_newer (0/1): a newer remote revision exists than the dirty content's base (§10.2); column from migration 1, written since M3.6.
  -- content_link, content_rev since migration 8 (D151): set only on a file without a remote state (`link_id` NULL) whose
  -- content is still a drive revision (kept by the conflict rule, 10-multi-device-conflicts.md §10.5): that revision, so
  -- a restart loads the file as it and not as an empty staged file, and drops a staging found for it (one that never
  -- became its content) unless the staging's sidecar records that it holds all of that revision at the row's
  -- content_gen (`complete`, 07-write-path.md §7.1); it then keeps the staging and stores the row as staged (NULL)
  -- before serving. Once the record is written the file is staged and its row stored so (D151, review round 4).
  -- NULL for every other row; rows from before have none.
  -- UNIQUE(parent_ino, name) WHERE parent_ino IS NOT NULL
  -- mode, mtime_ns, atime_ns (0: never set) and size are the local state; tombstones (deleted = 1) have no parent and name.
  -- Rows are rewritten in two steps (names and links cleared first), so renames and link adoptions in one batch
  -- never collide with the unique indexes. Migration 2 fills `mode` of M1 rows from the remote mode or the default.

remote(link_id TEXT PRIMARY KEY, parent_link TEXT, name TEXT, name_hash TEXT, kind INTEGER,
       active_rev TEXT NULL, size INTEGER, mtime_ns INTEGER, mode INTEGER NULL, sha1 BLOB NULL,
       trashed INTEGER, seen_at INTEGER, key_material TEXT NULL)
  -- key_material since migration 7 (M7.0.7b, D146 amended): the backend's digest of the node's key material at its last
  -- decode, hex, which the writes that encrypt to the node's keys expect (§6.3); NULL until a decode gives it (rows from
  -- before the migration, a node made here until its event's echo). An `ALTER TABLE ... ADD COLUMN`, no rewrite.

staging(ino INTEGER PRIMARY KEY, base_rev TEXT NULL, size INTEGER, materialized BLOB,
        snap_gen INTEGER NULL, snap_meta_gen INTEGER NULL)
  -- not used: the staging sidecar holds this (§7.1)

journal(ino INTEGER PRIMARY KEY, kind INTEGER, state INTEGER, attempts INTEGER, next_at INTEGER,
        last_error TEXT NULL, parked_reason TEXT NULL, updated_at INTEGER)
  -- not used: the journal is derived from the inode rows at mount (§8.2)

queued(ino INTEGER PRIMARY KEY, queued_at_ms INTEGER NOT NULL)
  -- since migration 4 (D105): when a journal entry was queued, in unix milliseconds. The journal inserts a row when it makes
  -- the entry and deletes it when the entry leaves (uploaded, forgotten), through the store's write queue, so the rows follow
  -- the entries in order. At mount the rows are read: an entry made for a restored inode starts with the age
  -- `now - queued_at_ms`, clamped to 0 .. 365 days, so `status` and `queue list` count from when the entry was queued. Rows
  -- of inodes with no entry at mount are deleted. A lost row (a crash) only means an age counted from the mount. The age is
  -- display only: `upload.max_dirty_age`, the debounce and the back-offs keep the monotonic time of this process.

own_revisions(link_id TEXT, rev TEXT, created_at INTEGER, PRIMARY KEY(link_id, rev))

revision_blocks(link_id TEXT, rev TEXT, idx INTEGER, plain_size INTEGER, sha256 BLOB,
                PRIMARY KEY(link_id, rev, idx))

-- pin = 1: never evicted, not counted against cache.max_bytes (§6.2)
cache_blocks(link_id TEXT, rev TEXT, idx INTEGER, bytes INTEGER, last_access INTEGER, pin INTEGER,
             PRIMARY KEY(link_id, rev, idx))

-- a file or a whole folder kept offline (D060); deleted with its node
pins(ino INTEGER PRIMARY KEY, path_at_set TEXT, created_at INTEGER)

conflicts(id INTEGER PRIMARY KEY, kind TEXT, ino INTEGER, link_id TEXT NULL, orig_name TEXT,
          conflict_name TEXT NULL, local_rev TEXT NULL, remote_rev TEXT NULL, local_device TEXT,
          remote_device TEXT NULL, created_at INTEGER, state TEXT, other_ino INTEGER NULL, detail TEXT NULL,
          notified_at INTEGER NULL)
  -- other_ino and detail since migration 3; index conflicts_state(state); created_at in unix seconds;
  -- remote_device is unused (always NULL; nothing recorded it)
  -- notified_at since migration 6 (M6.3, D140): unix seconds when the notification service took the conflict's desktop
  -- notification (§10.8); NULL: not shown yet. Migration 6 sets it on every existing row, so nothing old pops up. Written
  -- once (`UPDATE ... WHERE notified_at IS NULL`); the row's upsert (`store_conflict`) never changes it. With
  -- `notify.conflicts = false` the daemon sets it without a notification.
  -- The engine queues its conflict writes under the registry's lock (`record_conflict`, `set_conflict_other`,
  -- `mark_conflicts_notified`), so a mark is never queued before the row it marks.

event_cursor(volume TEXT PRIMARY KEY, event_id TEXT, updated_at INTEGER)

access_rules(id INTEGER PRIMARY KEY, ino INTEGER UNIQUE, link_id TEXT NULL, path_at_set TEXT,
             mode TEXT CHECK(mode IN ('ro','rw')), source TEXT CHECK(source IN ('cli','config')),
             status TEXT CHECK(status IN ('active','orphaned')), created_at INTEGER, updated_at INTEGER)

signatures(link_id TEXT PRIMARY KEY, parts INTEGER, signer TEXT, digest TEXT, first_seen INTEGER,
           accepted_digest TEXT NULL, accepted_at INTEGER NULL)
  -- since migration 5 (M6.0.6, D132): a node whose signatures did not verify at its last decode (§6.3); parts are bits
  -- (1 name, 2 key, 4 content: `content key` before D144, no migration), digest one token per failed part,
  -- first_seen and accepted_at unix seconds. Written
  -- with the node's `remote` row (`write_rows`; the Photos tree with its `photos` row), deleted when it verifies or its
  -- remote row goes; an upsert keeps first_seen and the accept. Loaded with the rows at mount (the tree's remote states
  -- carry the failures) and into the tree's memory (digest and accepted digest per link, for the refusals).
```

**Migrations:**
- Numbered SQL files, applied in one transaction at startup.
- A downgrade is refused.
- Migration 4 (M5.6, D105) creates `queued`.
- Migration 5 (M6.0.6, D132) creates `signatures`; a store from before has no found nodes until its nodes are decoded
  again.
- Migration 8 (D151) adds `inodes.content_link` and `content_rev` (`ALTER TABLE ... ADD COLUMN`, no rewrite). A kept file
  stored before it has lost the revision already: it still loads as an empty staged file.
- `inodes.state`, `inodes.nlookup_persist`, `remote.trashed` and `revision_blocks.sha256` are not used.
- `pdmount reset --keep-login` deletes the store, staging and block cache (the further trees' under `trees/` too, D110); the session, the SDK caches, `proton-root.json` and the device identity stay. It is refused while the journal has pending rows; a refusal for further trees names their `trees/<key>/` directories. `--orphan-trees` moves those trees' state to `orphaned/tree <key> (<time>)/state/`, with a manifest that `status` lists, instead of refusing: a gone share's kept state cannot be uploaded by mounting it (D118).
