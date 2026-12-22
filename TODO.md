# TODO

Last updated: 2026-12-22 (the fork is pushed and PdMount pins `488b96d`; one event pass per engine start, M7.0.8; the parity report M7.0.9; D147–D151, D154, D155 accepted).

## Next action

Open items only, newest first. Done items and their history: `docs/handoff-log.md`.

- **CI speed-up (user, 2026-12-17):** CI.1–CI.4 done (2026-12-19, unpushed); the full run takes about 10 min in six
  lanes instead of 63, about 29 in two (the default on GitHub).
- **M7.0.9's findings (2026-12-22), for the user to pick fixes:** High U23 (a storage error with a JSON body counts as an
  uploaded block, P31) and U25 (event errors lose their type: no token refresh, no root check, P33); Medium U22 (P31),
  U24 (P32), U26 (P34), U27 (P13 amended). `docs/sdk-parity.md`, "Follow-up to `cs/v0.38.0`".
- **Squash and consolidation (user, 2026-12-22), after M7.0.8 and M7.0.9:** the unpushed commits become three (M7 so far;
  documents, structure and fixes; CI and background-work fixes), D143–D155 consolidated (D129), a local backup branch kept,
  a full CI on the result. Then a push of `master` is planned, asked for again right before it.
- **Rest of M7 (since 2026-12-06):** not planned by the user's choice (2026-12-22): the token refresh of a cancelled
  caller (2026-11-18 V-10) and the notification findings (2026-11-20 V-1, V-3, V-10, V-11). Waiting: Q5 (watch the crypto migration), upstream PRs when the
  user says (D089), U9 is U26 now.
- **Test account (2026-12-06):** `pdmount-m1/` must be uploaded again (`scripts/testdata/make-m1-dataset.sh`, by the
  user) before real-account R scenarios.
- **X9, the owner's side (since 2026-11-15, user):** content and signer of `pdmount-test/x9` in the editor test share
  (`docs/plans/m5.md`, "X9").
- **Optional (user's call, 2026-10-27):** the rest of G6, pure refactors (list: `docs/handoff-log.md`, "Pre-M4 fix
  group G6, first part"); about one session, checked with `scripts/ci.sh` and 10 000-case proptests.
- **Optional (user's call, M4.15 step 3, not run):** `MODES="live fresh"` for the 20 R/G/N/A scenarios on the real account (about
  2 h); the write and sync paths changed since M2.8.

## Milestones

Scope and exit criteria: docs/design/16-milestones.md §16 (the only source; scenario IDs are defined in docs/design/15-testing-strategy.md §15.3). Tick a box here only
when every exit criterion in docs/design/16-milestones.md §16 passes. The task checklists of M0–M6 are in `docs/handoff-log.md`.

- [x] M0 Foundations (2026-10-19; browser opening at login waived)
- [x] M1 Read-only mount (2026-10-19; results under Done in `docs/handoff-log.md`)
- [x] M2 Writes, single device, access control (2026-10-22)
- [x] M3 Multi-device and sync robustness (2026-10-25)
- [x] M4 Performance and operations (2026-11-01)
- [ ] M5 User services, flush at session end, further roots (D074, D075, D078; plan `docs/plans/m5.md`)
- [ ] M6 Conflict notifications (D077; plan `docs/plans/m6.md`)
- [ ] M7 Upstream patches and crypto migration (plan `docs/plans/m7.md`; upstream PRs once stable, when the user says so, D089; V-11 of M6.0.3, a size limit on block bodies in the fork, user 2026-11-19; D134's gap: an accept bound to the signed packets, a P27 amendment)

## M7 tasks

Specifications: `docs/plans/m7.md`.

- [x] M7.0.1 Parity follow-up: the official SDK's changes since `cs/v0.33.0` (`cs/v0.33.1`, `js/v0.24.0`), a read-only report (user 2026-11-20)
- [x] [full] M7.0.2 U2: storage tokens out of `Debug` output, P16 amended (user 2026-11-21)
- [x] M7.0.3 Parity follow-up: the official SDK's changes since `js/v0.24.0` (`cs/v0.34.0`, `js/v0.25.0`), a read-only report (user 2026-12-05)
- [x] M7.0.4a U8 in the fork: extended-attribute signatures kept on the node, P27 amended (user 2026-12-05)
- [x] [full] M7.0.4b U8 in PdMount: the `content` part, refused and listed, D144 (user 2026-12-05)
- [x] [full] M7.0.5 V-11: encrypted block bodies bounded at 8 MiB, P2 amended, D145 (user 2026-12-15)
- [x] M7.0.6a D132's key-swap gap in the fork: a digest of a node's signed key material, P27 amended (user 2026-12-15)
- [x] [full] M7.0.6b D132's key-swap gap in PdMount: the `key` part's digest covers the key material, D146 (user 2026-12-15)
- [x] M7.0.7a Review fixes in the fork: bounded storage error bodies (P2), the key-material digest checked before writes (P27) (user 2026-12-15)
- [x] [full] M7.0.7b Review fixes in PdMount: writes bound to the known key material, a re-refusal warned, docs (user 2026-12-15)
- [x] [full] M7.0.7c An accept retries the node's parked writes; the notification counts re-refusals in its text (user 2026-12-15)
- [x] [full] M7.0.8 One event pass per engine start (user 2026-12-22)
- [x] M7.0.9 Parity follow-up: the official SDK's changes since `cs/v0.34.0`, a read-only report (user 2026-12-22)

## DS tasks

Documentation and code structure for task agents (D147). Specifications: `docs/plans/doc-structure.md`.

- [x] DS.1 `TODO.md` trimmed; standing notes separated from session state
- [x] DS.2 `docs/agent-brief.md`; the brief's reading list and a `Read:` field
- [x] DS.3 `AGENTS.md` slimmed; test-tool reference moved; a function index in `lib.sh`
- [x] DS.4 `DESIGN.md` subsections and a section index
- [x] DS.5 D129 amended; long decision entries reduced to reasons
- [x] [full] DS.6 `journal.rs`'s `impl Engine` to `engine/journal.rs`; `engine/tests.rs` split
- [x] [full] DS.7 Inline tests of the core and backend crates to sibling files; `fake.rs` split
- [x] DS.8 The binary crate's modules grouped into directories
- [x] DS.9 Module maps in the crate roots, a drift check, docs/design/03-architecture.md §3.1 reduced
- [x] DS.10 `scripts/ci.sh` output: a log per step, a summary on the terminal
- [x] DS.11 Agent worktrees: local settings from any worktree; `target/` seeded by reflink
- [x] DS.12 Stale build artifacts measured, cleaned with the user's agreement

## CI tasks

CI speed-up (user, 2026-12-17). Specifications: `docs/plans/ci-speed.md`.

- [x] [full] CI.1 Scenario lanes in `scripts/ci.sh`, per-scenario logs kept, the release build overlapped
- [x] CI.2 Test binaries run in parallel
- [x] CI.3 Second-run waits: where `a1 [second]`'s time goes (report)
- [x] CI.4 The CI's temporary files in a configured directory (`PDMOUNT_CI_TMP`; the user's value is in the local file)

## Open questions

| ID | Question | How to resolve | Milestone |
|---|---|---|---|
| Q1 | ~~Does the server enforce `CurrentRevisionID` and `OriginalHash`? At draft creation or at commit?~~ **Resolved (M3.1, real API):** `CurrentRevisionID` only at draft creation; revision drafts are exclusive per file across clients (D043). `OriginalHash` is enforced on rename and move (P14). Details: `docs/plans/m3.md`, "M3.1 outcomes"; docs/design/10-multi-device-conflicts.md §10.4. | — | M3 |
| Q2 | ~~Is there an API to update a folder's XAttr (mtime) after creation?~~ **Resolved: no.** Folder XAttr can only be set at creation. Rename has no XAttr; XAttr updates exist only for photo revisions (iOS-only) and albums (`driveTypes.ts` 4950–4980, 1782–1794, 3726–3736). D013 stands. | — | M2 |
| Q3 | ~~Does git's object finalization fall back from `link()` to `rename()` on EPERM?~~ **Answered by test:** G2, G3, G4, G6 and G7 pass on the fake mount, where `link()` returns EPERM (git 2.55). | — | M2 |
| Q4 | ~~Where is the SDK fork hosted?~~ **Resolved:** GitHub fork `colsen665/proton-sdk-rs2` (D089) | — | M0 |
| Q5 | Crypto migration timing, and how the community SDK will follow. Upstream 0.5.1 says nothing new on it (M6.0.1; it keeps the 0.4.0 note, no plan); its official-SDK baseline is `js/v0.22.2` (`docs/sdk-patches.md`, "Upstream 0.5.0 and 0.5.1") (M7.0.1, U5: the official JS SDK's code first names "Crypto V2", a signature of a hash of the manifest checked before the download; no date, `cs/README.md` unchanged at `js/v0.24.0`) (M7.0.3, U16: the schema adds hybrid folder keys, `links/hybrid-keys`, so a V1 folder can hold V2 children; still no date at `cs/v0.38.0`, M7.0.9) | Watch `cs/README.md`/changelogs and the upstream repo | M7 |
| Q6 | ~~Which server error codes signal a stale revision or name hash?~~ **Resolved (M3.1):** draft conflicts code 2500 (HTTP 409 for revisions, 422 for names, with `Details`); stale `OriginalHash` code 2000 "…out of date, rename/move failed."; move into a descendant code 2000 "Cannot move a folder into a sub-folder"; a removed draft at commit code 2511. Mapping: M3.12 in the plan's "M3.1 outcomes". | — | M3 |
| Q7 | Rate-limit thresholds for many small uploads (git, untar). **M1 data point:** prefetch at concurrency 4 got HTTP 429 within seconds; a cold rsync of 1000 small files (about 2 API calls each, unpaced) took 290–373 s without errors **M4.15 (4 uploads at once, P7): no 429 at this load.** 5000 small files drained at a steady 3.0 uploads/s, 3.1 calls/s; the rate follows from 4 uploads × about 1.2 s per call, so it is not a measured server limit. No default changes | — | M2/M4 |
| Q8 | ~~How are the fork patches submitted upstream?~~ **Route resolved:** PRs from the GitHub fork, once stable, when the user says so (D089) | User decision on timing | M7 |
| Q9 | ~~Should a daemon crash keep acknowledged changes that were not fsync'd (G5 `crash`)?~~ **Resolved (D032):** option (b), replies wait for the store commit (no fsync); measured within the docs/design/05-low-latency.md §5.7 SLOs. | — | M2 |
| Q10 | ~~Real-account checks of M5.12 and X9 (M5.14a): how to run them?~~ **Resolved (user, 2026-11-15): (A), the agent ran them.** Passed: the listing, names, roles, poll intervals, reads, X9's rsync and git with a fresh remount, a role change viewer and back. The web app's "can edit" is `admin` (22) on the server. Not checked on the real account: a refusal while the listing allows writing, a revocation with queued changes, `Degraded` names, an empty page after a deleted anchor. Results: `docs/plans/m5.md`, "Results: real account" | — | M5 |
| Q11 | ~~May the agent read the test account's Photos?~~ **Resolved (user, 2026-11-15): yes.** M5.13's check passed (timeline, local-time folders, reads, thumbnails in three sizes, remount from the store) | — | M5 |
| Q12 | ~~D120: may a pin download during the user's activity?~~ **Resolved (user, 2026-11-15): yes**, D120 accepted | — | M5 |


## Handoff notes

<!-- Rewrite at the end of every session. Budget: TODO.md <= 20 KB, Current state <= 3 KB. Standing notes (tools,
     tests, environment) go to docs/agent-brief.md; history to docs/handoff-log.md, never into TODO.md. -->

### Current state

- **PdMount:** local `master` holds M7.0.5–M7.0.7c (D145, D146) and the DS run (DS.1–DS.12, review fixes; D147,
  D148), the split of the decision log and the design (D149), and the reviewed follow-ups (D148's client, D150, D151:
  store schema 8, which an older daemon refuses), the CI speed-up (CI.1–CI.4), the gate's new order (D152), downloads after the turn (D153), the tests' quiescence (D154) and pins in paced turns
  (D155); GitHub `master` at
  `a66041b`, tag `v0.6.0`; nothing pushed since (user). Of the backup branches only
  `backup/m5-before-squash` is left (it resolves M5's cited hashes).
- **Build:** the main checkout's `target/` is the seed of agent worktrees (`PDMOUNT_TARGET_SEED`,
  `scripts/seed-target.sh`), built by a full CI there; clean it only between runs (`docs/multi-task-runs.md` §8). No agent
  worktrees are left (removed with the user's agreement, 2026-12-19).
- **SDK fork:** GitHub has `pdmount-0.5` at `488b96d` with `pin/488b96d`, which PdMount pins (2026-12-22); no local
  override is needed. The fork's working copy is still on the old 0.4 branch `pdmount`; the 0.4 branches and old
  `pin/*` tags stay on the fork.
- **Test account (2026-12-06):** `pdmount-test/` exists, `pdmount-m1/` does not; 895 MiB free of 5 GiB, a 633 MiB
  video (M6.0.11) in the trash (D036). The editor share keeps X9's data under `pdmount-test/x9`.
- **Sandbox user (as of 2026-11-16):** `~/ProtonDrive` runs the `e991d2d` release build (`target/mountbin/pdmount`);
  `default.toml` mounts My Files only, the M5 checks' config is kept as `default.toml.m5-checks`.

## Known gaps

Open gaps, with pointers. ‡: details in `docs/handoff-log.md`, "Known gaps details (moved by DS.1, 2026-12-15)".

- **Security reviews** (`docs/security/<date>-review/verification.md`): 2026-11-20: Low V-1, V-3's rest (V-5 accepted, docs/design/17-risks.md §17); Info
  V-8's cgroup part, V-10, V-11. 2026-11-18: Low V-10; V-4's and V-12's rests ‡; V-3's rest is P26; Info V-15–V-21.
  2026-11-15: Low V-9–V-20, Info V-21–V-33, C5-5. 2026-10-31: Medium R-1, R-9; Low R-2, R-3, R-12, R-14, R-15; Info
  R-4–R-6, R-8, R-16; code review C-6–C-10 ‡. 2026-10-27: Low S-9, S-10, S-12–S-18, S-25; Info S-19–S-24, S-26; two
  Lows from M4.0.2.2 and P16 ‡.
- **D146:** the `content` token covers link and revision id only; a node verifying again without an accept keeps its
  parked writes until `queue retry`, a change or a remount; `ProtonPhotosClient` is not bound (sdk-patches P27).
- **D139:** **Show** after a daemon restart does nothing; a `kill -9` after a send can repeat a conflict (docs/design/10-multi-device-conflicts.md §10.8).
- **Event polls:** a tree added while its volume's poller waits out a `Retry-After` ends that wait at once (M7.0.8's review;
  older).
- **Fork patches** (`docs/sdk-patches.md`): P26 (single-node reads, a create blocked by a degraded node), P4 (EIO at
  the last block without a claimed size), P19's windows (D133), P21 off and untested, P9 not run on the real account ‡.
- **Names:** D125 and D128 limits; a name held by a node in a local-only folder, at any depth since D151's review (user, 2026-12-17), is never freed (D116) ‡.
- **Further trees:** path commands, `stats`, hot-path check and stale-mount `unmount --force` per tree, flush order
  (D114); cache cap across trees (D110); a volume polled twice after a keyring wait (D110); scan waits (D111).
- **Downloads after their turn (D153):** a block that a scan read raised waits for a hanging scan download; a marker can
  take the client's last block permit. Pins and local-only files (D155): a target older than 10 min at its download, after
  a wait for the slot of over 2 min, or one the storage refuses (P2), is listed again by the download, outside a turn.
- **Photos (D113, D115):** one listing per photo for thumbnails; the shared gate under load; memory, threat model,
  `PhotoTag` ‡.
- **CLI and services:** `reset --keep-login` and another profile's mount ‡; a broken-pipe panic (M4.14) ‡; OpenRC
  does not rotate the log and restarts after an outside `fusermount3 -u` (D094, D093).
- **Measurement:** latency samples after the reply, a second `opendir` (D072) ‡; SSD-only numbers; D087's `fsync`
  margin (D087).
- **M4 performance** (`docs/plans/m4.md`, "M4.5 outcomes"; ‡): E1, E3–E11, E13, E15–E18, S-A2; inode scans per delete
  page; full relists (D034); own-trash relist; WAL volume per untar; staging under the staged-map lock; cold small-file
  reads; `batch_forget`.
- **SDK entity cache** stale after our own revisions (F14, F15 in docs/design/02-background-findings.md §2).
- **Accepted risks:** docs/design/17-risks.md §17 (M3; D040, D043); the 40 s visibility SLO (D050) ‡; M2's in DESIGN ‡.
- **Notifications (D148, after review round 8):** a `Notify` that timed out, or whose server left or whose
  connection broke during it, may still show; actions of notifications shown are lost when a timeout drops their
  connection. **Orphan export (D150):** the manifest can differ by what noticed the share's going first (user's
  choice); only `files/` is complete either way. **Kept content (D151):** a file row with no remote, no kept revision,
  no staging and a size above 0 (rows from before migration 8, or staging lost in a system crash) loads empty and
  uploads empty (user: record, plan task later); a `.pdignore` change reclassifies no existing file (user: keep).
- **Rename over a remote file during the source's first upload (older, low; D151's review round 5, user: record):**
  `adopt_on_replace` (`engine/namespace.rs`) adopts while that upload is in flight: the content lands as a conflict
  copy and the name goes back to the remote's content; nothing is lost. Reproduced for a kept file; inference: any
  staged file never uploaded. Fix: refuse the adoption while the upload is in flight, or let `record_upload` notice it.
- **DS run (D147):** about 45
  older `pub(crate)` items of the journal store not checked for narrowing; 22 older `cargo doc` warnings in `pdmount-core`; DS.5 entries of 4.7–9.9 KB;
  citations §3.6, §3.8 in `docs/sdk-evaluation-narrrl.md` broken; D149: 22 bare `§` in `docs/sdk-evaluation-narrrl.md`
  and `docs/sdk-parity.md` may mean the design and were left; headings from D091 on as long as their old index rows ‡.
- **Tests:** the CI root's leftover conflicts for m7 ‡; failures seen once under load ‡; flaky tests in
  `docs/agent-brief.md`. The property tests' quiescence can still end inside `keep_remote`'s listing (D154, known gap;
  user: recorded).
