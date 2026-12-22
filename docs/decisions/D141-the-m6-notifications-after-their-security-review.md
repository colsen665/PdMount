# D141 — The M6 notifications after their security review (M6.5): **Show** opens the folder through `xdg-open` only on the bus's error reply, never after a lost connection or a timeout, and once per notification; capabilities asked again when the service changes owner; `clean_name` also replaces invisible characters, blanks that are letters and slash look-alikes; `xdg-open` from an absolute `PATH` directory, in `/`, without `NOTIFY_SOCKET`; the desktop checks by hand as X21
- **Status:** merged into D138 (capabilities), D139 (**Show**, `clean_name`, `xdg-open`) and D142 (X21) (2026-11-20, D129)
- **Decided by:** claude
- **Date:** 2026-11-20
