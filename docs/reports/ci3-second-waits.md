# CI.3: where the `second` runs wait

Where the time of `r1`, `r3`, `g3` and `a1` in `second` mode goes, in the order before the scenario lanes and in a lane
of their own (`docs/plans/ci-speed.md`, CI.3). Measured on 2026-12-19 at `d1b6a01`, fake backend, development machine.
A is the device that writes, B the second one. Observations and inferences are marked where both occur.

## Result

- **`a1 [second]` takes 435 s in the old order because device A is behind, not B** (the plan had assumed B). A needs
  322 s to apply 29 pages of events, because the event sync waits in the same queue as small-file prefetch.
- The queue is filled by `g3 [second]`: its first step deletes the 200-commit repository that `g3 [live]` and `[crash]`
  left (1 139 items, 254 object directories). `rm -rf` opens each directory, and each opened directory starts a
  prefetch task.
- **All of that prefetch was for files already in A's cache:** 830 blocks read from the disk cache, none from the
  backend. Each still took a paced turn of 500 ms.
- With small-file prefetch off (configuration only), `a1 [second]` takes 49 s in the old order, the four runs together
  194 s instead of 649 s.
- The same delay can occur outside the tests (inference): after a large tree is deleted or browsed, changes from other
  devices can arrive minutes late, against the 40 s of D037.

## Times

Seconds, one traced run per row. "Catches up" is the wait for a barrier marker in `prepare_mount` (`send_marker`), after
the writer's queue is empty; "marker" is the wait for the scenario's own marker in `verify_cycle`.

| Order | Run | Total | `prepare_mount` | B catches up | A catches up | Scenario's steps | Marker on B | Check on B |
|---|---|---|---|---|---|---|---|---|
| Old | r1 | 68.6 | 41.6 | 30.0 | 7.0 | 0.5 | 16.0 | 4.3 |
| | r3 | 74.1 | 63.6 | 1.0 | 58.1 | 3.9 | 3.0 | 1.3 |
| | g3 | 71.2 | 42.6 | 36.1 | 2.0 | 2.1 | 19.1 | 1.9 |
| | **a1** | **435.0** | **422.9** | **96.3** | **322.1** | 0.5 | 6.0 | 0.1 |
| Own lane's order, alone | r1 | 106.8 | 70.7 | 31.1 | 28.1 | 0.3 | 25.1 | 4.3 |
| | r3 | 95.2 | 61.7 | 29.1 | 28.1 | 2.8 | 27.1 | 1.3 |
| | g3 | 98.7 | 64.7 | 32.1 | 28.1 | 1.6 | 26.1 | 1.9 |
| | **a1** | **104.7** | **95.8** | **71.3** | 20.1 | 0.4 | 3.0 | 0.1 |

The rest of each total is mostly waiting for upload queues (2 s per barrier, 2–6 s before the scenario's marker).

The `second` lane of the full run on `25c6fa4` (whole seconds, from the scenario logs; its root had been used by an
earlier run, so each scenario first deletes its old area):

| Run | Total | B catches up | A catches up | Marker on B |
|---|---|---|---|---|
| r1 | 87 | 32 | 27 | 12 |
| r3 | 103 | 29 | 35 | 28 |
| g3 | 64 | 28 | 16 | 7 |
| a1 | 129 | 95 | 10 | 14 |

## Events applied first

Pages applied while the barriers of `prepare_mount` waited (at most 50 events each):

| Order | Run | B: pages, events | B: longest gap | A: pages, events | A: longest gap |
|---|---|---|---|---|---|
| Old | r1 | 1, 1 | – | 1, 2 | – |
| | r3 | 3, 137 | 1 s | 9, 438 | 11 s |
| | g3 | 1, 2 | – | 4, 186 | 1 s |
| | a1 | 27, 1 330 | 45 s | 29, 1 430 | 108 s |
| Own | r1 | 2, 2 | 31 s (a poll) | 1, 2 | – |
| | r3 | 1, 2 | – | 1, 2 | – |
| | g3 | 4, 172 | 10 s | 1, 2 | – |
| | a1 | 4, 189 | 13 s | 1, 2 | – |

The number of events is not what costs the time. An undisturbed page takes 1–2 s; the 29 pages on A came after gaps of
108, 74, 43, 23, 12, 5, 3 and then 1–2 s.

## Where the devices wait

1. **The poll interval (30 s, D033).** An idle device sees a marker at its next poll. In the lane's order this is nearly
   all of the waiting, up to three times per run, about 28 s each.
2. **Paced work (D027).** Every step of the event sync (the poll, `get_nodes`, each listing) takes a turn of the
   session's gate (`gate.rs`), one start per 500 ms. Prefetch takes turns in the same first-come queue. Each opened
   directory has its own prefetch task (`prefetch_dir`), and each task waits for one file's turn at a time. With n
   tasks waiting, each step of the sync waits about n × 500 ms: 108 s for one poll means about 216 tasks. As tasks
   finish, the gaps shrink, which is the sequence above.

The event sync's patience (D120) does not help: it limits the wait for user requests, not for the queue.

`prefetch_dir` takes its turn before it looks in the cache. On A, between the end of `g3 [second]` and the end of
`a1 [second]`, the cache counters rose by 830 disk hits, 0 misses and 0 prefetched blocks. 830 turns are 415 s; from the
`rm -rf` to the last long page passed 418 s. On B the cause is the same: the check of `g3` (`git fsck`) opens the object
directories there.

**Check of the cause.** The same two orders with `prefetch_small_files = "0KiB"` in both profiles, nothing else changed:

| | Old order | With prefetch off | Own lane's order | With prefetch off |
|---|---|---|---|---|
| a1: B catches up | 96.3 | 15.1 | 71.3 | 4.0 |
| a1: A catches up | 322.1 | 1.0 | 20.1 | 27.1 |
| a1 total | 435.0 | 49.0 | 104.7 | 68.6 |
| r1, r3, g3 and a1 | 648.9 | 193.5 | 405.4 | 337.5 |

## What would cut the wait

None of these loosens an assertion or shortens a timer, and none raises the rate of API requests (D033). The savings are
inferences from the runs with prefetch off.

| | Change | Expected saving |
|---|---|---|
| 1 | Prefetch looks in the cache first and takes a turn only for a file that needs a request | Old order: about 455 s of 649 s. Lane: about 70 s of 405 s |
| 2 | The gate serves waiting steps of the event sync before waiting prefetch; spacing unchanged | About the same here. Also covers prefetch that does need requests, as in a large tree opened for the first time |
| 3 | `prepare_mount` drains both queues, then sends both barrier markers at once instead of one after the other | Lane: about 60 s more. Test code only |

**Recommendation:** 1 and 2 together. 1 removes turns that do nothing; 2 keeps remote changes within D037's bound when
prefetch is useful. Both change the product (`engine/prefetch.rs`, `gate.rs`); 2 amends D120. 3 is optional: a device
then applies the other's marker while its own is under way, so it needs a check that this starts no extra uploads.

The default full run gains little from this alone: it ends with its longest lane, and `second` (463 s) is not it
(507 s). The lanes would have to be balanced again. `--lanes 1` would gain about 7.5 min. The main reason for 1 and 2 is
the delay for users.

## Outcome (2026-12-20)

Changes 1 and 2 are built (D152); 3 is not. The same two orders, measured again with the method below, seconds:

| | Old order before | Now | Own lane's order before | Now |
|---|---|---|---|---|
| a1: B catches up | 96.3 | 14.0 | 71.3 | 27.1 |
| a1: A catches up | 322.1 | 2.0 | 20.1 | 29.1 |
| a1 total | 435.0 | 47.6 | 104.7 | 91.8 |
| r1, r3, g3 and a1 | 648.9 | 192.0 | 405.4 | 365.0 |

- **Old order:** as estimated (about 455 s expected, 457 s measured). After a full page, the next came within 1.0 s on A
  and 1.8 s on B; the longest gap was 108 s before.
- **Own lane's order:** 40 s instead of the estimated 70 s. No page waits for prefetch any more; what is left are polls
  (27–31 s each), and how many a run meets depends on when it starts. One run per order.
- **Full run, six lanes:** lane `second` took 346 s with changes 1 and 2 and 443 s on the final state, against 463 s
  before; the spread between runs is as large as the gain.

## Method and limits

- Old order: the `live`/`crash` set with the CI's sizes, then the four `second` runs, in one new root; the scenarios
  that followed them in the old full run are left out. Own order: the four runs in a new root. One run at a time.
- Times come from a timestamped shell trace (`BASH_ENV`, no script changed), pages from the daemons' logs, with
  `RUST_LOG=info,pdmount_core=debug`, counters from `pdmount stats --json`.
- One traced run per order. `a1 [second]` in the old order took 435 s here and 436 s in both earlier sequential runs;
  in its lane 104–129 s.
- The delay for users was not reproduced outside the scenarios or on the real account.
