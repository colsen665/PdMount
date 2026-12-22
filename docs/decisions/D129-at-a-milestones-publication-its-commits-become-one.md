# D129 — At a milestone's publication its commits become one commit (D090) and its decisions are consolidated: amendments folded in, related entries merged under one ID, `merged into Dnnn` stubs for the rest; amended (D147): entries reduced to what was decided, why, the alternatives and the `DESIGN.md` subsection
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-17; amended 2026-12-15 by D147, user's choice (D147 also records DS.5's one-time reduction of
  D091–D142)
- **Context:** M5 added 37 entries (D091–D128), several with long chains of amendments (D102, D106, D110) and later entries
  that amend earlier ones of the same milestone. Reading the rule in force meant reading its whole trail. The milestone's
  103 commits become one commit for publication (D090), so the log was the only remaining record of that trail.
- **Decision:**
  - When a milestone is published, its commits are squashed into one commit `Mn: <title>` (D090) and its decisions are
    consolidated in that commit.
  - Consolidation folds each amendment into its entry, which then states the rule in force, with the reason for a change
    kept where it still explains the rule. Closely related entries of the milestone are merged into one surviving entry,
    whose Refs end with a "Merged from" line naming each original with who decided it and when.
  - A merged ID keeps a stub: its heading and `Status: merged into Dnnn`. IDs stay unique and are never reused; citations
    in DESIGN.md, TODO.md, the plans and the code keep resolving through the stubs and are not rewritten.
  - Only the milestone's own entries are consolidated. Earlier entries keep their text; their status lines keep naming the
    entries that amend them.
  - The rule of the log that entries are append-only holds between publications.
  - Consolidation also reduces each entry to what was decided, why, the alternatives rejected and the `DESIGN.md`
    subsection that specifies it (a `Specified in:` line). Specification text that `DESIGN.md` already holds is removed
    from the entry; what `DESIGN.md` lacks is moved there first. Amended 2026-12-15 by D147, the user's choice: long
    entries repeated the specification, so a reader of the log read it twice. Earlier entries (D001–D090) are short
    already and stay as they are.
- **Alternatives:** Renumbering the merged decisions and rewriting about 1,700 citations: churn in code comments and
  plans for no gain in meaning. Consolidating the whole log at once: touches accepted M0–M4 entries that already read as
  current state. Folding amendments without merging: leaves 37 entries where fewer describe the same rules.
- **Consequences:**
  - The amendment trail of a milestone's decisions is gone from the repository once it is published, as its commits are.
    `docs/handoff-log.md` keeps the sessions' account of when and why each change was made.
  - M5: 37 entries became 20 surviving entries and 17 stubs. See the "Merged from" lines.
  - M6: 12 entries became 10 surviving entries and 2 stubs. See the "Merged from" lines.
  - M7 so far: 13 entries (D143–D155) became 10 surviving entries and 3 stubs, before the milestone's end by the
    user's choice (2026-12-22), as M7 waits for upstream; its commits until then became three.
  - Hashes of the milestone's commits cited in documents resolve nowhere once it is published, as with D090.
- **Refs:** docs/decisions.md (rules at the top); AGENTS.md "Release"; D090.
