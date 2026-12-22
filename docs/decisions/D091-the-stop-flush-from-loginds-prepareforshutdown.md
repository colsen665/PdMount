# D091 — The stop flush: from logind's PrepareForShutdown under a delay lock or the stop signal, one `shutdown_grace` for flush and running steps, back-offs kept, the daemon stays mounted after PrepareForShutdown, a second signal stops at once, SIGHUP flushes, notification, zbus 5 (amends D075)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; consolidated 2026-11-17
- **Context:** M5.0's probe (docs/plans/m5.md, "Results"). On Gentoo (OpenRC, elogind) a shutdown kills user services about
  16 s after their SIGTERM, whatever the unit's stop timeout, so D075's 90 s does not hold there; the network stays up to the
  end, and logout gives the full time. On Debian (systemd) a shutdown allows about 120 s, and the session bus is gone at
  SIGTERM. Both logind implementations send PrepareForShutdown before a shutdown they start and honour delay locks; with
  `InhibitDelayMaxSec` at 180 s, elogind held a reboot for 120 s with the network, the session bus and the desktop up.
  Root's `poweroff` and `reboot` on OpenRC bypass logind. M5.1 also had to settle the deadline against D062's wait, back-offs
  in the barrier, the daemon after a PrepareForShutdown flush, a second signal, SIGHUP (D026 ignored it; D075, user, flushes
  on it) and which `zbus` to take.
- **Decision:**
  - While mounted, the daemon holds a logind delay lock for `shutdown`. The flush starts at the first of PrepareForShutdown(true)
    (counted only from the owner of `org.freedesktop.login1`) and a stop signal; without logind or the lock, the signal alone
    starts it, as in D075. SIGHUP stops the daemon after a flush (replaces D026's "it ignores SIGHUP").
  - One `shutdown_grace`, from the first trigger, covers the flush and D062's wait for running steps.
  - The barrier keeps back-offs: an entry in its back-off after a failure starts at its end, not at once.
  - After PrepareForShutdown the daemon stays mounted until the shutdown's SIGTERM.
  - A second signal ends the waits at once.
  - A queue that is not empty at PrepareForShutdown gets a desktop notification.
  - Limits outside the daemon are reported, not changed: `service install` prints elogind's drop-in, `doctor` warns.
  - `zbus` 5.19, system bus only: 6.x was four weeks old, with its codec rewritten (zvariant merged in) and parser fixes in
    each point release; 5.19 had been out since August 2026. It adds about 20 crates to `Cargo.lock` against about 8 for
    6.2; M6.1 may move to 6. Review: `docs/security/threat-model.md`, "Dependencies".
- **Alternatives:**
  - A root `/etc/conf.d/user.<user>` (`retry`, `rc_after`) making OpenRC's shutdown wait: would cover root's `poweroff`, but
    not verified, and it changes how the system stops for all of the user's services. Accepting about 16 s on OpenRC.
  - No notification: the desktop would stay up without a word for up to the grace. claude offered it as optional; the user
    chose it.
  - A grace for the flush and another for running steps: a stop could exceed a unit's stop timeout of grace + 30 s.
  - Forcing back-offs as `sync` does: D075 says rate limits and backoff apply.
  - Stopping at the end of a PrepareForShutdown flush: the desktop still runs during the delay, and a cancelled shutdown
    would leave no mount.
  - Ignoring a second signal, or keeping its stop's waits: the daemon would be killed instead of committing and unmounting
    (OpenRC sends TERM again about a second before KILL, M5.0). Keeping SIGHUP ignored: contradicts D075.
  - zbus 6.2 (fewer crates, but four weeks old); `dbus` through libdbus (blocking; its async layer needs a dispatch thread).
- **Consequences:**
  - A stop takes at most the grace, the 10 s session wait and the commit, as `unmount --force`'s SIGKILL margin (grace + 30 s)
    assumes; after a second signal, about the commit alone.
  - On OpenRC without the root change, a shutdown through logind gives about 5 + 16 s, and root's `poweroff` and `reboot`
    about 16 s: documented limits; M5.2's warning and D076's marker cover what is left. Suspend is not covered.
  - A reboot from the desktop with changes pending keeps the desktop up for up to `shutdown_grace`; one with nothing pending
    is not delayed.
  - An entry rate-limited near a stop may be left for the next mount. A barrier entry written again during the flush stays
    in it, so a file written without pause can keep the flush to the deadline.
  - `zbus`, planned for M6.1 (D077), arrived in M5.1 with its review against D070.
- **Refs:** docs/design/04-concurrency.md §4.4, App. B; docs/plans/m5.md M5.0 results, M5.1; docs/security/threat-model.md;
  `crates/pdmount/src/service/flush.rs`, `crates/pdmount/src/service/logind.rs`; D026, D062, D070, D074, D075, D077.
  - Merged from: D091 (user, 2026-11-12), D092 (claude, 2026-11-12).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.4.7, §14.4.4 (elogind), §14.4.1 (unit order), docs/design/15-testing-strategy.md §15.3.7 (X1–X3, X11).
