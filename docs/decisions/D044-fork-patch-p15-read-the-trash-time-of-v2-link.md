# D044 — Fork patch P15: read the trash time of v2 link details
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-22
- **Context:** The M3.1 probe found that `get_nodes` reports a just-trashed node as not trashed, also a minute later.
  The SDK fills its link DTO from `POST v2/volumes/{id}/links`, whose `LinkDto` names the trash timestamp `TrashTime`
  (`cs/client/js/src/internal/apiService/driveTypes.ts`); the SDK reads `Trashed`, the v1 name, so `trash_time` is always
  empty. Consequence in PdMount: an event for a node trashed on another device looked like an echo of a known node
  (`Tree::knows_remote`) and was ignored.
- **Decision:** Fork patch P15 reads `TrashTime` and keeps `Trashed` as an alias. Pinned in PdMount.
- **Alternatives:** Work around it in the adapter (e.g. treat `State == 2` as trashed): the SDK does not expose the
  state, and the fix belongs in the DTO.
- **Consequences:** Behaviour change for SDK callers: trashed nodes now report their trash time (docs/sdk-patches.md,
  Behaviour changes). Remote trashes reach PdMount through events as designed (§9.3). Children of a trashed folder are
  still reported as not trashed, with the trashed folder as parent; detecting them needs the parent chain (M3.8
  `resolve_vanished`).
- **Refs:** docs/design/02-background-findings.md F16, docs/design/09-sync-engine.md §9.3; docs/sdk-patches.md P15; docs/plans/m3.md (M3.1 outcomes).
