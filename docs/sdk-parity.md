# Parity with the official SDK

A read-only check of the SDK fork and PdMount against the newest official Proton Drive SDK (M6.0.2, D099), done on
2026-11-18. The fixes are picked by the user in M6.0.4, after M6.0.5's recommendation. Upstream's changes since, and
the hashes its history rewrites changed, are at the end: "Follow-up to `js/v0.24.0`" (M7.0.1), "Follow-up to
`cs/v0.34.0`" (M7.0.3) and "Follow-up to `cs/v0.38.0`" (M7.0.9).

| Item | Value |
|---|---|
| Official SDK | `cs/v0.33.0` = `05c91159` (2026-11-05), the newest tag and upstream `main`; it contains `js/v0.23.0` (`8a44654a`) plus 28 commits |
| Fork | `pdmount-0.5` = `70f10ff` (P1–P19 on `base/0.5.1` = upstream `v0.5.1`, `e2e45bb`) |
| Upstream baseline | upstream 0.5.x ported the official SDK up to `8a44654a` (`docs/sdk-patches.md`, "Upstream 0.5.0 and 0.5.1") |
| PdMount | `worktree-M6` at `9818aa1` (M6.0.1) |

Citations: `cs/…:line` at `cs/v0.33.0`; `sdk/…`, `rs2/…` at upstream 0.5.1 (`base/0.5.1`); patched behaviour by its
patch (Pn); PdMount as `crates/…:line` at `9818aa1`.

**Status:** *same* (the fork and PdMount do what the official client does, or something stricter), *differs*, *missing*,
*not applicable*. **Severity:** High when a finding affects correctness, data integrity or the service rules of
`cs/README.md:38-47`; Medium when it costs requests, robustness or a visible oddity; Low otherwise.

## Summary

55 findings: 28 same, 16 differ, 7 missing, 4 not applicable. By severity: 4 High, 12 Medium, 9 Low, 30 without
action.

High:
- **W1:** blocks are uploaded without checking that they decrypt; the official SDKs verify every block before upload (P20).
- **R1:** one node that fails to decrypt fails the whole folder listing or event page; the official SDKs return it with
  its errors (P26).
  M6.0.4.3 (V-3, D130) covered part of it: in P13's batch a node under an undecryptable parent is degraded, and the
  poller gives up a page after three non-transient failures; a node that fails by itself in the batch, and listings
  through `NodeBatchLoader`, remain for P26.
- **R2:** one XAttr field that does not decode discards the whole XAttr, and the file then shows its encrypted size and
  reads as EIO (P4 amended).
- **R3:** block sizes written unsorted by a Windows client before 2025 make those files read as EIO; JS sorts them
  (P4 amended).

Nothing found breaks the service rules: identification, endpoints, retries, transfer limits and event cadence are the
official ones or below (§1, §5). The closest is E2: the last share used polls every 30 s until the daemon stops.

How it was done: the official C# and JS sources at the tag, the fork's `pdmount-0.5` against `base/0.5.1`, and
PdMount's adapter, engine and poller, read side by side; the 28 commits after `js/v0.23.0` read one by one. Two areas
(read path with auth, further roots) were searched by research agents and their High and Medium findings checked against
the code before they were taken in. Nothing was run against the real account.

## 1. Operational rules (`cs/README.md`)

`cs/README.md:38-47` is unchanged since `js/v0.21.0` (it says nothing about a number of volumes); D033 is the checklist
PdMount follows.

| # | Official behaviour | Fork | PdMount | Status | Severity | Proposed action |
|---|---|---|---|---|---|---|
| O1 | An honest `x-pm-appversion`, `external-drive-{name}@{semver}-{channel}` (`cs/README.md:46`, `:51-56`) | `AppVersionConfiguration` builds it (`rs2/utils.rs:47`), sent on every client (`rs2/client.rs:127-130`, `rs2/session.rs:125`) | `external-drive-pdmount@<version>-alpha` (`crates/pdmount/src/session/proton.rs:27-32`); PdMount's own timeline client is built from the session's HTTP client, so it carries the same headers (`crates/pdmount-backend/src/proton.rs:105-120`) | same | — | none |
| O2 | `x-pm-drive-sdk-version` names the SDK stack: `js@<version>` (`cs/client/js/src/internal/apiService/apiService.ts:178`), C# `<stack>@<version>` (`cs/client/cs/src/Proton.Drive.Sdk/Http/SdkHttpClientFactoryDecorator.cs:29`) | `rust@<crate version>` (`rs2/client.rs:131-134`, `:191-193`) | inherits the fork's | same | — | none: an honest value of its own, not an official one |
| O3 | Official endpoints only (`cs/README.md:45`) | `https://drive-api.proton.me/` by default (`rs2/client.rs:195-197`); P9 makes the session probe use the configured URL | the default URL; no override is offered | same | — | none |
| O4 | Event-based sync, no frequent tree walks (`cs/README.md:47`) | events API as the official one (§5) | event loop with a stored cursor (docs/design/09-sync-engine.md §9.1–§9.2); a full relisting only on `refresh` (§9.4) | same | — | none |
| O5 | Retries: 429 for every method after `Retry-After` (10 s without it), 5xx retried once, timeouts and network errors up to 3 times, and 60 s of refused requests after 50 consecutive 429s or 10 consecutive 5xx (`cs/client/js/src/internal/apiService/apiService.ts:23-82`, `:359-378`) | P12: the same constants and breakers (fork `http/retry.rs`), but 5xx and timeouts are retried for idempotent methods only, where JS retries a POST once too | per item back-off 1 s → 5 min with jitter, park after 5 attempts (docs/design/08-namespace-operations.md §8.2); the event loop's Fibonacci back-off (§5) | same (stricter) | — | none |
| O6 | Transfer limits: C# 6 files and 6 block transfers per direction (`cs/client/cs/src/Proton.Drive.Sdk/ProtonDriveClient.cs:28`, `Nodes/TransferQueue.cs:39-41`); JS downloads 5 files with 10 blocks each, uploads 5 files with 5 blocks each and 40 MiB of expected size (`cs/client/js/src/internal/download/queue.ts:17`, `download/fileDownloader.ts:22`, `upload/queue.ts:11,20`, `upload/streamUploader.ts:69`) | P7, P18 make both configurable (defaults 1 file, 6 blocks) | 4 upload files and 5 blocks in flight, 5 block downloads over all classes (D033, D058; docs/design/06-read-path.md §6.4) | same (below) | — | none; the 40 MiB has no counterpart, but 5 blocks of 4 MiB stay under it |
| O7 | Metadata requests: JS 15 node batches at once (`cs/client/js/src/internal/nodes/apiService.ts:29`), 100 links each (`:32`); C# 50 links per batch (`cs/client/cs/src/Proton.Drive.Sdk/Nodes/NodeProvider.cs:18`) | P13: 50 links per batch, one batch at a time | one gate per session, background work paced (D027, D110) | same (below) | — | none |

## 2. Write path

| # | Official behaviour | Fork | PdMount | Status | Severity | Proposed action |
|---|---|---|---|---|---|---|
| W1 | **Each encrypted block is checked before it is uploaded.** C# decrypts the data packet's prefix with the session key from the verification endpoint and compares it with the plaintext prefix (`cs/client/cs/src/Proton.Drive.Sdk/Nodes/Upload/Verification/BlockVerifierBase.cs:20-46`), and encrypts the block again on a mismatch (`Nodes/Upload/ContentEncryptionOperations.cs:77-88`). JS decrypts the whole block, "to try to detect bitflips / bad hardware" (`cs/client/js/src/internal/upload/cryptoService.ts:203-231`) | **missing:** `BlockVerifier::verify_block` ignores its session key and plaintext prefix and only XORs the verification code with the packet prefix (`sdk/block/verify.rs:10-47`); it is called by `sdk/block/upload.rs:78`, `:201`. No patch touches it | relies on the SDK; after the commit the block cache is seeded from the plaintext snapshot (docs/design/07-write-path.md §7.4 step 8), so a block that does not decrypt is not noticed until another device reads it | missing | **High** | **P20:** decrypt each encrypted block (or its first AEAD chunk) with the verification session key and compare it with the plaintext before computing the token; encrypt again once on a mismatch, then fail with a typed integrity error, which PdMount maps to `Integrity`; fixed by P20, M6.0.4.5 |
| W2 | **Small files in one request:** a file or revision under 128 KiB (with thumbnails, ×1.1 for encryption) is created and committed by one call to `…/files/small` or `…/revisions/small`, behind the feature flag `DriveSmallFileUpload` (`cs/client/cs/src/Proton.Drive.Sdk/Nodes/Upload/RevisionUploadBackendFactory.cs:11-12`, `:113-125`; `cs/client/cs/src/Proton.Drive.Sdk/FeatureFlags.cs:5`; JS `cs/client/js/src/internal/upload/index.ts:13`, `:40-47`, `upload/smallFileUploader.ts`). On a clean rejection it falls back to the draft path (`Nodes/Upload/FileUploader.cs:165-185`) | missing: every upload is draft, block request, block upload, commit; the fork has no feature-flag client | every git object and small file costs four or more requests | missing | Medium | **P21:** the small-file endpoints with the official fallback rules, used when the server's feature flag is on; a PdMount change only to pass the size it already knows. Fewer requests per small file, which matters for git and untar workloads (§17, rate limits); fixed by P21, M6.0.4.7 |
| W3 | **Draft clean-up (upstream 0.5 against official):** JS deletes the draft (new file: the node; revision: the revision) on any failure, the commit included (`cs/client/js/src/internal/upload/fileUploader.ts:134-144`, `upload/streamUploader.ts:147-190`). C# deletes it when the upload is disposed uncommitted (`Nodes/Upload/RevisionDraft.cs:153-176`, `Api/Files/RegularRevisionUploadBackend.cs:172-180`, `Nodes/Upload/UploadController.cs:81-130`) | upstream 0.5 deletes the draft when writing fails, but keeps it when the commit fails, "since it may have been applied" (`sdk/node/file/upload.rs:189-213`) | the next attempt finds its own stale draft and P11 deletes it (`ConflictDraftClientUID` equal to its client UID), as C# does (`Nodes/Upload/NewRevisionDraftProvider.cs:96-103`, `NewFileDraftProvider.cs:171-177`) | differs | Low | none: the kept draft is removed by the next attempt of the same client UID; a crashed device keeps blocking others until it uploads again (docs/design/17-risks.md §17) |
| W4 | **A commit answered "not in draft" (2511) is checked:** C# then reads the revision and reports success when it is `Active` or `Obsolete` (`cs/client/cs/src/Proton.Drive.Sdk/Api/Files/RegularRevisionUploadBackend.cs:143-170`, `:267-280`) | missing: the commit fails; P12 retries a PUT after a timeout or 5xx, so a commit whose first answer was lost comes back as 2511 | 2511 is transient (`crates/pdmount-backend/src/proton.rs:803`, `:815-816`); the next plan's pre-check sees a revision it does not know, reads the content and adopts it as identical (docs/design/07-write-path.md §7.4 step 5), and meanwhile the event for it may set `remote_newer` and send a notice (§10.4 layer 1) | missing; fixed by P22, M6.0.4.15 | Medium | **P22:** on 2511 at commit, read the revision and return the draft's revision id when it is active or obsolete (as C#); PdMount then records it as its own (`own_revisions`) and no notice is sent |
| W5 | Drafts send `ClientUID`, and `CurrentRevisionID` for a revision; a refusal with code 2500 carries `ConflictDraftClientUID`; an own stale draft is deleted and the creation retried, up to 3 times (`Nodes/Upload/NewRevisionDraftProvider.cs:9`, `:34-39`, `:83-110`; `Nodes/Upload/NewFileDraftProvider.cs:133`, `:171-177`; `Api/Files/RevisionConflict.cs:8-27`) | upstream sends no `ClientUID` for a new file (`sdk/node/draft.rs:130`); P11 adds it, the stale-draft recovery and the typed conflict errors | layer 3 of §10.4 (D043); `override_existing_draft_by_other_client` is false, as the official default | same | — | none |
| W6 | Drafts also send `IntendedUploadSize` (`Nodes/Upload/NewRevisionDraftProvider.cs:38`, `NewFileDraftProvider.cs:144`) | `intended_upload_size: None` for a new file (`sdk/node/draft.rs:131`); a revision draft has no such field (`sdk/node/draft.rs:194-197`) | the size is known before the upload (docs/design/07-write-path.md §7.4 step 3) | missing | Low | **P23:** send the size on both drafts; the server can then refuse an upload over quota at the draft instead of after its blocks; fixed by P23, M6.0.4.6 |
| W7 | Revision XAttr: `Common.Size`, `ModificationTime`, `BlockSizes`, `Digests.SHA1`, plus the caller's additional metadata (`Nodes/Upload/RevisionWriter.cs:231-238`). Since `271f64e4` C# writes `ModificationTime` with the caller's UTC offset and up to 7 fractional digits (`Api/Files/CommonExtendedAttributes.cs:11-12`); JS writes UTC | the same fields (`sdk/node/revision.rs:777-787`); `ModificationTime` written as UTC with milliseconds and read with any offset (`sdk/utils/serde.rs:161-182`; checked with chrono: `+08:00` and `-05:30` with 7 digits parse) | `mtime` plus `pdmount.mode` as additional metadata (docs/design/07-write-path.md §7.4 step 6, F10) | same | — | none (reading: see R5) |
| W8 | Manifest signature over the block hashes, thumbnails first, by type | upstream signs it; P2 orders thumbnail digests by type, as C# | — | same | — | none |
| W9 | Name hash of a moved or renamed node: C# hashes the name the caller gives (`Nodes/Move/NodeMoveOperation.cs:276-285`); on code 2000 it reads the node, and when name and parent are unchanged retries once with the server's hash, else fails with `NodeOutOfSyncException` (`:252-253`, `:313-344`) | P14: the caller supplies the hash | sends the hash it read fresh before the request (docs/design/08-namespace-operations.md §8.3, D038); on 2000 reads the node again | same | — | none (but see N2) |

## 3. Read path

| # | Official behaviour | Fork | PdMount | Status | Severity | Proposed action |
|---|---|---|---|---|---|---|
| R1 | **An undecryptable node is returned with its errors**, so a listing still shows its other children (C# `Nodes/DtoToMetadataConverter.cs`, errors per field; JS `cs/client/js/src/internal/nodes/cryptoService.ts:134-150`) | a node that fails to decrypt is an `Err` (`sdk/node/mod.rs:1243`, `:1440-1448`), which the batch loader and the folder enumeration propagate (`sdk/node/mod.rs:676`; `sdk/node/folder.rs:205`, `:210`); P13's `get_fresh_nodes_metadata` too | its `NodeLookup::Degraded` handling (`crates/pdmount-backend/src/proton.rs:665-677`, `:1087-1094`) is never reached for this case: one bad child makes the whole folder listing, or the event page that names it, fail | differs | **High** | **P26:** return a degraded node (`PotentialObject::Degraded`) for a node that fails alone, in folder listings, batch loads and P13; PdMount then shows or hides that one entry; fixed by P26, M6.0.4.9 |
| R2 | **XAttr fields are decoded one by one:** C# keeps `ModificationTime` as a per-field result with a lenient fallback, and the node keeps its size, digests and additional metadata when the time does not parse (`cs/client/cs/src/Proton.Drive.Sdk/Api/Files/CommonExtendedAttributes.cs:11-12`; `Serialization/Iso8601DateTimeOffsetResultJsonConverter.cs`; `Nodes/DtoToMetadataConverter.cs:240-245`); JS parses each field on its own (`cs/client/js/src/internal/nodes/extendedAttributes.ts:146-220`) | one field that does not decode (a time that is not RFC 3339, a number) fails the whole XAttr (`sdk/utils/serde.rs:172-181`, used at `sdk/api/attr.rs:14-17`); P4 then falls back to the encrypted size and the revision's creation time, without block sizes (fork `node/revision.rs:257-293`) | `st_size` becomes the encrypted size (`crates/pdmount-backend/src/proton.rs:567-583`, `:633-642`), so rsync's quick check differs and the last block's expected length is wrong: reads end in EIO (`crates/pdmount-core/src/cache/layout.rs:108-117`) | differs | **High** | **P4 amended:** decode each field on its own (an invalid time becomes `None` with a warning, as C#), and never take the storage size as the file size: leave it unknown so the adapter can take the size from the block sizes or the listing. No such XAttr has been seen; C#'s lenient parser suggests other clients write them; fixed by P4, M6.0.4.11 |
| R3 | **Pre-2025 block sizes are sorted:** for a revision created before 2025-01-01, JS sorts `BlockSizes` in descending order, because a Windows client wrote them unsorted (`cs/client/js/src/internal/nodes/extendedAttributes.ts:212-218`); C# does not use them on reads | P4 takes them as written (known gap, `docs/sdk-patches.md` "Known gaps after M0.2") | builds the layout from them and refuses a block whose decrypted length differs (`crates/pdmount-backend/src/proton.rs:966-973`): such files read as EIO | missing | **High** | **P4 amended:** apply the JS rule; PdMount change as a second line: when a block's length does not match, fall back to uniform 4 MiB sizes before failing; fixed by P4, M6.0.4.11 |
| R4 | Block listing: C# pages of 10, sorted, a gap fails (`cs/client/cs/src/Proton.Drive.Sdk/Nodes/Download/RevisionReader.cs:14-15`, `:277-363`); JS pages of 20 until an empty page (`cs/client/js/src/internal/download/apiService.ts:7`, `:62-72`) | P1: pages of 10, sorted, indices from 1 without a gap, the last block checked | through `get_block_map` (`crates/pdmount-backend/src/proton.rs:536-561`) | same | — | none |
| R5 | Digests and manifest: JS compares each block with its listed hash and verifies the manifest over the listed hashes (`cs/client/js/src/internal/download/cryptoService.ts:70-92`, `fileDownloader.ts:200`, `:310-315`); C# verifies the manifest over the downloaded digests after writing the content (`RevisionReader.cs:41-73`, `:366-382`), with the node key or the address keys of `SignatureEmail` | P2 (full downloads) and P17 (block maps): both checks, the same keys | `Integrity` (EIO), the map not cached (`proton.rs:552-559`, `:716-722`) | same (stricter) | — | none |
| R6 | Block retries: C# retries 4 times except decryption errors and 4xx other than 404/408/429, re-requesting the target on each 404 (`Nodes/Download/BlockDownloader.cs:39-61`; `Resilience/RetryPolicy.cs:17-33`); JS refreshes on every 404 and retries any other failure once, a hash mismatch included ("bitflips", `cs/client/js/src/internal/download/fileDownloader.ts:329-347`) | one refresh; a hash mismatch and a connection cut in the body are not retried (`sdk/block/download.rs:81-108`, P2); a block still missing after the refresh returns the raw 404 | never calls `BlockMap::refresh_urls`: an expired map is rebuilt only after its 10 min TTL (`proton.rs:53`, `:547`), and the block cache returns a fetch error without retry (`crates/pdmount-core/src/cache/block_cache.rs:545-557`). docs/design/06-read-path.md §6.1 says the map is refreshed on an expired target, which the code does not do | differs | Medium | PdMount change: on an expired target, refresh the map's URLs once and retry; retry a hash mismatch and a body error once. Fork: map "gone after refresh" to `DataIntegrityException`. Or correct docs/design/06-read-path.md §6.1; fixed by P2, M6.0.4.12; fixed in M6.0.9 |
| R7 | Download limits: C# 6 blocks per direction and 8 thumbnails (`ProtonDriveClient.cs:28-29`); JS 5 files × 10 blocks, 10 thumbnails | P7, P18 | 5 blocks in total (`crates/pdmount/src/session/proton.rs:292-318`), 8 thumbnails | same (below) | — | none (see O6) |
| R8 | **Signatures of names, node and content keys are verified, and a failure is kept on the node as a warning** (C# `Nodes/Cryptography/NodeCrypto.cs:331-347`, `DtoToMetadataConverter.cs:222-232`; JS `nodes/cryptoService.ts:96-150`) | `to_potential_author` always answers `Node` (`sdk/node/authorship.rs:63-68`); authors are the claimed emails (`sdk/node/mod.rs:1189-1194`, `:1322-1327`); the content key signature is not checked (`sdk/node/crypto.rs:286-308`); failures reach telemetry only. P17 made the key lookups work, nothing more | does not look at authors | missing | Medium | **P27:** carry verification failures into `name_author`, `author`, `content_author`, and verify `ContentKeySignature` as C#. PdMount change: log unverified nodes (the official clients show them too, with a warning, so nothing is refused). Not High: the official clients show the same content; fixed by P27, M6.0.4.10 |
| R9 | Thumbnails: types 1 and 2 (`Api/Files/ThumbnailType.cs:3-7`); 30 ids per request; no hash or signature check; JS retries twice | upstream's `fetch_thumbnail` checks nothing (`sdk/client.rs:613-685`) | Photos only: verified against the manifest (P17), SHA-256 and a 1 MiB cap; no retry (D115; F5) | same (stricter) | Low | optional: retry a thumbnail once |

## 4. Namespace

| # | Official behaviour | Fork | PdMount | Status | Severity | Proposed action |
|---|---|---|---|---|---|---|
| N1 | Trash, delete and move in batches of at most 150 links (`cs/client/cs/src/Proton.Drive.Sdk/Nodes/NodeOperations.cs:21`, `:184`, `:213`, `:238`, `:263`) | upstream sends all links of a volume in one request (`sdk/node/operations.rs:663-700`) | trashes in batches of 50 (`crates/pdmount-core/src/journal.rs:65`, `:1347`) | same | — | none (a fork caller with more than 150 links would need a cap: upstream's matter) |
| N2 | A refused rename or move is recognised by its code: 2000 (`InvalidRequirements`) leads to a fresh read of the node (`Nodes/Move/NodeMoveOperation.cs:252-253`); 2511 (`IncompatibleState`) has its own case (`:112`) | P8 gives the code and the message | `NameConflict` and `InvalidMove` are told apart by the English message of code 2000 ("out of date", "sub-folder", `crates/pdmount-backend/src/proton.rs:810-814`) | differs | Medium | PdMount change: on code 2000 for a rename or move, read the node and decide by its state (moved, renamed, cycle) instead of by the message, which the server may reword; the `Language` header is fixed to `en` (`rs2/client.rs:135-138`), so only a rewording breaks it today; fixed in M6.0.9 |
| N3 | Names: at most 255 characters (`cs/client/js/src/internal/nodes/validations.ts:5`; C# `Nodes/NodeOperations.cs:22`) | no validation on rename or move (`docs/sdk-patches.md`, known gap P10) | UTF-8, at most 255 bytes (docs/design/08-namespace-operations.md §8.8) | same (stricter) | — | none |
| N4 | Folder XAttr only at creation (`Api/Folders/FolderCreationRequest.cs:15-16`); no folder XAttr update in the C# API; the only XAttr update endpoint is for photo revisions (`cs/client/js/src/internal/apiService/driveTypes.ts:1889`). C# now writes the folder's time with its UTC offset (`Nodes/FolderOperations.cs:94-97`) | P5 writes and reads it (UTC) | creation time sent; later changes local only (D013) | same | — | none; Q2 stays open |
| N5 | Restore from trash, permanent delete, empty trash | in upstream | `trash empty --yes` only (D036); no restore | not applicable | — | none |

## 5. Events

What changed since `js/v0.21.0`: nothing in `cs/client/js/src/internal/events/` (identical files); C# event types are the
same. The scheduler below is what upstream 0.5 ported.

| # | Official behaviour | Fork | PdMount | Status | Severity | Proposed action |
|---|---|---|---|---|---|---|
| E1 | **`EventScheduler`:** the own volume every 30 s, other scopes every 10 min, plus up to 1 s of random jitter on every wait; the next poll is timed from the end of the callback; a scope is polled at once when added (`cs/client/js/src/internal/events/eventScheduler.ts:1-3`, `:20-35`, `:90-113`) | upstream's `EventScheduler` has the same intervals and jitter and also waits for the callback (`sdk/event_scheduler.rs:17-19`, `:81-106`, `:146-173`) | the same intervals (D107), timed from the end of a pass (`crates/pdmount-core/src/poller.rs:174-180`, `:183-235`); polls at its start and when a tree is added; **no jitter after a successful pass** (only after a failure, `:49-58`; the core stream has it, `:553`) | differs | Low | PdMount change: add the 0–1 s jitter to every wait of a volume poller, so the daemon's pollers do not stay in step; fixed in M6.0.8 |
| E2 | **One shared scope in the foreground, and back:** `setForeground` sends the others back and polls the new one at once; `setBackground` returns a scope to 10 min (`eventScheduler.ts:37-63`, `:75-88`) | the same, `set_background` included (`sdk/event_scheduler.rs:110-137`) | the volume of the tree used last polls at `sync.poll_interval` (D107): every lookup, open or opendir in a further tree touches it (`crates/pdmount-core/src/poller.rs:75-90`, `crates/pdmount-fuse/src/lib.rs:193-203`), and **nothing sends it back**: only a touch of another user's volume moves the foreground (own trees carry no `VolumeUse`, `crates/pdmount/src/roots.rs:845`). The last share touched, by a person or by an indexer once, is polled every 30 s until the daemon stops. A new foreground volume polls at once only if its last pass is older than the interval (`poller.rs:211-232`) | differs | Medium | PdMount change: the volume in use goes back to 10 min after a quiet period without a touch (2–5 min, a constant), as `setBackground` would. Not High: at most one other volume polls at 30 s, the most the official client polls while a share is open; fixed in M6.0.8 |
| E3 | Errors: the scheduler path has no back-off of its own (the caller's callback handles errors); the older `EventManager` backs off by the interval times 1, 1, 2, 3, 5, 8, 13, without jitter (`cs/client/js/src/internal/events/eventManager.ts:4`, `:126-133`, "FIXME jitter" at `:131`) | upstream's legacy `subscribe_to_tree_events` retries every 30 s without back-off (`sdk/events.rs:280-325`); PdMount does not use it | Fibonacci back-off plus up to 1 s of jitter, `Retry-After` honoured (`poller.rs:42-58`) | same (stricter) | Low | docs/design/09-sync-engine.md §9.2 says the official event manager adds the jitter; it does not (its FIXME). Reword in the next DESIGN change; fixed in M6.0.8 |
| E4 | `more`: read on at once; `refresh`: a `TreeRefresh` (JS) or `EventsContinuityLostEvent` (C#), then stop the page loop (`cs/client/js/src/internal/events/volumeEventManager.ts:36-73`; `cs/client/cs/src/Proton.Drive.Sdk/Volumes/VolumeOperations.cs:169-212`) | `poll_volume_events` returns the page as the server sends it (`sdk/client.rs:1247-1257`) | drains `more`, refreshes on `refresh` from a fresh latest id (`poller.rs:280-289`, `:321-326`; docs/design/09-sync-engine.md §9.4) | same | — | none |
| E5 | **Empty page with a newer id:** the cursor moves on ("to avoid inactive volumes from getting out of sync", `volumeEventManager.ts:62-70`; C# `VolumeOperations.cs:192-200`) | — | stores `page.next` whenever it differs (`poller.rs:312-320`) | same | — | none |
| E6 | **Scope gone:** a 404 on the events of a volume yields `TreeRemove` and polling stops (`volumeEventManager.ts:74-83`, `:88-97`) | an error; C# never produces its `EventsScopeAccessLostEvent` (`cs/client/cs/src/Proton.Drive.Sdk/Events/EventsScopeAccessLostEvent.cs:8`, only converted by the interop layer) | a refused stream (not found, permission denied) makes the shared tree check its root, and a gone root retires the share at once (`crates/pdmount-backend/src/shared.rs:421-433`; D112); otherwise the Fibonacci back-off | same | — | none |
| E7 | Core events: `core/v5/events`, `SharedWithMeUpdated` on `Refresh > 0` or `DriveShareRefresh.Action == 2`, every 30 s (`cs/client/js/src/internal/events/apiService.ts:43-71`; `events/index.ts:28`) | the same endpoints; `drive_share_refresh` decoded with its action (`sdk/api/events.rs:116-130`) | every `sync.poll_interval` (30 s) while a Shared mount is mounted; any `DriveShareRefresh` action or a refresh reads the listing again (`crates/pdmount-backend/src/proton.rs:1531-1547`, `poller.rs:512-531`) | differs | Low | none: a superset; another action costs one listing |
| E8 | Event types: Delete 0, Create 1, UpdateMetadata 2, UpdateContent 3, mapped to deleted, created, updated (`cs/client/js/src/internal/events/apiService.ts:20-25`) | the same (F12) | events carry only ids; nodes are fetched fresh in batches (§9.3, P13) | same | — | none |

## 6. Auth, keys and crypto time

The official SDK leaves login, session refresh and the account's keys to the host app (C#
`cs/client/cs/src/Proton.Drive.Sdk/IProtonAccountClient.cs:6-13`; JS `cs/client/js/src/interface/account.ts:34`); the
rows compare with what the official SDK asks of that host, and with the official CLI where it does the host's part.

| # | Official behaviour | Fork | PdMount | Status | Severity | Proposed action |
|---|---|---|---|---|---|---|
| A1 | **Crypto time:** C# takes each response's `Date`, keeps the latest only and never moves back; between responses it does not advance (`cs/client/cs/src/Proton.Sdk/Cryptography/CryptographyTimeProvider.cs:7-30`, `CryptographyTimeProvisionHandler.cs:9-20`, installed by `cs/client/cs/src/Proton.Drive.Sdk.CExports/InteropHttpClientFactory.cs:39`). The JS SDK leaves it to the app; the official CLI hands every response's `x-pm-date` (else `Date`) to `@protontech/crypto`'s `updateServerTime` (`cs/cli/src/api/serverTimeHook.ts:12-31`, `cs/cli/src/api/index.ts:33`) | upstream keeps an offset in whole seconds, overwritten by every response of the SDK's clients (`sdk/server_time.rs:13-26`, `:29-39`, `:63-87`), the CLI's pattern; P19 keeps the offset unless the new one differs by 2 s or more | PdMount's own clients (timeline, probe) do not feed it (`docs/sdk-patches.md`, behaviour change 2) | differs; fixed by P19 amended, M6.0.4.16 | Medium | **P19 amended:** never return a time earlier than the last one returned (a monotonic maximum, as C#), so no change of the offset, of any size, can date a signature before its key. Not High: such an upload fails and is retried; nothing wrong is written |
| A2 | Session refresh: the host's job | upstream returns `Ok(old token)` after a failed refresh (`rs2/auth.rs:194-220`); P9 returns a typed error; the probe URL stays hard-coded (`rs2/session.rs:511`) | `with_reauth` refreshes once on a 401 and retries once (`crates/pdmount-backend/src/proton.rs:338-351`); code 10013 is `Unauthorized`, other refresh errors transient (`:723-729`); proactive refresh every 30 min (docs/design/12-authentication-session.md §12.3) | same | — | none |
| A3 | Verification keys of an email: the host's `getPublicKeys(email, forceRefresh?)` (`cs/client/js/src/interface/account.ts:34`), so a client can look again past its cache after a failure | P17 decodes `keys/all`, keeps keys not flagged compromised, caches them 30 min, an empty answer too (`rs2/api/cache.rs:271`) | uses them for manifests (P17) | differs | Medium | fork or PdMount change: after a manifest or authorship failure with address keys, fetch the keys once past the cache; an author's rotated key otherwise reads as EIO for up to 30 min |
| A4 | Own signing key: the address's primary key (C# `Nodes/Upload/NewFileDraftProvider.cs:45`, `NewRevisionDraftProvider.cs:50`) | upstream signs with the first key whose OpenPGP version is below 6 (`sdk/node/draft.rs:58-74`), and its `primary_key_index` counts all active keys while the list holds only the unlocked ones (`rs2/account.rs:132-142`, `:258-318`): a key that fails to unlock shifts the "primary". One bad token signature fails the whole address (`:280`); the flag bits for encryption and verification are swapped (`:268-269`, unused) | inherits it | differs | Medium | fork patch: index the primary key by key id over the unlocked keys, fix the flag bits; revisit the v4-only signing when v6 primary keys arrive (Q5). High once primary keys move to v6; fixed by P28, M6.0.4.8 |
| A5 | Share keys: C# decrypts the share passphrase with the address keys without verifying (`Shares/ShareCrypto.cs:21-26`); JS verifies and reports, never refuses (`cs/client/js/src/internal/shares/cryptoService.ts:69-101`); secrets cached encrypted (`Caching/DriveCache.cs:58-69`) | verifies, reports, also tries the user keys (`sdk/share_ops.rs:100-146`) | encrypted SQLite secret cache, passphrases outside eviction (D085; `crates/pdmount/src/session/secret_cache.rs`) | same | — | none |
| A6 | Crypto libraries: C# Go backend 0.32.1 by default, Rust backend 0.40.1 (`cs/config/cs/Packages.props:4-5`); JS `@protontech/crypto` 2.2.0; no v6 key generation (`cs/client/cs/src/Proton.Drive.Sdk/Cryptography/CryptoGenerator.cs:23-26`) and no crypto-model feature flag (`FeatureFlags.cs:5` has only `DriveSmallFileUpload`); AEAD content only when the node key prefers it (`cs/client/js/src/crypto/driveCrypto.ts:30-42`) | proton-rpgp 0.3.1; reads SEIPDv2 content (`sdk/pgp.rs:269-288`) | — | same | — | none; see §8 (Q5) |

## 7. Further roots: shares, devices, photos

The scope polled for a shared node is the node's own volume everywhere (`cs/client/js/src/internal/events/index.ts:132-138`);
its cadence and revocation are E2, E6 and E7 above.

| # | Official behaviour | Fork | PdMount | Status | Severity | Proposed action |
|---|---|---|---|---|---|---|
| F1 | **Shared-with-me listing:** `GET v2/sharedwithme`, paged by `More`/`AnchorID`; an unknown `ShareTargetType` skips that link only (`cs/client/js/src/internal/sharing/apiService.ts:180-209`, `:191-194`; C# `Shares/SharingOperations.cs:54`) | `ShareTargetType` is a closed `Deserialize_repr` enum (`sdk/api/share.rs:703-712`, `:755-756`) decoded with the whole page (`:354-360`): one new numeric type fails the page, and the error carries the body (P16's "left as is") | its `_ => continue` for other types (`crates/pdmount-backend/src/proton.rs:1403-1407`) never runs, the listing fails, and a Shared mount stays empty (D112) | differs | Medium | PdMount change: read `v2/sharedwithme` into PdMount's own types with the type as a number, as `TimelineClient` does for the timeline (D119); or a fork patch with an `Unknown(u32)` variant; fixed in M6.0.9 |
| F2 | Shared types: Drive asks for Folder, File and ProtonVendor, Photos for Photo and Album (plus `photos/albums/shared-with-me`) (`cs/client/js/src/internal/sharing/index.ts:15`; `cs/client/cs/src/Proton.Drive.Sdk/ProtonDriveClient.cs:31-33`; `ProtonPhotosClient.cs:299-316`) | the same (`sdk/api/share.rs:715-722`) | Folder and File only: shared Docs, photos and albums are not shown | differs | Low | none; say so in docs/design/14-cli-socket-operations.md §14.5 at its next change |
| F3 | **Membership signatures:** JS verifies who shared (`sharedBy`) and, since `3b8d4428`, the invitee's acceptance (`acceptedBy`, signing context `drive.share-member.member`) with `Membership.AddressID` (`cs/client/js/src/internal/nodes/cryptoService.ts:401-409`, `:466`; `cs/client/js/src/crypto/driveCrypto.ts:663-684`); a failure is shown as a warning, not refused | `NodeMembership` has `shared_by` only (`sdk/node/mod.rs:455-459`, checked at `:1488-1525`); the membership DTO lacks `AddressID` and the acceptance signature (`sdk/api/share.rs:787-812`) | the owner label comes from the share's unverified `CreatorEmail` (`crates/pdmount-backend/src/proton.rs:1420-1445`, `:1511`); `shared_by` is not used; an editor's share is writable | missing; fixed by P24, M6.0.4.13 | Medium | **P24:** the membership fields and an `accepted_by` check, as JS. PdMount change: label owners from the verified `shared_by` and log a share whose signatures do not verify |
| F4 | One `GET shares/{id}` per share (C# `Shares/ShareOperations.cs:8-10`); the JS listing needs none per entry | `ShareOperations::get_share` fetches the share (`sdk/share_ops.rs:33`) and `decrypt_share_with_creation_time` fetches it again (`:172`) | one more GET per share for creator and creation time (`proton.rs:1420-1445`, kept per session): up to 3 GETs per share on a cold cache | differs; fixed by P25, M6.0.4.14 | Medium | **P25:** reuse the first response in `share_ops.rs`. PdMount change: take creator and time from the SDK's share, or keep its one GET per share and session |
| F5 | Thumbnails: the grid uses type 1; URLs 30 per request, 10 downloads at a time in JS; neither SDK verifies a thumbnail (`cs/client/js/src/internal/download/thumbnailDownloader.ts:14`, `:43-47`; `download/apiService.ts:8`; `download/cryptoService.ts:53-60`; C# `Nodes/FileOperations.cs:154-165`) | decryption only | same type, 30 per request, 8 at a time, plus per photo one revision listing, a manifest check and a SHA-256 compare (D115; `proton.rs:1586-1631`) | differs | Low | none: stronger by decision (D115); the extra listing per photo is paced by the gate |
| F6 | Timeline: `GET volumes/{id}/photos?PreviousPageLastLinkID=`; C# stops below 500 items and looks up (or creates) the Photos folder on every page (`Nodes/PhotosNodeOperations.cs:13-20`, `:75-82`); JS reads to an empty page (`cs/client/js/src/internal/photos/apiService.ts:181-199`); the Photos volume is polled every 30 s | stops below 500 (`sdk/photo.rs:259`, `:494`) | own client, the same request, read to its real end; never creates the Photos volume; events every 30 s (D113, D119) | same | — | none |
| F7 | Photo names: `POST photos/volumes/{id}/links`, 100 links per batch in JS, 50 in C# | upstream loads one node per request, 8 at a time (`sdk/node/operations.rs:129-166`); P13 batches 50 | 50 per request (`crates/pdmount-core/src/photos.rs:116`) | same | — | none; PdMount avoids upstream's per-node paths (`enumerate_shared_nodes_with_me`, `list_devices`) |
| F8 | Albums (cs/v0.32.0): `photos/volumes/{id}/albums`, album children, shared albums | the same endpoints (`sdk/photo.rs:627-705`) | no albums; a photo only in an album is a stranger (D113) | not applicable | — | none (out of scope) |
| F9 | Devices: `GET devices`, root = (`VolumeID`, the share's `LinkID`), names from batched node loads, and a root's rename encrypts the name with the share key, unhashed (C# `Devices/DeviceOperations.cs:13-30`, `:96-125`, `:143`) | the same mapping, but one share fetch and one node request per device, a root renamed through the generic rename, and one unknown device type fails the list (`sdk/device_ops.rs:42-61`, `:71`, `:271-280`) | `computers` roots are refused (D122); only the probe lists devices | not applicable | — | before Computers is built: port the root rename and drop the per-device share fetch (would be a patch then) |
| F10 | Invitations (`95601700`): all are loaded, one aggregated error at the end (`cs/client/js/src/internal/sharing/sharingAccess.ts:147-164`) | stops at the first failure (`sdk/sharing.rs:304-331`) | unused | not applicable | — | none |
| F11 | The deprecated `subscribeToTreeEvents` polled other volumes every 60 s (`cs/client/js/src/internal/events/index.ts:27`); the scheduler polls them every 10 min | — | the M5.9 probe's comment says 60 s "as the official JS client" (`crates/pdmount/src/probes/roots.rs:16-19`); an ignored test only | differs | Low | PdMount change: correct the comment and the probe's rate; fixed in M6.0.8 |

## 8. Q5: the crypto migration in the 28 commits after `js/v0.23.0`

Nothing. None of the 28 commits `js/v0.23.0..cs/v0.33.0` mentions the migration, a new key or encryption version, or a
date: their subjects and bodies name no crypto change beyond dependency updates, and `README.md`, `client/README.md` and
`client/js/README.md` are unchanged, so `cs/README.md:23-28` still says "end of 2026/early 2027", "may shift", with
migration steps to come in the README and changelogs. The changelogs since then (`cs/v0.32.0`, `cs/v0.32.1`, and
`js/v0.23.0`, which had none at the time of the upstream port) list search, albums and node-type names only.

The crypto-related commits:
- `52b42079` upgrades `@protontech/crypto` to 2.2.0; its patch (`cs/config/js/patches/@protontech%2Fcrypto@2.2.0.patch`)
  only switches the import from `openpgp/lightweight` to `openpgp` and adjusts stream types.
- `e3d029d2` fixes a memory leak when decoding armored messages and signatures by raising the C# crypto packages
  (`cs/config/cs/Packages.props`: the Go backend, the default, 0.31.0 → 0.32.1; the Rust backend 0.31.0-rust.1 → 0.40.1).
- `3b8d4428` adds the invitee's acceptance signature check (F3), with the existing signing contexts.
- `05c91159` builds the Kotlin client without the legacy Core; no change to the Drive crypto.

Q5 therefore stays as it is: watch `cs/README.md` and the changelogs (M7). Later hints: M7.0.1's U5, and M7.0.3's
hybrid folder keys ("Follow-up to `cs/v0.34.0`", Q5).

## Proposed patches

Numbered after P19 (`docs/sdk-patches.md`); none exists yet. Each would be one upstream-ready branch `0.5/<name>` on
`base/0.5.1`, as the others. They become patches only when the user picks them (M6.0.4).

| Patch | Finding | Severity | What | Where in the fork |
|---|---|---|---|---|
| P20 | W1 | High | Verify each encrypted block against its plaintext with the verification session key before computing the token; encrypt again once, then a typed integrity error | `block/verify.rs`, `block/upload.rs` |
| P21 | W2 | Medium | Small-file upload in one request (`files/small`, `revisions/small`) under 128 KiB, behind the server's `DriveSmallFileUpload` flag, with C#'s fallback rules (only before the POST or on a clean conflict) | `node/file/upload.rs`, `api/file.rs`, a feature-flag lookup |
| P22 | W4 | Medium | A commit answered 2511 reads the revision and succeeds when it is active or obsolete | `node/revision.rs` (commit) |
| P23 | W6 | Low | `IntendedUploadSize` on file and revision drafts | `node/draft.rs`, `api/revision.rs` |
| P24 | F3 | Medium | Membership `AddressID` and the acceptance signature in the DTO; an `accepted_by` result on shared nodes | `api/share.rs`, `node/mod.rs` |
| P25 | F4 | Medium | One `GET shares/{id}` per share: reuse the first response when decrypting | `share_ops.rs` |
| P26 | R1 | High | A node that fails to decrypt alone is returned degraded, not an error, in folder listings, batch loads and P13 | `node/mod.rs`, `node/folder.rs` (P13's `get_fresh_nodes_metadata`) |
| P27 | R8 | Medium | Verification failures of names, node keys and content keys kept on the node; `ContentKeySignature` verified | `node/authorship.rs`, `node/mod.rs`, `node/crypto.rs` |
| P28 | A4 | Medium | The primary signing key found by key id over the unlocked keys; the key flag bits corrected | `rs2/account.rs`, `node/draft.rs` |

Changes to existing patches:
- **P4** (R2, R3): decode XAttr fields one by one, never take the storage size as the file size, and sort pre-2025
  block sizes as JS does. Both are High.
- **P19** (A1): a monotonic floor on the crypto time, as C#'s provider. Medium.
- **P2** (R6): a block still missing after the URL refresh as `DataIntegrityException`; one retry of a hash mismatch.

PdMount changes without a patch: R6 (refresh the block map's URLs on an expired target, or correct docs/design/06-read-path.md §6.1), N2
(decide a refused rename by a fresh read, not by the message), E1 (jitter on every wait), E2 (the volume in use goes back
to 10 min when quiet), F1 (own types for `v2/sharedwithme`), A3 (keys past the cache after a failure), F3's labels from
`shared_by`, F11 (the probe's comment), and E3's wording in docs/design/09-sync-engine.md §9.2.

## Follow-up to `js/v0.24.0` (M7.0.1, 2026-11-21)

A read-only check of the official SDK's changes after `cs/v0.33.0` against the fork and PdMount. The fixes are picked by
the user afterwards.

| Item | Value |
|---|---|
| Official SDK | `js/v0.24.0` = `39933bb1` (2026-11-19), the newest tag and upstream `main`; it contains `cs/v0.33.1` = `459c04bd` (2026-11-18). History is linear: `js/v0.23.0` < `cs/v0.33.0` < `cs/v0.33.1` < `js/v0.24.0` |
| Range read | `cs/v0.33.0..js/v0.24.0`: 14 commits, 53 files (two thirds of the lines are lock files and translations) |
| Fork | `pdmount-0.5` = `19cc34d` (P1–P30), base unchanged: the community SDK has no release after 0.5.1 (crates.io, 2026-11-21) |
| PdMount | `master` = `a66041b` (v0.6.0) |

Citations in this section: `cs/…:line` at `js/v0.24.0`; the fork as `fork <file>:line` at `19cc34d`; PdMount as
`crates/…:line` at `a66041b`.

### Upstream rewrote its history

Between M6.0.2 (2026-11-18) and this check, upstream rewrote every commit after `d2ffde20` (2026-07-21) to add
`client/js/bun.lock`, and moved its tags. Each rewritten commit has the same patch, date and subject as before; the
trees differ only by that file. `cs/v0.33.0` is now `c92dbbd1` (was `05c91159`), with the same 28 commits after
`js/v0.23.0` as before. So every `cs/…:line` citation of M6.0.2 still holds; only commit hashes changed. The reference
checkout keeps the old tag targets under `refs/pre-rewrite-tags/`. Old hashes cited in the repository, and the two named
below:

| Old | New | What |
|---|---|---|
| `05c91159` | `c92dbbd1` | `cs/v0.33.0` |
| `8a44654a` | `2db7afc7` | `js/v0.23.0` (upstream 0.5's official baseline) |
| `28ac9cdc` | `007c9d1c` | `js/v0.22.2` |
| `e6a661f5` | `d0e30c6d` | `js/v0.21.0` (the dated records' `cs/`) |
| `52b42079` | `6737b662` | `@protontech/crypto` 2.2.0 (§8) |
| `e3d029d2` | `9d38b79c` | C# crypto packages (§8) |
| `3b8d4428` | `40b64798` | membership `acceptedBy` (F3, P24) |
| `271f64e4` | `36cd76df` | C# `ModificationTime` with its offset (W7) |
| `95601700` | `50a4648b` | all invitations before the error (F10) |
| `42e554ad` | `48f82555` | JS: close file handles when an upload stops early (U6) |
| `e7f6e69c` | `462fa244` | C#: dispose the transfer buffer of an upload's final empty read (U6) |

The M7.0.1 plan's leads came from the new history: `36cd76df`, `40b64798`, `48f82555` and `50a4648b` are in
`cs/v0.33.0` already; the first two and the last are M6.0.2's W7, F3 and F10, unchanged since. `48f82555` was not in
M6.0.2's report; it is U6 below.

### Changes

`cs/v0.33.1`'s changelog lists two Swift bindings; `client/js/CHANGELOG.md` has no `js/v0.24.0` entry (its last is
`js/v0.23.0`). The code changes that touch areas of this report are all in `0f0ae7d9`, `5ee47d5c` and `0d9bbb98`.

| # | Commit | Official behaviour | Fork | PdMount | Status | Severity | Proposed action |
|---|---|---|---|---|---|---|---|
| U1 | `5ee47d5c` | **A scope removed while its poll runs:** the `EventScheduler` used to set the next timer when the callback finished, so a scope removed (or removed and added again) during its poll went on polling, or polled twice. Now the timer is set only if the scope is still the same object (`cs/client/js/src/internal/events/eventScheduler.ts:96-103`) | upstream's scheduler has no such race: `remove_scope` drops the scope's channel and its loop ends after the running callback; adding the scope again starts a new loop (fork `event_scheduler.rs:140-144`, `:146-170`). PdMount does not use it | the poller of a volume is aborted when its last tree is removed, and a volume added again gets a new poller (`crates/pdmount-core/src/poller.rs:546-566`); a pass that is running skips trees retired meanwhile (`:359-365`) | same | — | none |
| U2 | `0d9bbb98` | **No block tokens in logs:** the log prefixes of block and thumbnail uploads and of thumbnail downloads no longer carry the storage token (`cs/client/js/src/internal/upload/streamUploader.ts:434`, `:495`; `download/thumbnailDownloader.ts:213`) | no log carries a token: P16 removed the thumbnail block list, the thumbnail download logs the token's length (fork `client.rs:748-752`); tokens go in the `pm-storage-token` header only (fork `api/storage.rs:145`, `:222`; the bare URL has none, `docs/sdk-patches.md` P2). But the five types that hold a token derive `Debug` with it: `BlockDto`, `BlockUploadTarget`, `BlockUploadUrl`, `ThumbnailBlock`, `BlockMapEntry` (fork `api/block.rs:32-49`, `:102-115`; `api/file/thumbnail.rs:5-14`; `node/file/block_map.rs:24-31`) | its own `BlockTarget` has no `Debug` (`crates/pdmount-backend/src/proton.rs:54-59`); the parity probe prints a token's length and part count only (`crates/pdmount/src/probes/parity.rs:1033-1035`) | same | Low | **P16 amended** (optional): a `Debug` that prints the token as its length on those five types, so a later `{:?}` in the fork or PdMount cannot log it; done in M7.0.2 |
| U3 | `0f0ae7d9` | **A revision without extended attributes:** JS returns the claimed signer as the content author without fetching keys and without error; before, a failed key fetch for the signer made the content author an error (`cs/client/js/src/internal/nodes/cryptoService.ts:581-599`). C# unchanged | the content author on a node comes from the content key's check against the node's author (fork `node/mod.rs:2310-2314`, `node/crypto.rs:228-236`), not from the XAttr; a missing XAttr is skipped (`node/revision.rs:319-325`) and not reported to telemetry (`telemetry.rs:279-281`). The signer's keys are still fetched (`node/crypto.rs:220-226`, cached 30 min by P17); a failed fetch shows only when the content key check fails (`node/authorship.rs:87-90`) | D132 counts a node as unverified by its name, node key and content key results only (`crates/pdmount-backend/src/proton.rs:910-923`), so such a revision is not refused; its size comes from the block sizes or the listing (P4) | same | — | none: the extra key fetch is one cached lookup per signer |
| U4 | `0f0ae7d9` | **Seekable streams do not check the author:** the JS `getSeekableStream` now documents that it verifies neither integrity nor the content author, since the manifest signature needs every block (`cs/client/js/src/interface/download.ts:36-38`; `download/fileDownloader.ts:64-65`) | P17 verifies the manifest of a block map before a block is given | reads go through the block map: the manifest is verified before the first byte (D135) | same (stricter) | — | none |
| U5 | `0f0ae7d9` | **Q5, first mention in code of "Crypto V2":** "The upcoming Crypto V2 model will close this gap by having a signature of a hash of the manifest which can be checked ahead of time to establish authenticity, following which any hash mismatch is an integrity error" (`cs/client/js/src/internal/nodes/cryptoService.ts:584-590`). No date; `README.md` and the changelogs are unchanged (`cs/README.md:23-28`: "end of 2026/early 2027") | — | under V1 a first read lists every block page to check the manifest (D135); a signed manifest hash would make that one check | — | — | none now; recorded in Q5 |
| U6 | `48f82555`, `462fa244` (both in `cs/v0.33.0`) | JS cancels an upload's source stream that was not read to the end, so the file handle is closed at once; C# disposes the buffer of an upload's last, empty read | the upload takes the source as an owned `Box<dyn AsyncRead>` (fork `node/file/upload.rs:197-199`); dropping the upload drops it | passes an owned reader of the staged file (`crates/pdmount-backend/src/proton.rs:1354-1393`) | not applicable | — | none: Rust closes the file when the reader is dropped |
| U7 | `1a2e90d4`, `459c04bd`, `bab36f8f`, `35d64278`, `6fecdf8a`, `908d5bc9`, `ddf05108` | Swift bindings of existing C# calls (`EnumerateNodesAsync`, the Photos album calls), a CI rewrite, package mirrors, lock files and SBOMs, Kotlin build changes; no change to requests, limits or the service rules | — | — | not applicable | — | none |

### Summary

7 findings: 4 same (U1–U4), 2 not applicable (U6, U7), 1 note (U5). None is High or Medium: nothing changes
correctness, data written for other clients, or the service rules. The one proposed change is U2's optional P16
amendment (Low). Q5 gains a first technical hint (U5) but no date.

## Follow-up to `cs/v0.34.0` (M7.0.3, 2026-12-05)

A read-only check of the official SDK's changes after `js/v0.24.0` against the fork and PdMount. The fixes are picked by
the user afterwards.

| Item | Value |
|---|---|
| Official SDK | `cs/v0.34.0` = `f62d6433` (2026-12-02), the newest tag and upstream `main`; it contains `js/v0.25.0` = `79263436` (2026-11-30). History is linear: `js/v0.24.0` < `js/v0.25.0` < `cs/v0.34.0` |
| Range read | `js/v0.24.0..cs/v0.34.0`: 31 commits (18 up to `js/v0.25.0`, 13 after), 253 files; most lines are the C# crypto refactor `79263436`, the OpenAPI schema, lock files and translations |
| Fork | `pdmount-0.5` = `05bece0` (P1–P30), base unchanged: the community SDK has no release after 0.5.1 (`proton-sdk-rs2` and `proton-drive-sdk`, crates.io, 2026-12-05) |
| PdMount | `master` = `9d5d24b` |

Citations in this section: `cs/…:line` at `cs/v0.34.0`; the fork as `fork <file>:line` at `05bece0`, under
`crates/proton-drive-sdk/src/`; PdMount as `crates/…:line` at `9d5d24b`.

### Upstream rewrote its history again

Between M7.0.1 (2026-11-21) and this check, upstream rewrote every commit after `711322f1` (2025-07-07), 1033 commits,
and moved 186 tags. The trees differ only by the removed `.eslintrc.js` files (ESLint's flat config, `47f78801`);
authors and dates are the same, and 18 translation commits differ in their subject, which names a hash. Only
`js/v0.0.4`–`js/v0.0.10` kept their targets. The reference checkout keeps the targets before this rewrite under
`refs/pre-rewrite-tags/2026-12-05/`, those before the first under `refs/pre-rewrite-tags/`. Hashes cited in the
repository, as M7.0.1 wrote them, and the tags:

| Old | New | What |
|---|---|---|
| `39933bb1` | `b2c4de3d` | `js/v0.24.0` |
| `459c04bd` | `c8093805` | `cs/v0.33.1` |
| `c92dbbd1` | `366cccbb` | `cs/v0.33.0` (M6.0.2's base) |
| `2db7afc7` | `68d65b3d` | `js/v0.23.0` (upstream 0.5's official baseline) |
| `007c9d1c` | `bc5de6db` | `js/v0.22.2` |
| `d0e30c6d` | `0ce43f7c` | `js/v0.21.0` (the dated records' `cs/`) |
| `d2ffde20` | `4b5ba942` | listing nodes shared by the user (the first rewrite's base) |
| `6737b662` | `5b0b029e` | `@protontech/crypto` 2.2.0 (§8) |
| `9d38b79c` | `e87bf408` | C# crypto packages (§8) |
| `40b64798` | `ac7a7b76` | membership `acceptedBy` (F3, P24) |
| `36cd76df` | `3f92007b` | C# `ModificationTime` with its offset (W7) |
| `50a4648b` | `3f3fac30` | all invitations before the error (F10) |
| `48f82555` | `588778f9` | JS: close file handles when an upload stops early (U6) |
| `462fa244` | `66bc1f99` | C#: dispose the transfer buffer of an upload's final empty read (U6) |
| `5ee47d5c` | `aea3cf5f` | U1 |
| `0d9bbb98` | `837496f6` | U2, P16 |
| `0f0ae7d9` | `120b2a26` | U3–U5 |
| `1a2e90d4`, `bab36f8f`, `35d64278`, `6fecdf8a`, `908d5bc9`, `ddf05108` | `1b67228a`, `021bd98f`, `3ed3445d`, `43806408`, `745b7924`, `19decd39` | U7 |

A hash from before the first rewrite (M6.0.2, `docs/sdk-patches.md`) maps through M7.0.1's table, then this one. The
`cs/…:line` citations of M6.0.2 and M7.0.1 still hold at their own tags. Many C# ones are elsewhere at `cs/v0.34.0`:
`79263436` moved the Drive cryptography into `Cryptography/Implementation/`, and W1, R5, R8, A4, A5 and A6 cite files
it moved or removed. Their current places are in `docs/sdk-patches.md` (P2, P20, P25, P27, P28) and below.

### Changes

`client/js/CHANGELOG.md` gains `js/v0.25.0` ("Filter invitations by node") and a late `js/v0.24.0` entry;
`client/cs/CHANGELOG.md` has no `cs/v0.34.0` entry (its last is `cs/v0.33.1`). `README.md` is unchanged, Q5's
`cs/README.md:23-28` included. The code changes that touch areas of this report are in `79263436` (C#: "put the Drive
cryptography behind one internal interface", 176 files) and `f27cc5ac` (the JS OpenAPI schema).

| # | Commit | Official behaviour | Fork | PdMount | Status | Severity | Proposed action |
|---|---|---|---|---|---|---|---|
| U8 | `79263436` | **Extended-attribute signatures count:** C# now takes a file's content author from the check of its revision's extended attributes against the revision signer, and the claimed signer when there are none; the content key's signature goes into the key author; a folder's extended attributes are decrypted and their signature goes into the key author too (`cs/client/cs/src/Proton.Drive.Sdk/Cryptography/Implementation/NodeCryptography.cs:15-36`, `:59-85`, `:227-245`). Before, C# ignored that signature and the content author was the content key's check (`DtoToMetadataConverter.cs:230-232` at `js/v0.24.0`). JS has done this since `js/v0.21.0` at least (`cs/client/js/src/internal/nodes/cryptoService.ts:262-282`, `:600-632`), so both SDKs now agree | the content author is the content key's check (fork `node/mod.rs:2310-2314`); a failed check of a revision's or a folder's extended attributes is only logged, and the claimed values are used (fork `node/revision.rs:293-315`, `node/folder.rs:363-398`) | D132 counts a node as unverified by its name, key and content key results (`crates/pdmount-backend/src/proton.rs:902-924`), so extended attributes whose signature fails are neither refused nor listed; the mtime it serves comes from them (`:966-969`, `:996-1001`) | differs | Medium | **P27 amended:** as both SDKs, a failed check of a file's extended attributes in `content_author`, of a folder's in `author`, and the content key's in `author`. Not High: the content is still checked against the manifest (P17); what a forger could change unseen is metadata (mtime, size, SHA-1). D132 would then refuse such nodes in My Files and Photos: the user decides |
| U9 | `f27cc5ac` | **Thumbnails by revision:** a new `POST /drive/volumes/{volumeID}/revisions/thumbnails` takes revision ids and a type, at most 150; the `POST …/thumbnails` by thumbnail id is deprecated (`driveTypes.ts:3140-3178`). Both SDKs still use the old one (`cs/client/cs/src/Proton.Drive.Sdk/Api/Files/FilesApiClient.cs:111`; `cs/client/js/src/internal/download/apiService.ts:126`) | the old one (fork `api/file.rs:596-598`) | Photos thumbnails through it (`crates/pdmount-backend/src/proton.rs:2221-2259`) | same | Low | none now; port when an SDK moves (would be a patch then) |
| U10 | `f27cc5ac` | **Membership signatures nullable:** the schema makes `InviterSharePassphraseKeyPacketSignature` and `InviteeSharePassphraseSessionKeySignature` of a membership optional and nullable (`cs/client/js/src/internal/apiService/driveTypes.ts:4872-4874`; a share's were already, `:6551-6552`). JS fails the inviter's check when it is missing, without fetching keys (`cs/client/js/src/internal/nodes/cryptoService.ts:430-436`) | both are `Option` (fork `api/share.rs:778-784`); a missing inviter signature gives a degraded inviter author, after the inviter's keys are fetched (fork `node/mod.rs:2389-2425`); a missing acceptance signature reads as not loaded (`:2440-2459`) | membership only in the probes (`crates/pdmount/src/probes/parity.rs:1318-1377`) | same | — | none |
| U11 | `79263436` | **C# verifies the share passphrase:** against the share creator's keys, with the address keys as stand-in; a failure is reported once per share and client (`verificationError`, `ShareKey`) and never refuses (`cs/client/cs/src/Proton.Drive.Sdk/Shares/ShareOperations.cs:53-75`; `Cryptography/Implementation/ShareCryptography.cs:9-59`; `Shares/ShareVerificationReporter.cs:22-39`). One more key fetch per share not in the cache | verifies against the creator's keys and reports, never refuses (fork `share_ops.rs:109-165`) | — | same | — | none; M6.0.2's A5 ("C# does not verify") no longer holds |
| U12 | `79263436` | **Other read checks:** a detached signature that cannot be read leaves the data decrypted with a verification error, where before the passphrase failed (`cs/client/cs/src/Proton.Drive.Sdk/Cryptography/Implementation/AuthorVerification.cs:53-76`); a link without a parent signed anonymously is decrypted without a check (`LinkDecryption.cs:16-53`, `:100-108`); a missing inviter key is told from an unreadable signature (`NodeCryptography.cs:263-296`); a manifest failure carries a reason, and a key fetch that fails is `VerificationKeysUnavailable`, not an exception (`RevisionCryptography.cs:186-229`; `Nodes/Download/RevisionReader.cs:33-58`) | an unreadable detached signature is a verification result, not an error (`proton-rpgp` 0.3.1 `verify.rs:165-196`, used by fork `node/crypto.rs:513-538`); a root is not checked against a parent key (P27); P17 makes a manifest failure a typed integrity error | — | same | — | none |
| U13 | `79263436` | **Data written by C#:** names are encrypted as bytes, not text (`Cryptography/Implementation/NameEncryption.cs:12-19`; before `EncryptAndSignText`, `Nodes/NodeOperations.cs:438` at `js/v0.24.0`), as JS does (`cs/client/js/src/crypto/driveCrypto.ts:469-476`); a new root's hash key is signed with the root folder key, not the address key (`RootShareCreation.cs:56-62`); the 128 KiB AEAD chunk is passed per call instead of set process-wide (`Cryptography/DriveCryptography.cs:16`; before `ProtonDriveClient.cs:85` at `js/v0.24.0`); a move fetches the signing key per node, and a failure fails that node only (`Nodes/Move/NodeMoveOperation.cs:272-285`). Readers verify a hash key against the node key and the author's keys, so both root forms verify | names as bytes (fork `node/crypto.rs:67-88`); creates no volume or device root | — | same | — | none |
| U14 | `79263436` | **Errors and caching:** armored values decode when used, so one malformed value fails its node, not the batch; cancellation of a key fetch propagates (`Account/AccountKeyProvider.cs:61`); more decryption telemetry (node key failures); the secret cache format is unchanged | armored messages and signatures are strings until used (fork `pgp.rs:109-150`) | — | same | — | none |
| U15 | `91259631` | **CLI `--preserve=timestamps`:** a downloaded file gets the revision's claimed mtime, else its creation time (`cs/cli/src/commands/fileSystem/preserveTimestamps.ts:43-45`) | — | the same order for files and folders (`crates/pdmount-backend/src/proton.rs:966-969`, `:996-1001`) | same | — | none |
| U16 | `f27cc5ac`, `d1f047a0`, `79263436` | **Crypto V2, more hints:** a new `POST /drive/v3/volumes/{volumeID}/links/hybrid-keys` "turns existing V1 folders into hybrid ones by setting their hybrid folder key, which allows them to hold children of both crypto versions", a "V2 symmetric node key encrypted and signed with the V1 node key", set once per folder (`driveTypes.ts:994-1008`, `:5073-5080`, `:9936-9956`); search blob keys differ "for crypto V1 and Hybrid nodes" and "for crypto V2 and migrated nodes" (`:6450-6456`). C# copies JS's Crypto V2 comment (U5; `NodeCryptography.cs:65-72`). `d1f047a0` renames the path of a "Drive crypto library" to `incubating/crypto/proton-drive-crypto` (`cs/client/js/tasks/search/search-bindings.mjs`); that crate is not in the public tree. No SDK calls the new endpoint; no date | V1 only | V1 only | — | — | none now; see Q5 below |
| U17 | `44223a05`, `1a9e2f47`, `cd960f82` | **C# crypto backend:** the default changes from Go (0.32.1) to Rust, raised to 0.40.2 (`cs/config/cs/Build.props:30-35`, `cs/config/cs/Packages.props:4-5`); key generation and feature flags unchanged (`cs/client/cs/src/Proton.Drive.Sdk/Cryptography/Implementation/KeyGeneration.cs:23-26`; `cs/client/cs/src/Proton.Drive.Sdk/FeatureFlags.cs:5`) | proton-rpgp 0.3.1 | — | not applicable | — | none; M6.0.2's A6 now reads "Rust backend 0.40.2 by default" |
| U18 | `d1e95db3` | C# reads epoch seconds as UTC and writes unspecified times as UTC, so times no longer shift by the device's offset (`cs/client/cs/src/Proton.Sdk/Serialization/EpochSecondsJsonConverter.cs:8-18`) | `DateTime<Utc>` throughout (fork `api/links.rs:426-432`) | — | not applicable | — | none |
| U19 | `cbe81ca0` | JS lists invitations of one node, `GET drive/v2/user-link-access` (`cs/client/js/src/internal/sharing/apiService.ts:268-281`, `sharingAccess.ts:147-150`) | — | invitations unused (F10) | not applicable | — | none |
| U20 | `2771aa45`, `4b7aa108`, `f62d6433`, `eacf7de8`, `77b9641a`, `f61589cb`, `318e49b9`, `d4837728`, `d6624a6a`, `47f78801`, `8f2289a3`, `9c7a3969`, `4739ff25`, `62c690e0`, `3c98d2b5`, `d33dad1c`, `fb4cd493`, `a30017d8`, `34c606cb`, `6deabc16`, `8cff4e79`, `c7c01f96` | C# buffers disposed on a failed download, exceptions kept in thumbnail results; search wasm randomness; Swift and Kotlin bindings; dependency, CI and lock-file updates; ESLint 10; translations; changelogs. No change to requests, limits or the service rules | — | — | not applicable | — | none |

### Q5

Upstream gives no date: `cs/README.md:23-28` still says "end of 2026/early 2027". The schema now shows how V1 trees
move: an existing folder gets a hybrid key, a V2 key sealed with its V1 key, and may then hold V1 and V2 children
(U16). The V2 shapes themselves (`CreateFolderCryptoV2Dto`, `CommitRevisionCryptoV2Dto` with a manifest hash, error
2032 "crypto v2 disabled") were in the schema at `js/v0.24.0` already (`driveTypes.ts:3464`, `:5164-5169`, `:11218`,
`:11459`). Inference, not read in code: a V1-only client cannot decrypt a V2 child, so the fork would return it as a
degraded node (P26). The first V2 node in a tree is the signal to act; until then nothing changes.

### Summary

13 findings: 1 Medium (U8), 1 Low (U9), 6 same (U10–U15), 4 not applicable (U17–U20), 1 note (U16). Nothing High: no
change to the correctness of what is read or written, to data written for other clients, or to the service rules. The
one proposed change is U8's P27 amendment, which widens what D132 refuses. Q5 gains the hybrid folder keys but no date.

## Follow-up to `cs/v0.38.0` (M7.0.9, 2026-12-22)

A read-only check of the official SDK's changes after `cs/v0.34.0` against the fork and PdMount. The fixes are picked by
the user afterwards. Everything below comes from reading code; nothing ran, and nothing was sent to a Proton account.

| Item | Value |
|---|---|
| Official SDK | `cs/v0.38.0` = `27a92f8c` (2026-12-21), the newest tag and upstream `main`; it contains `js/v0.25.0`, still the newest JS tag. History is linear; `cs/v0.35.0` = `042b19f5`, `cs/v0.36.0` = `d075ed49` and `cs/v0.37.0` = `c283f758` are in between |
| Range read | `cs/v0.34.0..cs/v0.38.0`: 44 commits, 307 files. C#, JS and the CLI by their diffs, except the ends of `2e917084`, `a4ed4a7e` and the photos client changes and the interop proto file, which were only skimmed; Swift, Kotlin, search, translations and build files only for protocol or service-rule changes |
| Fork | `pdmount-0.5` = `488b96d` (P1–P30), base unchanged: the community SDK has no release after 0.5.1 (`proton-sdk-rs2` and `proton-drive-sdk`, crates.io, 2026-12-22) |
| PdMount | `6243d96` |

Citations in this section: `cs/…:line` at `cs/v0.38.0`; the fork as `fork <file>:line` at `488b96d`, under
`crates/proton-drive-sdk/src/`; PdMount as `crates/…:line` at `6243d96`.

No tag moved and no history was rewritten since M7.0.3: the remote's tags differed from the reference checkout's only by
the four new ones.

### Changes

`README.md` is unchanged, so the service rules (`cs/README.md:38-47`) and Q5's `:23-28` are too. The OpenAPI schema
(`driveTypes.ts`) is unchanged. `client/cs/CHANGELOG.md` has entries up to `cs/v0.37.0` and none for `cs/v0.38.0`.

| # | Commit | Official behaviour | Fork | PdMount | Status | Severity | Proposed action |
|---|---|---|---|---|---|---|---|
| U21 | `77c41af5` | **Leftover draft revision:** when a name is taken by a node that has an active revision and an unfinished one, JS deletes only the draft revision, not the node; a new revision deletes this client's own leftover draft and tries again (`cs/client/js/src/internal/upload/manager.ts:284-308`, `:335-343`) | a node with an active revision is never deleted as a draft (fork `node/draft.rs:79-95`); the client's own draft revision is deleted before another try (`:62-74`, `:495-499`) | passes a client uid per device (`crates/pdmount/src/session/proton.rs:360`); another client's draft is waited for (`crates/pdmount-core/src/engine/journal.rs:1285`) | same | — | none |
| U22 | `6181e20c` | **Slow block uploads:** the storage ends an upload that takes too long with 408, 499 or 504 ("slow block uploads were observed to fail with it", 499; `cs/client/js/src/internal/apiService/errors.ts:123-134`). JS then uploads one block at a time for the rest of the file and tries the block up to 3 more times (`cs/client/js/src/internal/upload/streamUploader.ts:608-619`, `:661-662`). C# is unchanged: it retries 408 and 5xx, not 499 (`cs/client/cs/src/Proton.Drive.Sdk/Resilience/RetryPolicy.cs:28-32`) | 5 blocks at once, never fewer (fork `node/revision.rs:820`, `:925`); 5xx is retried 3 times at that parallelism (fork `api/storage.rs:171`, `:205`), 408 and 499 not at all; 499 counts as permanent (fork `error.rs:34-36`) | 499 becomes `Other`, a permanent error (`crates/pdmount-backend/src/proton.rs:1266-1275`), and the upload is parked after 5 attempts (`crates/pdmount-core/src/engine/journal/store.rs:54`, `:869`); 408 and 504 are `Transient` and send the whole file again | differs | Medium | **P31:** 499 is retryable; after 408, 499 or 504 the rest of the file goes up one block at a time |
| U23 | — (found while comparing `6181e20c`) | **A storage error with a JSON body:** both SDKs fail a block upload on any error status (`cs/client/js/src/internal/apiService/apiService.ts:296-312`, C# `cs/client/cs/src/Proton.Sdk/Api/Http/HttpApiCallBuilder.cs:102-104`) and ask for a new target after a 404 (`streamUploader.ts:621-641`; `cs/client/cs/src/Proton.Drive.Sdk/Api/Files/RegularRevisionUploadBackend.cs:214-222`) | an answer other than 429 and 5xx whose body starts with `{` is parsed and returned as `Ok` without a look at its status or `Code` (fork `api/storage.rs:218-239`). The three callers drop the value and count the block or thumbnail as uploaded (fork `block/upload.rs:221-235`, `:287-292`, fork `node/revision.rs:1089-1100`). An expired target (404 with `Code` 2501) is such an answer. The commit sends a signature, no block list (fork `node/revision.rs:1181-1193`), so only the server can notice the missing block | relies on the fork; no check after the commit was found | differs | High | **P31 too:** check the status and the `Code` before success; after a 404 ask for a new target once, as both SDKs do. High because, if the server accepts such a commit, a file is stored without a block. Whether the storage sends JSON errors here and whether the commit refuses a missing block was not tested |
| U24 | `37d1012b` | **Connection lost while a JSON answer is read:** JS reads the body inside its retry, so a cut answer is retried as a network error; before, it surfaced as an HTTP 200 error (`cs/client/js/src/internal/apiService/apiService.ts:195`, `:215-238`) | the retry sees the headers only (fork `http/retry.rs`); `parse_json_response` turns a failed read into an empty body (fork `api/mod.rs:272-279`), so the error is "JSON parse error", without its cause | not recognised as a transport error, so `Other` (`crates/pdmount-backend/src/proton.rs:1175-1193`): a permanent error, which counts towards parking an entry and giving up an event page | differs | Medium | **P32:** keep the read error; retry it for idempotent requests as a dropped connection |
| U25 | `c283f758` | **Access to a volume's events lost:** C# now reports it on HTTP 422 with code 2011 or 2501 and stops (`cs/client/cs/src/Proton.Drive.Sdk/Volumes/VolumeOperations.cs:199-214`, `:246-253`). JS ends the tree on "not found" (`cs/client/js/src/internal/events/volumeEventManager.ts:74-84`) | all four event requests decode the answer into a struct that requires `EventID` before they look at the status or `Code` (fork `api/events.rs:60`, `:71`, `:82`, `:99`; `:111`, `:120`, `:138`, `:147`). An error answer has no `EventID`, so it fails as a decode error and the typed `ApiError` is never made. The file is upstream's, unpatched | a decode error is `Transient` (`crates/pdmount-backend/src/proton.rs:1182-1183`). So three recoveries cannot start from an events request: the token refresh on a 401 (`:515-528`), the root check of a revoked share (`crates/pdmount-backend/src/shared.rs:462-469`), and giving up a page the server keeps refusing (`crates/pdmount-core/src/poller.rs:78-88`) | differs | High | **P33:** `parse_json_response` for the event requests, with a test per error answer. High because remote changes stay unseen: after a token expires, until another request or the 30-minute session check refreshes it (`crates/pdmount/src/session/auth.rs:20`, `:239-248`); with a page refused for good, without a limit (inference: such an answer was not observed). A revoked share is still noticed through the share listing and other reads. **Corrects E6**, which reads "same" |
| U26 | `49ee7a3a`, `38d36aa2` | **Thumbnails by revision:** both SDKs now use `POST drive/volumes/{volumeID}/revisions/thumbnails` with revision ids and a type, 150 per request (`cs/client/js/src/internal/download/apiService.ts:9`, `:132-137`; `cs/client/cs/src/Proton.Drive.Sdk/Api/Files/FilesApiClient.cs:103-117`, `Nodes/FileOperations.cs:16`, `:46`). The request by thumbnail id has no caller left; the schema marks it deprecated and gives no end date (`driveTypes.ts:3140`, `:3174`) | the deprecated request (fork `api/file.rs:591-637`). Its errors are plain text, not `ApiError`, and its log line holds the answer's body | Photos thumbnails through it (`crates/pdmount-backend/src/proton.rs:2343-2363`); a 401 there does not refresh the token, for the same reason | differs | Medium | **P34:** port the request by revision, with typed errors and no body in the log (P16). Answers U9's "port when an SDK moves" |
| U27 | `d67986d7` | **A result per node:** C# returns one result for each requested node; a missing ancestor is that node's failure alone, and not a sign that the node is gone (`cs/client/cs/src/Proton.Drive.Sdk/Nodes/NodeProvider.cs:243-245`; `Nodes/MissingNodeFilter.cs:11-28`) | P13's batch returns a node degraded only when a parent does not decrypt; any other parent failure fails the whole batch (fork `node/mod.rs:2220-2236`), a missing parent included (`:2147-2149`) | "Node not found" is `Other`; an event page that names such a node fails, and after 3 failures the page is given up for a refresh (`crates/pdmount-core/src/poller.rs:71`, `:86-105`) | differs | Medium | **P13 amended:** a missing ancestor degrades its node only. Inference: it needs a parent deleted for good between the event and the fetch, whose key is not cached, so it is rare; the refresh repairs it at the cost of requests |
| U28 | `dba6bd0a` | **Media type on a move:** C# can send a new `MIMEType` for a file with `move-multiple`; without one the type stays (`cs/client/cs/src/Proton.Drive.Sdk/Nodes/Move/NodeMoveOperation.cs:313-324`, `Nodes/Move/NodeMoveItem.cs:10`) | not in `move_multiple` (fork `node/operations.rs:337-344`) | uploads everything as `application/octet-stream` (`crates/pdmount-core/src/engine/journal.rs:1213`) and never changes a type | not applicable | — | none |
| U29 | `66531ca1`, `c69389ab` | **Folder creation errors:** C# names the node that holds the name, and reports a missing parent with its own error (`cs/client/cs/src/Proton.Drive.Sdk/Nodes/FolderOperations.cs:87-91`, `:130-136`) | the typed API error, details kept (fork `api/folder.rs:193-195`, fork `api/mod.rs:305-319`) | lists the parent to find the holder (`crates/pdmount-core/src/engine/journal.rs:1337-1360`); a missing parent has its own path (`:461`) | same | — | none; reading the holder from the details would save a listing |
| U30 | `cf5e2885` | **Anonymous moves in public links:** JS signed the name and passphrase with a key readers do not check against; now with the new parent's node key (`cs/client/js/src/internal/nodes/cryptoService.ts:880-882`) | checks an anonymous node against its parent's key (fork `node/crypto.rs:368-374`); its own moves sign with the user's address key (fork `node/operations.rs:313-321`, `:464`, `:577`) | — | same | — | none. Inference: nodes moved in a public link by an earlier web client fail this check and are listed as unverified (D132) |
| U31 | `52d9d741`, `199b40a0` | **Modification times:** C# leaves an invalid claimed time unset (`cs/client/cs/src/Proton.Drive.Sdk/Nodes/DtoToMetadataConverter.cs:260`); JS accepts an ISO 8601 string and writes it with its offset (`cs/client/js/src/internal/nodes/extendedAttributes.ts:119-137`) | an unreadable time is `None`; offsets are read (fork `node/revision.rs:425-443`); writes UTC (fork `utils/serde.rs:167`) | falls back to the creation time (`crates/pdmount-backend/src/proton.rs:1044-1045`, `:1077-1078`) | same | — | none |
| U32 | `d3a1f3a1`, `d075ed49`, `22b260e3` | **Seekable stream (C#, Kotlin, Swift):** reads parts of a file, one block and one listing request at a time (`cs/client/cs/src/Proton.Drive.Sdk/Nodes/Download/BlockTransferTargets.cs:12-19`), 2 blocks cached (`Nodes/Download/SeekableRevisionStream.cs:16`). Neither signatures nor the manifest are verified (`Nodes/Download/IFileDownloader.cs:14-15`) | listings by range (P30), manifest check for them (P17) | reads by range with verified listings (`crates/pdmount-backend/src/proton.rs:805-868`) | same | — | none; PdMount is the stricter one |
| U33 | `a4ed4a7e`, `2a9f68b5` | **Errors and results reshaped:** C# reports every failure as an exception that keeps its cause; thumbnail and node operations return the listings' result type. What is verified does not change (`cs/client/cs/src/Proton.Drive.Sdk/Cryptography/Implementation/NodeCryptography.cs:210-243`) | own error types | — | not applicable | — | none |
| U34 | `2e917084`, `c7188533` | **Secrets and logout:** C# encrypts the secrets of its second-level cache with a mandatory key, HKDF-SHA256 and AES-GCM (`cs/client/cs/src/Proton.Drive.Sdk/Cryptography/Implementation/SecretsProtector.cs:90`, `:116`); the CLI's logout ends the server session | the cache encryption is the same construction (fork `cache/encrypted.rs:61-75`) | all SDK caches are encrypted (`crates/pdmount/src/session/proton.rs:37-63`); `logout` ends the session (`:597`) | same | — | none |
| U35 | `14e840de`, `58055dc9`, `d6e8c2eb` | **C# crypto backend:** the Go backend is removed; Rust is at 0.41.1 (`cs/config/cs/Packages.props:22`) | proton-rpgp 0.3.1 | — | not applicable | — | none; replaces the versions in A6 and U17 |
| U36 | `a3c4364a`, `037359a6` | **Photos:** duplicates are looked up by name hash, 150 per request (`cs/client/js/src/internal/photos/apiService.ts:104`, `:271`); timeline items carry tags | — | Photos is read-only, so it looks up no duplicates; it reads the timeline's tags already (`crates/pdmount-core/src/photos/model.rs:37`) | not applicable | — | none |
| U37 | `2a02a1a7`, `dc364a2b`, `80250c90`, `1df6834e`, `61d6b177`, `e0281b35`, `0bd36dea`, `042b19f5`, `99dfe41a`, `92c97f4e`, `df880dde`, `aceb06ba`, `a48f187f`, `f826b42d`, `24d6a920`, `f00eeb06`, `bbdedb60`, `17fb1f7f`, `27a92f8c` | Swift and Kotlin bindings (callbacks, buffers, cancellation, a parallelism option), C exports for the host's thread pool and memory, the search crate's split, dependencies, translations, changelogs. No change to requests, limits or the service rules was found | — | — | not applicable | — | none |

The same decode-first pattern as in U25 is in the fork's `api/folder.rs:176`, `:209`, `api/devices.rs:186`, `:203` and
`api/file/photos.rs:1006`, `:1023`. For the folder listing it does no harm: its fields have defaults, so the error `Code`
is still read (fork `api/folder.rs:11-22`). P33 can cover all of them.

### Q5

No date and no new rule for the crypto migration. `cs/README.md:23-28` still says "end of 2026/early 2027", the schema did
not change, and no added line outside it mentions the hybrid keys or Crypto V2. U16 stands as written.

### Summary

17 findings: 2 High (U23, U25), 4 Medium (U22, U24, U26, U27), 6 same (U21, U29–U32, U34), 5 not applicable (U28, U33,
U35–U37). Proposed: P31 (U22, U23), P32 (U24), P33 (U25), P34 (U26) and an amendment of P13 (U27).

Both High findings are older defects in the fork's upstream base that this comparison brought up, not regressions from the
range. Neither changes what is written for other clients when requests succeed. No service rule changed.
