# 1. Goals, non-goals, requirements

## 1.1 Requirements

| ID | Requirement | Where addressed |
|---|---|---|
| RQ1 | `rsync` and `git` work correctly in and out of the mount. Their scenarios are the milestone functional tests | 15-testing-strategy.md §15, 16-milestones.md §16 |
| RQ2 | Low latency: working in the mount feels close to a local disk | 05-low-latency.md §5 |
| RQ3 | Use from several devices at once (PdMount instances and the official apps). Conflicting changes are expected and must never lose data | 10-multi-device-conflicts.md §10 |
| RQ4 | Per-path access control: a path and its sub-entries are Read or Read+Write. Rules are changed and listed at runtime with the CLI | 11-access-control.md §11 |
| RQ5 | Web authentication either opens the link in the default browser or only prints it on the command line | 12-authentication-session.md §12.2 |
| RQ6 | Crash-safe: acknowledged writes survive a daemon crash; fsync'd writes also survive a power loss; both are uploaded later | 04-concurrency.md §4.3, 05-low-latency.md §5.6, 07-write-path.md §7, 09-sync-engine.md §9 |
| RQ7 | A mount never hangs indefinitely, and recovery never needs a reboot | 04-concurrency.md §4, 14-cli-socket-operations.md §14.4 |
| RQ8 | Scope is My Files read-write; from M5, writable shares read-write, and other shares and Photos read-only, as further roots (D078–D081); Computers out of M5's scope (D122) | 14-cli-socket-operations.md §14.5 |

## 1.2 Non-goals (v1)

- Trash as a browsable tree. (Shared-with-me, Computers/Devices and Photos were non-goals until M5, D078.)
- Symlinks, hardlinks, device nodes, and arbitrary extended attributes.
- Multi-user mounts (`allow_other`); Windows and macOS.
- Real-time collaboration semantics. Concurrent writers on the same file get conflict copies, not merges.

## 1.3 Design principles

1. **Local first.** The local metadata store and staging area are authoritative for what the kernel sees. The network is
   never on the hot path (05-low-latency.md §5).
2. **Desired-state reconciliation.** The journal records *what the remote side should look like* per inode, not a list of
   past operations. Coalescing and reordering follow from that (08-namespace-operations.md §8.2).
3. **Never destroy a version.** Every byte acknowledged to an application ends up at its name, in a conflict copy, in revision
   history, or in the Proton trash (10-multi-device-conflicts.md §10).
4. **Bounded everything.** Deadlines on every slow path, bounded queues, bounded caches, and backoff on every retry.
5. **The SDK sits behind a trait.** Gaps in the community SDK are fixed in a fork and upstreamed. The core never sees SDK types (03-architecture.md §3).
