# D068 — `FUSE_HANDLE_KILLPRIV_V2` is not requested; the kernel keeps asking for `security.capability`
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-30
- **Context:** M4.5 counted 8819 `getxattr(security.capability)` requests for the 5000 files of the untar row (11 433
  writes). Before a write the kernel checks whether it must drop privileges (`file_remove_privs`,
  `dentry_needs_remove_privs`), which asks the file system for the capability attribute unless the inode is marked
  `S_NOSEC`. Fuse marks inodes `S_NOSEC` only on a super block with `SB_NOSEC`, which it sets only with
  `FUSE_HANDLE_KILLPRIV_V2` (Linux 6.18 `fs/fuse/inode.c` `process_init_reply`); with it, the first write after each
  attribute refresh asks once. The writeback cache does not change this. With V2 the kernel no longer clears
  setuid/setgid on write, truncation and chown: it passes `FUSE_WRITE_KILL_SUIDGID`, `FATTR_KILL_SUIDGID` or
  `FUSE_OPEN_KILL_SUIDGID` and the daemon must clear them (S-12). fuser 0.18 passes the write flag on, but not the
  setattr and open ones.
- **Decision:** not requested. Measured in M4.8 (untar time to acknowledgement, 12 alternating runs each, state on
  the SSD, no network profile): `getxattr` 8819 → 5000 per untar, median 0.777 → 0.774 s (interquartile ranges
  0.748–0.822 and 0.727–0.782 s). The plan kept V2 only if untar improved measurably; it did not.
- **Alternatives:**
  - Request V2 and clear setuid/setgid in the daemon on every write, truncation, `O_TRUNC` open and chown: about
    0.8 round trips less per small file, for code that has to guess the setattr and open flags fuser drops.
  - Answer `getxattr` with ENOSYS, which stops all `getxattr` requests: it would take away PdMount's own `user.pdmount.*`
    attributes (§8.7).
- **Consequences:** none in the code; the kernel keeps clearing setuid/setgid itself (through `setattr`).
- **Refs:** docs/design/05-low-latency.md §5.4; docs/plans/m4.md M4.5, M4.8 step 3a; security review S-12. Accepted by user 2026-11-01.
