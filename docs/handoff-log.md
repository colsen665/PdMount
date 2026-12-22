# Handoff log

Session-by-session handoff history, newest first, moved out of `TODO.md` on 2026-10-28 (user request) so that a
session start reads only the current state. Not read at session start: open it when `TODO.md` or a plan points to an
entry. At the end of a session, add its entry at the top of "Session entries" (AGENTS.md, "End of every session").

## Session entries

- **Fork pushed, pin moved, M7.0.8, M7.0.9 (2026-12-22, worktree `OptimizeContext`, after D155):** with the user's
  agreement the fork's `0.5/fix/block-verification`, `0.5/feat/node-verification`, `pdmount-0.5` (`488b96d`) and the tag
  `pin/488b96d` were pushed (the scan passed) and PdMount's pin moved from `5cc72a7`; `cargo-about` is not installed here, the
  crate versions are unchanged, so the licence file stays. M7.0.8: one event pass per engine start; the review found that
  the second pass had also retried a failed first poll, so a touch now shortens the wait after a failure (user). M7.0.9:
  the parity report to `cs/v0.38.0`, two High findings in the fork's upstream base (U23, U25), confirmed in the code, not
  against the server. D147–D151, D154, D155 accepted (user); V-5 of the 2026-11-20 review an accepted risk (user).
  Then (user) the 105 unpushed commits squashed into three, the fork pin `488b96d` moved into the first, since M7.0.7's code
  needs it to build; the files equal before and after; originals on `backup/m7-before-squash`. D143–D155 consolidated
  (D129, before the milestone's end): D153 and D155 merged into D152, D149 into D147; rules that only entries held moved
  to the design.
- **Pins and local-only files in paced turns (2026-12-21, worktree `OptimizeContext`, after D154):** D155. A pin's and a
  local-only file's content's metadata requests run in background turns, at most one block page a turn, no turn when a
  block needs no request (`Backend::block_located`); downloads stay in the prefetch slot. User's choices: the 8 min
  located margin (10 min TTL); once a file's downloads have started its turns wait for users at most 2 s (D110 / Q12 kept,
  D110 amended). Four review rounds (user decided rounds 3 and 4): a walk that never ended when steps came over 8 min
  apart; a local-only fetch that went on after its file was deleted or restaged; walks in progress evicted; a failed
  manifest's page listed by the download; all fixed with tests seen failing without their fix. Full CI passed on round
  4's code (two nits after it: a doc comment and one test's clock step, that test rerun). The user also decided: local
  `master` stays unpushed until M7 is complete, then one `M7` commit with its decisions consolidated (D090, D129).
- **The property tests' convergence flake (2026-12-20, worktree `OptimizeContext`, after D153):** the failure of
  `concurrent_regression_cases` seen 2026-11-12 and in D153's full CI (device B without `/a`; 53 of 320 runs under load)
  was a defect of the test harness: `Fleet::quiesce` ended while a background listing was queued or running (D069's
  relist after a freed name, the case after D046's). D154: the journal counts background listings, quiescence waits for
  them and for a refresh; two deterministic tests. 0 of 320 runs failed afterwards. Two review rounds; the second's low
  finding, an older window in `keep_remote`, recorded (user). Found on the way: one extra event poll per engine start
  (Next action). Full CI passed on the final code (comments changed afterwards), against the local fork copy
  (`488b96d`). `master` fast-forwarded to it (user), not pushed.
- **Downloads after the background turn (2026-12-20, worktree `OptimizeContext`):** D152's open limit closed, D153. Small-file
  prefetch, Photos' thumbnail batch and, found on the way, the pending markers' reader no longer hold a turn of the gate
  during a download or a wait for a download permit. User's choices: prefetch waits for no user request in flight before
  it downloads; the thumbnail call split into URLs and downloads; the marker included. Found while implementing: on the
  Proton backend `blocks()` usually makes no request, so the page with the storage URLs was listed by the download,
  which had left the turn; `Backend::locate_block` lists it in the turn. Two review rounds: the first found that a scan
  read could time out behind the longer prefetch queue (it now raises the download to the scan class) and that markers of
  several trees could download at once (one permit per session again); the second found both resolved and one low limit of
  the raise, recorded in D153. Full CI on the final code: every step passed but the unit test `concurrent_regression_cases`, the race
  of 2026-11-12 (device B without `/a`); under load (24 runs at once) it failed in 40 of 320 runs of `2d5a400` and 53 of
  320 with this change, a difference not significant (p about 0.14); investigated next (user). Built against the local fork
  copy (`488b96d`), not the pin. The Proton adapter's `locate_block` and split thumbnail call
  were not run on the real account.
- **Event sync before prefetch (2026-12-19/20, paused once by the user for a reboot; worktree `OptimizeContext`):** CI.3's
  finding fixed (user: both fixes). Prefetch takes a turn only for a request, the event sync's steps go before waiting
  guesses, Photos' event pass too (user, from the review), D152. Found on the way and fixed: an older deadlock between
  the thumbnail batch (slot, then turn) and small-file prefetch (turn, then slot) that would have stopped all background
  work. Two review rounds: the first found that the deadlock's fix let two requests start at once after a wait for the
  slot (now spaced from the request); the second found nothing important, its wording points are in the documents. Open:
  both tasks still wait for a download in their turn (user: a task of its own, `TODO.md`). Full CI passed on the final
  code (16 of 16, 634 s; documents changed afterwards), against the local fork copy (`488b96d`), not the pin. CI.3's
  four runs in the old order: 649 s before, 192 s now. Slow `read_disk` warnings (about 480 ms per 4 MiB block) in
  daemon logs of debug builds are older than this change (same with a binary of 2026-12-16).
- **CI speed-up (2026-12-17 to 19, worktree `OptimizeContext`):** CI.4 first (user), then CI.1 and CI.2 merged with it.
  A full run had hung for about 100 minutes in `bulk_read`: a Flatpak app started meanwhile held a copy of the test's mount, so
  the FUSE session never ended; the tests' unmount now fails after 10 s (`unmount_within`). Found while merging, with
  stubs: an interrupted `ci.sh` left its lanes running, which started further scenarios after the locks were free, and
  its release build; one exit handler now ends all background work first. Reviews of the merged result: two rounds. The
  first found that merged lanes (`--lanes 2` to `5`, two being the default on GitHub) had a `+` in their names, which
  D-Bus refuses in a socket's path; the second found nothing important, and its four minor points were fixed without a
  third round (user). Full runs, all passed: six lanes 595 s and, on the final commit `25c6fa4`, 577 s; two lanes
  1723 s. All of them built against the local fork copy (`488b96d`), not the pin. `master` fast-forwarded to `25c6fa4`,
  not pushed; the two agent worktrees removed. Then CI.3 (`docs/reports/ci3-second-waits.md`): `a1 [second]` waited for
  device A, whose event sync queued behind prefetch turns for files already cached; proven by a run with prefetch off
  (435 s to 49 s).
- **DS follow-ups and reviews (2026-12-16/17, paused once by the user; worktree `OptimizeContext`):** after the DS run:
  the journal store moved under `engine/`; the decision log and the
  design split into one file per entry and per section (D149, `scripts/decision-index.sh`, `scripts/design-cite.sh`);
  the review rule extended to fix commits and follow-ups (D098 amended, `docs/orchestration.md` per-task review).
  Independent reviews: the scripts closed after round 3; the notification client (D148) after round 8 (each `send`
  at most two `Notify` calls, never two to one server, none after one that may have shown, none past the deadline;
  connections dropped only when a call got no answer or zbus knows them closed); x16 made reliable (status lists the
  trees opened while mounting; the orphan export lists the device's created folders, D150, four review rounds, docs
  then reduced to what holds in either order by the user's choice); D151 (a kept file keeps its revision in the row,
  schema 8; a kept local-only file is fetched into staging) after five rounds on the local-only and durability part:
  rounds 1–4 each found a way to lose a kept file's content, two of them made by the previous round's fix (a restart
  dropping an upload's complete staging; a size check at load dropping the only copy). Final design: the staging's
  sidecar records it complete and synced, the file is then marked staged and its row stored; round 5 clean. User
  choices: Decided-by values kept; D148 close and double-change behaviour accepted; D150's order-dependent cases left
  as documented; "inside a local-only folder" means any depth (D121), a name held there stays a known gap; D151's
  content-lost rows and the rename race during a first upload recorded as gaps; `.pdignore` changes do not
  reclassify; the CI speed-up proposals become plan tasks. Full CI on `f3c3a12` passed (2026-12-17): every step of `scripts/ci.sh`
  with its commands, the scenario steps in six lanes with a `SCENARIO_ROOT` each, 13.5 min instead of 50–61; `master`
  fast-forwarded, not pushed.
- **DS run (2026-12-15/16, Opus orchestrator, worktree `OptimizeContext`; user: R1–R6, C1–C5, O1–O5, everything
  DS.1–DS.12, D147, fast-forward `master`, unpushed; seed = the main checkout's `target/`, rebuilt; clean the main and
  Orchestrator targets):** plan `docs/plans/doc-structure.md` (measurements and DS.1–DS.12), committed before M7.0.5's
  run, started after it. Agents in waves of at most three, cherry-picked onto `worktree-OptimizeContext` with their
  checkboxes; DS.6–DS.8 pure moves (`git diff -M --color-moved=zebra`, equal test counts). DS.8's move exposed a race
  in the notification client (the second server's capabilities asked before its `NameOwnerChanged` was subscribed):
  fixed by a fix agent, D148 proposed. Cross-task review: ten findings; three fix agents (scripts: a per-checkout CI
  lock, `seed-target.sh` failure paths and symlinked seeds, local settings merged per key; docs: decision paths after
  the moves, the header's one-time exception for DS.5 (D147), the release-tag fact in D097, amendment notes on D096,
  D110, D115, D132, stale pointers; code: D148's window after an owner change (asked again once, then safe
  capabilities), `DESIGN.md` module paths, `engine/tests/markers.rs` → `incoming_markers.rs`, a doc link). Full CI
  passed every step twice (on DS.11 and on the final tip). `master` fast-forwarded; nothing pushed. Measured: seeding
  compiles 24 crates instead of 496; the main `target/` held 111 GiB from rustc 1.99.1, the Orchestrator's 55 GiB
  (both cleaned; the main one partly by the user, its files belonged to the user's account). Build throughout against
  the fork's `488b96d` through an untracked override. Left open: D138's window between `GetCapabilities` and `Notify`;
  22 older `cargo doc` warnings in `pdmount-core` (four unresolved
  links: `Photos::thumbnail_ref`, `Photos::fetch_thumbnails`, `pdmount_fuse::mount_read_only`, `Tree::apply_listing`);
  DS.5 entries of 4.7–9.9 KB instead of 3 KB (reasons kept); citations §3.6, §3.8 in `docs/sdk-evaluation-narrrl.md`;
  the fork's deprecation warnings in `server_time.rs` (`fetch_update` → `try_update`); `area4.md` cites the old
  `markers.rs` (dated record); the publishing scan's 52 findings in older commits (DS.2's agent; not from this run). Follow-up (2026-12-16,
  user: "do it now"): the journal store moved to `engine/journal/store.rs` (97 % rename; `pdmount_core::journal`
  kept as a re-export module), DS.6's 36 widened items narrowed to `pub(super)`; about 45 items `pub(crate)` before
  DS.6 not checked. The run's 16 agent worktrees removed after checking each against `master` (user). Then (user: "one file per
  entry", "one file per section", "rewrite to file paths"; D149 proposed): two agents in parallel split
  `docs/decisions.md` into 146 files `docs/decisions/Dnnn-<slug>.md` with a generated index
  (`scripts/decision-index.sh`; 72 entries took text their hand-written index rows held; D103 and D131 never
  assigned) and `DESIGN.md` into 19 files `docs/design/NN-<slug>.md` (§1–§17, appendices A, B; `DESIGN.md` keeps a
  § → file table for dated records) with citations rewritten by `scripts/design-cite.sh` (279 explicit, 274 inside
  the design, 364 bare; 76 left, 22 of them unsure in `sdk-evaluation-narrrl.md` and `sdk-parity.md`). Both checks
  are CI steps. Three cherry-pick conflicts (README, agent-brief, multi-task-runs), both sides kept.
- **TODO.md history (moved by DS.1, 2026-12-15):** what DS.1 took out of `TODO.md` that no entry below already
  records, verbatim. Standing notes went to `docs/agent-brief.md` ("Standing notes"); the Known gaps as they stood are
  in the next entry.
  - *"Last updated" items without an entry of their own:*
    - 2026-12-15 (**D145, D146 accepted** by the user; next: the fork push and pin move, with the user's agreement).
    - 2026-12-15 (**M7.0.5 and M7.0.6 planned** (user): V-11, encrypted block bodies bounded at 8 MiB (P2 amended, D145
      pre-assigned); D132's key-swap gap, the `key` digest over all of a node's key material (P27 amended, D146
      pre-assigned); run by agents, commits local, nothing pushed).
    - 2026-12-05 (**D144 accepted** by the user; M7.0.4 planned, the real-account check of P27 after M7.0.4b agreed
      (user)).
    - 2026-11-20 (**Slow-download notification moved to M6.4**, alongside M6.2 (user); the exit check is M6.5).
    - 2026-11-20 (**D137:** the slow-download notification names the file, `notify.downloads` turns it off, on by
      default (user); added to M6.1).
    - 2026-11-20 (**D136 accepted** by the user; already built by M6.0.10).
    - 2026-11-15 (**X10 through the existing tests** (D123, user)).
    - 2026-11-12 (**M5.6 in progress:** `scripts/repro/m56.sh`; Gentoo found a desktop session bus separate from the
      service's; D100, D101 proposed, M5.16 planned).
  - *Next action items, done or superseded, with details no entry holds:*
    - **M7.0.3 done (2026-12-05), not pushed.** `docs/sdk-parity.md`, "Follow-up to `cs/v0.34.0`": 31 commits, 13
      findings: 1 Medium, 1 Low, 6 same, 4 not applicable, 1 note; nothing High. **U8 (Medium):** C# now counts the
      signature of extended attributes, as JS did already; the fork only logs a failure, so D132 neither lists nor refuses
      such nodes and PdMount serves their mtime. Proposed: amend P27, which widens what D132 refuses. **Next:** the user
      decides on U8 (and U9: watch only), then the rest of M7 is planned (V-11, D134's gap, Q5, upstream PRs when the user
      says). Upstream rewrote its history again (hashes mapped). Branches merged earlier the same day: the orchestration
      profile (D143 accepted) on top of M7.0.1 and M7.0.2, the M7 worktree removed.
    - **M6.0.6–M6.0.9 done (2026-11-19), with the real-account checks:** five agents. M6.0.7 (V-8, V-9): fork P29 verifies
      every signature at server time; P19 amended takes the offset from the Drive API only, the first within a day, a jump
      over 60 s on a second answer; `doctor` shows the mount's offset (D133 proposed). M6.0.6: unverified signatures as D132
      says, `pdmount signatures list|accept|check`, a notification, a `status` line, X18, schema 5 (D134 proposed). M6.0.8:
      the share in use back to 10 min after 5 quiet minutes (D112 amended, user), jitter on every poller wait. M6.0.9:
      unknown shared-with-me types skipped, a cut-off block body retried once, refused renames/moves decided by the node's
      state. One full `scripts/ci.sh` on the nine commits against the fork's local tip: every step passed but `test`, whose
      one failure (`fsync_of_a_remote_path_waits_for_the_upload`, unmount ECONNABORTED) also fails on the base (1 in 40
      runs under load; 0 in 40 on the new code); the test step passed on rerun. Real account: the parity checks (results
      in `docs/sdk-patches.md`, "Real account"; 0 unverified nodes of 3,720) and M6.0.7 (`doctor` +0 s, R1, 27 fresh
      blocks verified) found no warning, no 429. Fork pushed (user), PdMount pins `10a4471` (`pin/10a4471`).
      **Next: M6.1.** D133 and D134 accepted (user, 2026-11-19) with their known gaps; the one to fix is D134's key swap
      after an accept, in M7 (a P27 amendment). P21's small-file upload opens in the web client (user, 2026-11-19); only
      its flag source is open.
    - **M6.0.4.5–M6.0.4.16 done (2026-11-19):** the parity patches the user picked, one commit each on `worktree-M6`: P20,
      P23, P21, P28 (upload), P26, P27, P4 and P3, P2 (decode and read; D132 proposed), P24, P25, P22, P19 (shares, commit,
      time). One full `scripts/ci.sh` on the twelve passed against the fork's local `pdmount-0.5` `e9e8c02` through an
      untracked override; PdMount also builds against the pin `55adc5f`. D132 accepted with the user's amendment (M6.0.6
      planned). The fork is pushed (user) and PdMount pins `e9e8c02` (`pin/e9e8c02`). The user chose (2026-11-19): the
      PdMount security findings of M6.0.3 (V-6, V-7, V-12, V-13, V-14) are fixed in M6.0.4; the fork's (V-8 to V-11) and
      the PdMount-only parity changes (R6, N2, E1, E2, F1, A3, the F3 labels, F11, E3) are not.
    - **M6.0.4.17–M6.0.4.21 done (2026-11-19), M6.0.4 done:** V-12 (agent; known devices kept in the store and preferred by
      the marker cap, D096 amended), V-13 (the CI lock inside the private scenario root), V-14 (scan exemptions end at a path
      boundary; the push scan run on the unpushed commits finds nothing), V-6 (dist's actions pinned by commit), V-7 (the
      release build on the pinned toolchain, `cargo metadata --locked` first). One full `scripts/ci.sh` on the five passed.
      V-6 and V-7 run on GitHub only at the next push and release. **Next: M6.0.7** (V-8 and V-9: signatures verified at server time, P29; the offset from the Drive API, a day at start, a minute per jump unless confirmed, P19 amended; user), then **M6.0.6** (unverified signatures), then M6.1.
      **Needs the user:** the real-account checks the patch sections name (P21–P24, P27, P28, P2, P4), with consent (D030).
    - **M5.6 done:** Gentoo parts A and B with `scripts/repro/m56.sh`, results in `docs/plans/m5.md` ("Results: Gentoo"; the
      missing `-v` was fixed during the run, B2 gave findings 5–7). Debian accepted by the user (2026-11-13), no step details
      recorded.
    - **Finding 8 fixed (2026-11-14, D106 amended, user):** a start writes the session only when the tokens changed; a
      failed write after a verified session keeps the daemon online with the tokens unsaved (`status` `Tokens:` line,
      saved later after a no-prompt probe) and no longer latches the keyring; a write that timed out (`NoReply`) is read
      back and retried once (`keyring-d024.sh` case `w1`). Full CI green with D108. The user's check passed: after a
      restart online with the saved bus, no `Tokens:` line, no write warnings; `login` said "already signed in".
    - **Next: the release of M5** (AGENTS.md, "Release"; D124–D128 accepted by the user, 2026-11-17; M5 merged into
      `master`, not pushed): the final full CI passed on `e0a9b03` (every step, 2026-11-16); `dist plan`, tag `v0.5.0-rc.1`, push with the user's agreement after the
      GitHub settings below. M5.8 done (2026-11-16): review reports and verification in `docs/security/2026-11-15-review/`;
      unfixed Lows and Infos in Known gaps. Open from the real-account checks: the owner's side of X9 (content and signer
      of `pdmount-test/x9` in the editor test share). Nothing is pushed. The open findings:
      9. Done (D108, user): `pdmount login` with a working session says "already signed in" and exits 0; `login --force`
         signs in anew; a requested sign-in is announced as "sign-in link ready".
      5. Fixed by D109 (user, 2026-11-14): a start that fails before readiness is final. The OpenRC script's `start()`
         stops the supervisor after a failed `default_start` (a stray supervisor from before is left, and `status` and
         `doctor` name the command that stops it); under `--service` a failure before readiness exits 78 and the systemd
         unit has `RestartPreventExitStatus=78`; `notify_fd_ready` writes only to a pipe. Sandbox OpenRC test in
         `tests/service.rs`. The user's check passed on Gentoo (2026-11-14): a broken `default.toml` gave "failed to
         start" with no supervisor left; after the fix the start went online.
    - **Decisions:** D092–D096 and D100–D107 accepted by the user (2026-11-13), D102's own-user bus bullet confirmed; D110 (M5.10a) accepted by the user (2026-11-15) with two amendments (one profile-wide `cache.max_bytes`, roots mount after a keyring wait); D111–D119 and D121 accepted by the user (2026-11-15; D114 with option (a)), D120 accepted by the user (Q12, 2026-11-15); D124–D128 accepted by the user (2026-11-17); D026's status line (SIGHUP part
      superseded by D075/D092) confirmed.
    - **M5.15 done, GitHub side unchecked:** before the first tag the user enables Actions, allows the release job
      `contents: write` (Settings → Actions → General), and preferably restricts who may push `v*` tags; then push `master`,
      check that `ci.yml` passes, push `v0.5.0-rc.1` and check its Release (`sha256sum -c`, `--version`, only `/home/runner`
      paths in the binary).
    - **M4 is done and on `master`.** Decisions D057, D062, D068, D070, D071, D072, D085, D087 accepted, D088 (no passphrase move); the full CI passed on `bc03e80`. Sandbox profiles `default` and `second` were cleared (D088); `default` is logged in again, `second` needs a login from the user before the Q1/Q6 probe. Then M5 (`docs/plans/m5.md`). Before relying on the latency numbers on a spinning disk, run `m4.sh` with `BENCH_ROOT` there (Known gaps).
  - *Handoff notes: session history and superseded notes, as they stood. Corrected in `docs/agent-brief.md`: "Real
    account" (`pdmount-m1/` is no longer in My Files), "`cs/` sources" (the tag is in AGENTS.md, "Source citations"),
    "GitHub" (`ci.yml` and `release.yml` run on GitHub since M5.15), "Gentoo desktop bus" (M5.17 is done).*
    - **Orchestration (2026-12-05):** multi-task runs read `docs/orchestration.md` (settings, task specification T1–T9,
      D143) and follow `docs/multi-task-runs.md`. New plan tasks get a Fields block (M7.0.3 was the first).
    - **Toolchain (2026-12-05):** rustc 1.100.1; its clippy made `ExitCode` must_use, fixed in `daemon/reset.rs`'s tests.
      Built by path, the fork warns of `fetch_update`'s deprecation in `server_time.rs` (not under `-D warnings`). `poller.rs`'s
      `a_running_poller_follows_the_volume_in_use` failed once under load (M7.0.4b, load about 5.5) and passed 5 runs alone.
    - **M6 notifications (2026-11-20):** tests talk only to private buses with `pdmount fake notifications serve` (and the
      file-manager and `xdg-open` stubs in `tests/scenarios/stubs/`); `lib.sh` has `start_session_bus`, `start_notify_stub`,
      `notify_lines`. Known limits: Show after a daemon restart does nothing; a `kill -9` right after a send can show a
      conflict once more; `xdg-open`'s file manager stays in the service's cgroup.
    - **M7.0.5–M7.0.7 (2026-12-15):** fork `pdmount-0.5` at `488b96d` is local only; until the pin moves, build PdMount
      against it through the override below. Known gaps left open: the `content` token covers the link and revision id only (D146); a node that verifies
      again without an accept keeps its parked writes until `queue retry`, a change or the next mount; `ProtonPhotosClient`
      is not bound to key material (Photos is read-only, D113); P21's small-file path has no test.
    - **M7.0.4 (2026-12-06):** PdMount pins the fork's `pdmount-0.5` at `5cc72a7` (P20–P30, P2, P3, P4, P19, P16 and P27 amended), pushed.
      The M6.0.11 check left its 633 MiB test video in the test account's trash (storage 4.1 of 5.0 GiB; D036 allows
      emptying it when space runs low). For fork work before a push,
      point an untracked `.cargo/config.toml` `[patch.crates-io]` at a fork worktree (only that form; check with `cargo tree
      -p pdmount-backend -i proton-drive-sdk`). P21's small-file path is built but off: no flag source (sdk-patches P21). x16 has two timing races
      under load (see the M6.0.4.1 handoff entry). `mounted.rs`'s `fsync_of_a_remote_path_waits_for_the_upload` fails about
      1 in 40 under load with an unmount ECONNABORTED, before M6.0.6 too (cause not found; the kernel's FUSE sources are not
      installed here). `notify.rs`'s `another_server_is_asked_for_its_capabilities_again` failed once in the quick CI (M7.0.2, its 5 s wait for
      the new server's capabilities ran out) and passed 30 reruns after (cause not found).
    - **M6.0.2/M6.0.3 overlap:** parity R1 and security V-3 are one cause (an undecryptable node fails a whole batch);
      P13's part fixed in M6.0.4.3, the rest is P26. The official SDK reference checkout is at `cs/v0.34.0` (M7.0.3);
      upstream rewrote its history in November and again by December 2026 (same content, new hashes; old tag targets kept
      in that checkout under `refs/pre-rewrite-tags/` and `refs/pre-rewrite-tags/2026-12-05/`, the cited hashes mapped in
      `docs/sdk-parity.md`). A `git fetch --tags` there refuses moved
      tags; check with `git ls-remote --tags origin` before forcing.
    - **M6.0.1 (2026-11-18):** the `0.5/*` branches and `pdmount-0.5` are in the fork's working copy (`PDMOUNT_FORK_CHECKOUT`,
      still checked out on the old `pdmount`) and on GitHub; old 0.4 branches (`fix/*`, `feat/*`, `pdmount`) and `pin/*` tags stay on the fork for old commits. Upstream since
      0.5.0: a failed upload write deletes its draft (probe S3 logs a harmless "failed to delete upload draft … 2501" because
      P11 already removed it); crypto is dated by server time, which P19 steadies. P9 (token refresh) was not exercised by the
      real-account run. `reset --keep-login` refuses while another profile is mounted at its configured mountpoint (seen with
      the sandbox user's `~/ProtonDrive`); candidate for Known gaps.
    - **M5 published (2026-11-18):** commit hashes of M5 cited in the documents (for example `e991d2d`, `eba5175`) resolve
      only on the local branch `backup/m5-before-squash`, not on `master` or GitHub (D090, D129). GitHub job logs need an
      admin login: the user pastes them (no `gh` or token here). OpenRC 0.64 needs `-U` for a direct `supervise-daemon`.
    - **M5.8 (2026-11-16):** fixes merged on `worktree-M5` from agent worktrees (removed). Mounts now carry
      `fsname=pdmount:<profile>` (D127); a share's `.pdignore` does not apply to members (D124); share names are kept in
      `shared-names.json` (D125). The real `~/ProtonDrive` mount of the sandbox user runs the `e991d2d` release build
      (`target/mountbin/pdmount`), which predates these.
    - **Real-account checks (2026-11-15):** `~/.config/pdmount/default.toml` of the sandbox user was written for them
      (`shared` and `photos` roots) and moved aside afterwards to `default.toml.m5-checks`, so profile `default` mounts My
      Files only again; the test data stays under the editor share's `pdmount-test/x9` for the user's owner-side check.
    - **M4 exit result (2026-11-01, `afb99df`, on `worktree-M4`, not pushed):**
      - Passed on this code: `scripts/ci.sh`; `run-all.sh` on the fake in `live remount crash fresh`; pjdfstest; 10 000-case proptests. git 1.50, untar 11.36, read 1048 MB/s, gc 0.90 × cap. slo 13 of 13: `setattr` p99 0.75 ms (limit 2), `fsync` 32.7 ms (limit 40). Report: `target/bench/m4-2026-11-01/report.md`.
      - **The slo row often cannot get a verdict:** it needs 5 quiet rounds of 15. On 2026-11-01 7 of 8 attempts with the temporary build, the full run, and the first of two reruns at `afb99df` stopped at 3 or 4 quiet rounds. That gives no verdict on the limits; a rerun at a quiet moment can pass. Where the noise comes from is not known: it comes in bursts, sometimes after about 8 quiet probes in a run, so the benchmark's own deletes are a suspect, and btrfs has `discard=async`; discards were seen in only 3 % of 2 s samples, so this is unproven.
      - D087 closed the setattr miss: a WAL fsync and a staging fsync take turns. It costs `fsync` tail margin (Known gaps). The 10 000-case proptests also found an old bug, a zero-length write past the end set the size (M4.16.7); the kernel does not send such writes.
      - Security review: no High or Critical. No race test exists for C-3 and C-4 (fixed by reading the code). Remaining findings: Known gaps.
    - **Findings after M5.6 (2026-11-13):** 1–4 and 7 fixed on `worktree-M5` (not pushed); 5 and 6 open (6 is part of
      M5.17). Store schema 4 adds `queued` (D105): the journal writes a row per entry under its lock (a store write is
      queued without waiting; DESIGN §4). A flaky unit test was seen once by an agent:
      `daemon::tests::unmount_under_a_service_refuses_and_force_still_works` (`running_service` returned `None`, possibly
      before the stand-in process exec'd); passed on rerun and in the full CI.
    - **Current state (2026-11-12):** M4 is done and pushed. On `worktree-M5`, not pushed: M5.0–M5.5, M5.7 and two
      review-fix commits. The daemon flushes at SIGTERM/SIGINT/SIGHUP and at logind's PrepareForShutdown under a delay lock
      (`flush.rs`, `logind.rs`, zbus 5.19), warns at the next mount (`resume.rs`), writes an opt-in pending marker
      (`engine/marker.rs`), runs under a supervisor (`supervise.rs`) and installs itself as a service (`service.rs`).
      Scenarios x1–x4, x11, x12, svc in the CI's live list. M5 works as M4 did: one commit per task, agents per the plan's
      Model column (user, 2026-11-12). Per-session details: `docs/handoff-log.md`.
    - **Gentoo desktop bus (2026-11-13):** the desktop runs its own bus (SDDM, `dbus-launch`); never move it onto the OpenRC
      user bus (`~/.xprofile`): that broke udisks mounting in Thunar. The service reaches the keyring and notifications only
      after M5.17 (D102); until then `--allow-file-secrets` there.
    - **CLI bug, unfixed:** a command piped into a reader that closes early (`pdmount cache stats | head -2`) panics with a broken pipe after printing. Harmless to the mount. Seen in M4.14.
    - **M5–M7 planned (2026-10-30, on `master`):** D073–D083, `docs/plans/m5.md`, `m6.md`. Appendix B gets the new keys in M5.1
      and M6.2.
    - **The `gc` row runs again (M4.9):** it passes (0.90 × cap, 408 MiB after gc). It was last run from a cache already below the cap,
      so the case "cap lowered with a full cache" is covered there only by a full `all` run and the unit test.
    - **SLOs after M4.10:** the slo row fails on most runs, on the base as well. Six alternating rounds, `342ae90` against
      M4.10: checks 13, 13, 12, 11, 11, 10 against 13, 12, 12, 11, 11, 9 of 13; setattr p99 1.26–3.64 against 0.90–3.04 ms (limit 2);
      rename 0.84–2.59 against 0.84–3.26 ms (limit 2); fsync 26.4–29.1 plus one 78 against 26.9–31.5 plus one 82 ms (limit 30; both
      spikes in round 6, so the machine). fsync's median is 2.4 ms higher (28.7 against 31.1), which six rounds cannot separate from
      noise; the diff does not touch that path. The M4 exit run needs an answer to this: the limits are not met reliably on this SSD.
    - **Benchmarks (M4.3, D057; limits amended by D065/D066):** `scripts/bench/m4.sh [git|untar|read|slo|gc|all]`;
      rows run in subshells, so a stopped row is reported and the others still run. After M4.8: git 1.48 (D072; 3.10–3.47
      before), untar 11.09×, read 1078 MB/s, slo 10–13 of 13. The untar row is noisy on this
      SSD (one base run 16.5×); compare binaries by alternating runs. Swap a binary under a running test with
      `cp --remove-destination` ("Text file busy" otherwise). M4.5 baseline (3 runs, at `7197651`):
      git 1.89 / 2.68 / 0.42 (noise on both sides, M4.6.3); untar 14.0–15.1× (limit now 15×); read 1043–1094 MB/s;
      slo 14 of 15, fsync p99 34–48 ms (limit now 30 ms), setattr p99 1.70–1.96 ms (limit 2 ms, close); gc SKIP
      (2026-10-28: 2.0 × cap). A full `all` run writes about 4–6 GB to the SSD, 1.5 GB of it in the gc row: skip
      gc until M4.9 (user, 2026-10-29). The git.git mirror stays in `~/.cache/pdmount-bench/git.git` (169 MiB).
    - **Upload limits (M4.7, D058):** every drive client gets `session::TransferLimits` (files = `upload.concurrency`,
      1–4; blocks 5). The client's download queue gets them too: `download_verified` takes one of its 5 block permits
      (6 before), the same as `DOWNLOADS`. Q7 (real-account rate with 4 uploads) is M4.15.
    - **Deviations from docs/plans/m4.md (M4.12):** the shutdown test on a slow upload is `tests/scenarios/ops.sh` (`scripts/ci.sh`), with engine tests using pauses. Added: `read-only` on `status`'s mount line, `user.pdmount.access` answers `ro` on a read-only mount (`access effective` still shows the rules alone), and `unmount` waits for the daemon as long as the grace needs. `EventState` is one field, `Engine::last_poll`.
    - **Deviations from docs/plans/m4.md (M4.11):** `drop` does not use `resolve_keep_remote`, which uploads the local copy and trashes
      the node; it follows the plan's description ("remove the staging and the pending namespace change, then relist"), D061. A local
      change does not resume a user park. `entries_under` filters a copy of the entries instead of working under the journal lock.
      The CLI smoke test is `tests/scenarios/queue.sh` (`scripts/ci.sh`). `sync` of a path whose file was deleted answers "not found";
      `sync` of its folder covers the delete.
    - **Deviations from docs/plans/m4.md (M4.10):** no `Node.pinned` and no per-trigger block changes: one task reconciles from
      the tree (D060, "Reconciling"), which needs only wakes at the triggers. Added: a new turn every 16 blocks, a replacing file
      takes the pin over, `waiting-space` in `pin list`. Pin tests are in `engine/tests.rs` (`test_free_bytes` stands in for
      statvfs there); the statvfs path ran only in a manual smoke test on a fake mount.
    - **Deviations from docs/plans/m4.md (M4.9):** the protection follows the staging's `base`, not `set_base_rev`: that call
      only changes the upload's precondition, and unmaterialized bytes still come from `base` (the plan's "rebased" would have
      let those blocks be evicted). It is a guard the `Staged` holds, counted per revision in `staging::Protections`, not a set
      in `DiskCache` that the engine updates, so no way out of the staged map can leak an entry. The sweep reads its rows from the
      store with no lock and takes the index mutex only to drop one directory's dangling rows. `entries` is a `BTreeMap`, so a
      revision's or file's blocks are a range (`wipe <path>`, M4.10).
    - **Deviations from docs/plans/m4.md (M4.8):** D072 was not planned (the plan's M4.6 input pointed at kernel-side
      directory caching); it is what makes the git row pass. Linux 6.18 does not turn `O_WRONLY` into `O_RDWR`: reads arrive on
      write-only handles, and the engine checks access at open, so nothing changed for it. KILLPRIV_V2 dropped (D068). The
      fsx and writeback matrix ran on the binary before the last `opendir` fix (forget the hash next to another open
      handle); the default matrix, CI and benchmarks ran on the final code.
    - **Deviations from docs/plans/m4.md (M4.6):** M4.6.2 keeps the sequential fsync: the parallel flush it specified
      broke the 2 ms namespace SLO (p99 4.7–7.0 ms, D067). M4.6.2 also carries D069, a fix the 10 000-case proptests
      required (the fault fails on `25f8118` too). M4.6.3's git row gained `sync -f` after the local clone; without it
      the spread was 0.41–3.82. "Skipping unchanged rows" and "UPDATE in place" (after M4.6.1) were not specified as a
      task: untar stayed below 12× in alternating runs (10.9–11.6×), though the daemon writes about 310 MiB per untar
      of a 44.5 MB tar, mostly WAL pages of many small commits (a Known gap). M4.6.4: the SDK still decrypts into its
      own buffer; only our `Vec` growth and the `copy_block` copy are gone.
    - **Deviations from docs/plans/m4.md (M4.5):** no perf profile (above); the gc row ran once, not three times; run 1's
      rows come from two invocations; the getxattr round trips went to M4.8 (step 3a) instead of an M4.6 task.
    - **Deviations from docs/plans/m4.md (M4.4):** the LRU's capacity is 1024 or a quarter of the soft open-file limit,
      whichever is lower (at least 16), since a fixed 1024 runs out under the test's `prlimit --nofile=512`; the
      `FdCache` lives in `StagingDir` (clones share it), `Staged` keeps the path; local EMFILE/ENFILE of a backend is
      `Transient` (`BackendError::local_io`), the Known-gaps item M4.4 also asked for. M4.7: the sessions' builder
      test covers `TransferLimits::of`; the builders themselves are covered by the fork's test (no getters, no client
      without a session).
    - **Deviation from docs/plans/m4.md (M4.3):** `ops.py` (latency.sh's workload) gained an fsync every tenth
      iteration, so the slo row has fsync samples; `slo.py` fails a key without samples, except `readdir`/`readdirplus`
      (the kernel picks one) and `read_ram`; the gc row samples even without `cache gc` and reports SKIP.
    - **Deviation from docs/plans/m4.md (M4.2):** `fetch_block_into` reads its blob with `block_in_place` (on a
      multi-thread runtime), not `spawn_blocking`, because it fills a borrowed buffer; `fetch_block` uses
      `spawn_blocking`. Both read after the state lock is released.
    - **Instrumentation (M4.1, DESIGN §5.8):** `pdmount stats --json` gives per-op p50/p90/p99/max in µs, measured in the
      daemon from callback entry to reply (commit waits included); `--reset` clears the histograms between benchmark
      phases. Backend calls are timed as `backend_<method>`. `rate_limited` counts HTTP 429 answers (M4.15).
    - **Deviations from docs/plans/m4.md (M4.1):** the slow-request WARN is for requests that stayed on the hot path
      (DESIGN §5.8 "on the hot path"), so slow-path lookups, setattrs and writes waiting on the network are not logged,
      not only `read_slow`; `access` and `releasedir` are timed too; `staged_open_files` is the descriptor LRU's length
      since M4.4; `queue_oldest_secs` counts entries that are not parked; Prometheus series carry a `profile` label.
    - **Tmpfs layout:** fake runs keep everything under `SCENARIO_ROOT` (`/dev/shm/pdmount-tests`), including the test
      profile through `XDG_*_HOME`, so its daemon log is `$SCENARIO_ROOT/xdg/state/pdmount/fake-scenarios.log` and is gone
      after a reboot. To inspect the profile by hand, source `tests/scenarios/lib.sh` with `BACKEND=fake` and use `pd`. The
      old on-disk fake data (`~/.cache/pdmount-scenarios/fake-*`, `m1-nobig`, the `fake-scenarios` profile dirs) was deleted;
      only the real dataset copy `m1` remains there. The fake's old `state.json` is still migrated on open.
    - **Property tests:** keep their state in `/dev/shm` (disk fsyncs made a case 1.4 s); restarts and crashes run each
      engine in its own tokio runtime and wait until the old store writer is gone (two writers on one SQLite file lose
      commits). They found four real bugs (plan race → entry generations; stale listings → remote stamps; every new folder
      listed; listings overwriting pending files' mode/mtime).
    - **Real account:** `<test account>`. The dataset `pdmount-m1/` (from `make-m1-dataset.sh`) is in My Files; keep it
      for later milestones. Tests write only under `pdmount-test/` (D028). The local copy is in `~/.cache/pdmount-scenarios/m1`.
    - **Flatpak sandboxes copy the mount.** A Flatpak app did. The copies show ENOTCONN after an unmount until
      the app exits, and an unmount then takes the 10 s grace period.
    - **`cs/` sources:** `<official SDK checkout>/` is a clone at tag `js/v0.21.0` (`e6a661f5`, cs 0.24), chosen because every existing
      `cs/` line citation matches there.
    - **GitHub (D089, D090):** `origin` is `colsen665/PdMount`, public. No hosted CI; upstream PRs wait for the user. Local checkouts and bare repos from before the milestone rewrite hold the old history: never merge or push from them. Local locations: AGENTS.md, "Local paths".
    - **Deviations from DESIGN.md (already updated there):**
      - The SDK secret cache is in the data directory, the entity cache in the cache directory.
      - The browser is opened with `xdg-open`.
      - `nix` replaces `libc` (unsafe code is denied).
      - M1: one `RwLock` over the whole inode table, loaded completely at mount (§4.3); the `device-id` file stays a file (§13.1);
        the control socket falls back to the data directory without `$XDG_RUNTIME_DIR` (§13.1).
    - **Tried and dropped:** the fuser `experimental::AsyncFilesystem`, because it covers only lookup, getattr, read and readdir (D014).
    - **Unverified assumptions:** none open (Q1/Q6 resolved in M3.1; two devices of one account ran in M3.20).
    - **Review pending:** none (M3 decisions D040–D042, D045–D047 and D052 accepted 2026-10-26; D067 and D069
      2026-10-29).
- **Known gaps details (moved by DS.1, 2026-12-15):** the Known gaps section of `TODO.md` as it stood, verbatim;
  `TODO.md` keeps each open entry in one or two lines with a pointer. Removed there as closed: M6.0.3 V-11 (M7.0.5,
  D145); the M6.0.4 points "P2: the retry of a cut-off block body" (M6.0.9, parity R6) and "real-account checks of
  P21–P24, P27, P28, P2 and P4 are not done" (done 2026-11-19, `docs/sdk-patches.md`, "Real account"); "M3: a node
  whose metadata fails to decrypt reads as absent" (degraded is not absent: P26, D132, DESIGN §6.1); "M4:
  `timeouts.shutdown_grace` is parsed but not used" (M4.12, D062); "M4 (M4.6.3): the git row fails" (M4.8, D072: 1.48);
  "M5.3 test failed once" (the exec race fixed 2026-11-13, below); "No log rotation" (M4.12); "SDK (P4): `claimed_size`
  falls back to the encrypted size" (P4 amended 2026-11-19: never the storage size).
    By milestone.
    - **M6.0.3 security review, not yet fixed (2026-11-18; details, file:line and fixes in
      `docs/security/2026-11-18-review/verification.md`; groups "M6.0.3 V-n").** High: V-1 a gone share deletes the staged
      edits of an uploaded file moved into a local-only folder (M5.8 V-1's fix incomplete; M6.0.4). Medium: V-2 the
      session-fork selector in a failed sign-in poll's error, logged at WARN, kept for `status`, printed by `login`; V-3 one
      node with an undecryptable parent fails the whole P13 batch and the poller replays the page without limit; V-4 every
      job of a release run, build scripts included, holds a token that can write to the repository and Releases (GitHub
      settings, `github-attestations`). **Fixed in M6.0.4.1–M6.0.4.4:** V-1, V-2, V-3 (remainder: a link that does not
      decrypt itself, and `NodeBatchLoader` listings, parity R1/P26), V-4's repository part (left: the `plan`,
      `build-global-artifacts`, `host` and `announce` jobs keep the write token; the GitHub settings set by the user on 2026-11-19, which keep that token off published Releases, tags and `master`); V-5 by the tag ruleset (only the maintainer creates tags) and the real tag pattern in AGENTS.md and the threat model. V-3's remainder in listings and the trash is P26 (M6.0.4.9); V-8 and V-9 changed with P19's amendment (M6.0.4.16, below). **Fixed in M6.0.4.17–M6.0.4.21** (the user's pick, 2026-11-19): V-12, V-13, V-14, V-6, V-7.
      **Fixed in M6.0.7** (user, 2026-11-19): V-8 (P29), V-9 (P19 amended; after the start two agreeing wrong answers
      can still move the offset, D133). Open, Low (fork): V-10 a cancelled token refresh resends
      a spent refresh token; V-11 a block body read unbounded before its check: **fixed in M7.0.5** (an 8 MiB cap, P2 amended, D145). V-12's fix keeps a share member known
      before the user's other device ahead of it. Info: V-15 to V-21.
    - **M6.0.4 parity patches, open points (2026-11-19; details in `docs/sdk-patches.md`, P19–P28).** P26: `enumerate_nodes`
      (single-node reads) still fails on a node that does not decrypt; a create blocked by a degraded node keeps retrying.
      P4: a file without a claimed size gets EIO at its last block. P2: the official clients' retry of a cut-off block body
      is not done. P19 amended: after a step back of up to 60 s, keys and signatures keep the latest time, which lengthens
      V-8's window by up to 60 s; a far-future answer dates only what is made before the next answer (V-9), and a step back
      of more than 60 s can still date a signature before its key. P21 is off until a flag source is known. Real-account
      checks of P21–P24, P27, P28, P2 and P4 are not done.
    - **M5.8 security review, not fixed (2026-11-15; details, file:line and fixes in
      `docs/security/2026-11-15-review/verification.md`).** Fixed: V-1 to V-8 (D124–D128, D115 and D117 amended). Open,
      Low: V-9 share folders and block requests signed with the default address, not the share's membership address (SDK
      fork); V-10 share names and owners cleaned of control characters only (bidi, zero-width), `%` log fields raw; V-11
      a degraded share root reported gone by `poll_events` (plausible); V-12 each photo insert renames its whole month
      (quadratic); V-13 thumbnail cache unbounded, survives `logout`/`reset`, keeps an existing folder's mode; V-14 `login
      --force` does not end the old session on the server; V-15 the sign-in link in `xdg-open`'s argv (pre-M5); V-16 forged
      unicast `PrepareForShutdown` can stall the logind task (the flush then starts at SIGTERM); V-17 stop signals between
      the mount and the signal handlers kill the daemon without a flush; V-18 swap names unique per device only; V-19 a
      kept folder can come back under its swap name; V-20 about 20 MiB per further tree (640 MiB at 32 shares). Info:
      V-21 to V-33 (overflow of a huge `Retry-After`, export modes, listing before the share cap, tree slots never reused,
      a share revoked while unmounted, thumbnail hardening, peer-uid check age, unescaped wait reason, OpenRC `eval`
      quoting, the readiness pipe inherited, unit file modes, `reset` of an unreadable tree's state). Also: the engine's
      long-running tasks other than the marker reader and the Photos stages are not restarted after a panic (C5-5).
    - **D125 and D128 limits (M5.8).** A share first shown under a name like `Team (alice@…)` keeps it, and Alice's later
      share gets the number (user's call whether to always suffix such names). A file brought back by D128 whose removed
      folders were already dropped from memory comes back in the root, not at its old path.
    - **Flaky under load (M5.8, 2026-11-15/16).** With three fix agents building and testing in parallel: `queue`
      ("no base revision"), `ops` ("the upload was not slow"), `svc` ("no datagram") in the full CI on `976ea61`, all
      passed on rerun; unit tests `cache::tests::the_sweep_removes_orphan_files_and_dangling_rows` (2 s grace),
      `engine::tests::a_read_over_more_blocks_than_pool_slots_holds_few`, `fake::tests::faults_fire_before_the_round_trip`,
      and the proptest `random_changes_converge_to_the_model` ("engine still referenced after the kill") failed once each
      and passed on rerun. Watch for recurrences without load.
    - **A name held by a node in a local-only folder (D121):** a node waiting for that name never gets it (no loop: a check
      every 5 s, no API calls); older than D116.
    - **Shares (M5.14a, D114):** path commands (`access`, `conflicts`, `queue`, `pin`, `sync`), `stats` and the hot-path
      check reach My Files only; a Shared mount left stale by a crash needs `unmount --force <its mountpoint>` (My Files'
      `unmount --force` does not clear it); at a stop My Files' flush runs first, so a large queue can leave the shares no time.
      D076 in shares: option (a) chosen by the user (D114); since D126 every editor's PdMount reads a share's markers (at
      most 16 per pass, one notification per tree), so a member's marker is not limited to their own devices.
    - **Thumbnails (M5.13b, D115):** the manifest check costs one listing per photo (about 2 photos/s, more than the
      official clients, which do not verify thumbnails); an SDK fork patch keeping the thumbnails' digests in `BlockMap`
      would avoid it (needs a push). URIs use the mountpoint as configured. Decoders reviewed in M5.8 (V-5 fixed: frame sizes checked first).
    - **Photos and the session (M5.13a):** fixed: the session's gate, download slots and bulk-read guard. With the shared
      gate a Photos `ls` waiting for a month's names competes with My Files' user requests and could reach its metadata
      deadline under heavy load (a bounded-patience turn would help; for the review). No bound on the photos held in memory (about
      0.5 KB each); the threat model does not cover Photos metadata yet (M5.8). The SDK's `PhotoTag` is a closed enum, so an
      unknown tag would fail a whole timeline page: check on the real account.
    - **Scans are per session, not per process (M5.10b, D111):** a photo opened while a thumbnailer runs waits its turn for
      its first 8 MiB; M5.13b's stored thumbnails should remove most of those reads.
    - **Profile cache cap (M5.10a, D110):** an unmounted tree's blocks stay on disk uncounted until it mounts again; `cache
      gc` reaches My Files only; above 90 % a tree's write may wait on the profile-wide eviction lock while another evicts.
    - **Double polling after a keyring wait (M5.10a, D110):** a daemon that waited for the keyring keeps My Files' own event
      task, so a further tree on My Files' volume has that volume polled twice until the next start. Fix: let My Files join
      a poller after its own task started.
    - **Security (M4.16; R-n in `docs/security/2026-10-31-review/verification.md`).** Medium: R-1 Prometheus temp file follows a symlink planted in a shared-writable directory (`stats.rs`); R-9 the pin reserve is checked per file, so one large remote file can fill the disk with pinned blocks (`pins.rs`). Low: R-2 autostart for a profile never logged in prints the sign-in link to the session log; R-3 passphrases of a refused login stay in `sdk-keys.db`; R-12 unbounded `entry_path` recursion (plausible); R-14 `needs_login` by message match; R-15 unverified block listing refetched per read. Info: R-4–R-6, R-8, R-16. Fixed in M4.16.1–M4.16.5: R-7, R-10, R-11, R-13.
    - **Code review, M4.16.** C-1 to C-5 fixed in M4.16.1–M4.16.5. As reported, not checked: C-6 pin nudges can starve fetching (`pins.rs:509`); C-7 `fetch_pinned` never writes a RAM-only block to disk (`pins.rs:560`); C-8 a failed relist is not retried and leaks its count (`journal.rs:834`); C-9 eviction scan on every `put` when protected blocks fill the cap (`cache/disk.rs:299`, `DiskCache::put`); C-10 `pin_summary` costs a store read per pinned file on each `status` (`pins.rs:390`).
    - **Proptest regression case failed once (2026-11-12):** `engine::proptests::concurrent_regression_cases` failed in a quick CI at load about 12 ("names of core B against the fake": B had `[]`, the fake `["/a"]`, `proptests.rs:1029`), then passed 5 reruns at the same load. A convergence failure may be a real race (possibly from M5.1's back-off or barrier changes), not test timing: investigate before M6 if it recurs.
    - **M5.3 test failed once (2026-11-12):** `daemon::client::tests::unmount_under_a_service_refuses_and_force_still_works` (`daemon/client.rs:268`, `running_service` gave `None` for the stand-in daemon) in a quick CI at load about 6; passed 10 reruns. Not investigated.
    - **Under OpenRC the daemon's log is not rotated (M5.4, D094):** `supervise-daemon` writes its output to the profile's log, and `mount --foreground` does not rotate. An external `fusermount3 -u` makes the daemon exit 0, which OpenRC restarts (D093).
    - **Latency samples land after the reply (2026-11-12).** A request's sample is recorded when its stopwatch drops, after the reply, so `stats` read right after a request can miss it. Two mounted tests (`mount_lists_unchanged_directories_from_the_kernel_cache`, `mount_times_requests`) failed under load for this reason and now wait for the samples. Separately, a second `opendir` can arrive before the first handle's `releasedir`, which costs a cache hit (D072's conservative case). The cache unit test `the_sweep_removes_orphan_files_and_dangling_rows` failed once under parallel load and passed 5 reruns; not investigated.
    - **M4 numbers are for an SSD (2026-10-31).** Nothing is measured on a spinning disk. `BENCH_ROOT` chooses where the benchmarks run.
    - **D087 costs fsync margin (2026-11-01).** Alternating rounds: `fsync` p99 32.1 → 37.5 ms against a 40 ms limit; rounds above 60 ms 4 of 11 against 1 of 9, too few to tell from noise. The `TRUNCATE` checkpoint on the writer still stalls replies about 40 ms when the WAL passes 64 MiB. Why btrfs stalls a commit while a WAL fsync overlaps another file's fsync is not established, and the gate is measured on this SSD only.
    - M3 (accepted risks, DESIGN.md §17): a version restore inside our draft window is overwritten (D043); a revision
      written between the local-delete pre-check and the trash goes to the trash; a crash before the group commit loses a
      conflict record (not the copy); edit/edit above 16 MiB without a claimed SHA-1 always makes a copy (D040).
    - M3: a slow pass on the receiving device (paced listings, D027) can exceed the 40 s visibility SLO (D050); not seen in
      M3.20. Seen again 2026-11-13 in the full CI's `scenarios, live` (m7, marker b2a > 40 s; the others 26–29 s); m7
      passed alone on rerun (27–28 s).
    - Scenario state survives between full CI runs in one checkout (`/dev/shm/pdmount-ci-<n>` keeps the profiles): a run that
      fails halfway leaves open conflicts, and the next run's m7 then counts them ("create_create create_create
      remote_delete_local_edit", 2026-11-13). Remove the root before a rerun; m7 should count only conflicts from its own run.
    - Flaky unit tests (2026-11-13): fixed the exec race of `unmount_under_a_service_refuses_and_force_still_works`
      (`fake_daemon` waits for exec), the "Text file busy" race of the stub scripts (`test_support::write_executable`), and a
      broken pipe that hid a helper's missing answer (`run_helper`). 30 runs under a fork storm passed. One `scripts/ci.sh
      --quick` failed in its test step once afterwards with the log not kept; two reruns passed. Keep the log next time.
    - M3 (found by the M3.21 review, pre-dates M3): a node whose metadata fails to decrypt (SDK `Degraded`) is skipped by
      `get_nodes` and `list_children`, so it reads as absent: a clean local copy is removed, a pending one may be uploaded
      again (a duplicate), and a local trash of it counts as done without trashing. No data loss. Needs a third state in
      the `Backend` answers.
    - M4: `timeouts.shutdown_grace` is parsed but not used: SIGTERM does not wait for in-flight uploads as §14.4 says
      (pending work persists and resumes at the next mount). Implement it or drop it from the spec.
    - M4: every event page with a delete or trash scans all inodes (`Tree::pending_under_remote`) under the tree read
      lock; an index by remote parent would bound it.
    - M4: a directory with many children that changes remotely at every poll is listed in full each time (D034); measure.
    - M4: a trash of our own still lists the parent once (a trashed node is never an echo).
    - M4 option, only if flagged (pre-M4 review S-A2, deferred by the user 2026-10-27): keep the remote node a name clash
      hides as a RAM-only shadow and show it directly when the name is free, instead of the relists (`Node::clashed`,
      `take_relist`/`list_later`, the listing in `yield_to_remote`, the throwaway listing in `settle_name_clash`).
      Saves one listing per freed clash name. Against it: a shadow is a second copy of remote state that can be stale
      (D040's single meeting point), the restart path (`clashed` for every created node, D055) stays, and it changes how
      accepted D046 and D055 are carried out (new decision needed). Cheaper alternative if Q7 shows the cost: after
      `settle_name_clash`, insert the node from its fresh `get_nodes` answer instead of listing the folder again. Never
      the variant where a shadowed folder keeps its clean subtree (reverses D052).
    - M4 (left out by M4.5, numbers in `docs/plans/m4.md` "M4.5 outcomes"; pre-M4 review §2): E1 (listings mark all
      children changed), E3 (lookup takes the tree write lock; lookup p99 13–15 µs), E4/E5 (journal wake and scans; not
      visible in FUSE latencies), E6 (staging under the staged-map lock; create p99 1.2–1.5 ms), E7 (folder creates
      inline: 80 ms each, serial, delays the drain), E8, E9, E10, E11, E13, E15, E16 (read row at 1043–1094 MB/s), E17
      (getxattr p99 3 µs; round trips to M4.8), E18, S-A2. untar floor without the commit wait: 4.5× on the SSD (D065).
    - M4 (M4.6.1): the daemon writes about 310 MiB per untar of a 44.5 MB tar (`/proc/<pid>/io` write_bytes), mostly WAL
      pages of many small commits. Skipping unchanged rows and `UPDATE` in place would cut it; not specified, since untar
      stays below 12×.
    - M4 (M4.6.3): the git row fails at 3.10–3.47× (limit 2.0); about 1000 FUSE round trips per `git status` on the mount
      (M4.8 input).
    - SDK calls other than `get_nodes`, renames and moves (fresh, F15) read the SDK's entity cache (F14), which our own
      revisions leave stale; uploads take the base revision from PdMount, not from that cache.
    - M4: the first write to a remote file creates its staging under the staged-map lock, so other creates wait for that
      file creation.
    - M4: cold reads of many small files are API-bound (about 2 calls per file); cold `sha` of the dataset took 553 s, against
      104 s with a partly warm cache. No log rotation. fuser's `ForgetOne` is private, so `batch_forget` uses the default loop.
    - SDK (P4): without a `Size` XAttr, `claimed_size` falls back to the encrypted size (fork `node/revision.rs:321`). Uploads
      by the official web client carry it; all sizes in the M1 run were exact.
    - **Security (M4.0.1, verified Lows and Infos; details and file:line in
      `docs/security/2026-10-27-review/` (`verification.md` maps S-n to the area findings)):**
      - Low S-9: a listing applied while a local move into a folder that vanished remotely has just completed can hit
        `expect("counted above")` (`vfs.rs` `apply_listing_at`); the folder looks empty in RAM until relisted, nothing
        persisted. The 4a4eb28 fix covers followers, not stamped nodes. Needs a proptest case.
      - Low S-10: `Retry-After` has no upper bound (fork `error.rs:191`, `http/retry.rs:115-122`; core `events.rs:96-105`
        sleeps it; the journal clamps at 300 s).
      - Low S-12: remote modes keep setuid/setgid/sticky bits (`proton.rs` `parse_mode`, `vfs.rs:73,99`); the mount is
        `nosuid`, copies to local disk keep them.
      - Low S-13: the data directory, `state.db`, `device-id` and `proton-root.json` are created with umask modes before
        `create_private_dir` restricts the directory (fake profiles never restrict it).
      - Low S-14: `unmount --force` acts on any mount at the path, not only a pdmount one (`daemon/client.rs:158-205`, `force_unmount`).
      - Low S-15: the pid check compares only argv[0]'s basename, so a reused pid of another profile's daemon matches.
      - Low S-16: config durations near `u64::MAX` panic the event and journal tasks (`events.rs:98`, `journal.rs:713`);
        `Config::validate` has lower bounds only.
      - Low/Info S-17: remote names reach logs (`vfs.rs:1370`, `journal.rs:963`, parked reasons) and CLI output
        unescaped (newlines, terminal escapes).
      - Low S-18: a 1 MiB remote `/.pdignore` with many patterns is matched under the tree read lock on every create.
      - Low S-25: a 5xx retry of an applied rename/move resends a stale `OriginalHash`, which looks like a concurrent rename.
      - Low (M4.0.2.2): a block map that fails (a revision failing the manifest check, a failed key lookup) is not
        cached, so every read of that revision lists its blocks again (plus a `keys/all` call for an address the key
        cache has no entry for). The first M4.0.2.2 real-account run made about 2 000 such reads in 52 min without a 429.
        A short negative cache in `ProtonBackend::block_map` would bound it (D027 pacing).
      - Low (left by P16): the fork's generic decode helpers (`pdmount-0.5`: `api/mod.rs:260,295,309,318`, `api/storage.rs:193`,
        `api/docs.rs:231`, shared-by-me/with-me and album decoders; from 0.5 also `search.rs:223` and the Docs `docs.rs:1016`)
        put the whole response body into the error of a malformed reply, which PdMount logs at WARN. Seen once in M2.8
        (an event page without `EventID`). Truncate or drop the body there.
      - Info: S-19 (remote `/.pdignore` silently makes new files local-only; log it at info, show the rule count in
        `status`), S-20 (mode bits are advisory under kernel caching; `O_RDONLY|O_TRUNC`), S-21 (only the last directory
        component is chmod'ed; unbounded control `read_line`; `.tmp` reuse in `write_private_file`), S-22
        (`BlockKey::encode` not injective with NUL ids), S-23 (the fake backend module is compiled into every build;
        gated at run time by `cfg!`), S-24 (an empty name hash becomes an empty `OriginalHash`), S-26 (`$dir` inside
        `sh -c` strings in a1–a3).
    - M2 (in DESIGN.md): journal in RAM (rebuilt from rows at mount; parked items retried at the next mount);
      `mount -o ro`, `fsync.remote_paths` (M4); A5 needs a second client (fake only); access rules are local, so fresh mode checks only uploaded data in A1–A6.
- **M7.0.5–M7.0.7c run (2026-12-15, Opus orchestrator; user: "V-11 + D134 gap", 8 MiB cap, digest over all key
  material without the passphrase, plan and task commits, fix every review finding, an accept retries parked writes,
  neutral wording, EACCES cleared on accept):** six agent tasks in two waves plus two fix rounds, cherry-picked onto
  `m7-int` with their checkboxes and entries, then `master` fast-forwarded to `c6f55e2`. Fork `pdmount-0.5` at
  `488b96d` (merges `420f613`, `41fd9a0`, `c48890d`, `488b96d`; 378 tests, 1 ignored), local only; PdMount still pins
  `5cc72a7` and builds against `488b96d` only through an untracked override. Full CI passed every step three times:
  on M7.0.6b (fork `41fd9a0`), on M7.0.7b and on M7.0.7c (fork `488b96d`). The cross-task review after M7.0.6 found five
  gaps (unbounded error bodies, writes not bound to the key material, a re-refusal not warned, two docs); all fixed in
  M7.0.7a–c. One cherry-pick conflict (the `sdk-patches.md` State line), resolved by hand. D145 and D146 proposed.
  Nothing pushed.
- **M7.0.7c (2026-12-15, Opus agent; user: an accept retries, neutral wording, the EACCES cleared):** a parked entry
  keeps the link that refused it (`refused_by`, in memory, like the park); `signatures accept` retries those entries
  only and clears their deferred EACCES (`queue retry` unchanged), and its reply counts them; an accept racing a park
  is caught after it. The notification counts nodes newly found or no longer covered by their accept. `capture_logs`
  holds a second tracing dispatcher, so a WARN another test reaches first is not left disabled (M7.0.7b's test failed
  29 of 30 in a combined run, 0 of 20 after). Quick CI and x18 green. The second full CI (on M7.0.7b) passed every
  step. Not covered: a node that verifies again without an accept leaves its parked writes until `queue retry`, a
  change or the next mount.
- **M7.0.7b (2026-12-15, Opus agent, effort high; review findings 1, 3, 4, 5):** `RemoteNode.key_material` (opaque;
  the fork's digest in hex, zeros as `None`), kept in the tree and in the store (schema 7, `remote.key_material`, a
  plain added column); the `Backend` trait's writes take `&KnownKeys` (`*_with_keys`, the plain forms default to none);
  `BackendError::KeyMaterialChanged { node, fresh }` (EACCES). `Engine::keyed_write`: refused nodes are not written to;
  on a change the tree takes the fresh node, the write is refused if the node now is, otherwise sent once more; a
  refused write parks with EACCES at the next `close`/`fsync`. Digests go for every node the tree knows, not only
  accepted ones (a quiet swap of a verified node is caught too). A node whose accept stops covering it is warned and
  counted again. The fake: `fake unverified --rekey --quiet`; x18's quiet-swap step. Quick CI and `x18 g1 g3 r2 n1
  queue` (fake, live) green. Open: whether `signatures accept` retries parked writes; the notification still says
  "newly found".
- **M7.0.7a (2026-12-15, Opus agent, effort high; review findings 1 and 2, user: fix all):** fork `95635fb` (P2: a
  storage error or upload answer body read up to 64 KiB, then truncated) and `b255955` (P27: `NodeSecrets` carry the
  key-material digest; `ProtonDriveClient::with_expected_key_material(ExpectedKeyMaterial)`; create folder, upload new
  file or revision, move, copy and rename fail with `KeyMaterialChanged { node_uid }` before their write when a node's
  secrets differ; a cache entry without the expected digest is decoded fresh). Trial merge `488b96d` on `41fd9a0`, 378
  fork tests; PdMount quick CI green, no call-site change. Not covered: `ProtonPhotosClient` (Photos is read-only, D113)
  and P21's small-file path by test (off, no flag source).
- **M7.0.6b (2026-12-15, Opus agent, effort high):** the `key` token is SHA-256 over the part, its signer, the link and
  the hex of the fork's `key_material_digest` (D146 proposed); `name` and `content` unchanged; an all-zero digest is
  hashed as it is (fails closed; no PdMount path converts a cached link). The fake: a key generation per node,
  `pdmount fake unverified --rekey`; x18 accepts a folder's key, rekeys it, sees it refused again and accepts anew
  (live; x18 is live-only). Quick CI green through the override; D132's first known gap points to D146.
- **M7.0.6a (2026-12-15, Opus agent, effort high):** fork `20b7ba7` on `0.5/feat/node-verification` (P27 amended):
  `NodeBase::key_material_digest` (and on `DegradedNodeBase`), a `KeyMaterialDigest` printed and stored as hex, SHA-256
  over a domain string, a kind byte and length-prefixed fields with presence markers: `NodeKey`,
  `NodePassphraseSignature`, `SignatureEmail`, then a file's content key packet and signature or a folder's hash key
  and `XAttr`. First built with `NodePassphrase` too; a move re-encrypts it, so the user had it left out (2026-12-15):
  a key swap must change `NodeKey`, a passphrase changed alone does not decrypt. An anonymous node's move still changes
  it (new signature and `SignatureEmail`). Merged into `pdmount-0.5` after M7.0.5: `420f613`, `41fd9a0`, 365 fork
  tests; PdMount quick CI green through the override, no code change needed.
- **M7.0.5 (2026-12-15, Opus agent; user: "V-11 + D134 gap", cap 8 MiB):** fork `dbad49d` on
  `0.5/fix/block-verification` (P2 amended): `MAX_ENCRYPTED_BLOCK_SIZE` 8 MiB and `read_blob_body`, used by both block
  download paths and both thumbnail downloads; a `Content-Length` above it fails before the body, a chunked body once it
  crosses it; a `DataIntegrityException` of the fetch is no longer retried, the hash mismatch keeps its one refetch,
  now decided where the hash is checked. Tests on a local HTTP server; 355 fork tests on the trial merge (no
  conflicts); PdMount quick CI green through the override. D145 proposed. Branches built on P2 (P3, P29) not rebased.
- **Fork pushed, pin moved (2026-12-06, Opus; user: "push the fork, move the pin, merge to master"):** tag `pin/5cc72a7`
  (lightweight, as before); pushed `0.5/feat/node-verification`, `pdmount-0.5` and the tag, the scan passed. `Cargo.toml`
  and `Cargo.lock` at `5cc72a7`; `cargo-about` is not installed here, the licence file names no fork commit and the crate
  versions are unchanged, so it stays. Quick CI: test failed once on `notify.rs`'s capabilities test (known), which
  passed 5 of 5 alone, then the test step passed. `master` fast-forwarded; PdMount not pushed.
- **M7.0.4a and M7.0.4b (2026-12-05/06, Opus agents, effort high; user: "Fix U8 as suggested", D144 accepted):**
  fork: one commit `8c9432e` on `0.5/feat/node-verification`, `--no-ff` merge `5cc72a7` into `pdmount-0.5` (conflict
  with P4's amendment in `node/revision.rs`, resolved in the merge), 350 fork tests; branches built from `pdmount-0.5`
  not rebased (as after the P13 and P16 amendments). A revision's extended attributes that do not decrypt also fail the
  content author, as both official SDKs do (beyond the plan's wording, within D144). PdMount `0306e60`: `content` part,
  digest over link and active revision, the fake marks per revision; full CI through `[patch.crates-io]` in an untracked
  `.cargo/config.toml` (the `[patch."<git url>"]` form fails: cargo cannot patch a patch); test step green on its second
  rerun (`mounted.rs` kernel-cache race, then `poller.rs` under load). Real account (user's consent): the first P27
  run stopped at once, `My Files/pdmount-test` missing, the same with the old pin; the profile `default` is the test
  account but My Files has 2 entries, no `pdmount-m1/` or `pdmount-test/`. The user had `pdmount-test/` created through
  the running mount (`~/ProtonDrive`, the agent's daemon); the trash was not emptied (it may hold `pdmount-m1/`). The
  second run: 170 nodes, none unverified, 81 requests, no 429.
- **M7.0.3 (2026-12-05, Opus agent, effort high; user: "start M7.0.1", which was done, so M7.0.3):** the reference
  checkout's `git fetch --tags` refused moved tags again: upstream rewrote every commit after `711322f1` (2025-07-07),
  1033 commits, 186 tags, only `.eslintrc.js` files removed; old targets under `refs/pre-rewrite-tags/2026-12-05/`, tags
  forced, checkout at `cs/v0.34.0` (contains `js/v0.25.0`). Read `js/v0.24.0..cs/v0.34.0` (31 commits); findings
  U8–U20; U8 checked by the orchestrator against the fork (`node/revision.rs`, `05bece0`: a failed check is only logged).
  `cs/` rows of AGENTS.md and DESIGN.md moved; shifted citations moved in `docs/sdk-patches.md` (P2, P20–P25, P27, P28)
  and one code comment (`proton.rs`, `SharedApi`); M6.0.2's citations stay at its tag; dated records unchanged
  (`docs/decisions.md` and `docs/sdk-evaluation-narrrl.md` each cite a shifted line). crates.io: no release of
  `proton-sdk-rs2` or `proton-drive-sdk` after 0.5.1. The agent's quick CI failed at clippy on rustc 1.100.1
  (`ExitCode` must_use in two `reset` tests); fixed in its own commit, quick CI then green. Not verified: whether C#'s
  names as bytes change the OpenPGP literal type (U13), and U16's inference about V2 children.
- **Branches merged, M7.0.3 planned (2026-12-05, Opus; user: "do 1-3, merge to master and remove the M7 work
  tree"):** this session's `TODO.md` began from `master` and did not show M7.0.1 and M7.0.2, which were only on the M7
  worktree's branch. The orchestration commits were rebased onto them (conflicts in `TODO.md` and this log, both sides
  kept), `master` fast-forwarded, the M7 worktree and its branch removed. `git ls-remote` showed `cs/v0.34.0` and
  `js/v0.25.0` after M7.0.1's `js/v0.24.0`: M7.0.3 planned with a Fields block (D143).
- **D143 accepted (2026-12-05, user).**
- **Orchestration profile (2026-12-05, Opus; user: `init-orchestration`):** `docs/orchestration.md` written: the
  settings for multi-task runs, pointing to `docs/multi-task-runs.md` (D098 unchanged), and the task specification
  T1–T9. The user chose a Fields block at the top of each task's plan section (Acceptance, Areas, Size, Decision,
  Marks), the **user-run** mark for tasks the user runs or gates ("(user)" now only means requested by the user), a
  decision entry (D143, proposed) and no commit yet. Prerequisites: P1 in part (M7.0.1 lacks T6 and T9, T4 in part),
  P7 model only (no effort levels), the rest met. AGENTS.md: a document-map line and a rule. Not committed.
- **M7.0.2 (2026-11-21/22, Opus; user: "do U2", then "push the fork"):** in the fork, on `0.5/fix/no-secret-logs`:
  `c694f0d` replaces the derived `Debug` of `BlockDto`, `BlockUploadTarget`, `BlockUploadUrl`, `ThumbnailBlock` and
  `BlockMapEntry` with one printing the token as `<n bytes>`, with a test; `block.rs` and `thumbnail.rs` keep their CRLF
  line endings. Merged into `pdmount-0.5` as `05bece0` (345 tests, 1 ignored). PdMount's full `scripts/ci.sh` passed
  against it through a local override (every step). A restart cleared the scratchpad with the fork worktrees (pruned;
  the commits were in the fork's repository) and a mount of one of the user's profiles, remounted at the user's request
  with the M7 worktree's release build. Fork branch, `pdmount-0.5` and `pin/05bece0` pushed (user; the scan passed); pin
  moved, `Cargo.lock` two lines, licence file unchanged, quick CI on the pinned tree.
- **M7.0.1 (2026-11-21, Opus; user: "Start M7.0.1", paused once to mount a profile for the user):** the reference
  checkout's `git fetch --tags` refused four moved tags: upstream rewrote every commit after `d2ffde20` (2026-07-21) to
  add `client/js/bun.lock`; trees otherwise equal, patch ids equal, 163 of 166 commits matched by date and subject (3
  translation commits not cited). Old targets saved under `refs/pre-rewrite-tags/`, tags forced, checkout at
  `js/v0.24.0`. The 28 commits of M6.0.2 are the same set in the new history. Read `cs/v0.33.0..js/v0.24.0` (14
  commits) and the plan's leads; four leads were already in `cs/v0.33.0` (W7, F3, F10 and the new U6). Findings U1–U7 in
  `docs/sdk-parity.md`; the fork read at `19cc34d` with `git show` (its working copy stays on `pdmount`). `cs/` rows in
  AGENTS.md and DESIGN.md moved to `js/v0.24.0`; one citation shifted by two lines (`docs/sdk-patches.md`, P2). Earlier
  in the session: old worktrees `M4`, `M5`, `M5_plus_planning`, `pre-M5`, `pre-m4` and their branches removed (user).
- **v0.6.0 released (2026-11-20, Opus; user: "push"):** `master` `b295224..63b968d` pushed, the publishing scan
  clean after pattern exemptions for placeholder paths (`~/s`, `~/p`, `~/r`, `~/PdMount-m6`, the review's
  `~/Shared/Team/plan`); the tag was refused by the tag ruleset ("creations being restricted") until the user gave the
  push key a bypass. GitHub CI and the Release build green; the archive passes `sha256sum -c`, holds binary, LICENSE,
  README, user guide and licences, `--version` 0.6.0; GitHub lists two attestations for it (`gh attestation verify` not
  run: no `gh` here). Before the push: M7.0.1 planned (parity follow-up to `cs/v0.33.1`, `js/v0.24.0`), on the branch
  only.
- **M6 squashed, decisions consolidated, tagged (2026-11-20, Opus orchestrating, one Opus agent; user: "as proposed
  until push", the tag before the CI):** the agent consolidated D130–D142 (D129): D132←D134; D138←D141 (capabilities);
  D139←D141 (Show, `clean_name`, `xdg-open`; the open review findings in its Consequences); D142←D141 (X21); entries
  checked against the code (D139's `clean_name` set completed from `notify.rs`). Version 0.6.0, licences regenerated;
  `dist plan` and a local `dist build` (release config changed in M6.0.4) checked and deleted. 78 commits on
  `b295224` became one `M6:` commit on `master` (the earlier local `M6.0.5` commit on `master`, superseded by the one in
  the branch, kept as `backup/master-m6.0.5`; old branch tip as `backup/m6-before-squash`); tag `v0.6.0` on it; full
  CI on the tagged commit.
- **D141 accepted (2026-11-20, user).**
- **D142 (2026-11-20, user):** X21, M6's checks by hand on GNOME and KDE, not run; the user cannot install there and
  accepts the risk. M6's exit rests on X6, X20, the script's test and the security review.
- **M6.5 (2026-11-20, Opus agents: two area reviewers, one verifier and exit):** security review
  `docs/security/2026-11-20-review/`: nothing above Low; V-2, V-4, V-6, V-7, V-9, V-12 fixed and V-3, V-8 in part, each
  with a test (D141 proposed): Show's `xdg-open` fallback only on the bus's error reply and once per notification,
  `xdg-open` from an absolute `PATH` directory in `/` without `NOTIFY_SOCKET`, capabilities asked again when the
  service changes owner, `clean_name` widened and used by the signatures summary. Open for M7 or no fix: V-1 (a renamed
  share's notifications keep the old name), V-5 (names that look like addresses become links on GNOME), V-10, V-11 and
  the cgroup part of V-8. X21: `scripts/repro/m6-desktop.sh` for the user's checks on GNOME and KDE on a fake drive,
  its test `tests/scenarios/m6desktop.sh` in `scripts/ci.sh`, the checklist in `docs/plans/m6.md` ("Running the M6
  checks"); the user guide's notification section; DESIGN §10.8, §14.4, §15.3, §16, Appendix B.
- **M6.3 (2026-11-20, Sonnet agent):** store schema 6, `conflicts.notified_at` (old rows migrate as notified; the
  row upsert never clears it), marked once the server accepted; `notify_watch.rs` follows the notification bus and
  `NameOwnerChanged` (the bus chosen again every 60 s and at an attach or drop, `bus::attach_changed`), and at start or
  when the service appears each tree's unshown `open` conflicts go out, more than three as one summary;
  `Burst::retract` so a failed send does not use the window; `notify.conflicts = false` marks without sending (D140
  proposed); X6 step 5. A mark is not durable: a `kill -9` right after can show a conflict once more.
- **M6.4 (2026-11-20, Opus agent):** `pdmount-core/src/slow.rs` (`SlowReads` on the session's `ScanGuard`) reports a
  user read's wait past 5 s on the slow path (`Engine::read`, `PhotosTree::read`; scan reads and cached reads never),
  per file by seat and inode; the daemon's `downloads.rs` names the file and size, one per file per 10 min, three
  then a sum through `Coalescer`, each closed when its wait ends; `[notify] downloads`; scenario X20. D137 refined (no
  D141). Read bench unchanged. Merged after M6.2: `NotifyConfig`, Appendix B and the scenario lists joined.
- **M6.2 (2026-11-20, Opus agent):** one conflict announcer for the daemon (`conflict_notify.rs`) for My Files and
  every further tree: only `open` conflicts, "PdMount: conflict", the path in its tree and plain words per kind; three
  per 30 s through the new `notify::Burst`, the rest summed; **Show** calls `FileManager1.ShowItems`, else `xdg-open` on
  the folder with the attached bus and display; `[notify] conflicts` and `conflict_names`; scenario X6 (`x6.sh`), a
  file-manager stub and an `xdg-open` stub. D139 proposed. Open: a Show clicked after a daemon restart does nothing.
- **M6.1 (2026-11-20, Sonnet agent, Opus orchestrator; user: M6.1, then M6.2 with M6.4, M6.3, CI, exit):**
  `notify.rs` is a zbus client of `org.freedesktop.Notifications` on the route's bus (one connection per address on a
  runtime of its own, 2 s deadlines, capabilities per connection, the body escaped with `body-markup`); `notify-send`
  and its scenario stub removed; `doctor` has a `notifications` line; `pdmount fake notifications serve|invoke` is the
  test server; x4, x11, x12, x13, x16 use it on private buses. API for M6.2–M6.4: `Notification`, `send`, `close`,
  `capabilities`, `subscribe` (`Event::Action`, `Event::Closed`), `escape_markup`. D138 proposed. Quick CI and the six
  scenarios in four modes green in the agent.
- **M6.0.10, M6.0.11, fork pushed, D135 accepted (2026-11-19, Opus orchestrator, agents W (Sonnet) and L (Opus); user:
  both tasks, then D135, the fork push and a real-account check):** W (M6.0.10, `3d0a8c8`): `cache wipe` for every tree,
  by path or all, X19, D136 proposed. L (M6.0.11): the fake charges a round trip per block-list page (`d242b9d`);
  `block_lists.rs` lists by range in pages of 20 with a per-page expiry and the manifest verified before the first
  byte (`84f28ea`, fork P30 `f33d65e` on `0.5/feat/block-list-range`); readahead held until reads in order cross a
  block (`d4466e6`); Photos readahead on the session's permits (`a643e96`). The official clients: JS lists pages of 20
  and seeks with a page of one, checking neither manifest nor hash; C# pages of 10; both verify the manifest after a
  whole download (D135). Integrated by cherry-pick, W first; `docs/decisions.md` conflicts kept both sides. One full
  `scripts/ci.sh` against the fork merge `19cc34d` through a local override: every step passed (58 min; the live
  scenarios 35 min). The user accepted D135; the fork's tests pass on `19cc34d` (344, 1 ignored); `pdmount-0.5`,
  P30's branch and `pin/19cc34d` pushed (the publishing scan passed); PdMount pins `19cc34d` (`Cargo.lock`: the two
  fork crates only; the licence file unchanged). Real account (release build, My Files, the test account's Photos has
  no video): a 633 MiB MP4 with its index at the end, uploaded to `pdmount-test/m6011/` in 41 s, then for each run a
  fresh daemon and its blocks wiped by the new `cache wipe <path>`: pages of 20 full, 73–400 ms each; first frame
  median 2.6 s (1.5–4.0, 7 runs) against 4.5 s (2.4–7.3, 9 runs) on `c4958f4`; 10 s of playback 12.3 against 14.1 s;
  copies 43–44 s against 36–51 s; no 429. The three Photos thumbnails, moved aside, were made again by the new
  single-request path, byte-identical. A first round mixed an old daemon with the new client, whose absolute path the
  old daemon refused, so the wipe ran after each remount. The video was deleted (in the trash; storage 4.1 of
  5.0 GiB) and the check's config removed. AGENTS.md's full-CI time updated to about an hour. Open: D136 for review;
  M6.1 next, with the slow-download notification (a decision: it shows the file's name).
- **Slow large-video opens, M6.0.10 planned, D133/D134 accepted (2026-11-19, Opus orchestrator, one Opus agent):** the
  user checked P21's file in the web client (recorded), accepted D133 and D134 with their known gaps (D134's key swap
  after an accept planned for M7), asked for `cache wipe` in every mount (M6.0.10 planned) and reported a ~650 MiB
  phone MP4 taking minutes to open in SMPlayer from the Photos mount. A diagnosis agent on the fake (folder shaped like
  the user's, mpv/ffprobe, 20/5/2 MB/s at 80 ms) measured 1–12 s to the first frame; causes and the proposed M6.0.11 are
  in `TODO.md`'s Next action. The user's listing was kept in the scratchpad only, not in the repository. Parked for a
  reboot; nothing running or mounted, nothing pushed in PdMount since v0.5.0; the fork is at `pin/10a4471`.
- **M6.0.6–M6.0.9 and real-account checks (2026-11-19, Opus orchestrator, five Opus agents; user: M6.0.7 for V-8/V-9
  with the bounds' design, M6.0.6, the parity picks E2/E1/E3/F11 and F1/R6/N2, real-account checks approved, one CI,
  then the fork push):** A (M6.0.7): fork P29 (`f18062e`, on `pdmount-0.5` since it changes P2's, P24's and P27's
  checks) and P19 amended (`a6786c0`, `c368c40` merging P12 for the retry middleware); `doctor`'s offset; D133. The
  official clients verify at server time too. B: the parity probe (`probe_parity.rs`), results in each patch's "Real
  account" bullet: P28 v4 primary key, uploads and renames pass; P22 2511 then `Active`; P23 code 200002 at the draft;
  P21 accepted, a stale `CurrentRevisionID` answers 2511/409 (C# expects 2500), still falls back; P24 all verify; P27/P4
  0 of 3,720 nodes flagged, 316 rPGP "packet header mismatch" WARNs (re-encoding only, filtered from PdMount's log); P2
  token lifetime 1800 s, 404 not provable. C (M6.0.6): D132 built, D134. D (M6.0.8): `QUIET_PERIOD` 5 min, jitter
  scaled below 30 s intervals. E (M6.0.9): `SharedApi`; the fork already refreshes a 404 target per block, so PdMount
  adds only the cut-body retry (no map-wide URL refresh). Integration A, C, E, B, D by cherry-pick: `status` reply
  fields (A, C), D133/D134 and D112's two amendments kept side by side. Full CI against the fork's local merge: all
  green but `test` (a mounted test's unmount ECONNABORTED, reproduced on the base 1/40 under load, 0/40 on the new
  code; rerun green). Real account with the release build: `doctor` "+0 s", R1 live (21 commits), 40 dataset files
  read with 27 cache misses, no WARN, no 429. Fork merges redone with the usual messages (same tree), pushed with
  `pin/10a4471`; PdMount pins it (`Cargo.lock`: the two fork crates only; the licence file unchanged).
- **M6.0.4.17–M6.0.4.21 (2026-11-19, Opus orchestrator, one Opus agent; user: the PdMount security findings):** V-12
  (agent): `meta.incoming_devices` keeps up to 64 devices whose markers were read, preferred by the cap after the
  devices shown; a full list replaces the newest known device not read in that pass, so planted markers only replace
  each other; D096 amended. V-13: `scripts/ci.sh` makes the scenario root private before locking `<root>/.lock`. V-14:
  the scan exemptions end at a path boundary (the scanner matches `/home/<name>` alone, a `~/` path up to a space); the
  review's example strings exempt only in its report and in `.betterleaks.toml`; the pre-push hook run on the unpushed
  commits without a push finds nothing. V-6: `[dist.github-action-commits]` for checkout, upload-artifact,
  download-artifact and attest. V-7: `.github/build-setup.yml` installs 1.98.1 and runs `cargo metadata --locked`;
  `ci.yml` checks the versions agree. Not picked: V-8 to V-11 (fork). One full `scripts/ci.sh` on the five passed.
- **M6.0.4 pin (2026-11-19, Opus; user: push the fork):** pushed the nine new parity branches, the amended P2, P3, P4
  and P19 branches (fast-forwards), `pdmount-0.5` (`e9e8c02`) and `pin/e9e8c02`; the publishing scan passed. PdMount pins
  `e9e8c02`; `THIRD-PARTY-LICENSES.html` unchanged; quick CI green (the full CI had passed against the same tip through a
  local override).
- **D132 accepted (2026-11-19, the user):** with `pdmount signatures check [<path>]` added to the amendment and to
  M6.0.6: every folder under the path listed again and its nodes checked, paced as a refresh.
- **D132 amended (2026-11-19, the user; recorded by Opus):** of three options for unverified signatures (a mount flag
  `--accept-invalid-signatures`; `signatures list/accept/delete`; a mode per root with `list` and `accept`) the user chose
  the third without `delete`. Refused nodes stay listed and answer EACCES (hiding would let `rsync --delete` remove them
  from backups; renames would re-sign the name with the user's key). Planned as M6.0.6 with a count-only notification.
- **M6.0.4.5–M6.0.4.16 (2026-11-19, Opus orchestrator, three Opus agents; user: all proposed parity patches):** agent
  A (upload) P20 verifies each encrypted block before upload, P23 sends the intended upload size, P21 uploads small files
  in one request (off: no flag source), P28 signs with the primary address key; agent B (decode, read) P26 degrades
  nodes that do not decrypt in listings and batches (D132 proposed: known degraded children keep their entry, a folder
  holding one is not trashed), P27 keeps signature failures on the node (WARN once per node), P4 amended (XAttr fields
  decoded one by one) with a P3 fix (pre-2025 block sizes sorted), P2 amended (a block missing after its refresh is an
  integrity error, one retry of a hash mismatch); agent C (shares, commit, time) P24 verifies membership acceptance, P25
  fetches a share once, P22 accepts "not in draft" when the revision is sealed, P19 amended (the crypto time never goes
  back, within 60 s). Integration: thirteen fork merges on `pdmount-0.5` after `55adc5f`, tip `e9e8c02` (local, no
  conflicts; fork tests 329 pass); twelve PdMount commits, conflicts only between the agents' `docs/sdk-patches.md`
  sections and rows; one full `scripts/ci.sh` green through a local override; PdMount also builds against the pin.
  Open: D132, the fork push and pin move, the real-account checks, the open points in TODO's Known gaps.
- **D130 accepted (2026-11-19, the user):** the poller gives an event page up after three non-transient failures and
  refreshes the volume's trees from a fresh cursor; a node under an undecryptable parent is degraded in the P13 batch.
- **M6.0.4 GitHub settings (2026-11-19, the user; recorded by Opus):** the user set or checked the six settings of
  M6.0.3 V-4/V-5: immutable releases, a tag ruleset (all tags) and a `master` ruleset without a GitHub Actions bypass,
  read-only default workflow permissions, approval for external contributors' pull requests, Actions disabled on the SDK
  fork. Threat model and TODO updated (V-4, V-5 closed); AGENTS.md names dist's real tag pattern (V-5's repository
  part); D097's Consequences no longer say the default workflow permissions must allow writing.
- **M6.0.4 pin (2026-11-18, Opus; user: push the fork):** pushed `0.5/fix/no-secret-logs` (`1ea0985`),
  `0.5/feat/fresh-node-batch` (`223ae6a`), `pdmount-0.5` (`55adc5f`) and `pin/55adc5f`; the publishing scan passed.
  PdMount pins `55adc5f`; `THIRD-PARTY-LICENSES.html` unchanged; quick CI green (the code had passed the full CI against
  the same fork tip through a local override). `docs/sdk-patches.md`'s state text, stale since M6.0.1's push, updated.
- **M6.0.4.4 (2026-11-18, Opus):** M6.0.3 V-4, repository part: `github-attestations = true`, `release.yml`
  regenerated; the build job runs with `contents: read` (plus attestation rights) and attests the archive; `plan`,
  `build-global-artifacts`, `host` and `announce` keep `contents: write`. D097 amended; threat model, user guide and the
  release check name `gh attestation verify`. Integration: the four fixes on one branch, the fork's two patch branches
  merged locally into `pdmount-0.5` (`294c75e`, `55adc5f`, not pushed); fork tests (239 + 24) and one full
  `scripts/ci.sh` on the four with a local override to that tip passed. The pin stays at `70f10ff` until the fork push.
- **M6.0.4.3 (2026-11-18, Opus agent):** M6.0.3 V-3 fixed. Fork P13 amended (`0.5/feat/fresh-node-batch` `223ae6a`): a
  link whose parent does not decrypt comes back degraded and the batch goes on, told apart by a new
  `UndecryptableNodeError` type. PdMount's poller gives a page up after three non-transient failures
  (`BackendError::is_permanent`): fresh cursor, refresh of the volume's trees, a WARN line (D130 proposed, DESIGN §9.2).
  Fake fault `broken-nodes`, an E1 live step (about +100 s). Remainder of parity R1 (P26): a link that does not decrypt
  itself still fails the batch, and `NodeBatchLoader` listings still fail on one bad child (upstream code).
- **M6.0.4.2 (2026-11-18, Opus agent):** M6.0.3 V-2 fixed. Fork P16 amended (`0.5/fix/no-secret-logs` `1ea0985`): the
  session-fork poll's errors carry no URL (`without_url()`, path template `auth/v4/sessions/forks/<selector>`, serde
  errors without text); transport errors, timeouts (30 s per poll) and 408/429/5xx are retried until `FORK_MAX_WAIT`
  (`Retry-After` honoured); a login that ends without a session sends `DELETE auth/v4/sessions/forks/<selector>` (from
  the official API description; the official client never calls it). PdMount redacts `/sessions/forks/<…>` in the
  sign-in error before log, `login_error` and print. D071 amended, DESIGN §12.1. Untested: what a spent selector answers.
- **M6.0.4.1 (2026-11-18, Opus agent; user: "use the proposed fix"):** M6.0.3 V-1 fixed. `Engine::unqueued_staged`
  replaces `local_only_staged`: every staged, attached file not in the journal with `local_only` or pending content;
  `changes_to_keep()` counts it for `SharedRoot::remove`, and `export_queued` exports it once, as `not-uploaded` when the
  file has a remote. An uploaded file moved into a local-only folder still keeps its remote place and its edits stay
  local (DESIGN §7.7 now says so; the report's point 3 not adopted). D114 amended. Engine tests (two failed before the
  fix), `x16.sh` step. Under load x16 failed twice in steps it does not touch ("B's Incoming: to go" timing, `/d`
  missing from the manifest after an event-pass race); green on rerun and in the full CI.
- **M6.0.3 (2026-11-18, Opus orchestrating, four Fable reviewers, a Fable verifier, an Opus writer):** scope adjusted
  because M5.8 had reviewed all M5 code: PdMount `976ea61..9818aa1` (M5.8's fixes, OpenRC `-U`, the CI fix), the
  release pipeline (first review), the fork's P1–P19 at `70f10ff` and upstream `v0.4.0..v0.5.1`. 25 findings, 21
  groups: 1 High (V-1, M5.8 V-1's fix misses a moved-and-edited file), 3 Medium (V-2 selector in logs, V-3 batch
  failure loop, V-4 release token), 10 Low, 7 Info; none rejected. Rebase fidelity clean; M5.8 V-2 to V-8 and D128
  fixes complete. Threat model: assets A6–A8, actors S1–S4, a pipeline rating scale, the missing M5.8 review line. Six
  agents ran at once (the reviewers build nothing), over D098's three. Also this session: M6.0.2 and M6.0.5 by agents,
  integrated on a scratch branch with M6.0.3, TODO and log amended into each commit.
- **M6.0.5 (2026-11-18, Opus agent):** `narrrl/proton-sdk-rs` evaluated at its crates.io 0.12.1 (whose source commit is
  not on GitHub) in `docs/sdk-evaluation-narrrl.md`. Recommendation: stay on rs2 and the fork through M6, look again
  at M7 planning or if rs2 misses the crypto migration (Q5). narrrl lacks P6, P11, P14, P17 and block integrity checks
  (block hashes unread, a failed manifest check only logged, range reads unchecked); its batch move retries code 2000
  with the server's name hash (defeats D038); no web sign-in, though one could be built on its API. It builds without
  Go, clang or protoc. Patches: has 6, lacks 4, differs 9; findings: has 7, lacks 3, differs 6. No decision added.
- **M6.0.2 (2026-11-18, Opus agent with two research agents):** parity of the fork and PdMount with the official SDK at
  `cs/v0.33.0` (`05c91159`, the newest tag: `js/v0.23.0`, upstream rs2's baseline, plus 28 commits), in
  `docs/sdk-parity.md`. 55 rows: 28 same, 16 differ, 7 missing, 4 not applicable; 4 High: W1 blocks uploaded without
  checking that they decrypt (P20), R1 one undecryptable node fails a listing or event page (P26; same cause as M6.0.3
  V-3), R2 one bad XAttr field drops the whole XAttr and R3 unsorted block sizes from old Windows clients (both amend P4).
  Proposed P20–P28, amendments to P2, P4, P19 (never move crypto time backwards, as C#). No service-rule breach (nearest:
  E2, the last shared volume used keeps polling at 30 s). Q5: nothing new. `cs/` row moved to `cs/v0.33.0`; three
  citations in `docs/sdk-patches.md` moved; dated records keep `js/v0.21.0`.
- **M6.0.1 (2026-11-18, Opus orchestrating, Opus agents):** the SDK fork rebased onto upstream `v0.5.1` (`base/0.5.1` =
  `e2e45bb`). Triage: all 18 patches still needed; P1 reduced (upstream `bbcbf9c` fixed the 40 MiB truncation, F2, but
  has no public listing and no sort); F8 partly fixed upstream (P9 still returns the error). Each patch rebuilt as
  `0.5/<old name>`, merged `--no-ff` into `pdmount-0.5` in the old order; fork tests 268, workspace 352, no new clippy
  warning. PdMount needed no code change: requirement `proton-drive-sdk = "0.5"`, one citation, docs to 0.5.1 (dated
  records stay at 0.4.0). Full CI green against a local override. Real account (user's consent): Q1/Q6 probe S1–S11 as
  in M3.1 (`PROBE_PROFILE_B=same`, `second` not logged in); r1 (48 MiB, 12 blocks), g3, a1 live and r1 fresh green, no
  429. G3 hit "Signature has a creation time in the future" once (retried): upstream's whole-second server-time offset,
  overwritten by every response, can step back 1 s between a new key and its signature. P19 (user) keeps the offset
  unless it moves by 2 s or more; unit tests, quick CI and a g3 rerun green. Pushed with the user's agreement: 19
  `0.5/*` branches, `pdmount-0.5` at `70f10ff`, `base/0.5.1`, `pin/70f10ff`; PdMount pinned to it, override removed,
  licences regenerated. Also: M6.0.5 added (evaluation of `narrrl/proton-sdk-rs`, user), a dependency of M6.0.4 (user).
- **v0.5.0 released (2026-11-18, Opus):** full CI green on `42e3436`; the pre-push scan blocked 57 generic paths: exempted
  by pattern in `.betterleaks.toml` (standard files, made-up homes, placeholders) or inline `betterleaks:allow` where the
  scan matched whole tokens; a shared file's name dropped from `docs/plans/m5.md`. Pushed `318c015` and tag `v0.5.0`; the
  Release build passed: archive with binary, LICENSE, README, user guide and licences, `sha256sum -c` OK, `--version`
  0.5.0. GitHub's first quick CI failed: `protobuf-compiler` with `--no-install-recommends` has no well-known types
  (`google/protobuf/any.proto`); `ci.yml` and the user guide now install `libprotobuf-dev`, and `build-doctor.sh`
  checks that protoc finds `any.proto`. That fix is a local commit, not pushed.
- **M5 squashed, decisions consolidated (2026-11-17, Opus orchestrating, four Opus agents):** at the user's request the
  103 outgoing commits became one `M5:` commit (D090) and M5's decisions were consolidated (D129, user): amendments
  folded in, 37 entries merged into 20 (D091←D092; D093←D127; D094←D109; D096←D095, D126; D102←D100;
  D106←D101, D104; D110←D118, D120 in part; D111←D120 in part; D112←D107 in part, D125; D113←D119; D114←D124;
  D115←D107 in part; D116←D117, D121; D122←D123), stubs for the 17 merged IDs, citations unchanged. Each agent
  rewrote its groups into scratch files; the lead checked them against the code (D115's 1024 px canvas bound restored)
  and spliced them in. Old tip kept as `backup/m5-before-squash`. Release: the full CI on the squashed commit failed in
  `openrc_a_failed_start_leaves_no_supervisor`: OpenRC 0.64.1 (installed 2026-11-16) no longer reads `RC_USER_SERVICES`
  in `supervise-daemon`, so the stray-stop command that `status`, `doctor` and the user guide name needs `-U` (0.62 has it
  too); fixed in the M5 commit.
- **D124–D128 accepted, M5 merged (2026-11-17, Opus):** the user accepted D124–D128; `worktree-M5` merged into
  `master` (fast-forward), not pushed. No code change; next the release of M5.
- **M5.8 (2026-11-15/16, Opus orchestrating, five Opus reviewers, an Opus verifier, six Opus fix agents):** the exit
  check, the security review and the documentation. Scope of the review: all M5 code against `8b01e65` (M6.0.3 keeps
  the release pipeline and the SDK). Reports in `docs/security/2026-11-15-review/` (area1–5, verification: 33 groups,
  V-1 High, V-2 to V-7 Medium). The user chose to fix V-1 to V-7 and that a share's own `.pdignore` does not apply to
  members. Fixes, one commit each: V-5 frame sizes before WebP decoding (D115 amended); V-1/V-2 share ignore rules and
  local-only export (D124); V-3 stable share names (D125); V-7 swap-move retry (D117 amended, a fake "applied, then
  failed" rename); V-6 live mounts never stale, profiles on one mountpoint refused, `fsname=pdmount:<profile>` (D127);
  `doctor` root and thumbnail-folder lines; V-4/V-8 markers only in writable trees, capped, merged notifications, bad
  times ignored (D126). The V-7 agent's 10 000-case proptests found a pre-existing race (`two_devices_and_an_app_converge`):
  a write through an open handle to a file the app trashed was acknowledged and lost; fixed by bringing the file back
  (D128). Threat model: share members (T2s), Photos (T2p), thumbnails in A3/A5, WebP/PNG crates, V-28's window.
  User guide: per-mount commands, troubleshooting rows, the agents' sections. CI: the first full run on `976ea61` failed
  queue, ops, svc under the agents' load (green on rerun); the full run on `fa761c1` passed every step but svc, whose
  new D127 step raced a second-profile daemon from an earlier scenario (test fixed, `f91a7e5`; the whole live list green
  on rerun); pjdfstest and a 5 min fsx on a share passed. Open: D124–D128 for the user; D125's remaining case; the
  owner's side of X9.

- **Computers out of M5's scope (2026-11-15, Opus):** the user took M5.11 and M5.14b out of M5 (D122): no device on
  the test account. DESIGN RQ8, §14.5, X8, X9, the §16 M5 row and Appendix B no longer name Computers for M5; the
  plan keeps their specification; two code comments updated. Also this session: the post-commit hook (untracked,
  `.git/hooks/post-commit`) keeps the five newest timed bundles and folds older ones into one per day. Open for M5.8:
  whether X10 gets a scenario.

- **Real-account checks of M5 (2026-11-15, Opus):** the user answered Q10 (A: the agent runs them), Q11 (yes) and
  Q12 (yes: D120 accepted). With the release build of `e991d2d` on profile `default`: M5.12 (listing, names, roles,
  D107 intervals, reads, a new viewer share live in about 30 s), X9 in the editor share (rsync and git, checked again
  after `reset --keep-login`), a role change by the user to viewer and back (EROFS, then writable, log lines as
  D114), M5.13 (timeline, months in local time, reads, thumbnails per the freedesktop spec, remount from the store).
  The web app's "can edit" comes back as `admin` (permissions 22); the official SDK maps it the same way; a line in
  the user guide. The auto-mode check refused a probe write into a read-only share outside `pdmount-test/`; EROFS was
  then checked under `pdmount-test/` after the role change. Open: the owner's side of X9 (content, signer). Results:
  `docs/plans/m5.md`, "Results: real account". Next M5.8.

- **Pipelined M5 run, end (2026-11-15, Opus orchestrating):** the final full CI on `e991d2d` (every task, the cross-task review's four fix groups) passed every step. Disk: the parallel builds filled the SSD (about 04:30–05:05); the orchestrator cleared build folders (about 300 GB in all, with the user's agreement for older worktrees), the user ran a btrfs balance (all chunks had been allocated) and moved `/tmp` to the HDD; the errors seen in that window were checked: only a CI run's test, self-tests and release build failed for lack of space (green on rerun), the real drive's log has no ENOSPC and its bundles from that time verify. The agent worktrees and branches of the run were removed after their commits were merged; two older worktrees removed by mistake in that loop were restored from their commits (clean, so only ignored files could be lost). The user accepted D111–D119 and D121 (D114 with option (a) for D076 in shares). The real-account checks were refused by Claude Code's auto-mode permission check (a new build against the real account, a new `~/.config/pdmount/default.toml`); the drive was remounted with the earlier build and no config was written. Open for the user: Q10 (how to run the checks of M5.12 and X9), Q11 (Photos), Q12 (D120's pin downloads).

- **Review fixes P2 (2026-11-15, Opus orchestrating, two Opus fix agents):** D120. The first agent's work was cut off by a session restart and finished by a second in the same worktree. `begin_refresh` is an engine background task ended by `shutdown_by` (`stop_refresh`), and a refresh ends when the tree's root is `NotFound`/`PermissionDenied` (the refresh stays owed, no cursor stored); `Gate::background_patient` (2 s for users, queue and spacing kept) for polls, fresh cursors, `get_nodes` batches and event listings; turns wait for users outside the queue; a pin takes a turn only for its block list and downloads at prefetch priority, a thumbnail batch holds the prefetch slot and takes a turn only to start its request; a scan download waiting for its permit is raised when an interactive read joins it; the scan seat lives in `DiskCache`, so evicted, pinned or re-downloaded blocks leave the scan count. The second agent restored a check the first had dropped (a user request starting during the spacing holds back a turn within patience). M4 rows: read 1066 MB/s, git ratio 1.48. Open: R-9's free-space check now per block in `fetch_pinned`. The full CI on P1, R and J (`3898b6b`) passed every step.

- **Review fixes J (2026-11-15, Opus orchestrating, Opus fix agent):** D121. `trash_check` counts a child in a local-only folder as one the delete does not account for, so the folder is kept (`LocalDeleteRemoteChildren`) instead of a wait that re-checked the server about once a second; an entry made only by a wait, with no change or step since, wakes nothing when it leaves (`waited_into`); the D114 hold is the journal's while it lasts (new entries take it, other park reasons stay, `release_held` retries only its own); a moved-aside tombstone keeps its remote name (`vfs.rs` stores it) for `queue` and orphan manifests; waits have their own counter and respect `generation`. Eight tests fail on the old code.

- **Review fixes R (2026-11-15, Opus orchestrating, Opus fix agent):** D118. `Roots::shutdown` loops until no mount is mounted or busy and takes a mount an `unmount` was working on; a second stop signal reaches the roots (`Roots::hurry`: drains end, sessions, commands and cleanups get 0.3 s); mounts drain, detach and stop all at once; `--clear-stale`/`--if-stale` and the next start detach dead root mounts; gone shares: `Engine::retire` (gate closed, a change committed after it answered EIO), cleanups kept by tree key (a returning share waits up to 20 s), a poll pass skips a retired tree; removed trees: the name's entry invalidated first, ENOENT by name, EIO on handles; a forced unmount of a root counts once it leaves the mount table; `status` prints control characters as `?`; `reset --keep-login --orphan-trees`; over-long share names cut, degraded shares (D119) kept as shown. x14 gained six steps (each fails on the old binary); the flaky shared-mount test is fixed (product and test). A session restart cut off the full CI on P1 and the P2 agent; `/tmp` moved to the HDD meanwhile.

- **Cross-task review and group P1 (2026-11-15, Opus orchestrating, three Opus reviewers, Opus fix agents):** the combined full CI on `0fc10a2` (all tasks of the run) passed every step. Reviewers by area (daemon and roots; core concurrency; FUSE, Photos and backends) found 27 issues, 3 high: D116's wait loop re-checks a folder about once a second when the child sits in a local-only folder (API storm); one unknown photo tag or capture time stops the timeline and the Photos events; a timeline read that ends early deletes the rest of the library. Fix groups by file area: J (journal), P1 (Photos, backends), R (daemon, roots, FUSE tree set), P2 (gate, scan, lifecycle). P1 (`c34aa7a`, D119): `TimelineClient` with PdMount's own DTO, unapplied links kept in `photos.pending` so the cursor advances, an empty page after an anchor no longer ends the read, removal only after a clean read, resume after errors; a month a user waits on is fetched outside the gate, stage tasks restart after a panic; `Backend::get_nodes_checked` (`Found`/`Absent`/`Degraded`) and `SharedWithMe::shared_listing` keep degraded shares and photos; `replace_session` swaps the session and Photos clients in one write; strangers are looked at again; Photos names cut to 255 bytes.

- **Journal cycles (2026-11-15, Opus orchestrating, Opus fix agent):** the planner broke only a swap of two names; seven cycles deadlocked when their changes were queued together (offline, after a stop): a child (folder or file) or grandchild taking its deleted parent's name, through a sibling's rename, into a new folder at the deleted folder's name, `mv d b; mkdir d; mv b d/b`, three names rotated (the last two older than D116). A blocked node now follows what it waits for (`waits_for_me`, at most 4096 steps) and, on a cycle, renames itself to `.pdmount-swap-<ino>` first; a deleted folder whose name is taken is trashed under such a name (`move_aside`); `Journal::block` rechecks a waiting trash at once. D117 (a folder deleted while its name is taken lands in the Proton trash as `.pdmount-swap-<ino>`). Proptests gained `Op::Pause` (queue changes up) and three-level paths; the model now answers ENOTDIR as the engine does. 10 000 cases passed.

- **Photos integration (2026-11-15, Opus orchestrating, Opus fix agent):** `PhotosOptions::{scan, limits}` as `EngineOptions`; the Photos tree uses the session's background `Gate` and download slots, its opens and reads go through the session's `ScanGuard` (scan reads paced, user waits marked on both), `UserWait` moved to `crate::scan`; thumbnails take turns on the session gate (no starvation: FIFO turns, one at a time). Tests: a shared gate between Photos and an engine tree, a burst of Photo opens beginning a scan of the session. The combined full CI on the folder-trash fix, M5.14a and M5.13b (`ff17341`) passed every step.

- **M5.13b (2026-11-15, Opus orchestrating, Opus agent in a worktree):** `photos/thumbnails.rs`: when a month is opened, its photos' type 1 thumbnails (512 px WebP) are fetched on the tree's gate (one listing per photo for the manifest check: `verify_block_listing` and the type 1 digest before decrypting; batches of 30), bounded (1 MiB, 1024 px, decoder memory limit, `catch_unwind`), scaled to normal/large/x-large and written atomically to `$XDG_CACHE_HOME/thumbnails/<size>/<md5 of URI>.png` (0600, folders 0700) with `Thumb::URI` (GLib's escaping), `Thumb::MTime` (capture time), `Thumb::Size` and `X-PdMount::Revision`; valid files are kept, done and refused photos noted per session; `[photos] thumbnail_cache`. Fake photos carry WebP thumbnails (`fake photo add --thumbnail`). The disk filled up during this run (other worktrees' `target/` over 200 GB); the orchestrator cleared the finished agents' build folders (about 115 GB).

- **M5.14a (2026-11-15, Opus orchestrating, Opus agent in a worktree):** a folder share's gate opens for Editor or Admin (at open and each listing); `engine/rights.rs`: a role that no longer allows writing, or a `PermissionDenied` from a journal step (shares opt in), closes the gate and holds every queued entry until a later listing shows a role change; `engine/orphan.rs`: a revoked share's queued changes are exported to `orphaned/<share> (<time>)/` with `pdmount-orphaned.json` (raw state beside them when content is unreadable), notified and shown as `Orphaned:`; `pending_marker` per `[[roots]]`, without a device name on other users' volumes; further trees drain concurrently at a stop; conflicts and markers of further trees logged and notified with the tree's name. `TARGET=share` in `lib.sh` runs scenarios in an editor share (r1 g1 n1 m1 m3 in every mode, pjdfstest, 5 min fsx passed), a share pass in `ci.sh`; scenario x16. Merge: ten files, all unions; `TreeReply` has both `detail` (Photos) and `incoming`/`note` (shares).

- **Folder-trash fix (2026-11-15, Opus orchestrating, Opus agent):** found by M5.14a's agent in a pjdfstest run on a share: `Engine::trash_check` (`journal.rs`) answered a folder whose server listing still showed a child deleted locally with a transient error, counted as a failed attempt (back-off doubling to 5 min) and never woken by the child's trash; in a deep tree whose tombstones are queued together (after a stop, or offline) level n waited about 2^n s. Now `TrashCheck::Wait` and `Journal::wait_on` record `blocked_on`, and the folder is planned again when the child's entry ends (D116). Reproduced by an engine test, a restart test, a proptest regression case and an ad-hoc 30-level run (21 pending after 120 s before, drained at once after). My Files was affected too. The agent also found a deadlock (`mv d/a b; rmdir d; mv b d`), given to a fix agent.

- **M5.13a (2026-11-15, Opus orchestrating, Opus agent in a worktree):** Photos as `pdmount_core::photos::PhotosTree`, a `ReadOnlyTree` (not an engine) served by `pdmount_fuse::mount_read_only` (`RoFs`, kernel `ro`, EROFS for every change) alone in its mount; years and months from the timeline (500 per page, one page per background turn), names and sizes per opened month in batches of 50 (D072's page rule), the Photos volume's events polled by the tree itself; a store (`photos` table in `trees/<key>/state.db`) so a remount reads neither timeline nor names; reads through the tree's own `BlockCache` on the profile's cap; Live Photos' related photos beside their main photo; `PhotosClients` (the SDK's Photos client plus `DefaultPhotosApiClient`, whose timeline keeps `RelatedPhotos`) per session; thumbnail hook for M5.13b. Fake Photos volume and `pdmount fake photo add|seed|delete`; scenario x17. Merge: DESIGN §14.5 kept both the Photos and the bulk-read bullets; the Photos cache now takes the session's download slots (`CacheOptions::downloads`). Open: its own background gate and no bulk-read guard (fix agent next).

- **Transfer limits per session (2026-11-15, Opus orchestrating, Opus fix agent):** found by M5.10b: since M5.10a PdMount's own limits were per tree. On the real account the SDK's queues (one client for all trees) already capped transfers at 5 blocks per session; PdMount's priorities, pacing and the fake were per tree. `pdmount_core::limits::SessionLimits` (`EngineOptions::limits`): one set of download slots (`CacheOptions::downloads`), one upload permit pool beside each tree's own, and one background `Gate` (D027) for the session, so a user's request in any tree holds back every tree's background work. Journal metadata steps stay per tree. Noted as built in D110 and DESIGN §4.4, §5.3, §6.4. The combined full CI on M5.12 and M5.10b failed only in x12 (B's kernel entry for the trashed marker lingers a moment after `status` changed; the check now waits up to 5 s, `99b2d8d`; x12 passed alone three times).

- **M5.10b (2026-11-15, Opus orchestrating, Opus agent in a worktree):** `pdmount_core::scan::ScanGuard`, one per session (`EngineOptions::scan`); opens counted in the engine: 10 different files within 5 s begin a scan; reads through a handle opened during a scan, for its first 8 MiB, are scan reads: one download at a time over the session, 100 ms apart, none while a user's request is in flight, at most 20 s of waiting, no readahead, `Priority::Scan`; scan blocks at most 10 % of the cap; `[scan]` keys. M4 benchmarks passed (git ratio 1.49, read 1054 MB/s). The fake scenarios got `scan.interval = 10ms` in `lib.sh` (`SCAN_INTERVAL`): with 100 ms r1 fresh took 134 s instead of 33 s on the latency-free fake, with 10 ms 48 s. Merge: D111/D112 both added after D110 (kept both), `bulk_read.rs` given M5.12's `MountTree::place`. Found: D033's download limit is per tree since M5.10a; fix agent started.

- **M5.12 (2026-11-15, Opus orchestrating, Opus agent in a worktree):** `SharedWithMe` trait (`pdmount-backend/src/shared.rs`) for Proton (`get_shared_with_me` pages, `get_share` per share for creator and time, roots by `get_nodes_uncached`) and the fake; the core stream watched by `Pollers::watch_core` while a Shared mount is up, `DriveShareRefresh` re-reads the listing; one engine tree per share (gate closed) on its owner's volume poller, at most 32 shares, one `shared` root per profile; D107 names per folder of the listing, single shared files in a virtual `Shared files` folder (`ShareTree`); `mount_dynamic`/`TreeSet` with never-reused slots, so trees come and go in a live mount with stable inodes; a share goes on the listing or its root's first "not found", its open files get EIO and its state is deleted. Scenario x15. The split's full CI failed only in x2 (the daemon's log target moved to `pdmount::daemon::run`; fixed in `7e81dd9`). Real-account check of M5.12 still to do.

- **Module split (2026-11-15, Opus orchestrating, Sonnet agent in a worktree):** no behaviour change, agreed by the user to keep agents' reads small: `pdmount-fuse` gets `router.rs`, `mount.rs`, `convert.rs`; `daemon.rs` becomes `daemon/` (`launch`, `run`, `backend`, `handler`, `stop`, `client`, `process`, `reset`); `impl Engine` spread over `engine/` (`open`, `accessors`, `background`, `shutdown`, `cache_glue`, `namespace`, `io`, `listing`, `staging`, `access`, `ignore`, `inos`, `prefetch`); `cache.rs` becomes `cache/` (`layout`, `read`, `ram`, `disk`, `budget`, `block_cache`, `tests`). Each root file has a module map. Test counts unchanged (580 and 584 with the fake backend). The combined full CI on M5.10a (`8cc304d`) passed before the merge.

- **M5.10a, cache part (2026-11-15, Opus orchestrating, Opus agent in a worktree):** `pdmount_core::cache::DiskBudget`, one per profile, joined by every tree's `BlockCache` (`CacheOptions::shared`, `SharedCap { budget, keeps_half }`); shares: My Files `cap / 2`, the further trees split the rest, any tree may use free room; above 90 % of the cap the grown cache evicts its own blocks if over its share, then the caches furthest over their shares down to their shares (`evict_to` with a floor), then the grown one, to 80 %; one enforcement at a time (`enforcing` before any index lock). `status` and `cache stats` add a `Cache cap:` line with further trees; tree lines show their cache. Full CI on the second part (`31cf276`) passed; the cache commit was fast-forwarded on top.

- **M5.10a, second part (2026-11-15, Opus orchestrating, Opus agent):** per-mount states in `roots.rs` (not mounted, mounting, mounted, unmounting, failed) behind a short `parking_lot` lock, so `status` never waits; one 600 s drain deadline for all trees of an unmount, the client waits 660 s; `unmount --force` detaches at once; the roots mount in the background after the readiness report and, after a keyring wait, once the keyring answers (`Roots::set_session`, `keywait::try_finish`); an outside unmount is noticed by a 1 s watch and at each command; config `read_only` always holds. New scenario x14 (live only), x13 extended (roots wait for the keyring). The user accepted D110 with a profile-wide `cache.max_bytes` (My Files keeps half; built in M5.10a's cache part) and the mount after a keyring wait; skipped M5.11 for now; split M5.14 (M5.14a shares, M5.14b Computers); shared a folder from their account with the test account as editor and amended D028 for writes under `pdmount-test/` in it; asked for a pipelined run (next task during the CI, combined CI, one-by-one CI on failure). Known gap: double polling of My Files' volume after a keyring wait.

- **M5.10a, first part (2026-11-14/15, Opus orchestrating, Opus agent):** the tree shape of M5.10 without the bulk-read guard, D110 (proposed): `ProtonBackend::tree`/`FakeBackend::tree` share one session; an engine per tree with state under `trees/<key>/` (BLAKE3 of volume and root), shared `Health`, a runtime write gate (`EngineOptions::write_gate`, `Engine::set_write_gate`, checked in `ensure_writable`); `Router` in `pdmount-fuse` (`(i + 1) << 48 | n`, top level 0555 and EROFS, EXDEV between trees, none for one tree); `pdmount_core::poller` (one `Poller` per volume, per-tree cursors with a refresh on mismatch or partial failure, D107 intervals via `Cadence::touch`, `ShareListener` hook); `[[roots]]` (`computers`/`shared`/`photos` refused until M5.11–M5.13, `kind = "test"` in fake builds); the fake's volumes, shares and roles and `pdmount fake root`; `reset` covers `trees/`. The agent reached a large context; the user narrowed it (the per-mount commands to a fresh agent, their draft kept) and agreed a no-behaviour-change module split after M5.10a and code maps in briefs. CI and scenarios ran after a system reboot: quick CI, fake `r1 g1 ops svc x12` and the full CI green. Review of the per-mount draft found three issues, listed in `TODO.md` for the second part.

- **D102: an attach before the daemon, the service's bus for commands (2026-11-14, Opus orchestrating, Opus agent):** the user's M5.16 check found `doctor` failing on the keyring (its own desktop bus has only a never-answering activatable gnome-keyring) and no attach after a login (i3's `session attach` ran before the service's daemon). D102 amended (user): the client `attach` saves the attach file when no daemon answers (`keywait::save_for_next_start`, not when the desktop's bus is the service's), sends `AttachBus` once more after writing, and the daemon re-reads the file after `control::serve` (`restore_late_attach`); a process without an attached bus chooses the keyring's bus between its own and `$XDG_RUNTIME_DIR/bus` (`bus::choose_without_attach`, `keyring_buses`, `Choice::Service`; all keyring calls through `credentials::call`; the service's bus via the keyring helper). Tests: bus unit tests with private buses (gnome-keyring on B, never-answering activation on A), x13 step, `keyring-d024.sh` o4. At the user's request the real issue was tested before CI: after a new login the start took the saved attach and `doctor` was ok; that login had gnome-keyring on the desktop's bus. An agent's `cargo clean -p pdmount` (an incremental-compilation ICE) emptied the build cache.

- **M5.16, test isolation (2026-11-14, Opus orchestrating, Sonnet agent):** M5.16 by a Sonnet agent: `bus::session_address`/`own_state_blocking`/`describe_names`/`activation_command`, D101's gate in `credentials::on_own_bus` (none: unavailable at once; activatable: "D-Bus is starting the Secret Service", a failure names the activation command; capped at 6 s), `attached_bus` in the `status` reply, `doctor`'s `desktop bus` line and extended keyring line; `keyring-d024.sh` cases o1–o3. D100 and D101 amended as built (user). Two full CI runs failed in the fake scenarios because `pdmount reset` without a mountpoint looked at `~/ProtonDrive`, where the orchestrator had mounted the real `<test account>` drive (for the user's bundle hook): every `reset` refused "is mounted" (also the cause of the earlier single x12 failure). `lib.sh`'s `fake_config` now writes each test profile's mountpoint; x13's own call gets it too. The orchestrator once unmounted the real drive by sourcing `lib.sh` before setting `BACKEND=fake`, and remounted it.

- **Finding 5, D109 (2026-11-14, Opus orchestrating, Opus agents):** read-only investigation with OpenRC 0.63.3's source and a sandbox user-service tree: `supervise-daemon --start` waits for the readiness newline without a timeout; a daemon that exits first fails the start (service stopped) while the forked supervisor respawns it regardless of exit code; a respawn that succeeds runs outside OpenRC's state (stop says "already stopped", the logout skips it); a respawned daemon gets its log as fd 3, so the readiness newline overwrote the log's first byte. D109 (user): the script's `start()` stops the supervisor after a failed `default_start` unless a supervisor ran before (a stray: `status`/`doctor` warn with the stop command); failures before readiness under `--service` exit 78 (`supervise::failure_exit`), the systemd unit has `RestartPreventExitStatus=78`; `notify_fd_ready` writes only to a FIFO. Sandbox OpenRC integration test (skips without OpenRC), `svc.sh` extended. Full CI: every step passed but x12 once (`reset` right after `unmount` still saw the daemon; 3 of 3 alone passed; it ran while the orchestrator was mounting a real drive on the same machine). Found meanwhile: the CI clean-up ran `pd unmount` without a mountpoint, which falls back to `~/ProtonDrive` and unmounted the agent user's real mount; it now names `$MNT`/`$MNT2`.

- **Finding 8 fixed (2026-11-14, Opus orchestrating, Opus agent):** D106 amended (user). `Credentials::save_changed` skips a write when the resumed tokens equal the loaded ones; `LoggedIn.unsaved` carries a failed write to `Auth` (`Unsaved`, one WARN per streak, INFO when saved), whose saves probe `keyring_state` first while unsaved (allow mode also writes when unavailable); `status` prints `Tokens: not yet saved to the keyring (…)`, also via `StatusReply.tokens_unsaved`; `with_keyring_timeout` no longer latches on writes; `checked_write`/`is_no_reply` read back after a `NoReply` and write once more. Callers without a daemon (`status`, `login`, `trash empty`, probes) go on with the session. `keyring-d024.sh` case `w1` (SIGSTOP of gnome-keyring for 3 s during a save) passes via the write-again path; the read-back path is unit-tested only. Full CI green over D108 and this fix.

- **D108, finding 8 investigated (2026-11-14, Opus orchestrating, Opus agents):** D108 (user): `login` on a daemon that is not in `needs_login` replies "already signed in as <account>" (`daemon::sign_in_wanted`), without a daemon it resumes the stored session first (`status::login_check`; rejected → web sign-in, other errors → exit 1 with a pointer to `--force`); `login --force` (`Request::Login { force }`, `#[serde(default)]`) signs in anew; `auth::SignInReason` words the notification "sign-in link ready" for a requested sign-in, "sign in needed" for a rejected session. E2 checks it on the fake. Finding 8, read-only investigation: the start's failed write was `resume`'s unconditional `persist` after a verified session; the failure dropped the session and showed `needs_login`; a failed save while running latches `UNAVAILABLE`; `dbus-secret-service` 4.1.0's 2000 ms per call is a constant; NoReply is a client-side timeout, so the write most likely completed. The user approved the fix (skip unchanged writes, a failed write after a verified session does not fail the start or latch, read back and retry once after NoReply, a repro case pausing gnome-keyring) as a D106 amendment.

- **Restart check; findings 8, 9 (2026-11-14, Opus):** the user's check on Gentoo at `dcf79a4`: after an attach and a service restart, the new daemon took the saved bus and display (log line, `Bus:` line, file mode 0600). At that start a keyring write failed with `NoReply` after about 2 s (the fixed 2000 ms of `dbus-secret-service` 4.1.0), the daemon mounted and waited, and its 60 s timer brought it online. Then `pdmount login`, advised by the orchestrator, started a new web sign-in on the online daemon; the user completed it (`signed in again`). Recorded as findings 8 and 9 in TODO.

- **The attach survives a restart (2026-11-13, Opus orchestrating, Opus agent):** D102 amended (approved by the user): an attach that keeps an address saves it with the checked display in `$XDG_RUNTIME_DIR/pdmount/<profile>.attach` (0600, temp file and rename via `credentials::write_private_file`); the file goes when an attach finds the own bus and at every drop of the kept address (`forget`/`detach`, under the `ATTACHED` lock); `keywait::restore_saved_attach` at the start of `run_foreground`, before the first keyring call, reads it (`O_NOFOLLOW|O_NONBLOCK`, fstat: regular, own uid, ≤ 16 KiB), checks it like an attach and applies it without a keyring retry, or removes it and logs why. Unit tests in `bus::tests` (a `GLOBAL` mutex for the process-wide state), X13 extended (restart reuses the saved bus, a dead bus's file is removed, the C layout starts with the file removed; the keyring notifications are counted by text, 3 in the B part). For the user: reinstall, attach, restart the service, `status` keeps the `Bus:` line.

- **M5.17 done (2026-11-13, Opus):** third Gentoo check at `1a56c1d`: the OpenRC bus's `DISPLAY` blanked, the keyring locked, the service restarted; `session attach` set `DISPLAY` and `XAUTHORITY` on the daemon's own bus and gnome-keyring's dialog appeared; an unlock brought the mount online 7 s after the attach, a cancel left it waiting. The user found it as expected; M5.17 ticked. Open: the attach is lost at a service restart or respawn.

- **M5.17 Gentoo check, second round (2026-11-13, Opus orchestrating, Opus agent):** the user reinstalled the release build at `eba5175`; a manual `session attach` reported the keyring on the daemon's own bus and notifications on the desktop's, as the `status` `Bus:` line did. B2 (lock `collection/login` on the OpenRC bus, restart the service, attach): no dialog, mounted with `needs login`, one start, no respawn. Two problems: no "keyring needed" notification (at start, before the attach, `notify::deliverable` accepted the notification name as activatable on the daemon's own bus, the send failed there, and `notify_once` counted it as sent), and `pdmount login` failed with "unlock prompt was dismissed" (gnome-keyring activates `gcr-prompter` on the OpenRC bus, whose activation environment has no `DISPLAY`). `dbus-update-activation-environment DISPLAY XAUTHORITY` against that bus made the dialog appear; online 6 s after the unlock. D102 amended (approved by the user): `notify_once` uses `desktop_sent` and counts only a successful send (orchestrator); `session attach` sends `DISPLAY`, `XAUTHORITY`, `WAYLAND_DISPLAY`, and the daemon, when the buses differ and the keyring or notifications go to its own bus, sets the checked values with `UpdateActivationEnvironment` before the keyring retry (Opus agent: `bus::checked_display`, `display_for_own_bus`, `update_activation_environment`, a private `dbus-daemon` unit test with an activated probe, X13 extended). Found and not yet decided: a service restart drops the attach until the next login.

- **M5.17 Gentoo check, first round; flaky tests (2026-11-13, Opus orchestrating):** the user's check on Gentoo with i3: USB in Thunar works without the `~/.xprofile` snippet. The service went online from the keyring at a start: the gnome-keyring that PAM unlocked (`--daemonize --login`) owns `org.freedesktop.secrets` on the OpenRC user bus, while the desktop's `dbus-launch` bus has none (a `ReadAlias` there gets no reply). i3 runs no XDG autostart, so the attach entry never ran; a manual `session attach` then sent every keyring call to the desktop bus. Fix by an Opus agent (`eba5175`, D102 amended with the user's approval): per service, the attached bus if the name is owned there, else the own bus if owned, else activatable in the same order (`bus::choose`, 30 s cache, the own-user check kept); `status` shows a `Bus:` line; `service install`/`service` print the i3/sway `exec` line. Flaky tests: the exec race in `fake_daemon` (Sonnet agent, `eda2a1e`), "Text file busy" for stub scripts (`test_support::write_executable`) and a broken pipe hiding a helper's missing answer (`0d1e55e`). Full CI green at `eba5175`. The user's next steps: reinstall from `target/release`, `service install`, the i3 line, log in again, `status` shows `Bus: … keyring: the daemon's own bus, notifications: the desktop's bus`, B2 by locking `/org/freedesktop/secrets/collection/login` on `$XDG_RUNTIME_DIR/bus` and restarting the service.

- **M5.17, M5.9, D106, D107 (2026-11-13, Opus orchestrating):** M5.17 by an Opus agent (`session attach`, `AttachBus`, `keyring-helper` child over stdin/stdout, `notify-send` with the kept address, `keywait.rs`: a daemon whose keyring does not answer mounts at once in `needs_login` with a stand-in backend and a locked disk cache, D106). A read-only Opus review found 9 issues (systemd 90 s start vs 120 s keyring read: respawn loop; a new cache key under the live mount; another local user taking over a freed bus address; endless 60 s retries on API errors; exit delayed by a blocked keyring call; four Low); an Opus fix agent fixed all (`55c2575`: start probe and 30 s cap under `--service`, `caches_open` never makes a key, `SO_PEERCRED` via zbus on every use of the kept address, `keywait::Wait` classes with back-off ≥ `Retry-After`, `shutdown_timeout(2 s)`). D106 and the D102 bullet accepted by the user. Full CI at `fa9fc6f`: scenarios all pass; one flaky unit test (fix agent). The full CI before the fixes failed m7 from state left by the earlier failed run (Known gaps). Gentoo check for the user: reinstall the service (`pdmount service install`, the attach entry appears, `pdmount service` shows "desktop bus: handed over at each login"), log out and in (USB in Thunar works; `status` active with the keyring; log line "attached the desktop's session bus"), a notification from the service, B2 again (lock, restart the service, cancel: stays mounted, no respawn, `status` says it waits; unlock or `pdmount login`: online within about a minute), on Debian `pdmount session attach` says same bus. M5.9: probe `probe_roots.rs` by an Opus agent (snapshot), watch run by the orchestrator with the user (900 s, 198 SDK calls, no 429): new share, role change and revocation come on the core stream (`DriveShareRefresh` action 2), files under a share on the owner's volume, only share roots carry a role, Photos its own volume, thumbnails WebP 512/1920 px; the official client's `EventScheduler` polls other volumes every 10 min (30 s foreground). D107 (user): 10 min / 30 s, owner suffix on clashing share names, 512 px thumbnail as PNG. The snapshot and watch logs stay in the session's scratchpad (not in the repository).

- **M5.6 findings 1–4, 7 (2026-11-13, Opus orchestrating, Sonnet agents):** three agents in worktrees, cherry-picked onto `worktree-M5`, one commit per finding. 1: `resume.rs` `not_uploaded` and `flush.rs` `entries` agree in number; scenario greps x1–x4, x11, x12 adjusted. 2: `Flusher::spent` (a stop whose earlier grace is gone) logs "no grace left: it was used at PrepareForShutdown" instead of a second "the grace ran out"; unit tests only, no scenario for the sequence. 3: schema 4 `queued(ino, queued_at_ms)`; `Entry::carried` (clamped 0..365 days) plus the monotonic time gives the shown age; `dirty_since` stays an `Instant` for `max_dirty_age`; D105 (the user chose it over a ctime approximation and accepted it); the lock-order docs note that queueing a store write is below all locks. 4: the fake stores `proton-root.json` on an online start and starts `offline` or `needs_login` from it (`FakeClient::known_account`); E2 gained offline and unauthorized restarts; the A9 note in m5.md updated. 7: `credentials::read_would_prompt` before `status` resumes the session without a daemon; `Session: unknown (keyring locked …)`; `keyring-d024.sh` cases p0, s1c; D104 proposed. Conflicts on cherry-pick: DESIGN's `status` row and the decision index (unions). Full CI at `5ecb4ea`: all steps passed except `scenarios, live`, where m7 missed the 40 s visibility SLO once (b2a); m7 passed alone on rerun. Agent worktrees removed.

- **`~/.xprofile` fix withdrawn, D102 (2026-11-13, Opus):** the user reported that the M5.6 snippet moving the desktop onto the OpenRC user bus broke USB mounting (Thunar: "not permitted"; most likely gvfs's D-Bus-activated UDisks2 volume monitor ran outside the elogind session and polkit refused it) and reverted it. The user guide now warns against it and names `--allow-file-secrets` as the workaround; m5.md's Gentoo results say the steps ran with the snippet. The user chose the hand-over: D102 (proposed) and M5.17 (`[full]`, with finding 6): `service install` adds an attach autostart entry, `session attach` sends the desktop's bus address over the control socket, the daemon runs `notify-send` and a `keyring-helper` child with it. D100 amended to point to D102; DESIGN §14.2, §14.4 updated. Open in M5.17: the cache key while the keyring is out of reach at start. Docs only, no code. Then the user confirmed D026's status line and accepted D092–D096 and D100–D102.

- **M5.6 prep (2026-11-12, Sonnet agent, merged by Opus):** `service install --backend fake:<dir>` in `fake-backend` builds only (hidden and rejected in release builds); stored as `pdmount_mount_args` (OpenRC `conf.d`, backslash-escaped for supervise-daemon's split and `eval`) or `Environment=PDMOUNT_MOUNT_ARGS` (systemd drop-in), passed to `mount` as one word `--backend=fake:<dir>`; the script and template reference the variable for every install (goldens updated); a path with a quote, backslash or control character is refused; `pdmount service` shows the backend. D094 amended. Not run through a real systemd: the checklist's fake directory has no spaces.

- **D099 amended (2026-11-12, Opus):** the user added a Fable security review to the pre-M6 work: M6.0.3 (Opus orchestrates, area reviewers and verifier on Fable, as M4.0.1) covers M5 so far (services, supervisor, flush, logind/zbus, marker), the release pipeline (cargo-dist, workflows) and the rebased fork with upstream's 0.4.0→0.5.1 changes where PdMount uses them; M6.0.4 fixes every High/Critical finding plus the parity findings the user picks; M6.1 depends on M6.0.4.

- **M5.6 checklist (2026-11-12, Opus):** written in `docs/plans/m5.md`, "Running M5.6": build and install on both systems (Debian from a clone of local `master`), profile `m56` on a fake drive on disk with 0.5 MB/s up, service install with the elogind drop-in (Gentoo) and `systemd-analyze --user verify` (Debian), steps A1–A10 (readiness, crash restart, `unmount` refusal and `--force`, logout empty/with queue, reboot with queue and beyond the grace, offline at logout, root `poweroff`), part B on the real account (reboot with a queue, locked keyring at start). A gap found while writing it: units could not run on a fake drive, so a Sonnet agent adds `service install --backend fake:<dir>` in test builds.

- **DESIGN.md drift fixed (2026-11-12, Sonnet agent, merged by Opus):** found by the system design overview (a local, untracked HTML under `target/system-design/`). §3.1 workspace tree lists the real modules (flat files in `pdmount-core`, `engine/` and `store/`, the M5 modules, `scripts/bench/`, no `benches/`); §9.5 is the one description of kernel invalidation (`Effects::finish` → `Engine::apply_changes` → mpsc → `notify_loop` on the `pdmount-notify` thread), with §3.3, §3.4, §4.3, §4.4, §5.1 and §16's M1 row pointing to it; §3.2 `Backend` gains `upload_block_size()` and `revisions()`; module docs of `engine.rs`, `lib.rs`, `events.rs` follow D034/D027. `cargo doc -p pdmount-core` has 5 old warnings (private links), untouched.

- **D099 planned (2026-11-12, Opus):** at the user's request, before M6: M6.0.1 rebases the SDK fork onto upstream `v0.5.1` (per-patch keep/drop, `base/0.5.1`, integration branch `pdmount-0.5`, pin moved after the full CI and a short real-account check with consent; the fork's push needs the user), M6.0.2 a read-only parity report against the newest official SDK tag (`js/v0.23.0` when planned) in `docs/sdk-parity.md`, M6.0.3 the fixes the user picks. DESIGN §16's M7 row keeps the upstream PRs and the crypto migration.

- **M5.15 (2026-11-12, Sonnet agent, committed and merged by Opus):** cargo-dist 0.32.0 (`dist-workspace.toml`, generated `release.yml` left unedited, actions pinned by major tag) builds `pdmount-x86_64-unknown-linux-gnu.tar.gz` (about 18 MB: binary, LICENSE, README, user guide, THIRD-PARTY-LICENSES.html) with SHA-256 on a `v*` tag, on ubuntu-22.04; version 0.5.0; `[profile.dist]` thin LTO, `strip = "debuginfo"` (keeps the symbol table for backtraces). cargo-about 0.9.3 writes the committed licence file; the template covers the Go runtime, SQLCipher, SQLite and OpenSSL. `ci.yml`: quick CI on push and PR (also checks the licence file is current), full CI on demand and weekly; actions pinned by SHA, read-only. Local check: `dist plan`, a local `dist build`, `sha256sum -c`, `--version` 0.5.0. The agent stopped before committing when plan mode came on; the orchestrator committed it. Not done: the GitHub-side checks (TODO). Optional later: `github-attestations`.

- **D098 (2026-11-12, Opus):** at the user's request after the M5 agent session: `scripts/ci.sh` runs every step and ends with a PASS/FAIL/SKIP summary (`--fail-fast` to stop early; scenarios and `kill9` are skipped when the fake-backend build fails), and picks `/dev/shm/pdmount-ci-<cksum of the checkout path>` with an `flock` unless `SCENARIO_ROOT` is set. Tested with stubbed `cargo` and scenario scripts in a scratch worktree (failures reported, fail-fast, skips, lock refuses a second run). New `docs/multi-task-runs.md`: the procedure for requests covering several plan tasks; AGENTS.md points to it. M5.15 (Sonnet agent) merged after it.

- **M5.15 planned (2026-11-12, Opus):** the user asked for a one-command `.tar.gz` of the release build with cargo-dist and for GitHub CI. D097 accepted by the user (supersedes D089's "no Actions"): cargo-dist builds `pdmount-x86_64-unknown-linux-gnu.tar.gz` plus SHA-256 only on GitHub on a `v*` tag; `ci.yml` runs the quick CI on pushes and PRs, the full one on demand and weekly; version 0.5.0 for M5 and a tag `v0.<milestone>.0` at every milestone push; cargo-dist and cargo-about may be installed locally. Spec in `docs/plans/m5.md`, M5.15. Also: the eight agent worktrees and their branches were removed (all merged); the M5.2 agent's stale task was stopped.

- **M5 agent session (2026-11-12, Opus orchestrating):** the user asked for the remaining M5 tasks by agents per the plan's Model column, merged with CI. Done: M5.3, M5.4, M5.5 (Sonnet), M5.1, M5.7 (Opus), M5.2 (Sonnet), each one commit; a test-only fix of two flaky mounted tests (latency samples land after the reply). A cross-task review (Opus) found: a second signal still waited for running steps until the deadline (Medium); systemd's `ExecStopPost=-fusermount3 -uz` detached a hand-started daemon's live mount after a failed start (Medium); the `unmount --force` note was wrong on systemd; a marker written near the deadline was not trashed when the flush then finished; `notify-send` waited without a limit; a failed marker fetch re-announced it after a restart. All fixed in two commits `M5 review: …` (`unmount --if-stale`; `install` does not start over a hand-started daemon; a second signal hurries the stop to a commit in about 50 ms; D092–D094, D096 amended). Full CI passed on M5.3 alone and on the scenario block of M5.1/M5.4/M5.5; the final full run is recorded in TODO. Not done: M5.6 (user), M5.9–M5.14 (need the user's share, device and photo), M5.8.

- **M5.7 (2026-11-12, Opus agent, merged by Opus):** `crates/pdmount-core/src/engine/marker.rs`, per engine and tree. With `sync.pending_marker` (default off), a flush whose barrier still moves at deadline − 10 s writes `<root>/.pdmount/<device id>.pending` through the backend (JSON v1: device, time, entries, bytes; no names) and keeps flushing; trashed at any empty queue (same run or the next). Reader always on: lists `.pdmount` after event passes, reads other devices' canonical markers with bounds (4 KiB, one block, typed JSON, cleaned 64-char name); `status` shows `Incoming:`, one notification per marker revision (`meta.incoming_notified`), none after 7 days. `.pdmount` is EROFS in the mount, the name reserved in the root. Scenario x12 (two daemons on one fake drive). D096 proposed. For M5.14: `flush.rs` still drives one engine; the 10 s point and `pending_marker` must become per root. A real-account run needs the user's exception to D028.

- **M5.2 (2026-11-12, Sonnet agent, merged by Opus):** `crates/pdmount/src/resume.rs`: the queue captured right after `Engine::open`; any non-empty queue gets a WARN (clean stop and crash alike); unparked entries also get "PdMount: N changes from the last session are still uploading" and, only if that notification went out (`notify::desktop_sent`), a later "uploaded" (or "K of N uploaded, M need attention" when some were parked). Parked-only queues get the WARN only (D095, proposed). Nothing is forced. Scenario x4 (clean stop, empty queue, `kill -9`, failing notifier); the `notify-send` stub fails while `$X11_NOTIFY_FAIL` exists; x11 now counts only its own "before shutdown" lines. No scenario for the parked-only case.

- **M5.1 (2026-11-12, Opus agent, merged by Opus):** `flush.rs`: the first SIGTERM/SIGINT/SIGHUP runs `syncfs` (5 s cap), takes a barrier of the unparked entries (`Engine::flush_barrier`, `flush_to`, `shutdown_by`), forces them without the debounce but keeps back-offs (429), and waits until done, offline/`needs_login`, or the grace (default now 90 s); one deadline covers the flush and D062's wait; a second signal ends the wait. `logind.rs` (zbus 5.19, tokio, no default features; review in `docs/security/threat-model.md`, "Dependencies"): delay lock after mount, PrepareForShutdown only from logind's owner; `true` flushes, notifies "uploading N changes before shutdown", releases the lock, stays mounted; `false` re-locks. D092 proposed; D026's status line changed: SIGHUP now stops the daemon (D075 lists it), user to confirm. Scenarios x1 (mmap page reaches the upload only via `syncfs`), x2, x3, x11 (private `dbus-daemon`, `pdmount fake logind` stub, `notify-send` stub in `tests/scenarios/stubs/`); fake daemons get a non-existent system bus (`SCENARIO_SYSTEM_BUS`). Merge with M5.3–M5.5 resolved in DESIGN §14.4, decisions, ci.sh, run-all.sh, daemon.rs. A cache unit test (`the_sweep_removes_orphan_files_and_dangling_rows`) failed once under parallel load, passed 5 reruns (Known gaps).

- **M5.5 (2026-11-12, Sonnet agent, merged by Opus):** template `pdmount@.service` (`Type=notify`, `Restart=on-failure`, `After=dbus.socket dbus.service`, `%i`) plus per-profile drop-in `pdmount@<profile>.service.d/pdmount.conf` (`PDMOUNT_SECRETS`, `TimeoutStopSec=<grace+30>`, `ExecStopPost=-fusermount3 -uz <mnt>`); `enable --now`; uninstall `disable --now`, removes links, drop-in, the template with the last profile, `daemon-reload`. `doctor` warns on a stale drop-in and when grace + 30 s exceeds `user@.service`'s `TimeoutStopSec` (120 s assumed when unset). `systemd-analyze verify` was not run (no systemd here): M5.6.

- **M5.4 (2026-11-12, Sonnet agent, merged by Opus):** `crates/pdmount/src/service.rs`: `pdmount service [install|uninstall] [--manager openrc|systemd]`, state without an argument. OpenRC: shared script `rc/init.d/pdmount`, link `pdmount.<profile>`, per-profile `rc/conf.d/pdmount.<profile>` (secret flag, `retry=TERM/<grace+30>/KILL/5`, output to the profile's log); `rc-update --user add` and `rc-service --user start`. `install` prints the elogind drop-in (`InhibitDelayMaxSec=<grace>`), never writes `/etc`; `doctor` reads elogind's layered config and the stop timeout. Install starts the service; refuses over autostart or the other manager (D094, proposed). Gap: under OpenRC the log file is not rotated. Goldens in `crates/pdmount/tests/golden/`; integration tests with stub `rc-update`/`rc-service`/`systemctl` in `crates/pdmount/tests/service.rs`.

- **M5.3 (2026-11-12, Sonnet agent, merged by Opus):** `supervise.rs`: `NOTIFY_SOCKET` `READY=1` (path or abstract) and `--notify-fd <n>` after the mount answers; `--clear-stale` detaches a dead `fuse.pdmount` mount only when no daemon of the profile answers or runs; `--service openrc|systemd` is recorded in the pid file, and a plain `unmount` then refuses with the stop command (OpenRC restarts after exit 0), `--force` still works and says so (D093, proposed). `autostart enable` refuses while a user service is installed, `doctor` warns on both; `refuse_service_over_autostart` waits for M5.4. Gaps: the systemd "installed" check sees only links in `*.wants`; an external `fusermount3 -u` makes the daemon exit 0 and OpenRC restarts it. Scenario `svc` in the quick CI's live set.

- **D091 (2026-11-12, Opus):** the user raised `InhibitDelayMaxSec` to 180 s on Gentoo and ran `loginctl reboot` with the probe holding a delay lock: 120 s with nothing stopped (network, NetworkManager, session bus, desktop up), and the shutdown went on when the probe released the lock, before the limit (next kernel up 46.6 s after the release). The user accepted D091 with the notification: the flush starts at PrepareForShutdown under a delay lock; root raises the limit on OpenRC (`service install` prints it, `doctor` checks); systemd unit `After=dbus.service`; `zbus` moves to M5.1. DESIGN §14.4 and X11, `docs/plans/m5.md` M5.1 and M5.4/M5.5, `docs/plans/m6.md` M6.1 updated. M5.0 ticked.

- **M5.0 results (2026-11-12, Opus; committed):** the user ran the probe on Gentoo (two series) and Debian; results and answers in `docs/plans/m5.md`, "Results: Gentoo" and "Results: Debian". Gentoo: logout gives the full time; shutdown kills user services about 16 s after SIGTERM; `loginctl reboot` honours a delay lock (5 s). Debian: no stop at logout (the session stayed in logind); shutdown about 120 s, inferred cap of `user@.service`; session bus gone at once. Probe fixes: `summary` collapsed no ticks; a TCP time from a killed `date`. A mounted test failed once in CI (Known gaps). Next: verify `InhibitDelayMaxSec` raised on Gentoo, then a decision amending D075.

- **M5.0 probe (2026-11-09, Opus; not committed):** `scripts/repro/session-end-probe.sh`: `install openrc|systemd [--inhibit] [--no-enable]`, `uninstall`, `summary`, `log`, `run`. It logs the start (init system, parent, logind's `InhibitDelayMaxUSec` and `UserStopDelayUSec`, active NetworkManager connections as type and system/user owner), a liveness stamp every 10 s, logind manager signals from `gdbus monitor --system`, and from the first TERM/HUP/INT or PrepareForShutdown(true) a check each second (DNS, TCP connect to `drive-api.proton.me:443`, default route, NM state, session bus and notification server, system and user manager state) for up to `PROBE_LINGER` (120 s). Every line is fsynced. A run killed without an end line is reported by the next start. `uninstall` touches a marker so the stop skips the linger. The OpenRC unit mirrors the planned one (supervise-daemon, `need dbus`, `retry=TERM/150/KILL/5`, respawn settings); the systemd unit uses `Restart=on-failure`, `TimeoutStopSec=150`. Tested in the sandbox only, with scratch XDG directories; shellcheck clean. Run checklist for the user: `docs/plans/m5.md`, "Running the probe".

- **Publication (2026-11-01, Opus; D089, D090):** the maintainer was told and replied; the user took that as the go-ahead and raised the logging problem again in a follow-up mail. The SDK fork was recreated and pushed: `pdmount`, 18 patch branches, `pin/*`, `base/0.4.0`; `main` is upstream's plus the user's README note. `base/0.4.0` was retagged because its tagger was an old identity. GitHub's fork network keeps a deleted fork's objects, so those stay fetchable by hash. Upstream is at 0.5.1; the patches stay on `base/0.4.0` (TODO.md, Next action).

- **Publication rework (2026-11-01, Opus; D089, D090, nothing pushed):** the user chose a public fork after a scan, the maintainer told first, and P16 unchanged. A Betterleaks v1.9.0 scan of this history and of the fork found test values only here, and hits in upstream's commits only there; the 44 commits on top of `base/0.4.0` are clean, so the fork's hashes stand. Exemptions are in `.betterleaks.toml` and `.betterleaksignore`. Full `scripts/ci.sh` on the new top commit.

- **GitHub (2026-11-01, Opus; D089, D090):** real fork of the SDK and MIT repo. The fork's history was rewritten with `git filter-branch`: 40 commits, patch branch trees unchanged, upstream hashes unchanged. PdMount's history was rewritten before publication; it has one commit per milestone, each a cleaned tree, and local locations moved to `.pdmount-local.env`. gitleaks was not used, as the sandbox refused running downloaded tools; the secret scan was a masked pattern scan. Rule for each push: full `scripts/ci.sh` first (D084).

- **Decision review (2026-11-01, Opus; on `master`):** M4 pushed to `master` (`1c0dbd4`) on the user's request. The user accepted D057, D062, D068, D070, D071, D072, D085 and D087. The user amended D085 (D088): `move_passphrases` and its tests and the `rusqlite` dependency of `crates/pdmount` are gone. Before clearing, `default` had its passphrase in `sdk-keys.db` and `second` had one in `sdk-secrets.db`; both had empty journals and staging tables, and `second` held 6 conflict records and one orphan staging file (test data). `logout` on both got HTTP 401 from `/auth/v4`, so neither session was ended on the server (cause not looked into); both directories under `~/.local/share/pdmount` and `~/.cache/pdmount` were deleted, logs kept. The user wiped their own mount's state too and logged `default` in again: its passphrase is in `sdk-keys.db`, none in `sdk-secrets.db`. `scripts/ci.sh` (full) passed on `bc03e80`.

- **M4 exit (2026-11-01, Opus; M4 ticked, not pushed):** the user chose to find the cause of the setattr miss rather than raise the limit. Temporary timing logs, not committed: commits of 2 ms or more ran inside a WAL `fdatasync` (272 of 275); a stand-alone SQLite test shows the stall only when that overlaps a `fdatasync` of another file; replies over 30 ms were the `TRUNCATE` checkpoint. D087: the two kinds of fsync take turns (`afb99df`). A false lead: 4120-byte appends do not stall, and an early SQLite test was void because identical `UPDATE`s write no WAL frames.
  - Full run on this code: `scripts/ci.sh`, matrix, pjdfstest, 10 000-case proptests, git 1.50, untar 11.36, read 1048 MB/s, gc 0.90 × cap passed; slo stopped at 4 quiet rounds of 15. The attempt before it did not count: CI stopped at `cargo fmt` on my new test, and its proptests found the zero-length write bug (M4.16.7, reproduced by a regression case first); its slo row passed 13 of 13.
  - slo at `afb99df`: attempt 1 stopped at 3 quiet rounds; attempt 2 passed 13 of 13 (4 rounds not counted), `setattr` p99 0.75 ms, `fsync` 32.7 ms. Attempts were capped at 3, retried on the quiet-round count only.
  - The toolchain line in `AGENTS.md` was stale (1.99 nightly): builds use 1.98.1 stable. The user installed rustup for the sandbox user with the `gentoo` default, for Miri in another session; the compiler stayed the same.

- **M4.16 fixes and final run (2026-10-31, Opus; M4 not ticked):** the user chose "Median, quiet disk" (D086: fsync limit 40 ms, median of 5 rounds, other limits stay) and "Five plus cheap Lows". Commits: `ec77a7c` C-1, R-11, R-13; `815a25a` C-2, R-10 (live corruption of the new staging file, reproduced by a test first: it grew from 1 to 4,194,315 bytes); `4c1916d` C-3; `3d22f06` C-4; `bebd5ee` C-5, R-7; `df3d38b` D086. C-3 and C-4 have no race test.
  - Final run at `df3d38b`, 13:53–16:00: `scripts/ci.sh`, matrix on the fake (`live remount crash fresh`), pjdfstest, 10 000-case proptests passed. git 1.50, untar 11.24, read 1049 MB/s, gc 0.90 × cap pass. **slo fails on setattr:** median p99 3.00 ms, limit 2; rounds 3.28, 3.00, 3.75, 1.51, 2.32. fsync median 30.7 ms passes. 5 of 5 rounds quiet.
  - Diagnosis (scratch copies of `ops.py`, not committed; the numbers are in `TODO.md`): the tail belongs to the first committing operation after an fsync with other clients' fsyncs running, not to setattr. What it waits on is not established. A simple append-during-`fdatasync` test on btrfs does not reproduce it.

- **Passphrase eviction fix (2026-10-31, Opus):** the M4.15 blocker, D085. `secret_cache.rs` keeps `account:passphrase:*` in `sdk-keys.db` (no cap) and moves existing ones when the caches open; `map_error` turns locked keys into `Unauthorized`; `status` reports it and `mount` comes up waiting for the sign-in (`known_root_for_login`). No fork change. Checked with `status` on profile `default`, read-only: "needs login, run `pdmount login`" instead of the error; the passphrase there was already gone, so the user signed in again (`<test account>`). After it the passphrase is in `sdk-keys.db` and none in `sdk-secrets.db`. The next mount drained the 12 parked trash steps in about 30 s; `pdmount-test/untar/` is gone; unmounted afterwards. A daemon sitting in `needs_login` while the login happens was not run on the real account: the login was done with no mount up. Full `scripts/ci.sh` passed.

- **M4.15 (2026-10-31, Opus; the user agreed in the session):** real account, `59a5b13`, P7 on (4 files, 5 blocks). Everything under `pdmount-test/`. No 429 in any run. Step 3 (optional matrix) not run.
  - G2 and G3 (`G3_COMMITS=200`) `live`: PASS, 82 s and 77 s to acknowledge, then about 10.5 min to drain. 1113 uploads, 3298 backend calls, `rate_limited` 0, nothing parked. `backend_upload_new` p50 1.96 s, p99 4.02 s.
  - Untar of the M4.3 tar (5000 files, 100 folders) into `pdmount-test/untar/`: acknowledged in 1.14 s, drained in 1675 s (27.9 min). 5000 uploads, 5250 backend calls, `rate_limited` 0, 0 429 lines in the log, `deadline_expired` 0, `hot_path_network_calls` 0. Steady about 3.0 uploads/s from start to end. p99: `upload_new` 3.11 s (p50 1.17 s, max 4.13 s), `create_folder` 348 ms, `get_nodes` 2.82 s, `poll_events` 398 ms, `storage_info` 634 ms.
  - Q7 answered: no 429 at this load. The rate is what 4 concurrent uploads at about 1.2 s each give, so this is no server limit; no default change proposed. The server content of the untar was not read back: the check is that all 5000 uploads were committed. 
  - **Bug found at the cleanup: the session lost its key passphrase.** `rm -rf` of the untar area parked 12 folder trash steps with "At least one active user key exists, but none could be unlocked", and `status` now fails the same way. `session.rs` `client_options` opens the secret cache with `open_file(.., Some(5_000))`, whose LRU drops the oldest 1250 entries when full. Each file adds an entry, and `account:passphrase:<key id>` is written only at login and read only when the cached user keys are gone, so it is the first to go; the database now holds 3927 entries and no passphrase. Only a new login restores it. The profile is unmounted; the 12 trash steps are pending and retry at the next mount, so `pdmount-test/untar/` is still on the server (`rate_limited` stayed 0, 5590 calls). The numbers above were taken before this and stand.

- **M4.14 (2026-10-31, Opus):** `docs/user-guide.md`; outputs in it come from a fake mount. Every `--help` checked against §14.2 and the guide. Fixes: `mount` lacked the `--browser`/`--no-browser` that §12.2 and §14.2 specify (added); missing help on `access`, `conflicts resolve`, `queue show`, `queue drop --yes`; D-numbers out of help; §11.5's example used an absolute path the CLI refuses; §14.3 listed the wrong commands as not using the socket. Quick CI only, not pushed.

- **M4.13 (2026-10-31, Opus):** `pdmount autostart [enable|disable]` (D059), a `doctor` line. The `Exec` value is quoted, then string-escaped: the Desktop Entry spec applies both, which the plan leaves out. The user made quick CI the default (D084); tasks that need the full run are marked in `TODO.md`. Quick CI only, not pushed.

- **M4.12 (2026-10-31, Opus):** operations. Journal `stop_starting`/`idle` and the grace in `Engine::shutdown` (D062), `EngineOptions::read_only` and `-o ro`, `fsync.remote_paths` compiled at open and in config validation, `rotate_log`, status lines (`Engine::last_poll`). New scenario `tests/scenarios/ops.sh`. The user accepted D061. Deviations in `TODO.md`.

- **M4.11 (2026-10-30, Opus):** queue tooling and `sync` (D061). `engine/queue.rs` has the views, `retry`, `park`, `drop`, `sync_path`;
  `Journal` gets user parks, a hold for `drop`, `sync_round`; steps recheck park and hold when they start; `blocked_on` is cleared
  when a plan moves on. New scenario `tests/scenarios/queue.sh`, in `scripts/ci.sh`. The user accepted D060. Deviations in `TODO.md`.

- **M4.10 (2026-10-30, Opus):** pins (D060). `engine/pins.rs` reconciles the pinned revisions from the tree and fetches
  what is missing, paced; `DiskIndex::pinned_revs`; `pin`, `unpin`, `pin list`, `status` line. Smoke test on a fake mount
  passed (12 MB file, checksum equal; survives `gc` and `wipe`; unpin frees it). Deviations in `TODO.md`.
  Benchmarks: read 1073 MB/s; slo against the base in `TODO.md` ("SLOs after M4.10"): no regression shown, not met reliably on either.

- **M4.9 (2026-10-30, Opus):** disk cache maintenance. Protections as a guard in `Staged` (`staging::Protections`), ordered
  index (`by_age`), RAM hits touch the disk entry at most once per second per block, pinned bytes apart, a once-per-mount
  orphan sweep, `cache stats/gc/wipe` with their control requests. Deviations in `TODO.md`.

- **M5–M7 planning (2026-10-30, Opus, worktree `M5_plus_planning`):** the user added two milestones ahead of the upstream work
  (D073): user services with flush at session end (D074, D075), further roots (D078; layout accepted as D079), and conflict
  notifications (D077). The user asked whether a flush can leave a marker for other devices; the user accepted that as D076, with real-account tests left on the fake (no D028 exception).
  Read-write for Computers and writable shares added as M5.14 (D080); the SDK sources confirmed that Photos is different (no folder
  listing, creation, move or revision upload in the official client), so it stays read-only.
  Browsing many images got a strategy (D081): folders in stages, stored thumbnails in the local cache, a bulk-read guard.
  Plans in `docs/plans/m5.md` and `m6.md`; scenarios X1–X10 in DESIGN §15.3. No code changed. DESIGN §5.4, Appendix B and the D064/D068/D072 entries were left alone for M4.8.
  OpenRC facts come from this machine; logout and shutdown behaviour on OpenRC and systemd is unverified (M5.0).
  After M4.8 reached `master`, it was merged in and the plans checked against §5.4/§5.4.1 and D072: M5.1's `syncfs` only matters with
  the option on, Photos needs D072's rule in its own `opendir`, and the writeback cache stays off further mounts (D082).
  The user then had the option removed altogether (D083, code and test switches; D082 rejected). `scripts/ci.sh` run on that commit.

- **M4.8 (2026-10-30, Opus):** writeback-cache experiment, step 3a, and the directory page cache. Results in
  `target/m4.8/` (not committed); decisions D064 (user: stays off), D068, D072.
  - **Wiring:** `kernel.writeback_cache` requests `FUSE_WRITEBACK_CACHE` with a WARN at mount; `KERNEL_WRITEBACK=1` in
    `lib.sh` and `m4.sh`, `PDMOUNT_TEST_WRITEBACK=1` in the mounted tests (all 6 pass both ways).
  - **Suite:** default 124 of 124, writeback 120 of 124 (A6, a real behaviour change, see D064), pjdfstest passes both ways,
    fsx 1 h with it on passes (small 50.5M, large 11.8M operations).
  - **Benchmarks (`m4.sh`, off / on):** git 1.48 / not run (22-run A/B: 2.72 against 2.53); untar 11.09 / 12.52; read
    1078 / 1079 MB/s; slo 10 of 13 / 12 of 13; repeats with `target/m4.8/slo-repeat`: default 10–12, writeback 12.
  - **Step 3a:** KILLPRIV_V2 took `getxattr` from 8819 to 5000 per untar, no measurable time gained (D068).
  - **Directory pages (D072):** git row from 3.10–3.47 to 1.48. A review of `opendir` found that a hash could stay valid
    while pages came from another handle's snapshot; fixed by forgetting it.
  - **My mistakes, corrected in session:** a frozen binary named `pdmount-m48` made `unmount --wait` return early, and I
    first blamed the kernel's mtime flush and a control-socket race, wrote one of them into DESIGN and patched
    `control.rs`. Both reverted; the first two matrices are `target/m4.8/invalid-suite-*`.
  - **Open:** setattr p99 on the current tree against base (TODO "SLOs after M4.8"), unexplained. The conflict hazard of dirty
    pages is from reading the kernel, not from a test.
- **M4.6.1–M4.6.4 (2026-10-29, Opus):** performance fixes from "M4.5 outcomes", one commit each (`182b07a`,
  `a0f30d6`, `0713d59`, and M4.6.4). Results in `target/m4.6/` (not committed); full numbers in the commit bodies.
  - **M4.6.1** (E2, E12): `prepare_cached` in `write_rows` and the cache index writes; `Store::after` waits in a
    waiter list the writer drains after each commit (no no-op write). CI and 10 000-case proptests pass. On the SSD
    the gain is within noise (untar A/B medians 1.22–1.65 s for every variant); on tmpfs untar 0.84 → 0.54 s,
    create p50 58 → 32–38 µs. Alternating untar rows: base 11.57 / 16.50, M4.6.1 11.62 / 10.93 (two earlier M4.6.1
    runs at 20–21× were disk noise). The daemon writes about 310 MiB per untar (WAL write amplification; Known gap).
  - **M4.6.2** (D067): no sidecar for staging without a base, written before the data file when there is one;
    startup lists data files; `sync` flushes a changed sidecar first. The specified parallel data/WAL flush was built
    and measured: fsync p99 23.6–32.1 ms, but create/mkdir/unlink/rename/setattr p99 4.7–7.0 ms against the 2 ms SLO
    (WAL fsync overlapping the staging fsync on btrfs stalls the writer). Kept sequential: fsync p50 15–19 ms, p99
    28.7–31.5 ms, namespace p99 0.62–0.83 ms (slo alone, 3 alternating rounds). The first A/B used the same binary
    for all runs ("Text file busy" on `cp` while the previous daemon exited); rerun with `cp --remove-destination`.
  - **D069 (in M4.6.2):** the 10 000-case `two_devices_and_an_app_converge` failed on a case that fails on `25f8118`
    too (16/20 replays): a clashed, never uploaded file unlinked, then a restart before the queued listing ran, left
    the app's node hidden for good. The relist queue is now kept in `meta` (`relist`) until each listing succeeds and
    requeued at start. Shrunk to 6 steps by a step-skipping replay (`REPLAY_SKIP`, removed again); now in
    `concurrent_regression_cases`. CI, crash-mode fake scenarios (31 PASS) and 10 000-case proptests pass.
  - **M4.6.3:** git row with 11 alternating pairs, index-rewrite note, daemon stats. Spread without a sync
    0.41–3.82; the local clone's writeback slowed the local side, so `sync -f` after it: 3.47 / 3.10 / 3.16
    (accepted). The row now fails steadily (limit 2.0). `git status` does not rewrite the mount's index (creates and
    unlinks `index.lock` per run); `stats --reset` resets latency only, so uploads are logged as a difference.
  - **M4.6.4** (E14): `download_block_into` writes into the caller's buffer through a `Cursor<&mut [u8]>` lent via a
    `tokio::sync::Mutex` (`authed`'s closure is `Fn`); a full buffer (`WriteZero`) or a claimed size above it is an
    integrity error; `fetch_block` sizes its buffer from the claimed size; `copy_block` removed. Backend tests and CI
    pass; the Proton read path is checked in M4.15.
  - Cleanup: a fake-scenarios daemon left mounted by the crash-mode run and a dead `/tmp/.tmp…/mnt` test mount were
    unmounted.

- **M4.5 (2026-10-29, Opus):** baseline measurement, profiling, triage. Outcomes, baseline table, experiments and the
  M4.6.1–M4.6.4 specs: `docs/plans/m4.md`, "M4.5 outcomes".
  - Baseline at `7197651`, `scripts/bench/m4.sh` three times (`target/m4.5/bench-{1,2,3}/`):
    - git 1.89 / 2.68 / 0.42 (noisy on both sides);
    - untar 14.04 / 14.01 / 15.10;
    - read 1043 / 1081 / 1094 MB/s;
    - slo 14 of 15 each: fsync p99 48 / 35 / 34 ms, setattr p99 1.96 / 1.85 / 1.70 ms;
    - no 429s and no errors.
  - Changes to the runs: the gc row was dropped from runs 2 and 3 at the user's request (SSD writes: about 1.5 GB per
    gc run, its result is SKIP until M4.9). Stopping the first loop with `SIGSTOP` ended the background task and
    killed run 1 after its git row; run 1's other rows were rerun into its report.
  - No profiler: `perf_event_open` gives EACCES (even `cpu-clock`) and ptrace is blocked. Instead, A/B builds of a
    `git archive` copy with patches switched by environment variables (no commit wait, `prepare_cached` in
    `write_rows`, no sidecar for new files, parallel fsync), timed by an untar driver and an slo driver; plus a
    Python bare-disk fsync probe.
  - Findings:
    - untar on the SSD: about 0.5–0.6 s of 1.0 s is the commit wait (D032); with neither the wait nor the sidecar,
      4.5× local; on tmpfs 3.1×;
    - about 9 FUSE requests per file, 1.8 of them `getxattr(security.capability)`;
    - fsync makes three serial flushes, against a bare-disk `fdatasync` p99 of 8.9 ms under the same load.
  - User decisions: **D065** untar ≤ 15× local (was 3×); **D066** fsync p99 < 30 ms (was 10 ms). DESIGN §5.7 and
    §16, D057, `m4.sh` (15.0) and `slo.py` (30 000 µs) were updated.
  - Chosen fixes:
    - M4.6.1: E2 `prepare_cached`, E12 commit waiters;
    - M4.6.2: no sidecar without a base, data and WAL flushed in parallel (D067, to be added by the task). Found
      along the way: `staged_inos` lists `.state` files, so it must switch to data files first, or restart would
      recreate new files empty;
    - M4.6.3: git row, alternating sides and 11 pairs;
    - M4.6.4: E14.
    - M4.8 gained step 3a (the getxattr round trips, `FUSE_HANDLE_KILLPRIV_V2`).

    The left-out E items went to TODO Known gaps.
  - A full `all` run writes about 4–6 GB. A/B runs mostly used tmpfs, plus one confirming set on the SSD.

- **M4.4 + M4.7 (2026-10-28, Opus):** staging descriptors on demand (D063), fork patch P18 and P7 wiring (D058).
  - M4.4: `staging.rs` `FdCache` (`lru` of `Arc<File>` by inode under a `parking_lot::Mutex`; opens and evicted closes
    outside the lock), capacity `open_files_capacity()` = min(1024, soft `RLIMIT_NOFILE` / 4), at least 16;
    `StagingDir::with_capacity` for tests. `create` inserts its descriptor, `reopen` reads only the length, `remove`
    closes first. Gauge `staged_open_files` = LRU length. `BackendError::local_io` (EMFILE/ENFILE → `Transient`) in the
    fake's `io_error` and the Proton adapter's upload source. Daemon `grow_fd_table` comment updated.
  - Tests: `many_staged_files_share_a_few_descriptors` (50 files, capacity 4), `open_file_capacity_follows_the_limit`,
    `running_out_of_descriptors_is_retryable`, mounted `mount_keeps_more_pending_files_than_descriptors` (re-runs itself
    under `prlimit --nofile=512`, 2000 files written and read back with uploads held by a 1 h debounce, then drained;
    about 32 s). Checked that it fails (EMFILE at the first few hundred writes) with an unbounded capacity.
  - M4.7: fork branch `feat/block-parallelism` `faf4691` from `pdmount` (`with_block_transfer_parallelism`,
    `TransferQueue::with_max_degree_of_parallelism`, 2 tests), merged as `caafaea`, fork workspace tests 290 pass;
    pinned. PdMount: `session::TransferLimits` passed to `drive_client`, `proton_backend`, `proton_backend_offline`,
    `Auth` (re-login), `status`, `trash`, probe; `upload.concurrency` 1–4 (error names D033).
  - Correction to the plan: `download_verified` does use the client's download queue (one block permit), so its limit
    went from 6 to 5, equal to `DOWNLOADS`; DESIGN §6.4 says so.
  - `scripts/ci.sh` PASS for both (`target/m4.4/ci.out`, `target/m4.7/ci.out`). `scripts/bench/m4.sh git untar slo`:
    git PASS 1.93, untar FAIL 21.2, slo 13/15 (fsync p99 105 ms, setattr p99 2.19 ms); details in TODO.md Handoff
    notes, files in `target/m4.7/bench-2026-10-28/`.

- **M4.3 (2026-10-28, Opus):** exit benchmark harness (D057; DESIGN §15.1 "Benchmarks", §16).
  - `scripts/bench/m4.sh [git|untar|read|slo|gc|all]`: release build with the fake backend, profile `bench` via
    `tests/scenarios/lib.sh` with `SCENARIO_ROOT=$BENCH_ROOT/root` (disk), fake drive in `/dev/shm`, network profile
    from `RTT_MS`/`UP`/`DOWN` (seeding runs without it), config written per run (`cache.max_bytes` 4 GiB, 512 MiB for
    gc), report `target/bench/m4-<date>/report.md` (a section per run) plus row logs, `daemon.log`, JSON results.
    Rows run in subshells; a stopped row becomes a FAIL row. The mount clone is marked complete in its `.git`.
  - `scripts/testdata/make-untar-dataset.sh` (deterministic, checked byte for byte), `scripts/bench/slo.py`,
    `read.py --only/--json`, `ops.py` fsync every tenth iteration.
  - Engine test `first_bytes_and_listings_cost_the_slo_round_trips` (per-method backend counts from the latency
    histograms): first listing one `list_children`, once; non-prefetched small file one `blocks` + one fetch;
    prefetched one no call.
  - Runs: `all` stopped at git (EMFILE in the checkout, M4.4; daemon stalled with 3834 pending behind 29 parked,
    force-unmounted, state removed); `read gc`: read PASS 1074 MB/s, gc SKIP (peak 2.0 × cap); slo by hand without
    git: all PASS but fsync p99 72 ms. Details in TODO.md Handoff notes.
  - `scripts/ci.sh` PASS (`target/m4.3/ci.out`).

- **M4.2 (2026-10-28, Opus):** fake network profile and E19 (DESIGN §15.1).
  - `fake.rs`: `NetProfile { rtt, up_bytes_per_sec, down_bytes_per_sec }`, `profile.json` (`read_profile`,
    `write_profile`, `clear_profile`), re-read on a changed (mtime, length) stamp in `FakeBackend::enter`, which
    checks `faults.json`, then the injected one-shot failure, then sleeps the call's round trips without the lock.
    Costs: one RTT per call, `list_children` one per 150 children (the extra pages after the read), `get_nodes` one per
    150 ids, uploads three (draft; blocks plus `size / up`; commit, before the pause point), block fetches one plus
    `len / down`. `Links`: one `Mutex<Instant>` "busy until" per direction, shared by the handles of a process.
    `set_profile` for in-memory fakes; `set_latency` unchanged. `with_state` lost its fault argument.
  - E19: `State::children` (parent → name → link, non-trashed) and `State::used`, kept by `put_node`/`remove_node`/
    `update_node` (every insert, rename, move, trash, retention drop and journal record), rebuilt by `reindex` at
    load and moved over on reload. Block reads locate the blob under the lock (`BlockRead`) and read after it.
  - `pdmount fake profile [--rtt] [--up] [--down] <dir>` (no options: print it) and `fake profile clear <dir>`.
  - Tests: `round_trips_cost_time_but_overlap`, `transfers_share_one_pipe_per_direction`,
    `a_daemon_picks_up_a_changed_profile_file`, `faults_fire_before_the_round_trip`,
    `the_child_index_follows_random_changes` (400 seeded steps over two handles on one directory with compactions,
    index and used total checked against a scan after each). Existing fake and engine tests unchanged.
  - `scripts/ci.sh` PASS (`target/m4.2/ci.out`).

- **M4.1 (2026-10-28, Opus):** latency histograms and stats (DESIGN §5.8, App. B `[stats]`).
  - `metrics.rs`: `Op` (23 FUSE ops, 4 read sources, 16 backend methods), `Latency` (`parking_lot::Mutex<Histogram<u64>>`
    per op, µs, 1 µs–120 s, 3 digits; new dependency `hdrhistogram` 7.6 without default features), `Summary`,
    `Metrics::snapshot_latency/reset_latency`, counter `rate_limited`. `Stopwatch` records on drop, logs a slow
    hot-path request at WARN (one line per op per 10 s, with `suppressed`) and makes the slow-path span.
    `TimedBackend` wraps the backend inside `Monitored` (`Engine::open`) and counts `RateLimited`.
  - FUSE: `handle(op, req, ino, body(watch))`; `slow`, `retrying` and `committed` take and pass the stopwatch, so it
    drops right after the reply (after the commit for deferred replies); the slow-path future runs in
    `debug_span!("fuse", op, unique, ino)`. `read_local` returns `(ReadData, ReadFrom)` (`cache.rs`
    `get_local_from`), labelled `read_ram/disk/staging`; the slow branch is `read_slow`.
  - Gauges: `Engine::gauges` (`queue_pending`, `queue_parked`, `queue_oldest_secs` from `Journal::oldest_age`,
    `staged_open_files`).
  - `pdmount stats [--json] [--reset]`, new `crates/pdmount/src/stats.rs` (reply, text table, Prometheus text, textfile
    task); `Request::Stats { reset }` (`reset` defaults to false), `StatsReply.gauges/latency`. Textfile:
    `[stats] prometheus_textfile` (`~/` expanded, must be absolute), written every 15 s via `.<name>.tmp` + rename.
  - Tests: `latency_records_and_summarises`, `a_stopwatch_records_once_when_its_deferred_reply_drops`,
    `slow_requests_log_once_per_interval_with_a_count_of_the_rest`, `timed_backend_times_calls_and_counts_rate_limits`,
    the config test for `[stats]`, three `stats.rs` tests (Prometheus text, text table, atomic replace), and the
    mounted `mount_times_requests`. By hand on a fake mount: `stats`, `stats --json --reset` (histograms empty after),
    and the textfile.
  - Deviations: see TODO.md Handoff notes. `scripts/ci.sh` PASS (`target/m4.1/ci.out`).

- **Handoff split (2026-10-28, Opus; user request):** `TODO.md` had grown to about 27k tokens, read in full at
  every session start (Handoff notes alone about 20k, an append-only log since M3.1). The per-session entries, the
  M0–M3 checklists and the Done list moved here unchanged; `TODO.md` keeps the current state, the standing notes and a
  new "Known gaps" section (about 5k tokens). AGENTS.md (document map, end-of-session rule) and D021 (amendment)
  updated. Before that, the user had `worktree-M4` merged into `master` in the main checkout (fast-forward to
  `4139b1a`, `.claude/` ignored) and pushed to `origin`.

- **M4.0.2.4 (2026-10-28, Opus):** test-script safety (S-7, S-8).
  - `lib.sh`: `private_root` (mkdir 0700, refuse a symlink or another user's directory, chmod 0700) for
    `SCENARIO_ROOT`, which also covers the soak and bench roots, and for the bench scripts' `FAKE_DIR`;
    `remove_fake_dir` (only an empty directory or one with `snapshot.json` / `.seeded*`) replaces `rm -rf "$FAKE_DIR"`
    in `lib.sh` and `scripts/bench/{latency,read}.sh`; `ensure_dataset` removes only `$DATASET/pdmount-m1` and refuses a
    non-empty `DATASET` without it.
  - `tests/scenarios/selftest-lib.sh` (9 checks), run by every `scripts/ci.sh` (also `--quick`). AGENTS.md Commands
    names the refusals.
  - `scripts/ci.sh` PASS (`target/m4.0.2/ci-4.out`).
  - Session summary (M4.0.2.1–M4.0.2.4): 10 000-case proptests after M4.0.2.3: PASS (486 s, `target/m4.0.2/proptests.out`). Fork `pdmount` is at
    `631b4aa` (P16, P17). Where to work: this worktree, `.claude/worktrees/M4` (branch `worktree-M4`); nothing pushed.

- **M4.0.2.3 (2026-10-27, Opus):** bounds on remote claimed sizes (S-5, S-6).
  - `proton.rs` `file_size`: the saturating sum of the claimed block sizes wins over a differing claimed size (DEBUG
    log); an empty block list keeps the claimed size.
  - `Layout::new`: a declared block above 4 MiB, an empty non-last block or a sum other than the file size is
    `Integrity` (was a warning); an empty last block stays valid, and the 4 MiB fallback without sizes is unchanged.
    `BlockCache::get` refuses `expected_len > MAX_BLOCK_BYTES` before taking a buffer.
  - `stage()`: a size above `MAX_STAGED_SIZE` (4 TiB) is `CoreError::FileTooLarge` (EFBIG; new variant), before any
    file is created. `missing_blocks(limit)`; the snapshot materializes in batches of 64 and gives up after eight
    batches without progress (was: eight rounds over the whole list).
  - Tests: `the_block_sizes_decide_a_file_size`, `declared_sizes_must_fit_blocks_and_the_file`,
    `a_remote_file_too_large_to_stage_is_efbig`, `missing_blocks(1)` in the staging test.
  - `scripts/ci.sh` PASS (`target/m4.0.2/ci-3.out`).

- **M4.0.2.2 (2026-10-27, Opus):** manifest verification on block-map reads (S-4, S-11).
  - Fork P17 (`feat/block-map-manifest`, `6f6276d` + `5dd08b3`; `pdmount` `631b4aa`, pinned): `get_block_map` verifies the
    manifest signature over the listed thumbnail and block hashes (`verify_block_listing`; key selection shared with
    the full download as `manifest_verification_keys`) and refuses an empty block hash. PdMount's `map_error` already
    mapped both errors to `Integrity`; a test now covers the manifest one. `block_map()` caches only `Ok` maps.
  - Before P17 the SDK's manifest check had never run against real data (PdMount never used the full download). The
    official JS and C# SDKs build the same manifest from the listed hashes. Real-account check (user's OK,
    2026-10-27): `MODES=fresh tests/scenarios/run-all.sh sha`, read-only, plus reads of PdMount-uploaded files under
    `pdmount-test/`. First run: FAIL, 989 files EIO in 52 min (no 429): `get_address_public_keys` had never
    worked (its response type does not match the server's `keys/all` answer), so every address-signed file failed
    before any signature was checked. Fixed in the fork (`5dd08b3`, docs/sdk-patches.md P17). The failed lookups
    were not cached, so each failing read repeated a listing and a `keys/all` call; Known gaps. Second run (`631b4aa`):
    PASS, all 1004 files match, 735 s (cold `sha256sum` 12 min), no WARN/ERROR, no 429, 0 hot-path calls; then 115
    files under `pdmount-test/` (15 per scenario folder, under 20 MiB) read without error. Logs: `target/m4.0.2/real-*`.
  - Behaviour change: a revision whose listing fails the check is EIO on every read (docs/sdk-patches.md).
  - `scripts/ci.sh` PASS (`target/m4.0.2/ci-2.out`).

- **M4.0.2.1 (2026-10-27, Opus):** secrets out of logs (S-1 High, S-2, S-3).
  - Fork P16 (`fix/no-secret-logs`, `9290db0`; `pdmount` `946cf96`, pinned): the passphrase, address-key, `/users`,
    probe-body and serialized-passphrase debug logs are gone, and so are the drive SDK's share, thumbnail-block,
    link-move, copy, link-details and trash body logs; trash/share/thumbnail decode errors drop the body. The fork's
    generic decode helpers still put a malformed reply's body into the error (Known gaps, Low).
  - `main.rs` `log_filter`: `RUST_LOG` or `-v`, then `proton_sdk_rs2=warn`, **and** a hard cap that drops every
    `proton_sdk_rs2` record above WARN. Deviation from the plan: the plan's `EnvFilter` alone is not enough, since a
    more specific directive (`proton_sdk_rs2::account=debug`, a span directive) wins over a crate-wide one; the test
    showed the passphrase passing without the cap. Test: `sdk_debug_records_never_reach_the_log` (through the real
    `log`→tracing bridge; dev-deps `log` and `tracing-log`, both already in the lock).
  - `daemon.rs` `open_log`: log 0600, state directory 0700, also for existing ones (test `the_log_is_private`). The
    existing `~/.local/state/pdmount/*.log` become 0600 at the next background `mount`.
  - Sign-in link (D071, proposed): log and notification name the code only; `status`/`login` still get the link
    over the control socket. `notify::argv` factored out (test `the_sign_in_link_stays_out_of_the_log_and_the_notification`).
    D042 status: link-in-log part superseded.
  - `scripts/ci.sh` PASS (`target/m4.0.2/ci-1.out`; its `a1 [second]` failed because a `cargo run` in the worktree
    swapped the fake-backend binary mid-run, so the steps from there were rerun: `target/m4.0.2/ci-1b.out`, PASS).
    Lesson: no cargo commands in the worktree while `scripts/ci.sh` runs.

- **M4.0.1 (2026-10-27, Opus; reviewers and verifier on Fable):** first security review, whole codebase.
  - Threat model D070 (proposed), text in `docs/security/threat-model.md`. Five area reviews and the verification
    table in `docs/security/2026-10-27-review/`. Fix specs and batches: `docs/plans/m4.md` "M4.0.1 outcomes".
  - High S-1: the SDK fork logs the key passphrase, the unlocked address keys (every mount) and the `/users` body at
    debug; PdMount filters only `proton_sdk_rs2::secret`; `-vv` or `RUST_LOG` reach it; the log is world-readable
    (S-3). Mediums: S-2 sign-in link in the log and the notify argv, S-3 log modes, S-4 no manifest check on block-map
    reads (DESIGN §6.3 claims one), S-5 remote claimed size → unbounded staging allocation, S-7 `rm -rf "$DATASET"`.
  - User decision: fix the High and all Mediums before M4.1 (M4.0.2.1–M4.0.2.4, with Lows S-6, S-8, S-11 on the same
    code). Fork patch numbers: P16 secret logs, P17 manifest; M4.7's patch becomes P18. D071 (sign-in link) follows in
    M4.0.2.1. Other Lows/Infos in Known gaps ("Security (M4.0.1)").
  - Where to work (then): `.claude/worktrees/pre-m4`; M4.0.2 was done in `.claude/worktrees/M4` (see above).
  - Existing logs checked by count only (2026-10-27): `~/.local/state/pdmount/{default,second}.log` hold no
    passphrase/key lines (0 matches), but they are 0644 in a 0755 directory; M4.0.2.1 makes them 0600/0700.

- **M4.0 (2026-10-27, Opus):** M4 planned with the user; plan in `docs/plans/m4.md`.
  - User decisions: D056 (M4 workflow: one commit per task, batches per session); D059 (XDG autostart entry instead
    of a systemd unit; the machine has no systemd). Efficiency items are measured first (M4.3 harness, M4.5 triage);
    one user-gated real-account task (M4.15); git.git for the benchmark from kernel.org.
  - Docs: DESIGN §3.1, §12.2, §14.2, §14.4, §16, §17 for autostart; D020's systemd part superseded by D059;
    AGENTS.md (document map, Git exception); docs/pdcli-evaluation.md (`service.rs` not used).
  - Facts found while planning (details in the plan's "Today's state"): the staged-file descriptor limit (hard 4096
    here) blocks the 5k untar benchmark until M4.4; P7 is in the fork but never called; the fake has no latency for
    running daemons; `pins`, `cache_blocks.pin`, `shutdown_grace`, `fsync.remote_paths` and `writeback_cache` exist
    but are unused.
  - Risk noted in the plan: untar ≤ 3× local may be out of reach; M4.5 measures and asks the user.
  - Security (user): a first whole-codebase review by Fable comes before any M4 code (M4.0.1, fixes M4.0.2.n), and
    M4.16 reviews the M4 changes again (fixes M4.17.n).

- **Flaky test fixed (2026-10-27, Opus):** `events_flow_while_a_refresh_lists_again` no longer depends on the fake's
  latency. New fake pause point `FakePoint::ListBeforeRead` (in `list_children`); the test stops the refresh's first
  listing, checks "refreshing, no cursor stored" while it holds, and starts the second event pass before releasing
  it. That pass waits until it holds `event_cursor`, so it runs mid-refresh (the refresh ends only under that lock).
  A paused listing holds the background turn (`revalidate` keeps it across `list`), so nothing else can poll while
  it is stopped. Stress: 0/40 at 8-way and 0/80 at 16-way (before: 8/40 at 8-way). `scripts/ci.sh --quick`
  PASS (`target/g8/ci-flaky.out`).

- **Pre-M4 fix group G8, S-A3 (2026-10-27, Opus):** one effects accumulator for tree mutations (`vfs.rs`).
  - `Effects` collects rows, touched directory entries (each with its node before the first change) and attribute
    changes; `Effects::finish` derives every invalidation from before/after (rule in DESIGN §9.5). `Tree::mutate`
    wraps `split_conflict`, `yield_name`, `adopt_remote_placement` and `resurrect_minimal`; the listing records its
    whole directory (`Effects::listing`, since it takes the children) and finishes itself. `place`/`unplace` are
    the only entry primitives; `remove_subtree` unplaces its top; `detach_from_parent` and the B20 special case in
    `lose_name` are gone (the listing's before/after covers it), as is `lose_name`'s `dir_listed`.
  - Behaviour changes, all toward exactness: a node that a listing moves out of another folder now also drops that
    folder's cached pages (`Inode` on the old folder was missing); one invalidation per name (a replaced name sent
    both `Delete` and `Entry`); nothing for entries of a folder that is removed in the same mutation (resurrection
    sent `Entry`/`Inode` for the folder a moved-in node left). Order: per directory, names then the directory, then
    attribute inodes.
  - Tests: eight `vfs` tests now assert exact invalidation lists (one reordered); new
    `a_node_renamed_into_a_removed_folder_goes_home_without_touching_the_folder`.
  - Checks: 10 000-case proptests PASS, lock-order check on (`target/g8/proptests-sa3.out`, 445 s);
    `scripts/ci.sh` (default set) PASS (`target/g8/ci-sa3.out`).
  - S-A2: deferred by the user as an M4 option, picked up only if flagged (Known gaps, with the pros and cons).

- **Pre-M4 fix group G8, first part (2026-10-27, Opus):** structural items S-A7, S-A6, S-L3, S-L1, S-L2.
  - S-A7: the lock order is ranked (staging, staged map, access, tree, leaves) in the `engine.rs` module doc and
    DESIGN §4.3, and checked: `lock_order.rs` wraps those locks; debug builds panic when a lock is taken while one of
    equal or higher rank is held. The registry is a true leaf (B28's "documented rule" was the wrong way round; taking
    it under the tree is fine). The check found one real hazard at once: `resolve_vanished_now` read the tree inside
    the arguments of `record_conflict`, so the guard lived through the call, which reads the tree again; with a writer
    waiting between the two reads (parking_lot is fair) the thread deadlocks. Fixed; the engine tests that reach it
    (`m3_…`, `m6_…`, `events_keep_local_changes`, two trash tests) failed under the check before. 10 000-case
    proptests pass with the check on (`target/g8/proptests-sa7.out`).
  - S-A6: a semaphore permit per running upload replaces `uploads_running` and the `upload: bool` threaded through
    13 call sites; the permit is dropped before the outcome wakes the loop, and a panicking upload no longer leaks
    its slot.
  - S-L3: "needs listing" is `Err(NeedsListing)` everywhere (`Lookup::NeedsListing` and `opendir`'s `Ok(None)` are
    gone); FUSE `lookup` and `opendir` go through `retrying` (4 slow-path attempts like the other ops).
  - S-L1: typed control-socket replies in `control.rs`, used by the daemon to build and the CLI to read
    (`call_ok`, `ask`); the wire format is unchanged except the never-read `read_only` field. A wrong or missing
    field is now an "invalid daemon response" error instead of a silent 0. `queue_counts()` once per Status.
  - S-L2: `run_foreground` split into `open_backend`/`open_proton` (an `Opened` struct replaces the 5-tuple),
    `wait_for_stop` and `shutdown` (returns the commit result; tokens are still saved when it fails).
  - Checks: `scripts/ci.sh` (default set) PASS on the tree with all five items (`target/g8/ci-2.out`); 10 000-case
    proptests PASS on the final tree, lock-order check on (`target/g8/proptests-final.out`, 454 s).
  - Left: S-A3 (done in the next session) and S-A2 (M4 option).
  - Flaky test, pre-dates G8: `events_flow_while_a_refresh_lists_again` (fixed since, see above).

- **Pre-M4 fix group G6, first part (2026-10-26, Opus):** behaviour-preserving deduplication.
  - Engine: `Tree::subtree` (four walks), `split_conflict` on `yield_name`, `trash_finished` through
    `drop_detached`, `Tree::has_pending_work` (twice), `settle_name_clash` through `fresh_live`,
    `fresh_or_vanished` (five preambles), `UploadError::retry`, `events::write_cursor` (twice), `BlockKey::new`,
    `Content::of`, one name limit (`vfs::MAX_NAME_BYTES`), `load` deletes stale rows through `write_rows` (now also
    drops their unreferenced `remote` rows), a doc comment moved to `ensure_allowed`.
  - Backend: `fetch_block_into` is the required trait method, `fetch_block` the default (`MAX_BLOCK_BYTES`,
    `copy_block`); the Proton adapter's download is `download_block`. `upload_block_size` comes from the SDK
    (`target_block_size`, plaintext per block despite its doc). `hex` replaces three hand-written encoders.
  - Core infra and CLI: `store_layout` (twice), `paths::sqlite_files` (four loops), `doctor::find_in_path` reused by
    `notify`, `access::parse_mode`/`RuleSource::as_str`/`Connectivity::parse` in core, `reply_empty` in the FUSE
    adapter (six matches).
  - Bug found by the 10 000-case proptest while checking this part (pre-dates the review: `00a84c7` fails the same
    replay on its first run): a listing that finds a folder gone removed its whole subtree, including a node the
    same listing shows here (the remote moved it out, then trashed the folder). The listing then needed an inode
    number it had not counted and panicked (`counted above`), so the event page failed for good. Followers inside a
    removed subtree are now taken out first (`Tree::detach_from_parent`). Test
    `a_node_moved_out_of_a_vanished_folder_survives_the_listing` (fails on the old code). The failing run's output is
    in `target/g6/proptests.out`.
  - Left for later, optional (user, 2026-10-27; report S-E4–S-E6, S-E9, rest of S-E10/S-E11, S-B2, S-B9, S-I1,
    S-L4 `Ids`, S-L6 `Ctx`/home dir): the staging-lock helpers, `bind_remote`, `keep_pending` returning renamed names, the write/truncate pairs, the
    journal outcome prologue and wrappers, `Backend::revisions`, `ReadData` → `Bytes`, the FUSE id/TTL struct and a
    command context in `main.rs`. These touch lock-ordered code or many call sites and deserve their own session.

- **Pre-M4 fix group G5 (2026-10-26, Opus):** dead code and the conflict registry.
  - Removed: `ConflictKind::InterleavedRevision` (§10.8; old rows of it are skipped at load), the never-set
    `remote_device` (struct fields and CLI output; the column stays, unused, §13), `Renamed.old_parent/old_name`,
    `CoreError::{NotPermitted, FileTooLarge}`, `Staged::base_range`'s alias (the method is now `base_range`),
    `SignIn::expires_at`, `start_login`'s unused bool, `Mounted::join`, `Engine::is_listed`, the fake's migration
    from the old `state.json` format and its test.
  - `ConflictNote::new(kind, ino, orig_name)` plus struct update syntax replaces the 13 ten-field literals.
    `Conflicts::load` tracks the last id directly. `conflict_resolve` writes the state once (durably) and looks the
    conflict up with `Conflicts::get`, as `find_conflict` now does.
  - Test-only: `Engine::conflict_count`, `Conflicts::count_active` and `Tree::apply_listing` are `#[cfg(test)]`.
    Narrowed: `map_error`, `MODE_METADATA_KEY`, `ProtonBackend::client`, the fake's two default constants,
    `Gate::foreground_in_flight`.
  - One minimum for `cache.ram_bytes`: `pool::MIN_RAM_BYTES`, used by the config check and `Pool::new`.
  - Kept, with reasons: `kernel.writeback_cache` (M4 evaluates it, §5); `timeouts.shutdown_grace` (unimplemented;
    now an M4 Known gap); `control::remove` and `TokenSaver::snapshot` (used, and they name the intent);
    `RamCache.bytes` (E11 replaces that structure in M4). Skipped: S-C2 (embedding `ConflictNote` in `Conflict`;
    about 40 field accesses for little gain).

- **Pre-M4 fix group G4 (2026-10-26, Opus):** backend error classes.
  - B12: a reqwest error whose connection broke mid-request (`is_request`, `is_body`, `is_decode`) is `Transient`, not
    `Other`; `is_connect` stays `Offline` (Appendix A). Test `connections_that_break_mid_request_are_transient`
    (local servers that close early; fails on the old mapping).
  - B27: `ProtonBackend::fetch_block` downloads through `block_downloader().download_verified` and checks the claimed
    plain size itself, so a mismatch is `Integrity` instead of the SDK's untyped `ensure!` (`Other`). No test: it needs
    a real block map.
  - B26: a file revision without a claimed size takes the sum of its claimed block sizes; without a claimed mtime, its
    commit time. The P4 gap stays: a claimed size from P4's encrypted-size fallback is used as is. No test (needs SDK
    node structs).
  - S-B3: `BackendError::{is_unreachable, is_permanent, needs_the_user}` replace the journal's `permanent_reason`,
    `parks_at_once` and its inline list; same behaviour. S-B8: `map_error` finds every typed cause through one
    `cause::<T>()` chain search.

- **Pre-M4 fix group G3 (2026-10-26, Opus):** sync freshness.
  - B2 (D054, accepted by the user; supersedes D046's second bullet): `Engine::list` is answered by a listing that
    started after the call. Each listing takes a number from `listing_epoch`; after joining an older one, `list` lists
    again (at most two rounds). `ensure_listed` alone takes any listing. `yield_to_remote` lists once instead of up to
    three times. Test `a_listing_request_is_not_answered_by_an_older_listing` fails on the old behaviour. It holds
    the tree lock with std sleeps: a listing blocked on the lock can hold the worker that drives tokio's timers, so a
    tokio sleep there never woke.
  - B16: the six places that stored a freshly read remote state without a stamp use `Tree::set_remote_at`. Covered by
    the unit test `a_listing_fetched_before_a_stamp_leaves_the_node_alone` (helper level; the sites themselves are
    covered by CI and the proptests only).
  - B15 dropped, a false positive: `resolve_vanished` runs inside a listing that already holds a gate turn in the
    background (events, revalidation); a nested `gate.background()` would deadlock on the turn mutex, and in the
    foreground wait forever. Comment added.
  - S-A5 (running `resolve_vanished` outside the listing flight) not done: with D054 it no longer narrows a stale
    window, and it would change when resolution happens relative to the listing.
  - D055 (user's choice to fix it inside G3): the 10 000-case `two_devices_and_an_app_converge` failed, reproducibly
    on the code before G3 too (probably the M3.21 run's lost failure). A restart aborted `yield_to_remote` while it
    listed, before the conflict was recorded, so nothing showed the remote node again. The record now comes before the
    listing, open `CreateCreate`/`NameTaken` conflicts with a missing other copy list their folder at start, and a
    failed listing goes to the relist queue. Replay: 200/200 after, failed within 2–47 runs before; regression case
    in `concurrent_regression_cases`. The failing run's output is in `target/g3/proptests.out`.

- **Pre-M4 fix group G7 (2026-10-26, Opus):** tests and scripts, from the review report.
  - B17: `make_workdir`'s EXIT trap (`scenario_cleanup`) clears a fault the scenario injected, so a failed m4/m5/m7/e2
    no longer leaves A offline for the scenarios after it. `need_uid_a`, `a_offline` and `a_back` replace the copies in
    m4, m5, m7 and e2.
  - m1, m3, m6 and m7 no longer sleep `M_WAIT` (45 s, removed). `reach_b_while_held` sends a marker into the
    changed directory; B's listing that shows it shows the change (§15.3). The scenarios now check that B applied
    the change while the file was open. They are hardly faster: the marker waits for B's next poll, about as long as
    the old sleep (CI 2084 s; m7 312 → 250 s, m1 95 → 122 s, m3 and m6 unchanged).
  - Checked by hand: a scenario that fails while A is offline leaves `faults.json` empty (throwaway script; m4 with
    `QUEUE_TIMEOUT=2` failed only after its own clear, so it proved nothing).
  - `kill_daemon` (lib.sh) replaces kill9's `sleep 1` and the crash branch's copy. ci.sh keeps kill9's log on failure.
    r4 patches with one `dd bs=1M` instead of 1 M one-byte writes. g6 lost a one-item loop. latency.sh waits for each
    client and removes its temp directory on exit.
  - Engine tests: one `eventually`/`eventually_within` replaces `until` and four hand-written loops. The `.pdignore`
    loop now fails instead of going on silently. The pacing test runs on paused tokio time (exactly 6 calls; was a
    1.2 s wall-clock window with 2..=6). `EngineOptions::in_dir` replaces five literals; `mounted.rs` has
    `setup()` and `git_command()`.
  - Not done: e2 still waits out its 90 s outage, which §15.3 defines (shortening it is a spec change).

- **Pre-M4 fix group G2 (2026-10-26, Opus):** correctness, from the review report; each with a regression test that
  fails on the old code.
  - B8: a staged read plans again when a write moves its base pieces, instead of EIO (DESIGN §6.5; test
    `a_staged_read_survives_a_write_while_it_fetches_the_base`).
  - B9: keep-remote is refused for a local-only copy (D053, user's choice; §10.8).
  - B10: `.pdignore`: `*` and `?` stay within a name, and a middle `/` anchors (§7.7).
  - B11: staging writes and truncates put the data first, then the sidecar. `reopen` finishes a cut whose sidecar save
    was lost (§7.1).
  - B13: `fsync` persists the cleared deferred error (test `fsync_reports_a_deferred_error_once_across_a_crash`).
  - B18: conflict names cut the device label at 64 bytes, not chars (§10.7).
  - B19: `conflicts_for` also finds the other copy known only by its link, so the xattrs mark it. `find_conflict` lost
    its fallback, which took the registry under the tree lock (B28).
  - B20: `lose_name` sends the Delete invalidation for a folder whose only pending items were renames inside it.
  - B25: `Layout::new` refuses zero blocks for a non-empty file; `materialize` refuses a short base read.

- **Pre-M4 fix group G1 (2026-10-26, Opus):** session, token and config safety, from the review report.
  - B1: allow-file mode with the keyring unavailable and no `cache.key` creates a key only when no cache encrypted by
    the old one exists; otherwise the command fails (D029's "only missing is no entry"; DESIGN §12.4). Test
    `an_unavailable_keyring_is_not_a_missing_cache_key`.
  - B3: the daemon's watchdog reads the mount table again after an error instead of unmounting.
  - B4: a failed store commit at shutdown no longer skips the token save and the pid file removal.
  - B5: `unmount --force` waits 30 s (was 10 s) before SIGKILL.
  - B6: `release_access_rules` (scenario lib) removes only rules under `/pdmount-test/`. Checked read-only:
    `access_rules` in the `state.db` of `default` and `second` is empty; nothing suggests user rules were lost (only
    test scripts set rules as the sandbox user).
  - B7: the control socket backs off 100 ms after a failed `accept`.
  - B22: `Auth::adopt` takes the saver lock before storing the new session.
  - B23: `reset`, `trash empty` and `status` refuse while the daemon is still shutting down
    (`daemon::refuse_while_running`; DESIGN §14).
  - Only B1 has a regression test; B3–B5, B7, B22 and B23 are shutdown or race paths without a test harness, checked
    by review and CI only.

- **Pre-M4 review (2026-10-26, Opus; report only, user's choice):** `/code-review high` on 4 partitions (engine
  core, core infra, backend, FUSE and CLI) plus `/simplify` angles over all crates, tests and scripts; every bug
  candidate checked by hand against the code (no scratch tests). Report: `target/pre-m4-review/report.md`
  (`target/` is not versioned; the report is the only copy).
  - 29 bugs (B1–B29) plus 2 fake-fidelity items (F1–F2), 19 efficiency items (E1–E19, M4 input), and about 60
    simplifications, in fix groups G1–G8.
  - Most serious:
    - B1: in allow-file mode a transient keyring error creates a new cache key and deletes the SDK and block caches.
    - B2: event and refresh relists join a stale shared listing, and the cursor moves past the change (contradicts
      D046's premise).
    - B3: the watchdog unmounts on a `/proc/self/mountinfo` read error.
    - B4/B5: shutdown can skip `save_tokens`.
    - B6: `release_access_rules` removes all access rules of the profile in `second` mode (real account).
  - Decisions touched: D046 (B2, shadow entries), D034 (E9), D049 (E14: `block_downloader().download_verified` writes
    into the caller's buffer without a fork patch).
  - Dropped candidates are listed in report §5 so they are not re-raised.

- **M3.21 (2026-10-25, Opus):** exit check against §16 and a consistency pass. Results in `target/m3.21/`.
  - `scripts/ci.sh --full` (proptests at 10 000 cases, fake matrix `live remount crash fresh second` × 31 scenarios,
    kill9): PASS. pjdfstest: PASS (771 passed, 625 expected failures). fsx 1 h: PASS (44.3 M small, 12.5 M large ops;
    binary built before the D052 fix, which single-device fsx does not reach). Soak (M3.19) and real account (M3.20)
    passed earlier. A second `ci.sh --full` after the review fixes passed too. §16 reading: M2 is the engine test `m2_edit_edit_interleaved_at_commit`; A5 is skipped in `second`
    mode (§15.3); D051 for the real-account M cases.
  - The 10 000-case two-device proptest found two faults, both fixed with regression cases in
    `concurrent_regression_cases`:
    - Engine (D052): a folder that lost its name to a remote rename while it had pending items split off and took its
      clean bound children along, so they vanished from the remote folder. `lose_name` and `resurrect_minimal` now share
      `Tree::keep_pending`; for `lose_name`, nodes moved in keep their binding (their pending move goes on).
    - Harness: the ack of a write was looked up by path after the write, but a create/create yield could rename the file
      meanwhile and record a stale hash ("content acknowledged … is unreachable"). `apply` now returns the inode; acks
      are keyed on it.
  - One further 10 000-case run failed once; the output was lost (filtered before saving). Reruns at 10 000 (all four
    proptests) and 20 000 (`two_devices_and_an_app_converge` alone) passed, and so did `ci.sh --full`. If it recurs,
    save the full output first; the failing case then minimises by delta debugging over the printed steps, under
    parallel load (a single replay rarely fails).
  - `/code-review` (high) over `m3-start` to the working tree, 9 candidates, checked by hand; fixed with tests:
    - D052 fix, second part: a node moved into the folder kept its link, but its subtree was handled as the folder's
      own (clean children removed, pending ones unbound). Stay-bound nodes now keep their subtree. Renames inside the
      folder that lose are now recorded (`RenameRename`), as `resolve_vanished` records them.
    - `trash_check`: a folder counted a child folder it had deleted as unchanged without listing it; in one batch a new
      file inside that child went to the trash with the parent, unrecorded. The parent now waits for deleted child
      folders (engine test `a_local_folder_delete_keeps_what_is_new_in_a_nested_folder`).
    - `Auth::save_tokens` takes the token snapshot under the saver lock (an older snapshot could overwrite a newer one;
      refresh tokens are single-use); the daemon login swaps the saver and session under it too.
    - `Journal::replanned`: after the burst it backs off (1 s doubling to 300 s) instead of a flat second (D046 text).
    - `BlockCache::seed` takes a slot without waiting for readers (the commit waited up to 5 s per block).
    - Not changed: `Degraded` nodes read as absent (pre-M3; Known gaps); the O(inodes) scan per delete page (M4, Known
      gaps); closing M3 with the lost proptest failure: the user kept M3 closed (2026-10-26).
  - Consistency pass over §7.4, §9.2/§9.3/§9.6, §10.3–§10.8, §12, §13, §15, §16, §17: §9.2 polling cadence (interval
    from the end of a pass); §9.3 rename row (D052); §10.8 notifications as built (D042), `interleaved_revision`
    reserved; §15.1 fake toggles and real-account rows; §16 M3 row (D050, D051); §17 the local-delete trash window and
    a conflict record lost before the group commit. Spot checks: the rename race is branch A (server enforces
    `OriginalHash`); duplicates from nodes moved into a remotely trashed folder are §10.5 (D046).

- **M3.20 (2026-10-25, Opus; real account, user's OK for steps 1 and 2):** profile `second` re-signed in to `<test account>`
  by the user (device `adf6248f…`; `default` is `75f309cb…`). Results in `target/m3.20/` (`m.out`, `second.out`, logs).
  - First m1 run failed the 40 s marker check (B→A after about 39 s): B's debounce and upload (~6 s) + A's wait (30 s
    after the end of the previous poll, as the official event manager) + A's paced poll, `get_nodes`, listing (~9 s).
    The user chose D050: `send_marker` starts the clock when the writer's queue is empty (as the M3.18 plan text already
    said). Checked on the fake (m1 live, r1 second), then rerun.
  - Step 1: m1 m3 m6 m7 live, 4/4 PASS (97–138 s each); markers 2–18 s.
  - Step 2: `second` matrix (r1–r7, g1–g7, n1, a1–a4, a6; `R_FILES=200 R_BIG_MIB=20 G3_COMMITS=50`), 20/20 PASS,
    17:23–20:27 local (3 h; g3 1426 s, g5 1373 s, g2 1167 s, r6 1130 s). Scenario markers 3–33 s (max r7), catch-up
    barriers up to 69 s (limit 900). No HTTP 429. G7 verifies through `fresh` by design, so it checks no data on B.
  - Step 3 (`live fresh` rerun) not run: the user chose steps 1 and 2 only.
  - **Exit reading (confirmed by the user):** §16's "M1–M7 … on two real profiles" is read with §15.3's "selected cases
    repeated on two real profiles": M2, M4, M5 and the folder and app parts of M7 need fake injection and are covered on
    the fake (M3.18); the real account ran m1, m3, m6, m7.
  - The login link printed `&amp;` in its query (`app=drive&amp;pv=3`); sign-in worked anyway. Not in our sources
    (probably the server's URL); not investigated.

- **M3.19.3 (2026-10-25, Opus):** `Backend::fetch_block_into` (default: `fetch_block` and copy; longer than the buffer →
  `Integrity`); the fake reads into the buffer (`read_range_into`, `pread` from the blob), `Monitored` forwards it, the
  Proton adapter keeps the default. The cache downloads into the slot, then seals, writes and opens it in place.
  - `cache::ReadData { Slice(Bytes), Owned(Vec<u8>) }` (derefs to `[u8]`, compares with anything `AsRef<[u8]>`):
    `Engine::read_local`, `read`, `read_revision` return it. One block: a slice of its slot. Across blocks:
    `ReadBuf` in a scratch slot (pool class `SCRATCH`, 4 × 1 MiB, outside `ram_bytes`; `pdmount-fuse` asserts
    `FUSER_THREADS <= SCRATCH_SLOTS`); the slow path takes it after the first block arrives. Larger reads and staging:
    the heap. `assemble`/`append_span` are gone. FUSE replies from the slice unchanged (`reply.data(&data)`).
  - Tests: the allocation test also reads through `Engine` (1000 RAM hits, 100 disk hits, 100 reads across a block
    boundary: no allocation of 64 KiB or more, no fallbacks); fake `fetch_block_into` in memory and from a blob.
  - Not measured yet: `scripts/bench/read.sh` after the pool (compare with the M3.19.1 table below).

- **M3.19.2 (2026-10-24/25, Opus):** `crates/pdmount-core/src/pool.rs` (new): one `MAP_POPULATE` mapping per class
  (64 KiB, 1 MiB, 4 MiB; slots 40 bytes larger, laid out like a sealed disk-cache file, plaintext at 24), free lists,
  `SlotMut` frozen into `Bytes` with `Bytes::from_owner`, `Buffer` (slot or heap fallback). The 32 MiB default gives 79,
  7 and 5 slots (5/8 rounded to whole slots, so one 4 MiB slot per download in flight). DESIGN.md §3.4, §6.2, App. B.
  - `cache.rs`: the RAM LRU holds slots and evicts per class when a slot is needed; `get_local` never waits (heap fallback,
    `cache_pool_fallbacks`, not kept); downloads and `seed` wait up to 5 s. `DiskCache` seals/unseals in place; **disk
    hits are already read with `pread` into a slot and decrypted in place** (planned for M3.19.3, moved here because the
    M3.19.2 allocation test needs it). A download is still copied from the backend's `Bytes` into a slot, sealed, written
    and opened again in place (M3.19.3 replaces the copy with `fetch_block_into`).
  - `seed` is async now, so `Journal::commit_upload` is split into a sync `record_upload` (under the locks) and an async
    tail.
  - Config refuses `cache.ram_bytes` below 16 MiB; test configs use 16 MiB; `scripts/bench/read.sh` defaults to
    16 32 256. `pd stats` prints `cache_pool_slots_<class>  <n> of <m> in use`.
  - `unsafe`: the workspace denies it; `pool.rs` and the counting allocator in
    `crates/pdmount-core/tests/block_allocations.rs` allow it locally (mmap, raw slot slices, `GlobalAlloc`).
  - Found while testing: a read over many blocks held every block's `Bytes` (`try_join_all` in `read_layout`, the
    collecting loops in `read_local`/`read_revision_local`). With the fake's 4-byte blocks that pinned all 79 small slots,
    and every further download waited the full 5 s (`writes_racing_upload_commits_are_kept` went from 10 s to 18 min).
    Reads now copy each block out as it arrives (`append_span`, `buffered(READ_BLOCKS_HELD = 2)`); test
    `a_read_over_more_blocks_than_pool_slots_holds_few`.
  - Tests: pool unit tests, three cache tests (held slots and hot-path fallback, a download waiting for a held slot,
    `seed` round trip), the allocation-count test (1000 RAM hits and 100 disk hits after warm-up: no allocation of 64 KiB
    or more; checked to fail with heap buffers).

- **M3.19.1 (2026-10-24, Sonnet):** `cache.ram_bytes` default 256 → 32 MiB (config, config test, `tests/scenarios/lib.sh`,
  DESIGN.md §6.2 and App. B). New `scripts/bench/read.sh [ram_mib ...]` (+ `read.py`): fake release mount, 64 MiB file,
  sequential 1 MiB reads, 2000 random 128 KiB reads, 2000 mmap copies of 128 KiB; kernel page cache dropped before each
  test. Needs `cargo build --release -p pdmount --features fake-backend`.
  - Results (MiB/s, p50/p99 per read in µs; `disk` = after remount, `ram` = same mount again; 16 blocks in the file):

    | ram_bytes | state | seq | rand | mmap |
    |---|---|---|---|---|
    | 8 MiB | download | 871, 304/9014 | 158, 11/4633 | 273, 7/7054 |
    | 8 MiB | disk | 649, 213/9669 | 157, 12/5357 | 321, 7/4645 |
    | 8 MiB | ram | 839, 229/5285 | 159, 11/4250 | 339, 7/3964 |
    | 32 MiB | disk | 527, 221/26492 | 258, 11/4599 | 461, 6/5385 |
    | 32 MiB | ram | 944, 237/6811 | 287, 11/3453 | 471, 7/4673 |
    | 256 MiB | disk | 594, 259/11596 | 6776, 10/78 | 9400, 6/80 |
    | 256 MiB | ram | 4820, 181/576 | 6361, 11/88 | 8685, 5/110 |

  - Reading: sequential reads need only a few blocks (8 MiB is enough; 32 MiB is no worse). Random reads over a file
    larger than the RAM cache thrash it (a 128 KiB read decrypts a 4 MiB block): 6.8 GiB/s with 256 MiB (the whole file
    fits) against 0.16–0.29 GiB/s with 8 and 32 MiB. The kernel page cache (`FOPEN_KEEP_CACHE`) serves repeat reads in
    practice; this bench drops it on purpose. The `disk`/`ram` rows of one size share the RAM cache of the `seq` test
    before them, so the 256 MiB `disk` rand/mmap numbers are RAM hits.
  - M3.19.2 note: its pool needs at least 2 slots of 4 MiB + 40 bytes in the largest class (about 5/8 of `ram_bytes`),
    so `ram_bytes = 8 MiB` will be refused at startup; the 8 MiB bench size needs a different size then (16 MiB).
  - Soak/release note: `target/release/pdmount` now has the fake backend built in (the bench needed it).

- **M3.19 soak, the run that counts (2026-10-25, Opus):** 3 h, all five checks PASS. (c): A 64 → 71 MiB (×1.10), B 60 → 63
  MiB (×1.05); A was at 64, 68 and 70 MiB after 1, 2 and 3 h. (a): 4 failures, all inside the 7 outage windows. 359
  commits converged; no panics, no hot-path network calls. Results in `target/soak-results/full-3h/`.
  - After M3.19.3 the compressed soak still failed (c): A ×1.44, B ×1.45 (`target/soak-results/post-pool/`). Diagnosis:
    a parser of the heaptrack trace (live bytes per stack at two times; heaptrack's massif export loses the detail)
    showed live state grows only about 5 MiB an hour; the rest of the growth was the old heap RAM cache filling. RSS
    growth was glibc keeping freed buffers of 1 MiB and more (its mmap threshold rises to the largest freed mmapped
    chunk): `journal::hash_file` (1 MiB per upload), the fake's `stage_blocking` (1 MiB per upload) and the fake's
    `refresh`, which reread the whole journal (growing to 8 MiB) after every append by the other daemon.
  - Fix: 64 KiB stack buffers in both loops (DESIGN §6.2), and `refresh` reads only the journal after its offset. The
    compressed rerun passed (A ×1.11, B ×1.05; `target/soak-results/no-churn/`).
  - Runner: `target/soak-bin/run-soak.sh compressed|full <name>` (untracked; copies logs to
    `target/soak-results/<name>` every 5 min and unmounts at the end). Rebuild `target/soak-bin/pdmount` with
    `cargo build --release -p pdmount --features fake-backend` first.

- **M3.19 soak, first runs (2026-10-23/24, Sonnet then Opus):** `tests/soak.sh` works.
  - Checks (a), (b), (d) and (e) pass. Check (c) fails: 3 h run A ×1.64, B ×1.86; compressed 1 h runs about ×1.3.
  - heaptrack 1.5.0 is built in `<tools dir>/heaptrack` with libunwind 1.8.1 in `<tools dir>/libunwind`; sources and build
    fixes in `<tools dir>/src/`. It finds no leak.
  - Cause: glibc malloc keeps freed 4 MiB block buffers (`seed`, disk hits, `assemble`). With
    `GLIBC_TUNABLES=glibc.malloc.mmap_threshold=1048576:glibc.malloc.arena_max=4`, RSS halves and B stays flat. A still
    grows by about 25 MiB (explained 2026-10-25: mostly the heap RAM cache filling, see above).
  - The user decided D049, so M3.19.1–M3.19.3 come before the 3 h run that counts.
  - Results are in `target/soak-results/` (`heap/`, `malloc-ctl/`, `malloc-tuned/`, `ram8/`, `ram128/`). The runners
    are in `target/soak-bin/` (`run-variant.sh`, `run-heap.sh`, `run-malloc.sh`), and the binary copy is
    `target/soak-bin/pdmount`, because `/dev/shm` is noexec. The original 3 h logs were lost in a reboot (`/dev/shm`);
    keep results on disk.
  - Compressed soak (3 h of work in 1 h): `SOAK_DURATION=3600 RSYNC_EVERY=200 GIT_EVERY=10 BEDIT_EVERY=20 APP_EVERY=100
    AEDIT_EVERY=200 FLAP_EVERY=800 FLAP_JITTER=200 TOKEN_FIRST=600 TOKEN_EVERY=1200 OUTAGE_LENGTH=100 SAMPLE_EVERY=20
    tests/soak.sh`, with its own `SCENARIO_ROOT`.
  - Unmount after a run: `(BACKEND=fake SCENARIO_ROOT=<root> PROFILE=fake-soak PROFILE2=fake-soak-2 source
    tests/scenarios/lib.sh && pd unmount && pd2 unmount)`.

- **Runtime-dir bug (2026-10-23, Opus):** a user's first mount failed right after `mounted` with a bare
  `No such file or directory`: the daemon wrote the PID file before `control::serve` created `$XDG_RUNTIME_DIR/pdmount/`
  (since M1; after every reboot too, as the runtime dir is a tmpfs). The sandbox user has no `XDG_RUNTIME_DIR`, so its
  socket falls back to the data dir and nothing caught it. Fixed (`control::create_dir` before the PID file). Fake scenarios
  now set `XDG_RUNTIME_DIR=$SCENARIO_ROOT/xdg/run`, and `scripts/ci.sh` deletes it at the end so the next run's first mount
  creates it. Daemons started before this change (the soak's) have their sockets in the data dir: reach them with
  `XDG_RUNTIME_DIR=` empty.

- **Soak duration (2026-10-23, Opus):** the user cut the M3 soak from 24 h to 3 h and accepted the risk (D048).
  `docs/plans/m3.md` M3.19 now has `SOAK_DURATION=10800`, flaps every 40 ± 10 min, token expiry hourly from 30 min, and an
  RSS check on windows relative to the run length. DESIGN §15.1, §16 and §17 follow. No code changed; the script does not exist yet.

- **M3.18 (2026-10-22, Sonnet):** D047 (proposed). `tests/scenarios/`: `lib.sh` (`PROFILE2`/`MNT2`, `pd2`, `mount_second`,
  `device_uid`, the `second` mode with `send_marker`/`second_marker`, `event_barrier`, and for the M scenarios `prepare_two`,
  `sync_devices`, `hold_open`/`release_hold`, `expect_conflicts`, `fake_fault`), `m1 m3 m4 m5 m6 m7 e2`, `run-all.sh` (default
  list, both profiles' logs for the 429 check), `scripts/ci.sh` (second mode for r1 r3 g3 a1; `e1 e2 m1..m7` in live).
  - M scenarios, e2: live mode only (skip otherwise); m4, m5, e2 and the folder/app parts of m7 need the fake. E1: 40 s.
  - Daemon change (test builds' behaviour only): `watch_fake_session` ends `needs_login` after `fake fault clear`.
  - Timing of `scripts/ci.sh` on a fresh `SCENARIO_ROOT` (2026-10-23, passes): the live/crash set 4.5 min, the second set
    (r1 65 s, r3 102 s, g3 72 s, a1 463 s: a1 waits behind g3's event backlog at its start barrier) 12 min, e1 e2 m1 m3 m4 m5 m6
    m7 about 16 min; about 40 min with the build and tests. Each M scenario with an open file waits `M_WAIT` = 45 s. The fake
    accumulates state (50 000 changes, GBs of blobs) and slows down: delete `/dev/shm/pdmount-tests` now and then.
  - Findings that were not engine bugs: `git status` on B refreshes `.git/index`, a real remote edit, so A deleting the old
    area afterwards revived it (`local_delete_remote_edit`, `rm -rf` ENOTEMPTY): hence the B-to-A marker before each second run.
    Conflicts stay open across scenarios, so `expect_conflicts` filters by path.
  - Not done: the real-account variants (M3.20; the second profile must be signed in again first, see Next action). The
    marker allowance for big scenarios on the real account is unmeasured.
- **M3.17 (2026-10-22, Sonnet):** D046 (proposed). `engine/proptests.rs`: `two_devices_and_an_app_converge` (`Fleet` of two
  `Instance`s with their own runtimes, an app handle, `ack` and `app_written`, `quiesce`, `check_settled`) and
  `concurrent_regression_cases`; `check_tree` (`Tree::check_invariants`) also runs after every step of the single-device
  test. 2000 cases pass (72 s), 8000 passed once (306 s); the M3.21 exit check runs 10 000. It found five engine faults, all
  fixed (D046): a trashed folder failed the event page for good; a shared in-flight listing hid the remote node after a
  create/create yield; a hidden remote node stayed hidden when its occupant was unlinked before upload (`Node::clashed`,
  `Journal::list_later`); a node renamed into a folder deleted on the drive was dropped locally but lives on the drive
  (`resurrect_minimal` re-homing, `move_node` NotFound); a `Replan` hot loop (`Journal::replanned`).
  - Harness notes: the harness retries `NeedsListing` for rename like the FUSE layer (`lib.rs` `resolve`). A failing case
    does not always shrink to a stable minimum, since background tasks make runs differ: replay a printed case in a loop
    (a throwaway test with 200–400 iterations) and cut it down by removing one step at a time.
  - A node that vanishes right after a successful write is not acknowledged (`read_if_present`).
- **M3 planning (2026-10-22, Opus):** the plan was made from a code exploration of the conflict, auth/offline and test
  code; its findings (bugs and gaps with file:line) are in the plan's Context and in each task. Notable: connection
  errors probably map to `Other`, not `Offline` (fixed in M3.2); `timeouts.offline_read` is never read; the `conflicts` table
  and `inodes.remote_newer` exist but are unused; the fake has no pause points or faults for a running daemon.
- **M3.16 (2026-10-22, Sonnet):** D042 (proposed).
  - `proton.rs`: `Live { client, credential }` behind an `RwLock`, `replace_session`, `with_reauth` over a `Reauth` trait (impl
    for `TokenCredential`) around every `Backend` method, block-map and block-download calls included; `ProtonBackend::new` /
    `with_root` take the `TokenCredential`. The closure type is `Fn() -> Result<T>` (backend errors) instead of the plan's
    `anyhow::Result`, so `open_source` errors pass through. Tests: five with a mock `Reauth`. The expired-refresh case could
    not use a real `TokenCredential` (its error type and the response types are private to the SDK), so it checks that a refresh
    error goes through `map_error` (401 → `Unauthorized`, 503 → `Transient`).
  - `crates/pdmount/src/auth.rs` (`Auth`: session behind a tokio `Mutex`, token watcher, 30 min check, login task, sign-in slot,
    last login error); `notify.rs` (`desktop`, `Coalescer` with a deadline so held notices are flushed); `session.rs`:
    `begin_web_login` (no storing) + `store_login` + `end_unstored` + `drive_client`, `TokenSaver::{snapshot, save}` (save runs in
    `spawn_blocking`), `Resumed::NeedsLogin { logged_in, error }`. Deviation: the plan's `begin_web_login(on_sign_in) -> LoggedIn`
    is split so the daemon can refuse another account before anything is stored.
  - Daemon: starts in `NeedsLogin` with local state (`state.db` and `proton-root.json`), else bails. `Request::Login` (fake:
    error), `status` has `sign_in_url`, `sign_in_code`, `sign_in_error`; `pdmount login` talks to a running daemon
    (`login_via_daemon`); `mount` logs in first, `--no-login` fails. `announce_conflicts` notifies on the desktop.
  - Engine: `run_health` now probes on `kick()` while `NeedsLogin` (the probe bypasses `Monitored`'s refusal) and sets `Online`
    on the first answer; D041's "a rejected session is not probed" holds apart from this kick. Test:
    `needs_login_accepts_writes_and_a_kick_after_the_login_drains_them`.
  - Checked by hand: `login` against a mounted fake daemon prints the fake's error. **Not tested:** the web login inside the
    daemon, token rotation and the 30 min check against the real server (a real session; M3.20 or the user: expire the access
    token, or `pdmount login` against a mounted real profile), `notify-send` itself (no session bus here).
  - Do not smoke-test `pdmount login` without a running daemon: it starts a real web login (it only waits for a link, but it
    calls Proton).
- **M3.1 (2026-10-22, Opus):**
  - Fork: P14 `feat/caller-name-hash` (`0389db3`) and P15 `fix/link-trash-time` (`0459ebb`), merged into `pdmount`
    `c837e03`, pinned; the fork's 281 tests pass. Edits to the fork's mixed CRLF/LF files went through a script that
    keeps each region's line endings (`git show --stat` stays small).
  - P15 fixes a real M2 bug on the real account: `trashed` was never set (F16), so an event for a node trashed on another
    device looked like an echo and was ignored. Approved by the user (D044).
  - The probe is `crates/pdmount/src/probe.rs` (`#[ignore]`, command in its module doc; `PROBE_ONLY=S9,…` selects
    scenarios). It needs the daemon's 16 MiB worker stacks (`WORKER_STACK_SIZE`): with the test default it dies of
    SIGSEGV in key parsing. One SDK client instance runs one upload at a time (F5): two uploads through one instance,
    the first held open, deadlock; the probe gives a restarted A its own instance.
  - Profile `second` is signed in to another account (its `get_my_files_share` answers 2501 "Volume not found"); B ran as
    `default`'s session with another client UID. See Next action.
  - All probe `run-*` folders under `pdmount-test/q1/` are in the trash (a few bytes each).
- **M3.2 (2026-10-22, Sonnet):**
  - `map_error` (`proton.rs`): `transport_error` finds the `reqwest::Error` inside `reqwest_middleware::Error`
    (a test shows the plain chain search misses it); connect failures → `Offline`, timeouts → `Transient`. Body `Code` 401
    → `Unauthorized`. `HttpTransferError` (401 → `Unauthorized`, 429 → `RateLimited`, 408/425/5xx → `Transient`, other
    → `Other`) and `TooManyRequestsException` → `RateLimited` with `retry_after`. `reqwest-middleware = "0.5"` added
    (lock entry unchanged). DESIGN.md Appendix A and the §12.3 citations updated. `Offline` was already non-permanent
    in `journal.rs` `permanent_reason`.
  - Not fixable in the adapter: the SDK's own block-download retry (`block/download.rs` `classify_error`) downcasts
    only a bare `reqwest::Error`, so a connect failure through the storage client's middleware is not retried by the
    SDK (it fails at once and we classify it `Offline`). The storage upload loop's "network error on attempt N" is a
    formatted `anyhow!` string, so such an upload failure still maps to `Other`. Both are fork changes; not done.
- **M3.3 (2026-10-22, Sonnet):**
  - `BackendError::InvalidMove` (EINVAL), `RevisionMeta` and the `Backend::revisions` default (`lib.rs`); the fake got
    clients (`FakeClient`, `with_client`), revision metadata (`client_uid`, `sha1_claimed`, `seq`), pause points
    (`pause_at`, `FakePause`), two-phase uploads, the check toggles, `all_revision_sha1s`, `revisions`, and `faults.json`
    (`add_fault`, `clear_faults`, `FaultRule`). The daemon runs the fake as client `pdmount-<device id>`;
    `pdmount fake write|create [--app]`, `mkdir`, `fault offline|unauthorized|clear` exist. DESIGN.md §15.1 and Appendix A
    are updated.
  - `seq` is the fake's id counter at creation (the generation does not advance in an in-memory fake), and
    `revisions()` reports `created = UNIX_EPOCH + seq seconds`. A fault rule is checked by every call that has an
    operation tag (all trait methods); one-shot `inject_failure` fires after it. Pauses are per process (a daemon cannot
    be paused from the CLI).
  - A `fault clear` without `--client` removes every rule; with it, only that client's rules.
- **M3.4 (2026-10-22, Sonnet):** `crates/pdmount-core/src/conflicts.rs` with `conflict_name` (9 tests); `chrono` added to
  core. `attempt` 0 and 1 both mean no number. One addition to the plan: the sanitized device label is cut at 64
  characters (`DEVICE_MAX_CHARS`), so the 255-byte bound holds for any label; DESIGN.md §10.7 says so.
- **M3.5 (2026-10-22, Sonnet):** `Clock`, `system_clock`, `Namer` in `conflicts.rs`; `EngineOptions` has `device` and `clock`
  (the engine keeps both, `Engine::device()` / `clock()`); `Tree::set_namer` and `pick_conflict_name`, called by
  `Engine::open`. Test helpers in `engine/tests.rs`: `test_device`, `fixed_clock`, `CLOCK_SECS` (`pub(super)`, also used by
  `proptests.rs`), `open_device`; `open_with` is device `dev-a`. `mounted.rs` uses the system clock. No behaviour change.
- **M3.6 (2026-10-22, Sonnet):** `store/0003.sql` (schema version 3). In `conflicts.rs`: `ConflictKind` (with `ALL`, `parse`,
  `initial_state`), `ConflictState`, `ConflictNote`, `Conflict`, `ConflictNotice`, `Conflicts`, `store_conflict`, `store_state`.
  `Engine` has `record_conflict` (pub, so unused code does not warn before M3.8), `set_conflict_state`, `conflicts`,
  `conflicts_for`, `conflict_count`, `subscribe_conflicts`. `Node`/`NodeRow` carry `remote_newer` (stored, loaded; nothing
  sets it yet). A conflict row with a kind or state this version does not know is skipped at load (warn) but its id stays
  taken. `Conflicts::set_state` and `Engine::set_conflict_state` are additions for M3.14's `resolve`.
- **M3.7 (2026-10-22, Sonnet):** in `vfs.rs`: `Changes` has `vanished`, `clashes`, `notes`, `remote_newer` (nothing fills them
  yet; `Engine::apply_changes` ignores them with `..` until M3.8 wires them). `split_conflict`, `yield_name` (returns the old and
  the new name), `unbind_tombstone`, `adopt_remote_placement` (`Some(empty)` when the node is in place already, `None` when
  refused), `resurrect_minimal` (returns `Resurrected`; `kept` is in traversal order, parents before children, not sorted),
  test-only `check_invariants`. `split_conflict` puts the base revision (the node's old remote rev) into the note's `local_rev`
  and does not touch the generation counters of X (edit/edit means it is dirty already). DESIGN.md §10.5 names the primitives.
- **M3.8 (2026-10-22, Sonnet):** D040 created (proposed). `Tree::apply_listing_at` implements a)–f) of the task: tombstone
  revival (`Tree::revives`, shared with `unknown_count`), followers incl. `!is_within(dir, ino)` and contested renames
  (`RenameRename` only when the node actually moves), `vanished` instead of `forget_remote_subtree` (deleted), layer 1,
  `lose_name` (remote rename onto a used name) and the lazy/`local_only` rules for a new remote node on a used name.
  `Engine::apply_changes` now returns `vanished`, records `notes`, touches `clashes`/`remote_newer` and sends a
  `ConflictNotice{id: 0, EditEdit}` for layer 1. `Engine::resolve_vanished` (boxed future; spawns listings, never awaits
  one) and `events.rs` `apply_events` call it; `Tree::renamed_in` and `Tree::pending_under_remote` are its helpers. Tests:
  the seven engine tests of the plan, three vfs tests (`local_only` yield, pending node onto a used name, no cycle).
  Property tests pass at 2000 cases.
  - Things the next sessions must know: a clash (`changes.clashes`) is only touched in the journal; M3.10 must resolve it
    (the remote node stays hidden until then). The note for `RemoteDeleteLocalEdit` has `ino` = the top of the resurrected
    subtree and no link; `RemoteDeleteLocalRename` notes are recorded for nodes that are already removed (no path).
    A vanished node keeps its old remote state until `resolve_vanished` has run; the journal may see it in between
    (M3.9 must treat a base revision on a trashed link as "gone").
- **M3.9 (2026-10-22, Sonnet):** all in `journal.rs` (+ `Engine::allocate_inos` is `pub(crate)`, `RemoteState::with_content_of`
  in `vfs.rs`). `upload_now` runs `precheck_revision` before the snapshot; `settle_cheap` (metadata-only → `readopt_remote_content`;
  sizes differ → split) and `settle_with_snapshot` (`remote_matches` → `adopt_base`, else `split_edit_conflict`) are shared with
  layer 3 (`RevisionConflict`). `UploadError::Replan` ends a job with `journal.succeeded`. `commit_upload` returns `bool`
  (the commit guard applies to revision uploads only) and clears `remote_newer`. `remote_newer` bypasses the debounce in
  `upload_wait` (not with an open writer). `snapshot()` parks "content only in the emptied trash" when the base revision is gone.
  11 new engine tests (the eight of the plan, plus the trashed-before-upload case; `m1_two_engines` uses two engines on
  one fake). Property tests pass at 2000 cases; `scripts/ci.sh` passes.
  - For M3.10/M3.11: `Target::New`'s `AlreadyExists` branch still parks (M3.10). `vanished(ino)` (journal) is the helper
    for "the remote file is gone": `resolve_vanished` then `Replan`. `fresh_live(link)` is `get_nodes` for one link, trashed
    counted as gone. Layer 3 and the commit guard have no test of their own (the fake cannot hold another client's draft open).
- **M3.10 (2026-10-22, Sonnet):** all in `journal.rs`. `name_clash` / `settle_name_clash` is the one resolver for `upload_new` and
  `create_folder` on `AlreadyExists` (holder link from the error, else a listing of the parent); it always ends in
  `UploadError::Replan` or an error. Identical file (`remote_matches`, so also without a claimed SHA-1) → `adopt_identical_file`
  (bind, staging `set_base_rev`; the replan is a `Target::Revision` that uploads only a differing mode/mtime); folder →
  `bind_folder` + spawned `list(ino)`; otherwise `yield_name`, `list(parent)`, `record_conflict(CreateCreate)`. `same_content`
  is gone. `create_folder` now returns `UploadError` (`bind_folder` is the old binding block); `execute` maps `move_node`'s
  `BackendError` into it and handles `Replan`/`Park` for steps (M3.11 can return them from `move_node`/`trash`).
  `parent_vanished` (NotFound from create → `resolve_vanished` on the parent) is covered by
  `a_new_file_in_a_folder_trashed_remotely_is_created_again`. Seven new engine tests. Property tests pass at 2000 cases.
  - For M3.11: a holder known by an *attached* other inode is Transient (the next plan blocks on it); a deleted tombstone
    holder is unbound without trashing (unreachable in practice, `plan()` blocks the new node on the tombstone's trash).
- **M3.11 (2026-10-22, Sonnet):** all in `journal.rs` (+ `RemoteState::with_placement_of` in `vfs.rs`).
  - `move_node` is `self: &Arc<Self>` and returns `UploadError`: `fresh_live` first; placement changed →
    `remote_moved_first` (inode follows, `RenameRename`; a remote move to our own target is silent; if it cannot follow the
    local placement is kept and the next plan pushes it); else the rename carries `fresh.name_hash` (the plan's `expected`
    only as a fallback). `NameConflict` → fetch again, same handling, park when the node did not move;
    `InvalidMove` → `keep_server_placement` (`MoveCycle`, park if the inode cannot follow); `AlreadyExists` →
    `yield_to_remote` (`NameTaken`; the tail of `settle_name_clash` extracted, M3.10 tests unchanged); `NotFound` → `vanished`.
  - `trash` is `self: &Arc<Self>`: `get_nodes` for the batch, `trash_check` per entry (`base_of` = staged base or remote rev),
    `keep_remote` (unbind, await a listing of the remote parent, record with `other_ino`), `trash_finished` (the old
    `Ok | NotFound` arm). A folder waits (Transient) while a kid is attached elsewhere.
  - Tests: the eight of the plan, run with the journal alone (`start_journal` in `engine/tests.rs`, so no event loop
    races the executor). Verified by mutation that `a_folder_waits_for_children_moved_out` fails without the wait.
  - **One unexplained failure:** the first 2000-case run of `random_changes_converge_to_the_model` (about 14 s in) failed;
    I only saw the tail of the output. About 115 000 further cases in 55 runs (including 2 × 10 000 and 3 parallel runs) passed.
    If it shows up again, capture the full output (proptest prints the minimal failing input).
  - For M3.14: `LocalDeleteRemoteChildren` has `detail` = the number of foreign children, `other_ino` = the folder's new inode.
- **M3.12 (2026-10-22, Sonnet):** all in `proton.rs`. `get_nodes` uses `get_nodes_uncached_with_name_hashes` and fills
  `name_hash` with the lowercase hex digest (`hash_to_hex`; `list_children` and `root` leave it `None`). `rename` decodes
  `expected` (`hash_from_hex`; a malformed one is `Other`, so the journal parks it) and calls the `_with_original_hash` variant
  of `rename_node` / `move_node`; `None` sends no precondition. `map_api_error`: code 2000 with "out of date" →
  `NameConflict`, with "sub-folder" → `InvalidMove`, other 2000 stay `Other`; code 2511 → `Transient`. DESIGN.md Appendix A and
  F15's status are updated, no new decision. The real API was not touched (the conditional calls were verified in M3.1);
  the first real-account run that renames is M3.20. No own-draft deletion (P11 does it, per "M3.1 outcomes").
- **M3.14 (2026-10-22, Sonnet):** D045 (proposed).
  - The engine side is `engine/surface.rs` (a submodule of `engine`, because it needs the engine's private fields), not
    `conflicts.rs`; the types `ConflictView` and `Resolution` are in `conflicts.rs`. `Engine::conflicts_list` / `conflict_show` /
    `conflict_resolve` / `xattr` / `xattr_names` / `conflict_open_count`; `CoreError::Refused(String)` (EINVAL) carries the
    user-facing refusals; `Journal::entry_state` feeds `parked` / `uploading` / `pending`.
  - The other copy of a conflict is `other_ino` while it is attached, else the node now bound to the conflict's link
    (`local_delete_remote_edit` records the old tombstone as `ino`; the file came back as a new inode).
  - `status` shows only `open` conflicts (notices are in `conflicts list`). `list` hides resolved ones unless `--all`.
  - The daemon logs each new conflict with the command to show it (`announce_conflicts`); M3.16's `notify::desktop` joins there.
  - Tests: six engine tests (`resolve_*`, `conflicts_list_and_show_*`, `xattrs_*`), a mounted `getfattr` test
    (`mount_reports_state_in_xattrs`), formatting and control-serialization unit tests. Checked by hand on the fake with the
    CLI: an edit/edit, `list`, `show`, `getfattr`, `resolve keep-local`.
  - Not tested: `keep-local` with a copy that was never uploaded (the `adopt_on_replace` path; the engine tests of §7.6 cover
    the adoption itself); `keep-remote` of a directory.
- **M3.15 (2026-10-22, Sonnet):** D041 (proposed). `crates/pdmount-core/src/health.rs`: `Connectivity`, `Health` (`set`,
  `observe`, `state`, `since`, `subscribe`, `wait_online`, `kick`) and the `Monitored` backend decorator. `Engine::open` wraps the
  backend (`engine.backend` is the monitored one, so the block cache is watched too); `Engine::health()`; `Engine::run_health`
  (started by `start_background`) probes every `sync.probe_interval` while `Offline` and calls `Journal::wake_all` on the
  transition to `Online`. `run_journal` and `run_events` wait for `Online`; `failed()` leaves `attempts` alone for
  `Offline` / `Unauthorized`. FUSE: `deadline_for` (unit test) shortens the metadata and block deadlines to `offline_read`
  when the state is not `Online`; local `fsync` keeps its deadline. Status: `connectivity` and `connectivity_since` in the
  reply, a `Connection:` line, and `needs_login` shows as the session line. Offline mount: `Resumed::Offline`,
  `ProtonBackend::with_root` / `volume_id`, `proton::is_connection_error`, `session::KnownRoot` (`proton-root.json`, written
  after every online mount), `ProfilePaths::proton_root_file`; the daemon sets `Offline` before `start_background`.
  Five engine tests (names as in the plan) on a fake opened from a directory, switched by `faults.json`; they ran 5 times
  without a failure.
  - **Not tested:** the offline mount itself (needs a real session and no network); `Resumed::Offline` rests on
    `is_connection_error` finding a `reqwest` connect error inside what `ensure_authenticated` returns. M3.20 or the user
    should try it once: block the network, `pdmount mount`.
  - **For M3.16 (done, see its note):** `NeedsLogin` is sticky: `observe` never leaves it, `Monitored` refuses calls, and `run_health` does not
    probe it. The login must call `health.set(Online)`. A session mounted offline is unchecked, so its access token may be
    expired when the connection returns; the reactive 401 refresh (M3.16 part 1) must cover that, or the first request
    sets `NeedsLogin`. The probe task and `kick()` are ready for the login task.
- **Deviations from docs/plans/m3.md:** M3.15: `Resumed::Offline` carries the error as well, so `status`, `trash` and the probe keep their old error; `needs_login` is not probed (the plan says every non-`Online` state); the event task, after a failed poll while not `Online`, waits for `Online` and polls again at once instead of backing off;  M3.14: see above (module location, `other copy` by link, `status` counts open only; the
  notification hook only logs until M3.16); M3.11: the remote state is refreshed with placement and hash only (`with_placement_of`,
  or the hash alone when unchanged), not `set_remote(fresh)`, so a newer revision stays visible to the upload pre-check; the
  keep-case awaits the parent listing instead of spawning it, to name `other_ino`; M3.10: the identical-file case binds and replans through the revision path as the plan says, but the existing crash-adoption test now exercises it too (no separate path); the yield records `remote_rev` and leaves `remote_device` empty; M3.9: the "base is fresh" case and `readopt`/`adopt_base` update only the content fields
  of the node's remote state (`with_content_of`), not its parent and name, because a full `set_remote(fresh)` would make a
  remote rename look like a pending local one and push it back; the conflict note keeps `local_rev` = the base revision that
  `Tree::split_conflict` records (M3.7, tested) instead of `None`; M3.8: `resolve_vanished` builds each chain from fresh `get_nodes` results
  (node, then its parents up to the root, through trashed nodes) instead of the tree's remote parents, so an unknown or stale
  parent link is covered; batches are `events::NODE_BATCH` (100), not 50; nested targets are dropped by an `is_within` check
  instead of a sort by depth; `Tree::unknown_count` counts revivable tombstones and `list_now` allocates what `NeedInos`
  asks for (it spun forever otherwise); M3.7: none; M3.6: `Engine::record_conflict` is `pub` (not `pub(crate)`) to avoid dead-code warnings until M3.8; `set_conflict_state` / `Conflicts::set_state` added for M3.14; rows with an unknown kind or state are skipped at load; M3.1: P14's API is three new SDK methods instead of new parameters; P15 added
  (D044); M3.13 skipped (D043); the M3.12 text is amended by "M3.1 outcomes". Record later ones here and in the task's
  commit body.
- **Review:** the user reviews M3 with Opus at the end: `/code-review` over `m3-start..HEAD`.

- **Done this session (2026-10-20/21):**
  - D034 accepted by the user (`ac21af3`).
  - Committed after `ac21af3` in one commit: M2.9 (pjdfstest, fsx and their fixes) and the M2.10 real-account check
    (D035 proposed); full `scripts/ci.sh` and the property tests at 10 000 cases pass on it.
  - D035 checked against `cs/README.md`'s operational requirements: no rule broken, but one request per node where the
    official SDKs batch. Fork patch P13 (`feat/fresh-node-batch` `f245e14`, merged into `pdmount` `7c92076`, pinned):
    `get_nodes_uncached`, 50 links per `get_details`; the adapter's `get_nodes` uses it; D035 amended, then accepted by the user.
    Run against the real account in the M2.8 matrix. The fork's files mix CRLF and LF: edit them with an editor that keeps line
    endings (a Python rewrite turned `node/mod.rs` into a whole-file diff).
  - D036 (trash may be emptied when storage runs low; `pdmount trash empty --yes`, `TRASH_MIN_FREE`), the `STOP_ON`
    guard, then the full real-account matrix: 60/60 (G7 `remount` passed on its rerun after a transient EIO, M2.8).
    Slow-path EIO answers are logged at warn level since (`pdmount-fuse` `slow`). M2 ticked.
  - **M2.9:** pjdfstest (`<tools dir>/pjdfstest`, upstream `85a8aea`, `autoreconf -ifs && ./configure && make pjdfstest`)
    and fsx (`<tools dir>/fsx/fsx`: xfstests' `ltp/fsx.c` compiled alone with `<tools dir>/fsx/config.h`, a hand-written
    config with `HAVE_*` defines plus `assert.h`, `getopt.h`, `sys/param.h`). `tests/pjdfstest.sh` copies the suite to
    `SCENARIO_ROOT`, cuts the file-type loops to regular/dir, symlinks the binary (`/dev/shm` is `noexec`) and compares
    each test file's failures with `tests/pjdfstest.list`; regenerate the list only after reviewing new failures.
    Fixed: local atime (`Node::atime`, `inodes.atime_ns`, 0 = follows mtime, no migration), nlink 0 for orphans,
    `SetAttr::handle` for ftruncate. fsx: `tests/fsx.sh`; `-c` needs root (`drop_caches`).
  - **fsx 6 h run:** `SCENARIO_ROOT=/dev/shm/pdmount-fsx PROFILE=fake-fsx PDMOUNT=<tools dir>/bin/pdmount-fsx tests/fsx.sh`
    (a copy of the debug binary, so rebuilds do not touch it); the passing run's output is in `target/m2.9/fsx-6h.out`
    and `target/m2.9/{small,large}.out`, the failed first run in `target/m2.9/fsx-6h-sigbus.{out,log}`. fsx dies of an
    mmap SIGBUS without writing its `.fsxlog`; the daemon's warning "block sizes do not add up to the file size" was
    the clue (a revision paired with a newer size). `tests/fsx.sh` leaves the mount up at the end: unmount it (with
    the run's `XDG_*_HOME`) before deleting its `SCENARIO_ROOT`, or `rm -rf` deletes through the mount. Watch
    `state.db-wal` and `df /dev/shm` during long runs.
  - **M2.10 real-account check:** found and fixed F14/D035 (stale SDK entity cache in `get_nodes`); per-page log line
    "event page applied" and a debug line "remote change" (known vs remote rev/parent/name) in `events.rs`; see
    `RUST_LOG="info,pdmount_core::events=debug"`. Logs in `target/m2.10/`.
  - **Calibration slice:** results under M2.8. The fake matrix (96/96, 16.9 min), CI and the property tests at 10 000
    cases pass on the final code.

## Milestone checklists M0–M6

Moved from `TODO.md` once the milestones were done; `TODO.md` keeps the milestone boxes.

### M0 tasks (in order)

- [x] M0.1 Decide where the SDK fork is hosted (Q4): local bare repo `<fork>` (D022). Created, with branch `pdmount` and tag `base/0.4.0`.
- [x] M0.2 All patches P1–P12 applied: one branch per patch, each with its own commit and tests. Merged into fork `pdmount` (`8c7ff8b`).
  The combined branch passes 236 SDK tests (baseline 150) and pdcli's tests, and passes `cargo fmt --check`.
- [x] M0.3 Workspace with `pdmount-core`, `pdmount-backend` and `pdmount`, `[patch.crates-io]` pinned to fork `8c7ff8b`, and clippy config.
  `pdmount-fuse` is created in M1 together with its first code.
- [x] M0.4 `Backend` trait, `FakeBackend` and Proton adapter:
  - The fake backend models name uniqueness, base-revision and name-hash preconditions, trash, quota, paged events with
    `refresh`, fault injection, and clones sharing one drive. It has 10 tests.
  - The Proton adapter implements the read side. Writes return `Unsupported` until M2.
- [x] M0.5 `login` (browser and/or printed link), `logout`, `status`. The session is stored in the keyring, with a 0600 file
  fallback and a 20 s keyring timeout (D024, superseded by D029). The SDK caches are encrypted.
  Verified live by the user: sign-in through the printed link for profiles `default` and `second`.
- [x] M0.6 `doctor`: checks /dev/fuse, fusermount3, fuse.conf, config, keyring, login, disk space, clock and version. On this
  machine (sandbox user): no FAIL; warnings for fuse.conf (D020) and the keyring (no session bus, file fallback D024).
  Since D029 the sandbox user runs it with `--force-file-secrets`; without a flag the keyring check fails there.
- [x] M0.7 `scripts/ci.sh`: fmt, clippy `-D warnings`, 50 tests, release build. Passes. Fake-backend mount tests are added in M1.

### M1 tasks

- [x] M1.1 Store: rusqlite (same version and features as the SDK), WAL, writer thread with group commit and per-write
  savepoints, full §13.2 schema as migration 1, downgrade refused. Paths `state.db`, `blocks/`, `staging/`.
- [x] M1.2 Inode tree and engine: listings applied as diffs (moves, renames, removals, invalidations), stable inode numbers
  from a durable reservation, readdir snapshots, nlookup/forget, hot-path guard and counters, event cursor on the first
  mount, startup revalidation (D025).
- [x] M1.3 Block cache: layout from declared sizes or 4 MiB blocks, RAM LRU, encrypted disk cache with eviction,
  single-flight downloads with per-class permits, readahead, listing and small-file prefetch. The Proton block-map memo is
  bounded and fetches once per revision.
- [x] M1.4 `pdmount-fuse`: read-only `Filesystem`, slow path with deadlines and a 64-request bound, `catch_unwind`, kernel
  capabilities and TTLs, `FOPEN_KEEP_CACHE`/`FOPEN_CACHE_DIR`, notify thread.
- [x] M1.5 CLI: `mount [--foreground]` (D026), `unmount [--wait|--force]`, `stats`, `reset --keep-login`, control socket,
  `status` with mount state. Smoke-tested on the real account (empty drive), including kill -9 → `unmount --force` → mount.
- [x] M1.6 Tests: 96 unit tests, plus a mounted fake-backend test (rsync twice, git clone and fsck, EROFS, remount
  with the same inode numbers) that runs in `scripts/ci.sh`.
- [x] M1.7 Dataset generator and scenario scripts `tests/scenarios/{r6,g6_read,sha,kill9}.sh` (`VERIFY_MODE=live|fresh`).
- [x] M1.8 Fixes from the real-account run:
  - Speculative API work is paced and yields to user requests (D027). Before, prefetch caused HTTP 429, and four
    `opendir` calls passed their deadline.
  - The daemon exits after an unmount even when another mount namespace holds a copy of the mount (a Flatpak app did;
    DESIGN.md §14.4).
  - `unmount` waits for the daemon process, and `mount` refuses to start while it runs.

### M2 tasks (in order)

Scope and exit criteria: DESIGN.md §16. Real-account writes only under `My Files/pdmount-test/` (D028).

- [x] M2.0 Reproduce the D024 keyring hang in this environment before D024 is accepted (user request, 2026-10-20).
  `scripts/repro/keyring-d024.sh`: hang reproduced, fallback after 20 s, migration back works. Results in D024 Refs.
- [x] M2.0b D029: `--allow-file-secrets` / `--force-file-secrets`, three-state keyring answers, the file-wins rule,
  no migration while another daemon runs, cache reset on a new key, `login` ends an unstored session, `logout` reports
  leftover keyring entries, the daemon saves only changed tokens, `mount` reads the session before starting the daemon,
  `doctor` reads the lock state without prompting. 11 unit tests; the harness cases s0–f3 pass.

- [x] M2.1 Persistable fake: the state is saved to a directory, and `pdmount mount --backend fake:<dir>` exists in test
  builds only (§15.1). Scenario scripts gain `BACKEND=fake` and the `remount` and `crash` verify modes (§15.3).
  `scripts/ci.sh` runs r6, sha and g6_read in all four modes plus kill9 on the fake.
- [x] M2.2 Staging (§7.1, §7.2): staging files with a sidecar (base revision, materialized blocks), snapshots, reads of
  dirty inodes (§6.5), `FUSE_ATOMIC_O_TRUNC` without fetching old content (`crates/pdmount-core/src/staging.rs`).
- [x] M2.3 Local-first namespace operations (§8.1–§8.6): create, mkdir, rename (NOREPLACE; EXCHANGE/WHITEOUT EINVAL),
  unlink and rmdir with orphans and tombstones, setattr (mode, mtime, size), listing merge that keeps local changes.
  Per-inode staging locks; the table stays one `RwLock` (§4.3). Daemon-side permission checks (D031).
- [x] M2.4 Journal (`crates/pdmount-core/src/journal.rs`): reconciliation, dependencies, name reservation and swaps,
  debounce, upload job with snapshot, SHA-1 adoption after a crash, atomic-save adoption, `own_revisions`, `fsync=local`,
  quota pre-check and deferred errors, backoff and parking, `unmount` drain, `reset` refusal while pending.
- [x] M2.5 Proton adapter writes: `upload_new`, `upload_revision` (with the expected SHA-1), `create_folder` (P5),
  `rename_node` / `move_node` with a new name (P10), `trash_nodes`; P6's revision uid. Run against the real API in the M2.8 matrix (2026-10-22).
- [x] M2.6 `.pdignore` (§7.7): profile file plus `/.pdignore`, reloaded when it changes; local-only content in staging.
- [x] M2.7 Access control (§11): rules bound to inodes, EROFS (D019), masked write bits, runtime changes with kernel
  invalidation, orphaned rules, config import once per path, `pdmount access set|unset|list|effective`.
- [x] M2.8 Tests:
  - [x] Journal property tests at 10k cases (§15.1): `PROPTEST_CASES=10000 cargo test -p pdmount-core proptests`, about
    140 s; 50 000 cases passed. Restarts and crashes run each engine in its own runtime.
  - [x] Scenarios R1–R7, G1–G7, N1 and A1–A6 in `live`, `remount`, `crash` and `fresh` on the fake
    (`BACKEND=fake tests/scenarios/run-all.sh`, in tmpfs, 13 min). 2026-10-20: 92 of 92 pass (after D032).
  - [x] The same in `live`, `remount` and `fresh` on the real account, under `pdmount-test/`: one run at a time, stop at the
    first HTTP 429, modest G2/G3 datasets (D030).
    - [x] Calibration slice (2026-10-20, user's OK): R1 (`R_FILES=200 R_BIG_MIB=20`) and G3 (`G3_COMMITS=50`) in
      `live` pass; no 429. R1: 201 uploads (21.5 MiB) drained in 318 s; G3: 265 uploads in 531 s (about 0.5 uploads/s,
      bound by per-file round trips). Zero hot-path calls, panics and expired deadlines.
    - [x] The full matrix (2026-10-21 21:25 – 2026-10-22 00:30 CEST, user's OK): R1–R7, G1–G7, N1, A1–A4, A6 in
      `live`, `remount`, `fresh`, 60 of 60 pass, 3.1 h of runs; no HTTP 429, no panics, expired deadlines or hot-path
      calls; the trash never needed emptying. One transient failure, rerun and passed: G7
      `remount` got EIO on reads for a few minutes after its fresh remount (`git fsck` passed, `git status` failed),
      next to the only malformed API reply in the log (an event page without `EventID`); minutes later everything read
      back intact. The daemon did not log why it answered EIO; slow-path EIO answers are now logged at warn level.
      Logs: `target/m2.8/ra{,2}.out`, `target/m2.8/ra{,2}/`.
- [x] M2.9 pjdfstest and fsx, over the fake backend only, never the real account (D030), on tmpfs to spare the disks
  (user request 2026-10-20):
  - [x] Test data in tmpfs: one root variable in `tests/scenarios/lib.sh` (`SCENARIO_ROOT`, default `/dev/shm/pdmount-tests`
    when `/dev/shm` exists, else `~/.cache/pdmount-scenarios`) for the fake drive, datasets and mountpoint; the test
    profile's state (state database, staging, block cache, log) follows through the XDG variables; a small
    `cache.max_bytes` in that profile's config. `/dev/shm` is a 16 GB tmpfs (31 GB RAM).
  - [x] Fake persistence without full rewrites: changes go to an append-only log next to a snapshot that is compacted
    now and then, instead of rewriting `state.json` (15 MB after one scenario matrix) on every change. Every change is
    still on disk before the call returns, because the fake lives in the daemon process (crash mode).
  - [x] Fake growth bounded: keep the last N revisions per file (configurable) and delete their blobs; drop the content of
    trashed nodes; trim the change and event logs with sequence numbers, so `scenario_area`'s mark keeps working.
    Before, the fake kept every revision (1.8 GB, 23 400 blobs after one matrix).
  - [x] Build pjdfstest and fsx from source as the sandbox user in `<tools dir>/` (Handoff notes).
  - [x] The pjdfstest subset (§15.1): `tests/pjdfstest.sh`, 149 test files, 771 assertions pass; every failure is listed
    with its reason in `tests/pjdfstest.list` (other users, unsupported types, directory nlink, quota ENOSPC). It found
    three bugs, fixed: atime was not kept (§8.5), an open unlinked file reported nlink 1, ftruncate through a writable
    handle checked the mode again (EACCES for a file created with mode 0).
  - [x] fsx with mmap for 6 h: `tests/fsx.sh` (two instances, 256 KiB and 8 MiB files). The first run (2026-10-20
    23:44 CEST) found a race: the 256 KiB instance passed (7 356 225 operations), the 8 MiB one died of SIGBUS after
    about 5 h 44 min. A write or truncation released the staging lock before it raised `content_gen`, so an upload
    commit in between marked the file clean and dropped the staging: the write was lost and the size outgrew the
    revision (short reads, so the kernel cut the size and mmap faulted). Fixed (DESIGN.md §4.3, §7.4) with the test
    `writes_racing_upload_commits_are_kept`, which lost writes on every run before the fix. The second run (06:53) filled
    the 16 GB tmpfs after 13 min: the SQLite WAL had grown to 14 GB (database 4.8 MB), because under steady writes a
    passive checkpoint never catches up with the writer, so the WAL never starts over. Fixed with a `TRUNCATE`
    checkpoint once 64 MiB is left after a passive one (DESIGN.md §4.3), test `steady_writes_keep_the_wal_bounded`;
    the WAL now stays under about 130 MB under fsx. Run on the sync thread's own connection, that checkpoint lost row
    writes in turn ("store write failed: database is locked", 1 581 times in the third fsx run, which was stopped; the
    matrix's one failure, G2 `fresh`, a row left pending): the writer's transactions got `SQLITE_BUSY` while it held
    the database. `BEGIN IMMEDIATE` fixed the unit test but the matrix still logged 35 such errors, so the `TRUNCATE`
    checkpoint now runs on the writer between two batches, asked for by the sync thread (§4.3); the writer's
    transactions are deferred again, as before. The test now also reads before writing, runs a concurrent reader,
    idles now and then and counts the rows (it lost 43–66 of 10 000 with the checkpoint on the other connection).
    The fifth run with the same seeds (1792532643/4, 2026-10-21 08:24–14:24 CEST) passes: 293 720 176 and 77 959 489
    operations, no panics or expired deadlines, no hot-path network calls, no store errors; the WAL stayed at 91 MB.
  - The first three items also took the scenario matrix (M2.8) off the disk (DESIGN.md §15.1, §15.3).
- [x] M2.10 Event-based sync, brought forward from M3 so that PdMount follows the official SDK's operational
  requirements before the real-account matrix (D033). The backend side exists: `latest_event_id`, `poll_events` with
  `more`/`refresh` in the Proton adapter and the fake; the first mount stores the cursor (`event_cursor`) and uploads
  record `own_revisions`.
  - [x] Block downloads capped at 5 over all priorities, one below C#'s 6 (`DOWNLOADS` in `cache.rs`; test
    `at_most_five_blocks_download_at_once`).
  - [x] `sync.poll_interval` (default and minimum 30 s) replaces the unused `poll_active`/`poll_normal`/`poll_idle`.
  - [x] Event loop (§9.2, `crates/pdmount-core/src/events.rs`): resumes from the stored cursor at mount (startup
    revalidation is gone); polls every `poll_interval`, drains `more` at once; after errors waits the interval times
    1, 1, 2, 3, 5, 8, 13 with jitter, or a longer `Retry-After`; the cursor is queued after the page's rows.
  - [x] Applying events (§9.3, D034, accepted 2026-10-20): batched `get_nodes` for known links or children of listed
    directories; echoes skipped; the listed directories a change touches are listed again, a directory a node left
    after the one it entered, so remote changes go through `Tree::apply_listing_at` (moves keep inodes and listed subtrees).
  - [x] Echo suppression (§7.5): a node equal to the tree's remote state (parent, name, active revision) costs no
    listing; uploads in flight are protected by `remote_stamp` and pending content.
  - [x] Dirty or pending inodes: the listing rules keep local changes (content conflicts park at upload, remote deletes
    resurrect); M3's conflict engine refines this.
  - [x] Refresh (§9.4): in the background, events keep flowing from the fresh cursor, the cursor is stored only after a
    successful pass, a refresh asked for meanwhile repeats it. D025 superseded by D034.
  - [x] Tests on the fake: 10 event tests (every kind, moves between listed directories, echoes, local changes kept,
    pages and cursor across a restart, refresh, events during a refresh, back-off steps, listing order); the property
    tests with another device's write/create/rename/trash at clean points (10 000 cases pass; they found two bugs, see
    D034); scenario E1 (`pdmount fake rename|trash|write` while mounted; visible after 28–29 s) in all four modes.
  - [x] Real-account check of the event stream (2026-10-20, no 429): one log line per applied page (kinds, resolved,
    echoes, listings). It found that `get_nodes` answered from the SDK's entity cache, stale after revisions and other
    devices' changes (F14); fixed by fetching each node fresh (D035, accepted; batched by P13). After the fix every own change of the
    check and of the calibration (436 creates, a rename, an overwrite) was an echo; a trash still costs one listing.
    Event kinds: Create, UpdateMetadata for a new revision, UpdateContent for a rename and a trash (§9.3).

### M3 tasks (in order)

Specifications: `docs/plans/m3.md` (one task per session, one commit per task, D039). Exit criteria: DESIGN.md §16.

- [x] M3.0 Plan into the repo, decisions D037–D039, SLO amendment (§16), this checklist; tag `m3-start`
- [x] M3.1 Fork patches P14 and P15 (D044), real-API verification of Q1/Q6: results in `docs/plans/m3.md`, "M3.1 outcomes"
- [x] M3.2 Error classification fixes in the Proton adapter (connection errors, body 401, block downloads)
- [x] M3.3 Fake groundwork: clients, pause points, check toggles, revision metadata, fault file, CLI
- [x] M3.4 Conflict naming (pure function)
- [x] M3.5 Device identity, clock and namer in the engine and tree
- [x] M3.6 Conflict registry, migration 0003, persisted `remote_newer`
- [x] M3.7 Tree resolution primitives
- [x] M3.8 Listing rules: layer 1, remote deletes, rename/rename, tombstone revival, name clashes (D040)
- [x] M3.9 Upload path: layers 2 and 3, identical content, metadata-only races, edit/edit split
- [x] M3.10 Create/create (files and folders)
- [x] M3.11 Namespace executor: rename/rename, move cycles, local delete vs remote edit, folder delete
- [x] M3.12 P14 wiring in the adapter and the M3.1 error codes
- [x] M3.13 ~~Revision post-check~~ skipped by the user (D043): drafts are exclusive per file; only a restore can race
- [x] M3.14 Surfacing: `conflicts` CLI, status, xattrs, notification hook
- [x] M3.15 Health: connectivity state, offline mode, probe (D041)
- [x] M3.16 Auth: reactive 401, rotation, proactive refresh, `needs_login`, daemon login, `mount` login (D042)
- [x] M3.17 Property tests: two devices plus an app; "no acknowledged content unreachable", "two cores converge" (D046)
- [x] M3.18 Scenarios: `second` mode, `m1`…`m7`, `e2`, CI (D047)
- [x] M3.19.1 RAM cache at working-set size (D049)
- [x] M3.19.2 Block pool reserved at startup; the RAM cache and `seed` use it (D049)
- [x] M3.19.3 Reads through the pool: disk hits, downloads, replies (D049)
- [x] M3.19 Soak script and the 3 h run on the fake (D048)
- [x] M3.20 Real-account runs: `second` mode and selected M scenarios (user-gated, D030)
- [x] M3.21 Exit check and documentation consistency pass (Opus)

### M4 tasks

Specifications: `docs/plans/m4.md` (one commit per task; several tasks per session as its "Sessions" table recommends,
D056). `[full]` needs the full `scripts/ci.sh`; the others `--quick` (D084). M4.15 is the real-account run, gated by the user. Exit criteria: DESIGN.md §16 (measured as D057 defines in M4.3).

- [x] M4.0 Plan into the repo, decisions D056 and D059, DESIGN §14 autostart, this checklist; tag `m4-start`
- [x] M4.0.1 First security review, whole codebase (Opus; reviewers on Fable); D070 threat model. 1 High, 5 Medium
- [x] M4.0.2.1 Secrets out of logs: fork P16, crate-wide SDK log filter, log 0600, no sign-in link in log/notify (S-1–S-3, D071)
- [x] M4.0.2.2 Manifest verification on block-map reads: fork P17 (S-4, S-11)
- [x] M4.0.2.3 Bounds on remote claimed sizes (S-5, S-6)
- [x] M4.0.2.4 Test-script safety: `rm -rf` targets, private `/dev/shm` roots (S-7, S-8)
- [x] M4.1 Latency histograms, gauges, `stats --json/--reset`, slow-request log, Prometheus textfile
- [x] M4.2 Fake network profile (RTT, shared bandwidth) for running daemons; E19 fake fixes
- [x] M4.3 Exit benchmark harness `scripts/bench/m4.sh`, datasets, SLO checker (D057)
- [x] M4.4 Staging descriptors on demand (D063)
- [x] M4.5 Baseline measurement, profiling and triage (Opus); D065, D066
- [x] M4.6.1 Store writes: cached statements, commit waiters (E2, E12)
- [x] M4.6.2 Staging without a sidecar for new files (D067; the parallel data and WAL flush was measured and dropped)
- [x] M4.6.3 Benchmark harness: a stable git row (D057)
- [x] M4.6.4 Proton block buffer sized once (E14)
- [x] M4.7 Fork patch P18 and P7 wiring (D058)
- [x] M4.8 Writeback-cache experiment (D064: stays off; D068; D072 directory pages)
- [x] M4.9 Disk cache: protections, ordered eviction, orphan sweep, `cache stats/gc/wipe`
- [x] M4.10 Pins (D060)
- [x] M4.11 Queue tooling and `sync [<path>]` (D061)
- [x] M4.12 Operations: shutdown grace (D062), `mount -o ro`, `fsync.remote_paths`, log rotation, status additions
- [x] M4.13 `autostart enable/disable` (D059), `doctor` line
- [x] M4.14 User guide and reference consistency
- [x] M4.15 Real-account run: P7 and Q7 (user-gated, D030)
- [x] [full] M4.16 Exit check, security review of the M4 changes (Fable), documentation pass, M4 ticked (Opus)
- [x] M4.17 Fixes of High/Critical findings of that review: none found, not needed

### M5 tasks

Start after M4. Specifications: `docs/plans/m5.md`.

- [x] M5.0 Probe of logout and shutdown on Gentoo and Debian (D091)
- [x] [full] M5.1 Flush on SIGTERM and at PrepareForShutdown, delay lock, notification (D075, D091, D092)
- [x] M5.2 Warning at start when a flush did not finish (D095)
- [x] [full] M5.3 Daemon under a supervisor: readiness, stale mount, `unmount` (D093)
- [x] M5.4 `pdmount service`, OpenRC (D074, D094)
- [x] M5.5 `pdmount service`, systemd (D094)
- [x] M5.6 Manual runs on Gentoo and Debian (user)
- [x] [full] M5.7 Pending marker (D076, D096)
- [x] M5.9 Probe of the further roots, read-only on the real account (D107; question 3 waits for a device, question 6's desktop part not run)
- [x] [full] M5.10 Several roots in one daemon (D079, D080, D110), bulk-read guard (D081, D111)
  - [x] M5.10a Tree shape: engines per tree, router, write gate, pollers, `[[roots]]`, fake volumes; per-mount
    status/unmount/`-o ro` (X14); roots mount after a keyring wait (D110 amended, X13)
  - [x] M5.10a cache part: profile-wide `cache.max_bytes` across trees (D110 amended)
  - [x] M5.10b Bulk-read guard (D081, D111)
- ~~M5.11 Computers, read-only~~ out of M5's scope (D122)
- [x] [full] M5.12 Shared-with-me, read-only (D112)
- [x] [full] M5.13 Photos, read-only, folders in stages and stored thumbnails (D081)
  - [x] M5.13a Photos tree, folders in stages, reads (D113)
  - [x] M5.13b Stored thumbnails (D081, D107, D115)
- [x] [full] M5.14a Read-write for shares where the role allows (D080; real-account check in the editor test share, D028 amended)
- ~~M5.14b Read-write for Computers~~ out of M5's scope (D122)
- [x] M5.15 Release archive with cargo-dist, GitHub CI (D097)
- [x] [full] M5.17 The desktop hands its session bus to the service; a daemon without a keyring waits (D102, finding 6)
- [x] M5.16 Session bus check in `doctor`, Secret Service ownership before keyring calls (D100, D101)
- [x] [full] M5.8 Exit check, security review, documentation (last; D124–D128)

### M6 tasks

Specifications: `docs/plans/m6.md`.

- [x] [full] M6.0.1 SDK fork rebase onto upstream `v0.5.1` (D099); P19 added
- [x] M6.0.2 Parity check against the official SDK (D099): `docs/sdk-parity.md`, 4 High (W1, R1, R2, R3)
- [x] M6.0.3 Security review: PdMount since M5.8, the release pipeline, the rebased fork (Opus; reviewers on Fable): 1 High (V-1)
- [x] M6.0.4 Fixes: High/Critical review findings, and the parity findings the user picks (after M6.0.2, M6.0.3, M6.0.5): V-1–V-7, V-12–V-14, P20–P28, P2/P3/P4/P19 amended
- [x] M6.0.5 Evaluation of the community SDK `narrrl/proton-sdk-rs`: `docs/sdk-evaluation-narrrl.md`, recommends staying on rs2
- [x] [full] M6.0.7 Signatures verified at server time (V-8, fork P29) and a bounded server-time offset (V-9, P19 amended); M6.0.3 findings, user 2026-11-19; before M6.0.6
- [x] [full] M6.0.8 Event polling parity: the share in use back to the background rate, jitter on every wait (E2, E1, E3, F11; user 2026-11-19)
- [x] [full] M6.0.9 Backend adapter parity: unknown shared-with-me types skipped, block target refresh, rename/move codes by state (F1, R6, N2; user 2026-11-19)
- [x] [full] M6.0.6 Unverified signatures: a mode per root (refuse in My Files and Photos, warn in shares), `signatures list`, `check` and `accept`, a notification (D132 amended, user)
- [x] M6.0.10 `cache wipe` for every mount: a path in Photos or a share wipes its blocks there, no path wipes every tree (user 2026-11-19)
- [x] [full] M6.0.11 Large-file reads: Photos readahead, block lists by range, readahead held until the pattern is known (user 2026-11-19)
- [x] M6.1 Notifications over D-Bus, replacing `notify-send`
- [x] M6.2 Conflict notifications with name, kind and actions (D077)
- [x] [full] M6.3 Conflicts missed while no desktop ran
- [x] [full] M6.4 Slow-download notification with the file's name, `notify.downloads` (D137, user 2026-11-20); after M6.1, alongside M6.2
- [x] [full] M6.5 Exit check, security review, documentation

## Done

- [x] 2026-10-19 Design documents: DESIGN.md, docs/pdcli-evaluation.md, docs/sdk-patches.md, README.md (`13d1e45`).
- [x] 2026-10-19 SDK fork bare repo created (M0.1, D022).
- [x] 2026-10-19 SDK patches P1–P12 (M0.2), fork `pdmount` `8c7ff8b`.
- [x] 2026-10-19 M0.3–M0.7: workspace, backend, auth, doctor, local CI.
- [x] 2026-10-19 Handoff docs: AGENTS.md, CLAUDE.md, docs/decisions.md, TODO.md (the commit after `13d1e45`; `git log -1 -- AGENTS.md`).
- [x] 2026-10-19 M0 exit check passed (browser opening waived).
- [x] 2026-10-20 D011–D020 and D025–D027 accepted by the user.
- [x] 2026-10-20 M2.0: D024 keyring hang reproduced with `scripts/repro/keyring-d024.sh`.
- [x] 2026-10-20 M2.0b: D029 secret storage modes, replacing D024.
- [x] 2026-10-20 D030: stress and conformance tests only on the fake.
- [x] 2026-10-20 D031 accepted by the user: permission checks in the daemon.
- [x] 2026-10-19 M1 read-only mount; exit check passed on the real account with the dataset uploaded by the web client.
  The sha256 of all 1004 files matched (the 2 GiB file included), with exact sizes. R6 and the G6 read side passed in
  `live` and `fresh` mode, and kill -9 → `unmount --force` → mount recovered. Throughout: `hot_path_network_calls = 0`,
  `deadline_expired = 0`, `handler_panics = 0`. Timings: sha live 104 s, sha fresh 553 s, R6 fresh 290 s, G6 fresh 18 s.
