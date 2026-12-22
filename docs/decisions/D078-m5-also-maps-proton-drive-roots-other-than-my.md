# D078 — M5 also maps Proton Drive roots other than My Files (extends D003)
- **Status:** accepted (Computers out of M5's scope, D122)
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** D003 limited v1 to My Files. The user asked to add the mapping of other folders ("shared, photos, etc") to M5.
- **Decision:** M5 maps Shared-with-me, Photos and Computers. Trash stays out ("etc" is read as the trees D003 named; Trash has
  `trash empty` and the web client).
- **Alternatives:** A milestone of its own (not chosen by the user; see Consequences).
- **Consequences:** Extends D003 and RQ8. This is the largest part of M5, and it does not depend on the services and flush tasks,
  so its tasks come after them and could be split off. The engine assumes one root and one volume today.
- **Refs:** docs/design/01-goals-requirements.md §1, docs/design/14-cli-socket-operations.md §14.5, docs/design/16-milestones.md §16; docs/plans/m5.md M5.9–M5.13; D003.
