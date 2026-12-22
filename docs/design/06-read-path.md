# 6. Read path

## 6.1 Block map

- Proton stores content in plaintext blocks of 4 MiB (`sdk/node/revision.rs:34`), encrypted per block. Offsets come from
  `Common.BlockSizes` in the revision XAttr (`sdk/node/file/download.rs:165-170`). If that field is absent, offsets assume a uniform 4 MiB size and are
  validated against the decrypted lengths. The fork reads each XAttr field on its own, so one that does not decode drops
  only itself, and sorts the block sizes of revisions created before 2025-01-01 in descending order, as the JS SDK does
  for a Windows client that wrote them unsorted (P4 and P3 amended, M6.0.4.11).
- Sizes are the uploader's claim, so they are bounded before they size anything (S-5, S-6):
  - A file's size is the sum of its claimed block sizes when the revision has them (saturating); a claimed `Size` that
    differs is logged at DEBUG and ignored. Without block sizes, the claimed `Size` is used, and staging bounds it (07-write-path.md §7.1).
    Without either the size is unknown (the fork no longer takes the encrypted storage size for it, P4 amended): the
    adapter shows the storage size, an upper bound, and logs it once per node at WARN; the last block then reads as EIO
    rather than the file showing empty.
  - A layout (`cache/layout.rs` `Layout::new`) refuses, as `Integrity` (EIO), a declared block above 4 MiB, an empty block
    before the last, and declared sizes that do not add up to the file size. A block fetch refuses an expected length
    above 4 MiB before it takes a buffer.
- **Block lists by range** (M6.0.11, D135; fork P30; `pdmount-backend/src/block_lists.rs`, shared by the adapter and the
  fake). The layout comes from the node's claimed block sizes when the revision read is the node's active one and has
  them (the SDK's node cache, no listing); otherwise from the whole listing, verified, with the sizes of the listed
  revision (P30 `listed_block_sizes`). A block read lists only its page: 20 blocks from the page's first index (the JS
  SDK's `BLOCKS_PAGE_SIZE`, `cs/client/js/src/internal/download/apiService.ts:8`; C# and the fork use 10), each listed
  block with its storage target, its hash and the content key. A target is used for 10 min after its listing (the
  storage token lives 30 min, P2); an expired one is listed again with its page alone, under that page's lock, so the
  file's other downloads go on. Background work lists a block ahead of its download, in its turns
  (`Backend::locate_block`, D153, D155): one page per call, the block's own when it was never listed, then the pages
  the manifest still lacks, and the verification with the last. The block's own page is listed again for its age only
  once the manifest lacks no page (verified, or not after a failed verification), so calls further apart than 8 min
  still end the walk. A listing of one page takes one
  call, one of `n` pages `n` calls, plus one when the block's own target is older than 8 min by the end of the walk.
  Besides its page, the verifying call may ask for the signer's keys; on the Proton backend, while the count is not
  known, each call asks for the node (`get_node`, for its claimed sizes), and a layout without claimed sizes then reads
  the listed revision's sizes (`listed_block_sizes`, a revision listing when the page's answer carries none).
  `Backend::block_located` says without a request whether a download would make one: a target listed less than 8 min
  ago (a fifth of the 10 min kept for the wait for a download slot) and the manifest verified; a block that is not is
  located again before a pin's or a local-only file's download (05-low-latency.md §5.3). Without a claimed count, a
  page shorter than asked for marks the end of the listing. The list of a located block is not dropped before its
  download or its target's 10 min. With a claimed count, a page that answers fewer blocks than asked for, not past the
  end, is followed by a listing from the block itself, so a server that caps the page size still finds every block;
  without a count such a page is taken for the end, and the manifest of a capped listing fails (`Integrity`).
- **The manifest still comes first** (S-4, P17): the listed hashes are authenticated by the revision's manifest
  signature, which covers every block, so the first read of a revision lists the other pages in order, one at a time,
  beside its own download, and gives its bytes only once the manifest verified and lists the hash the block was
  checked with. The listing ends at the claimed number of blocks (without one, at a short page; a listing cut short
  fails the manifest). The verified hashes stay while the adapter keeps the revision (256 revisions, idle ones dropped
  first), so a page listed again after its 10 min needs no new verification: its hashes must equal them. A large
  file's first read thus waits for max(its page and download, the whole listing), where it waited for the whole
  listing and then the download: 9 pages for a 650 MiB video instead of 17, the download beside them. A manifest that
  does not verify fails the read (`Integrity`, EIO) and is listed again at the next read, as before.
- A block download that meets an expired target (404, `sdk/error.rs:38-40`) refreshes that block's target itself,
  through a one-block listing (P2). A block the listing no longer has, or whose fresh target is missing as well, is an
  integrity error (§6.3). The official clients also refresh one block's target per 404 (M6.0.9, parity R6). This
  request is the download's own, also for background work: a pin's or a local-only file's download, or a small file's,
  that meets a refused target refreshes it outside a turn (D155).
- Sizes per revision are persisted in `revision_blocks`; hashes and URLs are not.

## 6.2 Cache layers

| Layer | Key | Content | Limit | Eviction |
|---|---|---|---|---|
| RAM LRU | `(link, rev, idx)` | decrypted plaintext blocks, in block pool slots | 32 MiB (`cache.ram_bytes`, at least 16 MiB), reserved at startup | LRU per pool class, when a slot is needed |
| Disk | `(link, rev, idx)` → `cache/blocks/xx/<blake3(key)>` | nonce ‖ XChaCha20-Poly1305 (key = `blake3::derive_key("pdmount block cache v1", cache master key)`, AAD = block key) | `cache.max_bytes` (10 GiB), 90 %/80 % watermarks on the unpinned bytes, of all trees together (14-cli-socket-operations.md §14.5) | LRU by `last_access`, kept ordered in memory; RAM hits count too (stored in batches every 60 s) |

Revisions are immutable, so cache entries never need invalidation, only eviction.

The disk layer can get its key after the start (D106): a daemon that starts before the keyring answers opens the index
(`cache_blocks`) without a cipher. Eviction, pins and the `cache` commands work; reads miss (never "corrupt", so nothing is
deleted), and downloads go to RAM only, nothing is sealed or seeded. `BlockCache::unlock` sets the key once.

The RAM LRU is sized to the working set of blocks being read, not to a long-term cache: a block arrives as 4–32 FUSE reads of
at most 1 MiB, and without it each read would decrypt the whole block again (AEAD per block). Long-term caching of file
content is the job of the kernel page cache (layer 1, 05-low-latency.md §5.4, `FOPEN_KEEP_CACHE`) (D049).

**Block pool (D049, `crates/pdmount-core/src/pool.rs`).** All of `cache.ram_bytes` is reserved when the cache opens, so after
startup the cache makes no block-sized allocation:
- One anonymous mapping per size class (`MAP_PRIVATE | MAP_ANONYMOUS | MAP_POPULATE`, never `MADV_FREE`): it is resident
  from the start and stays so. The classes hold blocks of up to 64 KiB, 1 MiB and 4 MiB; each slot is 40 bytes larger, room
  for the nonce and tag of a sealed block, so a slot is laid out like a disk-cache file with the plaintext at offset 24.
- The split is fixed: about 5/8 to the 4 MiB class, rounded to whole slots, 1/4 to the 1 MiB class and the rest to 64 KiB.
  The 32 MiB default gives 5, 7 and 79 slots: one 4 MiB slot per download in flight (§6.4). The 4 MiB class needs at least
  2 slots (a read across a block boundary holds two), so `cache.ram_bytes` must be at least 16 MiB.
- A block uses the smallest class it fits in. A free list per class hands out slots; a slot frozen into `Bytes`
  (`Bytes::from_owner`) goes back when the last clone is dropped. The RAM LRU holds those `Bytes`, so a reply holding a
  clone keeps its slot alive after eviction; the LRU's size counts slot sizes, so it never exceeds `ram_bytes`.
- Taking a slot when none is free evicts LRU entries of that class until one is. If every slot of the class is still
  referenced, the hot path (`get_local`) never waits: it reads into a heap buffer, counted in `cache_pool_fallbacks`, and
  does not insert the block into the LRU. The slow path (downloads, `seed`) waits up to 5 s for a slot of its class to be
  freed or become evictable, then falls back the same way.
- A read holds at most 2 blocks at once (`READ_BLOCKS_HELD`): it copies each block out as it arrives and drops it, so a
  read over many small blocks cannot pin a whole class and make its own downloads wait.
- Disk-cache hits are read (`pread`) into a slot and decrypted in place; blocks for the disk cache, from `seed` and from
  downloads, are sealed in place in a slot (`seed` blocks do not go into the LRU).
- Downloads go straight into a slot: `Backend::fetch_block_into`. The fake reads its blob into it; the Proton adapter
  overrides it: `download_verified` writes through a cursor over the slot, after a check of the claimed size. The slot is sealed, written to the disk cache and opened again in place, then goes into the LRU.
- **Replies:** a read inside one block (the common case) is answered with that block's `Bytes`, sliced to the range;
  `ReplyData::data` copies it into the kernel. Only a read across blocks assembles, into a scratch slot of 1 MiB (the
  largest FUSE read): 4 of them, one per fuser thread, reserved with the pool and not part of `cache.ram_bytes`. The hot
  path takes the heap if none is free (`cache_pool_fallbacks`); the slow path waits up to 5 s for one, after the first
  block is there. Larger reads (materialization across blocks) and reads of dirty inodes from staging (§6.5) use the heap
  as before (`ReadData::Owned`).
- `pdmount stats` shows the slots in use per class (`cache_pool_slots_<class>`, `cache_pool_slots_scratch`).
- Outside the cache, streaming loops over files (hashing a staged file before upload) use a 64 KiB buffer on the stack,
  not a heap buffer per call: once glibc has raised its mmap threshold, freed heap buffers of 1 MiB and more stay in its
  arenas, and per-upload churn of them made RSS grow in the soak (M3.19).

**Never evicted:**
- Blocks with `pin = 1`, the current revisions of pinned files (05-low-latency.md §5.3, D060), which are also not counted against the cap (their size
  is reported apart). A revision's later blocks and `seed`s get the same value, and a revision let go is evictable by its last use.
- Blocks of a revision a staged file still reads, that is, the `base` of a staging that is not fully materialized. Each staging
  holds this protection for as long as it has a base, however it ends, so it comes back at mount when the staging is reopened. It
  follows `base`, not `base_rev`: an upload's new precondition does not change where the unmaterialized bytes come from.

Open handles have no protection of their own: the kernel page cache and the RAM LRU serve them, and a block evicted under one is
fetched again.

The watermarks are also checked when the cache opens, so a lowered `cache.max_bytes` applies at mount, not at the next insert.

**Orphan sweep.** Once per mount, a background task without API calls removes files in `cache/blocks` that have no row, and rows
whose file is missing (both left by a crash). It holds the index mutex only to drop the rows of one directory. Files younger than the
sweep's start (less 2 s) are left alone: `put` renames a file into place before its row is queued.

## 6.3 Integrity

### 6.3.1 Blocks and manifests (P2, P17)

Each fetched block is checked against `BlockDto.hash_digest` (P2), and the manifest signature over the listed thumbnail and block
hashes is verified once per block map, when it is built (P17); a listed block without a hash fails it too. A block whose hash
does not match is fetched once more inside the SDK (a bit flip on the way, as the JS SDK retries it); a block still missing
after its target was refreshed is an integrity error too ("File contents are incomplete", C#'s `DataIntegrityException`;
P2 amended, M6.0.4.12). An encrypted block or thumbnail body that the fork downloads above 8 MiB (twice the 4 MiB
block every official client writes; the fork's limit, `MAX_ENCRYPTED_BLOCK_SIZE`) fails as an integrity error before
more of it is read, by its `Content-Length` or as soon as the received bytes cross the cap, and is not fetched again
(P2 amended, M7.0.5, D145); the body of a storage error is read up to 64 KiB and cut there (P2 amended, M7.0.7a).
PdMount's own Photos thumbnail reader (`download_thumbnail` in `proton.rs`) has its own, lower cap:
`MAX_THUMBNAIL_BYTES`, 1 MiB, encrypted or decrypted. The fork retries a failed connect, a timeout and a retryable status itself, but not a
connection that breaks while the block's body is read; the adapter fetches such a block once more, as the JS SDK
retries any failed block once, and a second cut is `Transient` (EIO for the read; M6.0.9, parity R6). A hash mismatch
is not retried by the adapter again. On mismatch: EIO, the
block (or, for the manifest, every block of that revision) is not cached, and the event is logged at ERROR. Disk-cache entries that fail AEAD authentication are deleted and re-fetched
transparently. Local corruption is treated as a cache miss, never as a fatal error.

### 6.3.2 Node metadata signatures (P27, D132)

Node metadata signatures (the name's, the passphrase's, a folder's hash key's and extended attributes', a file's content
key's and its active revision's extended attributes') are verified by the SDK when a node is decoded (fork P27); a
failure is kept on the node as an unverified author, not an error (D132 amended by the user, M6.0.6; D134 for the
choices it left open; D144 for the extended attributes; D146 for the key's digest):

- *Found:* the adapter reports a node's failed parts with the node (`RemoteNode::unverified`): `name`; `key` (the SDK's
  node author: the passphrase, a folder's hash key, the key a folder's content is encrypted to, and its extended
  attributes, and a file's content key); and `content` (the SDK's content author: a file's active revision whose
  extended attributes, mtime, size and digests, did not verify against the revision's signer or did not decrypt), the
  signer each claims, and a digest, one token per failed part (`<part>:<the first 16 hex digits>`): SHA-256 over the part, its claimed signer and what
  PdMount sees of what the signature covers (the decrypted name for the name; for the key the link and the hex of the
  fork's digest of the link's key material as the server sent it, `key_material_digest` (P27: the node key, the
  passphrase's signature and signature email, a file's content key packet and its signature, a folder's hash key and
  extended attributes; not the encrypted passphrase, which a move rewrites), so an accept holds for that key material
  only (D146); the link and the active revision for the content, so an accept holds for one revision). An all-zero
  key-material digest (a node not decoded from a link) is hashed as it is. It logs such a node at WARN once per node and process
  (at most 10 000 remembered). Whenever the tree applies a decoded node (a listing, an event's node, a fetch after a
  change) its remote state carries the failures; the tree keeps them in its store's `signatures` table next to the
  node's `remote` row (13-storage.md §13.2), with when it was first seen, and drops the row when the node verifies again or its remote
  row goes. A remote state the executor builds from its own change keeps the failures it had until the next decode. A
  node is checked only when it is decoded: one in a folder never listed on this device, or unchanged since its listing,
  is not checked again until a refresh (09-sync-engine.md §9.4) or `signatures check` lists its folder. A node decoded but not placed in
  the tree (an event's node in a folder never listed) is not recorded; it is found when its folder is listed. The Photos tree does the same with
  the photos whose names it fetched.
- *Mode per root:* `signatures = "refuse" | "warn"` (appendix-b-configuration.md): the profile's key is My Files', each `[[roots]]` entry
  has its own; `refuse` by default for My Files, Photos and a test tree on the user's own volume, `warn` for shared roots
  and a test tree on another user's volume. In `refuse` mode a found node is listed under its name and `stat` works,
  but opening it (files and folders), renaming, moving and deleting it, replacing it by a rename, and changing its mode,
  size or mtime answer EACCES (appendix-a-error-mapping.md), until it is accepted; nothing is created in, moved into or renamed within a
  folder whose `key` part failed (the new name and content would be encrypted to that key). A node whose name alone
  failed takes new entries. `warn` only records and announces it. Photos is read-only: there only the open is refused.
- *Accept:* `pdmount signatures accept <id>` (14-cli-socket-operations.md §14.2) stores the node's digest as accepted on this device and profile; the
  node is handled as verified while each of its failed parts' tokens is among the accepted ones. A part that verifies
  later needs nothing; a new part, another claimed signer, (for the name) another name, (for the key) other key
  material, such as a node key or content key the server swapped under the same signer, or (for the content) another
  active revision asks again; a rename, a move (of a node that is not anonymous) or a new revision keeps an accept of
  the key (a move of an anonymous node changes its digest, but its `key` part then most likely verifies: the move
  signs it anew). A node whose accept stops covering its failures (other key material, a new part, another signer)
  is refused again: the tree logs it at WARN with its link and what changed ("key material or its signer changed
  since the accept", "`<part>` changed since the accept" or "`<part>` failed since the accept") and counts it with the
  newly found nodes of the notification. A row stored before D144 with the part `content key` (the same bit) is shown as `content`
  and refuses until the node is decoded again; an accept of it asks again then. An accept of a `key` token from before
  D146 (over the link and signer only) covers its stored row and asks again once the node is decoded again. The id is the first
  8 hex digits of the BLAKE3 hash of the node's link; an id that names two nodes is refused.

### 6.3.3 Writes bound to the key material (D146)

- *Writes bound to the key material* (D146 amended, M7.0.7): the tree keeps each node's key material from its last
  decode (`RemoteState::key_material`, the `remote` row's `key_material` column since schema 7; a node made here
  learns it from its event's echo, without a listing). Every write the executor sends (a new folder or file, a
  revision, a rename or move, a move aside, the pending marker's writes) passes what the tree knows of the nodes it
  encrypts to (`Engine::keyed_write`): the parent it writes into (`Into`: its `key` part must verify or be accepted)
  and the node it changes (`Itself`: every part). The tree's refusal is asked first, so a change queued before its
  node or folder was refused is not sent either. When the backend answers `KeyMaterialChanged`, nothing was sent; the
  node decoded again gives the tree its key material and failures, through its row as a listing would (so the
  `signatures` table and the re-refusal above follow), and the write is refused if the tree now refuses that node, or
  else sent once more with the new key material; a second change, or a node that could not be read again, fails the
  step as an error that backs off and parks after the usual attempts. A refused write is parked with the reason
  ("refused: the signatures of the folder it is written to do not verify; see `pdmount signatures list`") and the
  node's next `close` or `fsync` answers EACCES (also an `fsync` in `remote` mode, which otherwise answers EIO for a
  parked entry; `pdmount sync` names the entry and its reason). The parked entry keeps the link of the node that
  refused it (in the journal's memory, as the park itself): `pdmount signatures accept` of that node retries it, as
  `pdmount queue retry` would, and clears the EACCES the refusal left for the node's next `close` or `fsync` (`queue
  retry` alone keeps it), leaving other parked entries alone (M7.0.7c); `queue retry`, a new change of the node
  or the next mount also send it. A refusal by two nodes parks with the first; its accept retries the entry, which the
  second then parks again with its own link. A step refused while the accept runs looks again after it parks, so it
  is not left behind. After a restart nothing is parked, and the entry's next step finds the refusal again if it
  still holds. A node without known key material (a row from before schema 7 until its next
  decode, a folder made here until its echo) is not checked. In the fork the check sits where a write reads the
  node's secrets (P27, M7.0.7a), so a secrets cache entry with other or no key material is decoded fresh first.

### 6.3.4 Reports and `signatures check` (D132)

- *Reported:* `pdmount signatures list [--json]` (id, root, state, path with an unverified name marked, failed parts,
  claimed signer, first seen); a desktop notification per tree at most every 10 minutes with the count of nodes newly
  found or no longer covered by their accept ("N files or folders newly found with signatures that do not verify, or no
  longer covered by their accept; see `pdmount signatures list`") and the command, never names (unverified remote text); a `Signatures:` line in `status` for My Files and each
  further tree when there are any; an INFO log line per batch found besides the adapter's WARN.
- *`pdmount signatures check [<path>]`:* lists every folder under the path in My Files, or every folder of every tree
  without one, from the server through the tree (D054: a fresh listing), one listing per background turn as a refresh
  (09-sync-engine.md §9.4, D027), and counts the folders listed, the nodes decoded and the unverified ones; the folders it lists stay
  listed. In Photos it reads every photo's node again, a batch per turn. It runs in the daemon; the command shows its
  progress every 10 s and a summary, exit 1 when a folder could not be listed. On the real account it counts as a
  long-running test (D030). One check runs in the daemon at a time; the command polls it each second.

### 6.3.5 Server time (P29, D133)

Every signature (manifests, node metadata, memberships, address key tokens) is verified at server time, the time the
SDK dates keys and signatures with, not at the device clock (fork P29, D133): on a device whose clock is slow, what was
signed in its last seconds verifies instead of failing (EIO for a manifest, an unverified author for metadata).
Server time is the device clock plus the SDK's offset, one per process, taken only from the answers of the Drive API
host (its `x-pm-date`, else `Date`; not block storage or public links). The first offset after a start is adopted only
within a day of the device clock, else it is refused with a WARN in the log and the device clock is used; a later
change of more than a minute is adopted only when a second answer confirms it, a smaller one of 2 s or more at once,
and the time never goes back by up to a minute (fork P19 as amended). `doctor`'s clock line shows the offset (14-cli-socket-operations.md §14.2).

## 6.4 Scheduling

- **In-flight dedup:** a `HashMap<BlockKey, Shared<BoxFuture<…>>>` running a spawned task means readers, readahead, prefetch, and materialization share one download.
- **Four priority classes** with separate permits: interactive (reads and foreground materialization), readahead (also materialization and base reads for uploads), prefetch, and scan (1 permit, below).
- **Transfer limits (D033), kept slightly below the official SDKs:**
  - Downloads: at most 5 blocks in flight over all classes. The C# SDK allows 6 block transfers per direction, shared by
    all files (`cs/client/cs/src/Proton.Drive.Sdk/ProtonDriveClient.cs:28`, `Nodes/TransferQueue.cs:39-41`); the JS
    SDK 5 files (`download/queue.ts:17`) with up to 10 blocks each (`download/fileDownloader.ts:22`). Readahead (2) and
    prefetch (1) together leave interactive reads 2, and 1 while a scan download (1, D111) runs too.
  - Uploads: `upload.concurrency` (4, at most 4) files at once, with at most 5 blocks in flight over all of them (D058):
    the drive client is built with P7's `with_max_concurrent_file_transfers(upload.concurrency)` and P18's
    `with_block_transfer_parallelism(5)`; the SDK's own defaults are 1 file and 6 blocks. The official limits are 5
    files with 5 blocks each and 40 MiB in total (JS, `upload/queue.ts:11,20`, `upload/streamUploader.ts:69`) and 6
    files with 6 blocks in total (C#). The client's download queue gets the same limits: the adapter's block
    downloads (`download_verified`) take a block permit from it, 5 now as `DOWNLOADS` above (before, 6), and take no
    file permit.
  - *Per session* (D110): Proton's rate limits are per session and user (`cs/README.md:40`), and a daemon's trees share
    one session and one drive client (`ProtonBackend::tree`, so the client's queues above are already shared). PdMount's
    own limits are counted the same way: one `pdmount_core::limits::SessionLimits` per daemon, made by My Files' engine
    and passed to every further tree (`EngineOptions::limits`, and `PhotosOptions::limits` for Photos), holds the download permits (5 in total, per class as
    above), the `upload.concurrency` permits (an upload takes one of its tree's and one of the session's) and the gate of
    the background turns (05-low-latency.md §5.3), so a request a user waits on in any tree holds back the background work of all. Photos'
    readahead takes the same two readahead permits as the engines' (D135). An
    engine opened without one (tests) has its own. Not shared: the FUSE slow-path limit (64, per mount, as the kernel's
    `max_background`) and each tree's journal steps other than uploads (one at a time per tree). A batch of Photos'
    thumbnails holds the session's prefetch slot while it downloads (D120), taken after its background turn ended: no
    turn is held during a download or the wait for a permit, and no permit while waiting for a turn (D153). Pins and
    local-only files' content locate each block in turns first, when it needs a request (D155), then take the prefetch
    slot for its download alone. A pending
    marker's block (at most 4 KiB) takes none of these permits but one of the client's 5 block permits, and a permit of
    its own (`SessionLimits::markers`): one marker at a time over the session, so hanging ones cannot take all 5 (D153).
  - *Raising (D120, D153):* scan and prefetch have one permit each, so their downloads queue. A read that joins a
    download still waiting for its class's permit can raise it, and the download waits for a permit of the reader's class
    instead: a read a user waits on raises both to interactive, a scan read raises a prefetch download to scan, where an
    interactive read can raise it once more. A block raised to scan counts against the scan share, as it was downloaded
    in that class. A readahead raises nothing: nobody waits on it, and a user's read that needs the block joins the
    download itself.
- **Seeding:** after a successful upload, the snapshot is split into blocks and inserted under the new revision. When git reads a pack it
  just wrote, nothing is downloaded.
- **Bulk-read guard (D081, D111; `crates/pdmount-core/src/scan.rs`, `[scan]` in appendix-b-configuration.md).** A thumbnailer, a content-type
  sniffer or a recursive `grep` opens many files and reads the start of each; as interactive reads they would take every download
  slot, readahead and the block cache. One guard per session sees the opens of every tree (My Files and the further roots, 14-cli-socket-operations.md §14.5):
  My Files' engine makes it (`ScanGuard`) from `[scan]` and the profile's cache cap and passes it to every further tree through
  `EngineOptions::scan`, as the connectivity is (14-cli-socket-operations.md §14.5.1). The engine, not the FUSE layer, notes the opens, so every tree is
  covered and the router is untouched.
  - *Detection:* only opens for reading alone count, and only those a program asked for (not the engine's own reads, not
    `O_CREAT` of an existing file). A scan begins
    when `scan.opens` (10) different files were opened within `scan.window` (5 s), counted over all trees, and ends at an open after
    which at most one file was opened within the window. A handle is classed when it is opened: one opened while no scan runs is
    interactive for good, so opening one photo after a scan stays fast.
  - *Scan reads* are the reads through a handle opened during a scan until `scan.first_bytes` (8 MiB, two blocks) were read through
    it; the rest of the file is read interactively, so a large file copied whole is held back only at its start. A scan read that
    needs the network (its block list or a block that is neither cached nor being downloaded) first takes a turn of the guard's
    gate (`gate.rs`): one at a time over the session, starts `scan.interval` (100 ms) apart, and none while a request a user waits
    on (an interactive read, a listing, a write that fetches) is in flight in any tree. A turn waits at most a third of
    `timeouts.block` (20 s), then the read goes anyway, so the guard slows a scan but never makes it time out. The download takes the
    scan permit and a download slot; scan reads do not hold back the tree's background work (05-low-latency.md §5.3) and get no readahead. An
    interactive read that joins a scan download still waiting for the scan permit raises it: the download waits for an
    interactive permit instead, so a user's read never queues behind the scan (D120).
  - *Cache share:* blocks that scan reads stored on disk are tracked by the guard, by age; above `scan.cache_share` (10 %) of
    `cache.max_bytes` the oldest of them are evicted, whichever tree holds them (pinned and protected blocks excepted). An
    interactive read of such a block takes it out of the scan blocks, and so does any download of it other than a scan read's, a
    pin of its revision, and its leaving the disk by another path (the cap, `cache gc`, a wipe, a corrupt file; D120), so the
    share counts only scan blocks on disk. The share is not kept across a restart: earlier scan blocks
    are ordinary blocks then. The RAM pool is shared as before (§6.2).
  - The guard is per session, not per process: during a scan, a file another program opens is classed as part of it.
    `scan.opens = 0` turns the guard off.
- **Slow downloads (D137; `crates/pdmount-core/src/slow.rs`).** A read a user waits on (not a scan read) that has waited
  5 s on the slow path, in any tree (an engine's `Engine::read`, Photos' `read`), reports its file to the session's
  `SlowReads` (on the guard, so one subscription sees every tree; a file is its tree's seat and its inode): a `Began`
  with the file's name as the tree shows it and its size, once per file while any of its reads still waits, and an
  `Ended` when the last of them got its bytes or failed (also when it is cancelled). The wait measured is the read's own,
  layout and blocks: a read served from the cache, or by a readahead that arrives in time, never reaches 5 s. One timer
  per slow-path read (`tokio::time::timeout` around the read's future, which goes on after it fires), none for a scan
  read and none while nothing subscribes; the hot path (`read_local`) is unchanged. Only reads through the kernel are
  measured: the engine's own reads of a file (`read_whole`, for `.pdignore`) go around the timer, as nobody waits on them.
  The daemon's notification is 14-cli-socket-operations.md §14.4.

## 6.5 Reads of dirty inodes

Materialized ranges come from staging. Unmaterialized ranges come from the base revision through the cache. Reads past the staging size
return EOF. Base ranges are fetched without the staging lock; a write meanwhile can move them, so the read plans again and
fetches only what is still missing (up to 8 times) instead of failing.
