# D030 — Stress and conformance tests only on the fake; a load budget for real-account runs
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-20
- **Context:** The M2 exit check includes a 6 h fsx run, and the task did not say which backend it uses. fsx issues
  thousands of small writes and truncates per minute; against the real account that becomes a stream of revision
  uploads that could get the account banned. The M1 run already saw HTTP 429 at a concurrency of 4 (TODO.md Q7).
- **Decision:**
  - fsx, pjdfstest and the soak test run only over the fake backend. Its fault injection supplies latency and 429s.
  - Real-account scenario runs (only under `pdmount-test/`, D028) run one at a time, are not looped or repeated without
    a reason, and stop at the first HTTP 429 instead of retrying.
  - Datasets for many-small-file scenarios (G2, G3) stay modest until Q7 has measured limits.
  - Agents ask the user before starting any long-running test against the real account.
- **Alternatives:** A short fsx run against the real account: still upload-heavy, and it proves nothing the fake cannot.
- **Consequences:** The real API is exercised only by the scenario scripts. Rate-limit behaviour under load is learned
  from short, deliberate runs (Q7), not from stress tools.
- **Refs:** docs/design/15-testing-strategy.md §15.1, §15.3, docs/design/16-milestones.md §16; TODO.md M2.8, M2.9, Q7; AGENTS.md.
