# D120 — Gate, scan and lifecycle after the M5 review: a turn waits for users out of the gate's queue; the event sync's turns wait for users at most 2 s, still paced; turns hold metadata requests only (a pin's blocks and Photos' thumbnails ride the prefetch download slot; amends D060's fetching); the refresh task is a background task and ends when the tree's root is gone or refused; an interactive read raises a waiting scan download; scan blocks forgotten when they leave the disk or are downloaded again by another read
- **Status:** merged into D110 (session gate, refresh task) and D111 (scan downloads and blocks) (2026-11-17, D129)
- **Decided by:** user
- **Date:** 2026-11-15
