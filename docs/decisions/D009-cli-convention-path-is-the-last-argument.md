# D009 — CLI convention: path is the last argument
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-19
- **Context:** The draft had `access set <path> ro|rw`.
- **Decision:** Options first, then the verb or mode, then at most one positional path, which comes last. Example: `access set ro|rw <path>`.
- **Alternatives:** —
- **Consequences:** Applied to every subcommand (docs/design/14-cli-socket-operations.md §14.2), e.g. `conflicts resolve keep-both <id|path>`.
- **Refs:** docs/design/14-cli-socket-operations.md §14.1.
