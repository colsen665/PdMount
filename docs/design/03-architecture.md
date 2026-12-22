# 3. Architecture overview

## 3.1 Workspace

The tree goes down to crates and directories. The file-level map of each crate is the "Module map" section of its
root's module doc (`lib.rs`, `main.rs`), and of each module with submodules (`engine.rs`, `cache.rs`, `photos.rs`,
`daemon.rs`, `roots.rs`, each directory's `mod.rs`); `scripts/check-module-maps.sh`, run by `scripts/ci.sh --quick`,
checks that every `mod` is named there (D147). A directory the tree leaves out (`vfs/`, `poller/`, `proton/`,
`commands/status/`, …) holds the unit tests of the file beside it.

```
PdMount/
├── Cargo.toml                 workspace; [patch.crates-io] → SDK fork at a pinned rev
├── crates/
│   ├── pdmount-core/          no fuser dependency; all logic; unit and property tests; tests/: the block pool's allocations (D049)
│   │   └── src/               map: lib.rs
│   │       ├── engine/        `impl Engine` by job, the journal store (map and lock order: engine.rs); tests/: one file per topic
│   │       ├── cache/         block cache (map: cache.rs)
│   │       ├── photos/        the Photos tree (map: photos.rs)
│   │       └── store/         SQLite store and its migrations
│   ├── pdmount-backend/src/   the Backend trait and its implementations (map: lib.rs)
│   │   └── fake/              in-memory Proton model for tests (map: fake/mod.rs)
│   ├── pdmount-fuse/          fuser::Filesystem over the engine, mounts; tests/: mounted tests
│   │   └── src/               map: lib.rs
│   └── pdmount/               the binary; tests/: `service` against stub managers, golden unit files
│       └── src/               CLI, daemon, control socket (map: main.rs)
│           ├── daemon/        the mount daemon: start, run, stop, unmount, reset (map: daemon.rs)
│           ├── roots/         further roots (map: roots.rs)
│           ├── service/       the daemon under a service manager or the desktop session (map: service/mod.rs)
│           ├── notify/        desktop notifications (map: notify/mod.rs)
│           ├── session/       the Proton session and its secrets (map: session/mod.rs)
│           ├── commands/      the commands (map: commands/mod.rs)
│           └── probes/        probes of the real account (map: probes/mod.rs)
├── tests/
│   ├── scenarios/             r*.sh, g*.sh, a*.sh, n1, e*, x*, m*, queue, ops, kill9, … (VERIFY_MODE); run-all.sh
│   ├── pjdfstest.sh           runner: the subset, expected failures from pjdfstest.list
│   ├── pjdfstest.list
│   ├── fsx.sh
│   └── soak.sh
├── scripts/
│   ├── ci.sh                  local CI
│   ├── bench/                 benchmarks: read, latency, M4 exit benchmarks
│   ├── repro/                 probes and reproductions (keyring, session end)
│   └── testdata/              the M1 dataset
└── docs/
```

**Adapted from pdcli (MIT, with attribution in file headers):**
- `pdcli/credentials.rs`: keyring storage with a 0600 file fallback
- `pdcli/pdignore.rs`: matcher only; the default list is emptied
- `pdcli/service.rs` (systemd user unit): rewritten as `service/install.rs`, which also supports OpenRC and runs the daemon in the foreground under the manager (D074, D093, D094); the XDG autostart entry (`service/autostart.rs`, D059) remains for desktop login

## 3.2 Backend trait

The core talks only to this trait, implemented by `proton::ProtonBackend` (SDK adapter) and `fake::FakeBackend`.

```rust
#[async_trait]
pub trait Backend: Send + Sync + 'static {
    async fn account(&self) -> Result<AccountInfo>;                              // username, root (cached)
    fn upload_block_size(&self) -> u64;      // plaintext block size of uploads (default 4 MiB); seeds the cache after an upload
    async fn root(&self) -> Result<RemoteNode>;                                  // the tree's root (My Files' for the main backend)
    async fn list_children(&self, folder: &LinkId) -> Result<Vec<RemoteNode>>;  // paginated inside
    async fn list_children_checked(&self, folder: &LinkId) -> Result<Listing>;  // {children, degraded}: children that do not decrypt named apart (D132); default: none
    async fn get_nodes(&self, ids: &[LinkId]) -> Result<Vec<Option<RemoteNode>>>;
    async fn get_nodes_checked(&self, ids: &[LinkId]) -> Result<Vec<NodeLookup>>; // Found, Absent or Degraded (D113); default from get_nodes
    async fn blocks(&self, file: &LinkId, rev: &RevisionId) -> Result<Vec<BlockInfo>>; // {index, plain_size?}
    async fn locate_block(&self, file: &LinkId, rev: &RevisionId, idx: u32) -> Result<()>; // one step of the metadata requests of a block's download, ahead of it: at most one page (D153, D155); required
    fn block_located(&self, file: &LinkId, rev: &RevisionId, idx: u32) -> bool; // whether that download would ask for nothing; no request (D155); required
    async fn fetch_block(&self, file: &LinkId, rev: &RevisionId, idx: u32) -> Result<Bytes>; // verified plaintext; default over fetch_block_into (probes, tests)
    async fn fetch_block_into(&self, file: &LinkId, rev: &RevisionId, idx: u32, buf: &mut [u8])
        -> Result<usize>;                    // into a pool slot (§6.2); required, every backend and wrapper implements it
    // The four writes that encrypt to a node's keys: each backend and wrapper implements the `_with_keys` form, which
    // checks the nodes it uses against `keys` (D146 amended); the plain form expects nothing (tests, probes, tools).
    async fn upload_new_with_keys(&self, parent: &LinkId, name: &str, src: UploadSource, meta: FileMeta, keys: &KnownKeys)
        -> Result<(LinkId, RevisionId)>;                                          // checks parent
    async fn upload_revision_with_keys(&self, file: &LinkId, base: &RevisionId, src: UploadSource, meta: FileMeta,
        keys: &KnownKeys) -> Result<RevisionId>;                                  // checks file; Err(RevisionConflict)
    async fn create_folder_with_keys(&self, parent: &LinkId, name: &str, mtime: SystemTime, keys: &KnownKeys)
        -> Result<LinkId>;                                                        // checks parent
    async fn rename_with_keys(&self, node: &LinkId, new_parent: Option<&LinkId>, new_name: &str,
        expect: Option<&NameHash>, keys: &KnownKeys) -> Result<()>;               // checks node and its (new) parent
    async fn trash(&self, nodes: &[LinkId]) -> Result<Vec<Result<()>>>;
    async fn revisions(&self, file: &LinkId) -> Result<Vec<RevisionMeta>>;       // oldest first; default Unsupported (tests, diagnostics)
    async fn latest_event_id(&self) -> Result<EventId>;
    async fn poll_events(&self, since: &EventId) -> Result<EventPage>;          // {next, more, refresh, events}; the backend's volume, called by its poller (§9.2)
    async fn storage_info(&self) -> Result<StorageInfo>;                          // used, max
}
```

`RemoteNode` carries the following fields:

| Field | Meaning |
|---|---|
| `link_id`, `parent_link_id`, `name`, `kind` | Identity, location, and type |
| `active_revision` | Current revision id |
| `size` | Plaintext size, from P4 |
| `mtime` | Modification time |
| `mode` | From the `pdmount.mode` XAttr, if present |
| `sha1` | Content digest, if present |
| `name_hash` | Name hash, used as `OriginalHash` |
| `trashed` | Whether the node is in the trash |
| `unverified` | The signatures that did not verify at decode (fork P27): parts, claimed signer and digest (06-read-path.md §6.3, D132, D144, D146); `None` when all did |
| `key_material` | The backend's digest of the node's key material at this decode (`KeyMaterial`, opaque to the core: the fork's `key_material_digest` in hex, the fake's own); `None` when unknown (06-read-path.md §6.3, D146 amended) |

`KnownKeys` is a list of `(LinkId, KeyMaterial)`: the key material a write expects of the nodes it uses. A backend
checks each node of the write that is in it (the parent of an upload or a new folder, the file of a revision, the node
and its new or current parent of a rename or move) before anything is written to or encrypted for it, and fails with
`KeyMaterialChanged { node, fresh }`, `fresh` being the node decoded again when that worked; a node not in it is not
checked (06-read-path.md §6.3).

`BackendError` is a typed enum: `NotFound`, `AlreadyExists`, `PermissionDenied`, `QuotaExceeded`, `FileTooLarge`, `TooManyChildren`,
`NestingTooDeep`, `RevisionConflict{current}`, `NameConflict`, `InvalidMove`, `RateLimited{retry_after}`, `Transient`, `Unauthorized`, `Integrity`,
`Offline`, `Unsupported`, `KeyMaterialChanged{node, fresh}`, `Other`.

A backend serves one tree: a volume and a root folder on it (D080, D110). `ProtonBackend::new` resolves My Files;
`ProtonBackend::tree(volume, root)` makes the backend of a further tree over the same session (`live` behind an `Arc`, so
a new login reaches every tree), client and transfer limits, and `account().root` and `root()` name that tree's root
(`root()` fetches it by id; My Files' keeps `get_my_files_folder`). `FakeBackend::tree` does the same on the fake.

A node the server returns but whose metadata cannot be decrypted, or whose name the SDK refuses, is `Degraded`, not
absent (D113, D119): `get_nodes_checked` tells the two apart, while `get_nodes` keeps answering `None` for both (the
default of `get_nodes_checked` derives from it; the wrappers forward it). The Photos tree keeps a degraded photo's name
(14-cli-socket-operations.md §14.5.4); `ShareTree` reports a root gone only when absent and a degraded shared file is `Transient` (14-cli-socket-operations.md §14.5.2); a
further tree's degraded root is `Transient` from `root()`.

The SDK's `BlockMap` (content key, URLs, tokens, hashes) stays inside the Proton adapter, memoized per revision for 10 minutes with
one fetch per revision at a time. The core sees only `BlockInfo` and asks for blocks by index.

## 3.3 Component diagram

```
             kernel (VFS, page cache, dcache)
                        │  /dev/fuse
        ┌───────────────▼────────────────┐
        │ pdmount-fuse  (n_threads = 4)  │  catch_unwind around every callback
        └───────┬───────────────┬────────┘
       hot path │ (RAM only)    │ slow path: Reply moved into a tokio task, with deadline
        ┌───────▼───────────────▼──────────────────────────────────────────┐
        │ pdmount-core                                                      │
        │  vfs ── access ── staging ── cache(RAM LRU │ disk blocks)         │
        │   │                  │            ▲                               │
        │   ▼                  ▼            │ fetch / seed                  │
        │  store (SQLite WAL, single writer, group commit)                  │
        │   ▲        ▲                ▲                                     │
        │   │   journal executor ── conflict ──┐                            │
        │   │        │                         │                            │
        │   └── sync engine (events) ──► invalidation channel ──► (§9.5)    │
        └────────────┬─────────────────────────┬────────────────────────────┘
                     │ Backend trait           │
        ┌────────────▼──────────┐   ┌──────────▼─────────┐
        │ proton adapter (SDK)  │   │ fake (tests)       │
        └────────────┬──────────┘   └────────────────────┘
                     ▼
              Proton Drive API
```

The channel's receiver goes to `pdmount-fuse`, whose notify thread calls `fuser::Notifier` (09-sync-engine.md §9.5).

## 3.4 Data flows

- **Read (warm):** kernel `read`, then vfs, then cache RAM hit, then reply from a slice of the block's pool slot (06-read-path.md §6.2). No disk
  access, no network.
- **Read (cold):** kernel `read`, then cache miss, then a slow-path task: `block_map` (memoized), then `fetch_block_into` a pool
  slot (06-read-path.md §6.2), then verify, then seal it in place for the disk cache and open it again, then insert into the RAM LRU, then
  reply from the slot. Readahead schedules the next blocks.
- **Write:** kernel `write` → access check → `pwrite` to staging, bump `content_gen`, reply. Then `release`
  → debounce → journal executor → snapshot → upload → commit to store (clean only if the generation is unchanged).
- **Remote change:** sync loop → `poll_events` → resolve nodes → one store transaction (apply and advance the cursor)
  → invalidation channel → notify thread → `inval_entry`/`inval_inode`/`delete` (09-sync-engine.md §9.5).
