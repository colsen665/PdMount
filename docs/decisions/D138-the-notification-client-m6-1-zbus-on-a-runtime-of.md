# D138 — The notification client (M6.1): zbus on a runtime of its own, one connection per bus, capabilities per connection and again when the service changes owner (M6.5 V-4), handles of bus and id, `notify-send` removed, stub server `pdmount fake notifications` for the scenarios
- **Status:** accepted; amended by D148 (capabilities, `Notify` and `CloseNotification` bound to the server that answered; a handle names the server)
- **Decided by:** user
- **Date:** 2026-11-20; consolidated 2026-11-20
- **Context:** D077 replaces `notify-send` with `org.freedesktop.Notifications` over zbus, so that actions, closing and
  `replaces_id` become possible (M6.2, M6.4) and no notification text appears in `/proc/<pid>/cmdline` (D071). The callers
  are synchronous and asynchronous, on short-lived runtimes (`session/bus.rs`'s blocking helpers run one call each). The M6.5
  security review (`docs/security/2026-11-20-review/verification.md`, V-4) found that capabilities asked once per
  connection outlive a change of the server behind the name.
- **Decision:**
  - One connection per bus address (the route of D102 amended: the attached bus or the process's own), checked as every bus
    connection is (the peer's uid, `bus::connect`), kept on a runtime of its own with one worker, made again after a
    failure (one retry when a send or a close fails on an old connection), and made outside the lock of the table of
    connections, so a bus that does not answer holds up no call on another. A call has the 2 s of `BUS_TIMEOUT`;
    `desktop_sent` at most 10 s in all, because a server that D-Bus starts at the first call needs time.
  - `GetCapabilities` once per connection and again after the service's `NameOwnerChanged` (another server, or one
    restarted with another configuration), so a server that reads markup never gets an unescaped body because an
    earlier one did not (V-4): buttons only with `actions`, the body escaped only with `body-markup`.
  - A notification is named by a `Handle` (bus and id), not an id alone: ids belong to one server, and the route can change
    between a send and a close. `subscribe()` is a broadcast of `ActionInvoked` and `NotificationClosed` for ids this
    process sent (a bounded set per connection).
  - `desktop` queues in order (bounded, the rest dropped) instead of one thread per message; the first failure is
    logged once at INFO, the following at debug level until one goes out.
  - `deliverable()` asks the bus whether the name is owned or activatable (as before, without the tool check); `doctor`
    gets a `notifications` line from the same question.
  - Tests: `pdmount fake notifications serve|invoke` (and the same module in unit tests) is a server on a private bus
    that logs every call as JSON and sends `ActionInvoked` or `NotificationClosed` on request; the scenarios use it
    through `lib.sh`, and D-Bus activation starts it in `x13`.
- **Alternatives:** a connection per call (a handshake each, no signals); the caller's runtime (a connection dies with a
  blocking helper's runtime); `notify-send` kept for the plain ones (two paths, names still in arguments); asking
  `GetCapabilities` before every send (one more call per notification, for a change that is rare).
- **Consequences:** a notification that is queued when the process exits may not be sent (`notify-send` outlived the
  daemon); the notices that matter at an exit (the flush's) are sent before the flush. The signals reach a listener only
  while the connection lives. No new crate or feature: `zbus` stays `default-features = false, features = ["tokio"]`
  (M5.1); the proxy and interface macros are in `zbus_macros`, already in the tree.
- **Refs:** docs/plans/m6.md M6.1; docs/design/14-cli-socket-operations.md §14.4, docs/design/15-testing-strategy.md §15.3; docs/security/2026-11-20-review/verification.md V-4; D042,
  D071, D077, D091, D102, D106, D137, D139.
  - Merged from: D138 (claude, 2026-11-20, accepted by user 2026-11-20), D141 in part: capabilities asked again after
    an owner change (claude, 2026-11-20, from the M6.5 review, accepted by user 2026-11-20).
