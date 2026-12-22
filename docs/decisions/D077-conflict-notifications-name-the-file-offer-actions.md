# D077 — Conflict notifications name the file, offer actions, survive a missing desktop, and use D-Bus directly
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** §10.8 sends "N new conflicts; see `pdmount conflicts list`" through `notify-send`, for all kinds, and loses it when
  there is no session bus. D042 and D071 declined a D-Bus library because it served one message.
- **Decision:** Conflicts in state `open` get a notification naming the file and what happened, with a **Show** action. Conflicts
  not yet shown go out when a desktop session appears. Notifications go through `org.freedesktop.Notifications` directly (`zbus`).
- **Alternatives:** Keeping `notify-send` (no dependency, but no practical actions from the daemon, and file names in
  `/proc/<pid>/cmdline` for other local users); a tray indicator as well (more work, and overlaps with the undecided resolution UI).
- **Consequences:** A new dependency and a store migration (`notified_at`). File names come from other devices, so the text is
  escaped. A setting removes names from the text for lock screens. A resolution UI can build on the action later; not decided.
- **Refs:** docs/design/10-multi-device-conflicts.md §10.8, docs/design/16-milestones.md §16; docs/plans/m6.md; D042, D071.
