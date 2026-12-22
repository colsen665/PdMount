# D149 — The decision log and the design in one file per entry and per section; citations name their file
- **Status:** accepted (user, 2026-12-22)
- **Decided by:** user
- **Date:** 2026-12-16
- **Context:** after DS.1–DS.12 (D147) agents read the design by subsection and decisions by ID, but both files stayed
  whole: `DESIGN.md` 333 KB in 17 sections (§14 97 KB), `docs/decisions.md` 378 KB with 146 entries and a 34 KB index
  written by hand. Parallel agents adding entries write at the same two places (the end of the entries and of the
  index), the edits most likely to collide in a cherry-pick (inference). The log's own rule already said to split it
  past about 50 entries.
- **Decision (user's choices, 2026-12-16):**
  - each decision entry is a file `docs/decisions/Dnnn-<slug>.md` (heading `# Dnnn — <title>`); `docs/decisions.md`
    keeps the rules, the template and an index generated from the entries by `scripts/decision-index.sh --write`;
    `--check` is a CI step and also refuses a missing ID (D103 and D131 were never assigned and are listed);
  - each design section is a file `docs/design/NN-<slug>.md` (§1–§17, appendices A and B), headings one level up,
    section numbers kept; `DESIGN.md` keeps the header, the source-citation prefixes and a § → file table;
  - citations name their file (`docs/design/06-read-path.md §6.2`; inside `docs/design/` a sibling name, the same file
    bare); `scripts/design-cite.sh --rewrite` made the change, `--check` is a CI step. Dated records keep
    `DESIGN.md §n.m`, resolved by the table in `DESIGN.md`.
- **Alternatives:** the log split by range (published entries in an archive file): fewer files, entries added in
  parallel still collide; only §14 out of `DESIGN.md`: every citation stayed valid, the user chose one file per section;
  `DESIGN.md §n.m` kept with a resolver script: no citation edits, one extra step per lookup (user: rewrite);
  `docs/adr/NNNN-title.md` as the old rule said: the IDs that about 4,500 citations use would not match the names.
- **Consequences:** index rows were hand-written and some held more than their entry: 72 entries took that text (70
  headings, 6 Status, 2 Date lines; 19 stubs gained `Decided by` and `Date`), so headings from D091 on are as long as
  their former index titles; the index grew from 35 KB to 49 KB (links). Rewritten: 279 explicit design citations, 274
  cross-file references inside the design, 364 bare `§` lines that meant the design; 76 bare `§` left (own sections,
  other documents named), 22 of them unsure in `docs/sdk-evaluation-narrrl.md` and `docs/sdk-parity.md`. Rust comments
  are longer where a citation was rewritten. `scripts/doc-index.sh` takes a directory.
- **Specified in:** `docs/decisions.md` (rules, layout), `DESIGN.md` (the section table), `AGENTS.md` (document map).
- **Refs:** D147, D129, D143 (T10's `Read:` field names files); commits "Decision log: one file per entry, a generated
  index", "DESIGN.md: one file per section under docs/design/, citations name their file".
