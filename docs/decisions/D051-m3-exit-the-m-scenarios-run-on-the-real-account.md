# D051 — M3 exit: the M scenarios run on the real account only where no fault injection is needed
- **Status:** accepted
- **Decided by:** user (confirmed at M3.20)
- **Date:** 2026-10-25
- **Context:** docs/design/16-milestones.md §16 asked for "M1–M7 … on two real profiles", while §15.3 marks only some M cases as real. M2
  needs a pause at the commit, M4 and M5 an offline device, and the folder and app parts of M7 an offline device and an
  official-app writer; a daemon on the real account cannot be given those.
- **Decision:** The M3 exit runs M1–M7 on the fake (M2 as the engine test `m2_edit_edit_interleaved_at_commit`) and M1,
  M3, M6 and the file part of M7 on two real profiles of one account.
- **Alternatives:** Fault injection against the real account (a proxy that drops connections): more machinery and load on
  the service for cases the fake already models.
- **Consequences:** The real-account evidence for M2, M4, M5 and the M7 folder and app parts is indirect: the server
  behaviour they depend on was verified in M3.1 (§10.4).
- **Refs:** docs/design/15-testing-strategy.md §15.3, docs/design/16-milestones.md §16; docs/plans/m3.md M3.20; TODO.md M3.20.
