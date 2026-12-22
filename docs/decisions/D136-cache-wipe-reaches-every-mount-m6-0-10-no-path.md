# D136 — `cache wipe` reaches every mount (M6.0.10): no path wipes every tree's cache; a relative path is My Files', an absolute one is resolved by the mount it is in (My Files, Photos, a share); the reply names what each tree freed. Amends D110's "path commands reach My Files only" for this command
- **Status:** accepted (user, 2026-11-20)
- **Decided by:** claude
- **Date:** 2026-11-19
- **Context:** the user asked for repeated cold-cache runs of the slow-video diagnosis. Photos and each share have a block cache of
  their own; `cache wipe` reached My Files' only (D110: path commands reach My Files only), so a Photos video stayed cached.
- **Decision:**
  - `cache wipe` without a path wipes the cache of every mounted tree: My Files, Photos, each share and test tree.
  - With a path, a relative one is My Files' (as every path command), and an absolute one is resolved by the mount it is in:
    My Files, a Photos mount (`<mount>/2024`, `<mount>/2024/06`, `<mount>/2024/06/<name>`: a year or month wipes every named
    photo below it), or a Shared mount (`<mount>/<share>/<path>`; the files folder, or a shared file below it, wipes the shared
    files' trees; the mount root wipes all its trees). A path outside every mount, or one that names nothing, is refused and
    nothing is wiped by it.
  - The reply names what each tree freed (the root as `signatures list` names it) and what is left of the profile's cache; the
    new fields are optional, so older peers parse it. Pinned and protected blocks stay, as before. `cache gc` stays My Files'
    (D110 amended).
- **Alternatives:** a `--all` flag instead of the no-path default: the no-path form wiped My Files only until now, and the user
  asked for every tree. A mount named by an option: the path says it already.
- **Consequences:** a relative path in a Photos or Shared mount is not taken from the shell's directory (relative paths stay My
  Files'); give an absolute one. A subfolder wipe reaches only the files the tree has listed, as it did in My Files. A
  daemon from before M6.0.10 answers the new client's absolute path with "no such file or directory" and wipes nothing
  (seen in the M6.0.11 real-account check); restart the daemon after an upgrade.
- **Refs:** docs/design/14-cli-socket-operations.md §14.2, §14.5, docs/design/15-testing-strategy.md §15.3 (X19); D009, D110; docs/user-guide.md.
