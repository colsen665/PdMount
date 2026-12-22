# 2. Background and findings

## 2.1 Prior attempts

| Attempt | Approach | Outcome | Lesson |
|---|---|---|---|
| protonfuse (Aug–Sep 2026) | Rust/fuser 0.18, drove the official `proton-drive` CLI as a subprocess REPL; whole-file download on open | Read-only. 1–2 s per operation; rsync of a 200 KB repo took 3.5–6.5 min. Mounts hung and once required a reboot | No subprocess. Resolve by node id, not by path from the root. No global mutex. Never panic in callbacks |
| Official CLI (Bun build of ProtonDriveApps `sdk/cli`) | Path-based commands | 12k root-folder resolutions and 18k `children` calls in 7 days of logs; p50 API latency 222 ms | Cost grows with path depth. Use events, not tree walks |
| pdcli 0.3.1 / 0.4.0 mount | Community SDK, fuser 0.17 sync trait, whole-file cache plus journal | Write-sync bugs break rsync and git (verified by the user) | See `docs/pdcli-evaluation.md` |

## 2.2 SDK findings that shape the design

Found in 0.4.0, the version the fork started from; the evidence cites 0.5.1. Upstream 0.5.0 fixed F2 and part of F8; the
rest are fixed in the fork (`docs/sdk-patches.md`, which also lists what else upstream changed). All of them are hidden
behind the `Backend` trait.

| # | Finding | Evidence | Patch |
|---|---|---|---|
| F1 | File nodes report `storage_quota_consumption` as `claimed_size` and the revision `creation_time` as `claimed_modification_time`. The revision XAttr is never decrypted, so st_size and st_mtime are wrong | `sdk/node/mod.rs:1393-1425` | P4 |
| F2 | 0.4.0 listed only the first 10 blocks, so files over 40 MiB were truncated. Fixed upstream in 0.5.0, which pages the listing inside `create_download_state` but has no public listing and refuses an unsorted page; P1 now only provides the sorted, public listing | `sdk/node/revision.rs:233-270`, `sdk/node/download.rs:18-19` | P1 |
| F3 | Block SHA-256 is not verified; there is no manifest signature check | `sdk/node/download.rs:547-561` | P2 |
| F4 | `download_range` rebuilds revision and block state on every call | `sdk/node/file/download.rs:173-212` | P3 |
| F5 | One whole-file transfer at a time per client (`Semaphore::new(1)`) | `sdk/node/transfer.rs:19` | P7 |
| F6 | Upload returns only `NodeUid`, not the new revision | `sdk/node/file/upload.rs:134-139` | P6 |
| F7 | Errors are `anyhow` strings | `sdk/api/file.rs:163-185` | P8 |
| F8 | No 401 refresh in requests, and a failed refresh keeps the old tokens and reports success. Partly fixed upstream in 0.5.0: a failed refresh is logged, fires `refresh_token_expired` on code 10013 and no longer broadcasts the old pair, but still returns `Ok` | `rs2/auth.rs:194-220` | P9 |
| F9 | Folder mtime is ignored on create and never decoded | `sdk/node/folder.rs:121`, `:111` | P5 |
| F10 | Revision XAttr carries custom keys (flattened `additional_metadata`), so POSIX mode can be stored remotely | `sdk/client.rs:800`, `:829`; `sdk/api/attr.rs:53-56` | (P4 to read) |
| F11 | New-revision drafts send `CurrentRevisionID` (an optimistic-concurrency base), and rename/move send `OriginalHash` | `sdk/node/draft.rs:194-197`; `sdk/api/links.rs:562`, `:638` | P11 |
| F12 | Events contain only ids and type (`Delete=0, Create=1, UpdateMetadata=2, UpdateContent=3`, `link_id`, `parent_link_id`, `is_trashed`), plus `more` and `refresh` flags | `sdk/api/events.rs:143-214` | — |
| F13 | Login is only the browser session fork; `on_sign_in(url, code)` callback | `rs2/session.rs:240-250` | — |
| F14 | `get_node` and `enumerate_nodes` (one `get_node` per id, 8 at once) answer from the SDK's entity cache, which revision commits and other devices' changes do not update; `get_node_uncached` evicts the entry and fetches it again; `get_nodes_uncached` (P13) does that for many links, 50 per `get_details`. Folder listings (`NodeBatchLoader`, 50 links per `get_details`) are always fresh but do not refresh that cache. Seen on the real API in M2.10 (D035). 0.5.0's new `get_node_hierarchy` (a node and its ancestors) reads through the same cache, one `get_node` each | fork `8c7ff8b`: `client.rs:556-563`, `node/operations.rs` (`get_node_metadata`, `enumerate_nodes`), `node/mod.rs` (`NodeBatchLoader`); `sdk/client.rs:601` (`get_node_uncached`), `:716-738` (`get_node_hierarchy`) | — |
| F15 | Rename and move fetch the node's name hash fresh right before sending it as `OriginalHash`, so the server's check never fails; decoded nodes drop the hash | fork `7c92076`: `node/operations.rs` (`rename`, `move_single`) | P14 |
| F16 | Link details (`v2/volumes/{id}/links`) carry the trash time as `TrashTime`; the SDK reads `Trashed`, so every node looks untrashed | fork `7c92076`: `api/links.rs` (`LinkDto`) | P15 |

## 2.3 Environment (development machine)

- Gentoo, libfuse/fusermount3 (setuid), `/home` on btrfs, so `FICLONE` reflinks are available.
- `/etc/fuse.conf` has `user_allow_other` commented out. fuser rejects `AutoUnmount` without `allow_other`/`allow_root`
  (`fuser/session.rs:163-171`), so the design must not depend on it (14-cli-socket-operations.md §14.4).
- pjdfstest and fsx are not installed; agents build them from source in `<tools dir>/` (15-testing-strategy.md §15.1).

## 2.4 Official SDK constraints (`cs/README.md`)

- Third-party clients must send an honest `x-pm-appversion` (`external-drive-<name>@<version>`). They must use event-based sync rather than
  frequent tree walks, and must back off on errors.
- Login must show that the app is third-party and not officially supported by Proton.
- A cryptography migration is announced for the end of 2026 or early 2027. Old clients will stop working (17-risks.md §17).
