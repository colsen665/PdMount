# D079 — Further roots: one mountpoint per root in one daemon, read-only at first
- **Status:** accepted (engine unit and read-only part amended by D080)
- **Decided by:** user
- **Date:** 2026-10-30
- **Context:** The mount root is My Files itself, so new top-level names could collide with the user's folders, and moving My Files
  under a subfolder would change every path, access rule and `.pdignore`. Photos and shares have rules My Files does not: share
  permissions vary, shares can be revoked, and Photos is a timeline with albums rather than a tree.
- **Decision:**
  - One daemon and session, with one FUSE mount and one engine and store per configured root: `<mnt>` stays My Files, and for example
    `~/ProtonDrive-Shared`, `-Computers`, `-Photos` hold the rest. Only configured roots are mounted, so nothing changes by default.
  - One session, because a second daemon on the session could rotate its tokens, and rate limits are per session and user (`cs/README.md`).
    All roots share one set of transfer limits and backoff.
  - All further roots are read-only at first (EROFS, D019). Writing to shares with editor rights is a later decision.
  - Remote changes come from events only, one cursor per volume (`event_cursor` already has the volume as its key). If a volume
    offers no events to a non-owner, that root needs a design change, not recursive polling (`cs/README.md`).
- **Alternatives:** Virtual top-level folders in one mount (collide with user folders, or need a migration of paths); a daemon per
  root (a session each, or token rotation between them).
- **Consequences:** Several mountpoints to configure; `status` and `unmount` become per root. M5.9 can overturn parts of this.
  Real-account tests are read-only on these roots (D028), and the user has to provide a share, a device and a photo.
- **Refs:** docs/design/14-cli-socket-operations.md §14.5; docs/plans/m5.md M5.9; D003, D019, D028.
