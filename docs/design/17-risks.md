# 17. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Proton cryptography migration (end 2026 / early 2027, `cs/README.md:23-28`) | Old clients stop interoperating | The `Backend` trait isolates crypto. Keep the fork small. `doctor` checks versions. Drain the queue before upgrading |
| Community SDK maturity (pre-1.0, single maintainer; F1–F9) | Bugs and API churn | Pinned fork, patches upstreamed, contract tests against the fake encoding protocol assumptions |
| A version restore by another client lands while our revision draft of that file is open (`CurrentRevisionID` is not checked at commit, 10-multi-device-conflicts.md §10.4) | Our commit replaces the restored version without a conflict copy | Needs a restore of the same file during the seconds of an upload; the restored revision stays in the history (D043) |
| A local delete is uploaded while another device writes a new revision of the file (trash has no server precondition, 10-multi-device-conflicts.md §10.5) | The new revision goes to the trash with the file | The pre-check (`active_rev == base_rev`) narrows the window to the seconds between it and the trash call; the trash is recoverable |
| The daemon crashes between a conflict and the group commit of its record (10-multi-device-conflicts.md §10.8) | The conflict copy exists, but `conflicts list` does not show it | The copy carries the conflict name (10-multi-device-conflicts.md §10.7) and is never lost; only the record and its notice are |
| The soak runs 3 h instead of 24 h (D048) | Slow memory or disk growth and rare long-run faults may go unseen before the M3 exit | Fault loops run often enough to recur several times in 3 h; the RSS check compares windows relative to the run length; a longer run needs only `SOAK_DURATION` |
| A client crashes with a revision draft open | Other clients cannot upload that file until the crashed client uploads it again (P11 removes its own stale draft) or the server collects the draft | Other devices treat the refusal as transient and retry with backoff (10-multi-device-conflicts.md §10.4) |
| Rate limits under git/rsync workloads (thousands of small uploads) | 429 lockouts | Debounce and coalescing, 4 upload workers, adaptive backoff honouring `Retry-After`, prefetch budgets |
| Metadata-only revisions re-upload content | Bandwidth, revision history growth | 30 s coalescing; `upload.meta_revision` policy; visible in `queue list` |
| Plaintext staging and local-only files | Local data exposure | Mode 0700; recommend full-disk encryption; block cache encrypted |
| No remote atomic rename-over when the source is already remote | Short window with the name missing remotely | Rare in practice (temps are never uploaded); logged |
| Two concurrent git writers on one working tree | Repository-level inconsistency | Documented single-writer rule (10-multi-device-conflicts.md §10.9); conflict copies as a last resort |
| `AutoUnmount` requires `user_allow_other` | Stale mount after a crash | `unmount --force`, `doctor` guidance |
| FUSE_INTERRUPT not supported by fuser | Stuck requests | Deadlines on every slow path; Reply drop → EIO |
| Some notification servers turn address-like names into links (security review 2026-11-20, V-5) | A shared file named like an address can put a link into a PdMount notification, one click away | Accepted (user, 2026-12-22): the file manager shows the same name, nothing on the disk changes, and a fix could not be checked without GNOME and dunst desktops (D142) |
| Terms of service | Account action | Honest app version, event-based sync, backoff, third-party notice, no Proton branding |
