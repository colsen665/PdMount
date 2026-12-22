# D147 — Documents and code laid out for task agents: size budgets, `docs/agent-brief.md`, one file per decision and design section, module maps, quiet local CI, seeded worktrees
- **Status:** accepted (user, 2026-12-22)
- **Decided by:** claude (scope, timing and the amendments of D129 and D143 by the user, 2026-12-15; one file per
  entry and section by the user, 2026-12-16)
- **Date:** 2026-12-15; consolidated 2026-12-22
- **Context:** a task agent's brief loaded about 85 KB of documents before any code, about half of it unrelated to the
  task, and local CI runs streamed their whole output into its context. `DESIGN.md` (333 KB) and the decision log (378
  KB) were single files, where entries added in parallel collide (inference).
- **Decision:**
  - Budgets: `TODO.md` 20 KB, `AGENTS.md` 12 KB, `docs/agent-brief.md` 10 KB, a design subsection 10 KB. History goes
    to the handoff log.
  - A task agent reads `docs/agent-brief.md`, its task section and what `Read:` names (D143, T10), not `TODO.md`.
  - Consolidated decisions keep what was decided, why, the alternatives and a pointer to the design (D129 amended).
    D091–D142 were reduced so once (user, 2026-12-15).
  - One file per decision, with the index generated from the entries, and one per design section, numbers kept;
    citations name the file (user, 2026-12-16). CI checks the index and the citations. Dated records keep `DESIGN.md
    §n.m`, resolved by the table in `DESIGN.md`.
  - Code is split by job, and each crate root carries a module map that the quick CI checks.
  - Local CI writes a log per step and prints a summary; on GitHub it streams.
  - Scripts find the local settings from any worktree; a new worktree's `target/` is a reflink copy of
    `PDMOUNT_TARGET_SEED`. Its tracked files are then touched: cargo judges a workspace crate by mtime alone, so
    changed sources could else pass for built.
- **Alternatives:**
  - Briefs that name line ranges: lines drift, and `AGENTS.md` is loaded regardless.
  - `sccache`: not installed; the fallback if seeding does not reuse artifacts.
  - The log split by range: parallel entries still collide. Only §14 out of `DESIGN.md`: the user chose every section.
  - `DESIGN.md §n.m` kept with a resolver script: one more step per lookup (user: rewrite the citations).
  - `docs/adr/NNNN-title.md`: the names would not match the IDs that about 4,500 citations use.
- **Consequences:** headings from D091 to D142 are as long as their former index rows. 22 bare `§` in
  `docs/sdk-evaluation-narrrl.md` and `docs/sdk-parity.md` may mean the design and were left.
- **Refs:** `docs/plans/doc-structure.md` (measurements, DS.1–DS.12); D098, D129, D143.
  - Merged from: D147 (claude, 2026-12-15, accepted by user 2026-12-22), D149 (user, 2026-12-16, accepted by user
    2026-12-22).
- **Specified in:** `AGENTS.md`, `docs/agent-brief.md`, `docs/decisions.md` (rules, layout), `DESIGN.md` (section
  table), docs/design/03-architecture.md §3.1 (module maps), `docs/multi-task-runs.md` §3 (seeding).
