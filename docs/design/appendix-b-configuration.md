# Appendix B. Configuration reference

```toml
# ~/.config/pdmount/<profile>.toml
mountpoint = "~/ProtonDrive"

[device]
name = "laptop"                 # default: hostname

[auth]
browser = "auto"                # auto | always | never

[access]
default = "rw"                  # rw | ro
# [[access.rule]] path = "/Archive"  mode = "ro"

[cache]
max_bytes = "10GiB"             # the profile's disk cap: My Files and every further tree together; My Files
                                # keeps at least half (D110 amended, §14.5)
ram_bytes = "32MiB"             # at least 16MiB; the block pool, reserved at startup (§6.2)
prefetch_small_files = "256KiB"
prefetch_dir_budget = "16MiB"

[scan]                          # the bulk-read guard, all trees together (§6.4, D081, D111)
opens = 10                      # different files opened within `window` that begin a scan; 0 = off, else at least 2
window = "5s"                   # more than 0s, at most 60s
first_bytes = "8MiB"            # read through a handle opened during a scan before its reads are interactive
interval = "100ms"              # spacing of the starts of scan downloads, one at a time; at most 10s
cache_share = 10                # percent of cache.max_bytes that blocks of scan reads may fill (0-100)

[upload]
concurrency = 4                 # 1-4: files uploaded at once (D033, D058)
debounce = "2s"
max_dirty_age = "10m"
meta_revision = "always"        # always | max_size:<bytes> | never

[fsync]
mode = "local"                  # local | remote
remote_paths = []               # globs of paths from the mount root that use remote fsync, e.g. "/important/**"; an invalid one is a config error

[kernel]
attr_ttl = "60s"
entry_ttl = "60s"
negative_ttl = "10s"

[sync]
poll_interval = "30s"           # event polling; at least 30s, the official clients' interval (D033)
probe_interval = "30s"          # connectivity probe while offline or signed out; at least 10s (D041)
pending_marker = false          # leave .pdmount/<device id>.pending when a stop's grace runs out with changes left (D076)

[timeouts]
metadata = "20s"
block = "60s"
offline_read = "2s"
shutdown_grace = "90s"          # flush at a stop and wait for running uploads (D062, D075, D091)

[stats]
prometheus_textfile = ""        # e.g. "~/node-exporter/pdmount.prom"; empty = off (§5.8)

[photos]
thumbnail_cache = true          # a photos root writes Proton's thumbnails of the months opened to
                                # $XDG_CACHE_HOME/thumbnails (§14.5, D081, D115)

[notify]                        # desktop notifications (§10.8, §14.4, D077, D137, D139)
conflicts = true                # one per conflict to look at (state open), with a Show action, also for one recorded
                                # while no notification service ran (D140); false = none, and none later either
conflict_names = true           # false: a conflict's body names neither the file nor its tree (a lock screen); other
                                # notifications still name a share or a file (D139): set downloads = false as well
downloads = true                # name a file whose read has waited 5 s for its blocks, in any tree (D137)

signatures = "refuse"           # My Files' nodes whose signatures do not verify (§6.3, D132): refuse (EACCES until
                                # `pdmount signatures accept`) | warn (listed and announced only). A top-level key:
                                # put it before the first [table]

# Further roots (§14.5, D079, D110), each on its own mountpoint; none by default. Mountpoints may not overlap
# My Files' or each other.
# [[roots]]
# kind = "shared"               # shared: one tree per share (M5.12, D112), at most one; photos: the Photos timeline
#                               # by year and month, read-only (M5.13, D113), at most one; computers: refused
#                               # (D122); test: test builds only
# mountpoint = "~/ProtonDrive-Shared"
# read_only = false             # like `mount -o ro`, for this mount (a photos root is read-only anyway)
# pending_marker = false        # leave .pdmount/<device id>.pending in each writable tree's root when a stop's grace
#                               # runs out with its changes left (D076, D114); in a share it names no device
# signatures = "warn"           # refuse | warn (§6.3, D132); default: warn for shared, refuse for photos, for a test
#                               # tree refuse on the user's own volume and warn on another's
# Only kind = "test", with a fake drive (`pdmount fake root` prints volume and root):
# [[roots.tree]]
# name = "Team"                 # the tree's folder in a mount with several trees
# volume = "vol-1"
# root = "link-2"
# writable = false              # opens the tree's write gate
```
