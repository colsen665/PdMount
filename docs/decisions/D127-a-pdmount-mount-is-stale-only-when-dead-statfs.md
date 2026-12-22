# D127 — A pdmount mount is stale only when dead (`statfs` answers ENOTCONN); another profile's live mount is never detached and refuses `--clear-stale`, `--if-stale`, `mount` and `unmount`; mounts are `fsname=pdmount:<profile>`; `service install` refuses and `doctor` warns when profiles share a mountpoint (V-6)
- **Status:** merged into D093 (2026-11-17, D129)
- **Decided by:** user
- **Date:** 2026-11-17
