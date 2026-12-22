# D028 — Real-account tests write only under `pdmount-test/` (and under `pdmount-test/` in the editor test share for M5.14a)
- **Status:** accepted (amended 2026-11-15)
- **Decided by:** user
- **Date:** 2026-10-19, 2026-11-15
- **Context:** From M2 on, scenario scripts write to the real account (`<test account>`, profile `default`). The account
  holds the M1 dataset `pdmount-m1/`, which later milestones keep reading.
- **Decision:** Agents and scripts create, change and delete only under `My Files/pdmount-test/`. Everything else is
  read-only for them.
- **Alternatives:** Writes anywhere except `pdmount-m1/` (not chosen).
- **Consequences:** Real-account scenario scripts take their target directory under `pdmount-test/` and clean it up
  there only. The persistable fake covers anything that would need to touch other paths.
- **Amended (user, 2026-11-15):** for M5.14a's real-account check, agents and scripts may also create, change and
  delete under `pdmount-test/` inside the folder the user shared with the test account as editor (its name is
  `PDMOUNT_WRITE_SHARE` in `.pdmount-local.env`). Reads of that share need no further asking (D030 still applies to long
  runs). The rest of the share stays read-only.
- **Refs:** AGENTS.md; docs/design/15-testing-strategy.md §15.3.
