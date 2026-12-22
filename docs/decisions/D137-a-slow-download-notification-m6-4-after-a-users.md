# D137 — A slow-download notification (M6.4): after a user's read has waited 5 s for a file's blocks, a notification names the file and its size; one per file per 10 min, summed beyond three per 30 s, closed when the wait ends; `notify.downloads` (default `true`) turns it off
- **Status:** accepted
- **Decided by:** user (claude: the 5 s wait, the limits, the setting's name)
- **Date:** 2026-11-20
- **Context:** the user opened a ~650 MiB phone video from the Photos mount in a file manager and waited minutes with
  nothing on screen. M6.0.11 made the first frame sooner, but a large file on a slow link still takes as long as its
  blocks take. The question left open was whether a notification may show the file's name.
- **Decision:**
  - When a read the user waits for (not a scan read, D081, D111) has waited 5 s for a file's blocks, in any tree, a
    notification "PdMount: downloading" names the file (not its path) and its size, cleaned and escaped like every
    remote name (D070, D139).
  - At most one per file per 10 minutes and three per 30 s (`notify::client::Burst`), the rest summed in one, which counts as
    one of the three; closed when the wait ends, where the notification service supports it, and every one still open
    when the daemon stops.
  - `notify.downloads` in the `[notify]` table (Appendix B), default `true`; `false` turns it off: the daemon then does
    not subscribe, and the engine measures nothing. `notify.conflicts` and `notify.conflict_names` (D139) are in the
    same table.
  - Sent over D-Bus (D138), so the name is not in a process's arguments as it would be with `notify-send`.
- **Alternatives:** no name ("a file is downloading"): says too little when several files open; the name only when
  `notify.conflict_names` allows: ties two kinds of notification to one setting; a progress bar: the notification
  spec's `value` hint is not widely shown.
- **Consequences:** a file's name can appear on screen, and on a lock screen that shows notifications; set
  `notify.downloads = false` to avoid that. A thumbnailer or indexer reading files does not cause notifications.
- **Refs:** docs/plans/m6.md M6.4; docs/design/06-read-path.md §6.4, docs/design/14-cli-socket-operations.md §14.4, docs/design/15-testing-strategy.md §15.3 (X20), docs/design/appendix-b-configuration.md; D070, D077, D081, D111, D135, D138,
  D139; `crates/pdmount-core/src/slow.rs`, `crates/pdmount/src/notify/downloads.rs`. Accepted by user 2026-11-20: the file's
  name shown, a setting to turn it off, on by default; the timing and limits proposed by claude.
