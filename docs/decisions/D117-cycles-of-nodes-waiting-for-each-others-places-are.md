# D117 — Cycles of nodes waiting for each other's places are broken through `.pdmount-swap-<ino>`: a node with a remote place whose dependencies lead back to it moves there first (any length, not only a swap of two); a folder whose trash waits while a local node is placed at its remote name moves there first and is trashed under it. Amended (M5.8, V-7): a node found at its own `.pdmount-swap-<ino>` in its known folder is its own move aside whose reply was lost; only its remote state takes that name, never its local one
- **Status:** merged into D116 (2026-11-17, D129)
- **Decided by:** user
- **Date:** 2026-11-15, 2026-11-16
