# D021 — Handoff docs: AGENTS.md (CLAUDE.md refers to it), TODO.md, this log
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** Sessions need a reliable entry point and must be able to tell fixed decisions from proposals.
- **Decision:** Agent instructions live in `AGENTS.md`, and `CLAUDE.md` only refers to it. Status and next steps go in `TODO.md`. Decisions go in this log
  (format suggested by Claude).
- **Alternatives:** Everything in CLAUDE.md, or in user-local memory: tool-specific, and not versioned with the repo.
- **Consequences:** These files are updated as part of every session (rules in AGENTS.md).
- **Amendment (2026-10-28, user):** the per-session handoff history moved from TODO.md to `docs/handoff-log.md`, which is
  not read at session start; TODO.md keeps the current state, standing notes and known gaps (it had grown to about
  27k tokens, read in full at every session start).
- **Refs:** AGENTS.md; TODO.md; docs/handoff-log.md.
