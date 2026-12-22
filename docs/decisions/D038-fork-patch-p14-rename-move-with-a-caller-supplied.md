# D038 — Fork patch P14: rename/move with a caller-supplied original name hash
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-22
- **Context:** Rename/rename detection (docs/design/10-multi-device-conflicts.md §10.5) relies on the server's `OriginalHash` precondition. The SDK's
  `rename_node`/`move_node` compute that hash from the SDK's entity cache, which is often stale (F14, D035), and the
  Proton adapter cannot pass the hash it knows: `convert_node` leaves `name_hash` empty and `rename` ignores `expected`.
  So the precondition protects nothing on the real account, and a stale cache can even reject our own renames.
- **Decision:** A new fork patch P14 lets the caller supply the original name hash to `rename_node`/`move_node` and
  exposes a decoded node's name hash. The adapter fills `RemoteState.name_hash` from fresh node fetches and passes it.
  Each rename also gets a fresh pre-check (`get_nodes`) before it is sent.
- **Alternatives:** A pre-check only, without an SDK change: leaves a race window, as with trash, and keeps the stale
  cache hash in the request.
- **Consequences:** One more fork patch to carry and upstream later (D023). One extra `get_nodes` per rename or move.
  Whether the server enforces `OriginalHash` at all is verified in M3.1 (TODO.md Q1, Q6); if it does not, only the
  pre-check remains and docs/design/17-risks.md §17 gets a "rename race" risk.
- **Refs:** docs/design/10-multi-device-conflicts.md §10.4, §10.5; docs/sdk-patches.md (P14, added in M3.1); TODO.md Q1, Q6; docs/plans/m3.md M3.1,
  M3.11, M3.12.
