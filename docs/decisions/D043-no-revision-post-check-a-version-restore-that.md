# D043 — No revision post-check: a version restore that lands during our upload is overwritten
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-22
- **Context:** The M3.1 probe (docs/plans/m3.md, "M3.1 outcomes") found that the server checks `CurrentRevisionID` only
  when a revision draft is created, not at commit. Revision drafts are exclusive per file: while one client's draft is
  open, another client's draft creation is refused (HTTP 409, code 2500, `Details.ConflictDraftClientUID`), so two
  clients' uploads cannot interleave. A version restore by another client (an asynchronous operation, answered with code
  1002) did land while our draft was open, and our commit then replaced it; the restored revision stayed in the history.
  The plan's branch B for this case was a post-check (M3.13): list the file's revisions after each commit and keep any
  foreign revision between the base and ours as a conflict copy.
- **Decision:** No post-check; M3.13 is skipped. The restore race is recorded as a docs/design/17-risks.md §17 risk.
- **Alternatives:** M3.13 as planned: one more API call (the revision list) per upload, to catch a race that needs a
  restore of the same file during the seconds of an upload.
- **Consequences:** A restore made on another device during our upload of the same file is silently superseded by our
  revision; it can be restored again from the history. Layer 3 of §10.4 is the draft refusal (`RevisionConflict`).
- **Refs:** docs/design/10-multi-device-conflicts.md §10.4, docs/design/17-risks.md §17; TODO.md Q1, Q6; docs/plans/m3.md (M3.1 outcomes, M3.13).
