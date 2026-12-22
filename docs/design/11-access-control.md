# 11. Access control per path (RQ4)

## 11.1 Model

- A rule sets an entry **and all its sub-entries** to `ro` (Read) or `rw` (Read+Write).
- **The nearest rule wins.** The effective mode of an entry is the mode of the closest ancestor-or-self that has a rule. With no rule anywhere, the root default
  applies: `access.default = "rw"`. `mount -o ro` is equivalent to a root rule of `ro`.
- Rules are **bound to the node** (`link_id`, or `ino` for entries not uploaded yet), and they record the path at the time they were set,
  for display.
  - A rule follows its entry through local and remote renames and moves.
  - If the entry is deleted, the rule becomes `orphaned`. It is shown by `list`, never applied to a new entry with the same name, and removed with
    `access unset`.
- Rules are **local to the device and profile**. They are not synced to Proton.

## 11.2 Enforcement

Rules are enforced in the FUSE handlers before any state change. Denied operations return **EROFS**, so rsync and git report "Read-only file
system".

| Operation | Checked against |
|---|---|
| `open` with `O_WRONLY`/`O_RDWR`/`O_TRUNC`, `write`, `setattr` (size, mode, times, owner) | the entry |
| `create`, `mkdir` | the parent directory |
| `unlink`, `rmdir` | the parent directory |
| `rename` | source parent **and** target parent (and the target entry when replaced) |

- Moving an entry with a rule carries the rule. Moving a subtree out of a `ro` area is denied, because its source parent is `ro`.
- **Write gate (D080, D110, D114):** each tree has one, open for My Files; a share's follows its role (14-cli-socket-operations.md §14.5). It is
  checked with the rules above: closed, every operation of the table answers EROFS, reported modes lose their write
  bits and `user.pdmount.access` reads `ro`, as under `mount -o ro`; work already accepted still uploads. It changes at
  runtime (`Engine::set_write_gate`), invalidating the tree's cached attributes; unlike `-o ro` it is not a kernel
  read-only mount.
- **Reported attributes:** in `ro` subtrees, `getattr`/`lookup`/`readdirplus` clear the write bits (`& !0o222`). Tools see read-only
  before they try to write. The stored mode is unchanged, so switching back to `rw` restores the exact original mode.
- **Permission checks** are the daemon's, not the kernel's: the mount has no `default_permissions`, which would answer
  EACCES from the cleared bits before PdMount could answer EROFS (D031). The engine checks the owner bits of the stored mode
  (read, write, search) and answers `access(2)`; EROFS comes first.
- **Remote changes keep syncing into `ro` subtrees.** `ro` blocks local writes; it does not freeze synchronization. Conflict handling is
  unchanged.

## 11.3 Resolution

A check walks up parent links to the nearest rule (bounded by tree depth); with no rules at all it is O(1). A rule change
increments `meta.access_version`. Memoizing per inode is a later option if profiling shows the walk.

## 11.4 Changing rules at runtime

The command goes from the CLI to the control socket to the daemon. No remount is needed.

1. Resolve `<path>` to an inode (listing it if needed). Reject paths outside the mount.
2. Persist the rule and bump `access_version` in one durable transaction.
3. Queue `inval_inode` for every inode in the subtree that is cached by the kernel, so the reported mode bits update without waiting for the TTL.
4. Switching to `ro` while writable handles are open:
   - New write opens are refused.
   - Later `write`/`setattr` calls on already-open handles return EROFS.
   - Content already accepted (dirty or in staging) and queued journal items **still upload**: they were acknowledged before the switch.
     `access set` prints how many pending items fall inside the subtree.

## 11.5 CLI

Following the CLI convention, the path is always the last argument (14-cli-socket-operations.md §14.1).

```
pdmount access set ro|rw <path>     # create or replace the rule on <path>
pdmount access unset <path>         # remove the rule on <path>
pdmount access list [<path>]        # all rules, or rules at/below <path>
pdmount access effective <path>     # effective mode of <path> and the deciding rule
```

`<path>` is absolute inside the mountpoint or relative to the mount root.

Example output:

```
$ pdmount access list
MODE  PATH                      SET AS                    SOURCE  STATUS
ro    /Archive                  /Archive                  cli     active
rw    /Archive/inbox            /Archive/inbox            cli     active
ro    /Photos-old               /Old/Photos               config  active
ro    -                         /Scratch/tmp              cli     orphaned
(default: rw)

$ pdmount access effective Archive/inbox/a.txt
rw  (rule: /Archive/inbox)
```

Rules can be preseeded in `<profile>.toml`:

```toml
[access]
default = "rw"

[[access.rule]]
path = "/Archive"
mode = "ro"
```

Config rules are imported at mount time. From then on the database is authoritative, and `list` marks each rule's source (`cli` or `config`).
