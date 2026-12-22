# D139 — Conflict notifications (M6.2): one announcer per daemon (three per 30 s for the profile, `notify::client::Burst`), conflicts looked up when sent and only while `open`, path and plain words per kind; one rule for names in notifications (`clean_name`: control, bidirectional and invisible characters, blanks that are letters, slash look-alikes); **Show** by `FileManager1.ShowItems`, `xdg-open` on the folder only on the bus's error reply (absolute `PATH` directories, in `/`, without `NOTIFY_SOCKET`), once per notification; notified when the server took it (M6.5 V-2, V-3, V-6, V-8, V-9)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-20; consolidated 2026-11-20
- **Context:** D077 asks for a notification per `open` conflict with the file's name, what happened and a **Show**
  action; the plan (M6.2) sets three per 30 s with the rest summed, `notify.conflicts` and `notify.conflict_names`.
  Before, each tree announced on its own: My Files "N new conflicts" at most every 30 s, each further tree one
  "conflict in <tree>" per conflict without a limit. The M6.5 security review of the notifications
  (`docs/security/2026-11-20-review/verification.md`, two areas, nothing above Low) found that **Show**'s fallback
  also ran on a bus that did not answer (V-6), that any process of the session could invoke **Show** without limit
  (V-9), that names could still hide or fake text (V-2, V-3), and that the `xdg-open` child inherited a `PATH` lookup
  in the working directory and `NOTIFY_SOCKET` (V-8); the rules below include their fixes.
- **Decision:**
  - One announcer per daemon takes every tree's conflicts, so the limit is the profile's, not each tree's; its limiter
    is a burst of three per 30 s with the rest summed, not one per gap.
  - A conflict is looked up when sent and announced only while still `open`, so the text has the copy's current path
    and a conflict resolved meanwhile is not shown.
  - The body names the file's path (with its tree when the profile has further roots) and what happened;
    `notify.conflict_names = false` leaves out the whole first line, the tree included (a share's name can say as much
    as a file's).
  - One rule for names in every notification (`notify::clean_name`): a name from another device must not reorder,
    split or hide the text or read as a path (D070).
  - **Show** asks the file manager on the bus the notification went to (`ShowItems`); only when that bus answers with an
    error does `xdg-open` run. A bus that does not answer, or fails the user check, gets neither: its address must not
    go to a program (V-6). The `xdg-open` child is looked up in `PATH`'s absolute directories, run in `/` without
    `NOTIFY_SOCKET` (V-8), in its own process group. **Show** acts once per notification (V-9: any process of the
    session can send the signal; servers send it once).
  - A conflict counts as notified when the server took the notification that names or sums it, the point where D140
    records `notified_at`.
- **Alternatives:** the limit per tree (several shares could each send three); `notify::Coalescer` (allows one per
  gap); the text at record time (a path from before the copy's rename, and conflicts resolved within the 30 s still
  shown); `xdg-open` only (it opens the folder without selecting the copy); `ShowFolders` (no selection either); waiting
  for `xdg-open` (some implementations run the file manager in the foreground); a re-check of the bus just before
  `xdg-open` (adds nothing after an error reply on the checked connection); `chdir("/")` for the whole daemon (would
  change how relative paths in commands resolve; the child alone is enough).
- **Consequences:**
  - A desktop without a file manager service and without `xdg-open` gets nothing from **Show** (logged at WARN). A
    **Show** clicked after the daemon restarted does nothing: the new daemon does not know the old ids. A click on
    **Show** while the desktop logs out or the file manager starts slowly opens nothing (the file manager, once
    started, shows the folder itself). A second click on the same notification's **Show** does nothing.
  - `xdg-open` and a file manager it starts are in a process group of their own, so a signal to the daemon's group does
    not end them; under systemd they stay in the service's cgroup, and a stop of the service (its default
    `KillMode=control-group`) ends them. `systemd-run --user --scope` would move them out; it is not used until it can
    be tested under systemd (review of M6, 2026-11-20).
  - Names with ZWJ emoji sequences show U+FFFD between the emoji, as device names already did.
  - Open for M7 or no fix (the user's choice): V-1 (a renamed share keeps its old name in its notifications), V-5
    (names that look like addresses become links on some servers), V-10, V-11 of the review.
- **Refs:** docs/plans/m6.md M6.2, M6.3; docs/design/10-multi-device-conflicts.md §10.8, docs/design/14-cli-socket-operations.md §14.4, docs/design/15-testing-strategy.md §15.3 (X6), docs/design/appendix-b-configuration.md;
  docs/security/2026-11-20-review/ (V-2, V-3, V-6, V-8, V-9); D070, D077, D102, D132, D137, D138, D140, D142;
  `crates/pdmount/src/notify/conflicts.rs` (`Announcer`, `notified`), `notify::client::Burst`, `Engine::conflict_view`,
  `marker::is_hidden`.
  - Merged from: D139 (claude, 2026-11-20, accepted by user 2026-11-20), D141 in part: **Show**'s fallback, once per
    notification, `clean_name`, the `xdg-open` child (claude, 2026-11-20, from the M6.5 review, accepted by user
    2026-11-20).
- **Specified in:** docs/design/10-multi-device-conflicts.md §10.8 ("Desktop notifications": when, the text, the **Show** action, notified),
  docs/design/14-cli-socket-operations.md §14.4.3 (the notification client, `notify::clean_name`), docs/design/15-testing-strategy.md §15.3.8 (X6), App. B (`notify.conflicts`,
  `notify.conflict_names`).
