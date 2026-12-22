# D148 — The notification client subscribes to its signals before a new connection's first call returns (`ActionInvoked`, `NotificationClosed`, the owner change; within one call's deadline), and binds capabilities to the server that answered `GetCapabilities`: `Notify` and `CloseNotification` go to that server's unique name, and a handle names the server: a server replaced right after the first call was kept with the old capabilities. Amended (review rounds 3 and 4): every D-Bus timeout counts as one, and a call with an effect that timed out is not made again (a `Notify` may have been shown); `NoReply` is a server that has gone. Amended (review round 5): one send makes two `Notify` calls at most, never two to one server, none after one that may have been shown (it timed out, or the server answered other than with a refusal), and ends at its deadline on the notification runtime. Amended (review round 6): only a call that got no answer drops the connection; a `Notify` not tried, or an answer, keeps it and its listener. Amended (review round 7): a connection zbus knows to be closed is replaced before a call is made on it
- **Status:** accepted (user, 2026-12-22)
- **Decided by:** claude
- **Date:** 2026-12-15; amended 2026-12-16 (review rounds 2, 3, 4, 5, 6, 7 and 8)
- **Context:** `entry_for` spawned the connection's listener and returned at once; the listener subscribed to
  `ActionInvoked`, `NotificationClosed` and the service's owner change (three `AddMatch` round trips) only when the
  notification runtime's one worker got to it. A server that replaced another right after the first call was missed, and
  its predecessor's capabilities stayed for the life of the connection, so a server with `body-markup` could get an
  unescaped body (V-4 of D138 again). Found through `another_server_is_asked_for_its_capabilities_again`: flaky before
  the DS.8 module move (once in 12 runs of `notify::client::tests`), failing on every full run of the binary's tests
  after it (changed test order); a 500 ms wait in the test made it pass, and it passed alone. A narrower window: a
  `GetCapabilities` answer that arrived before an owner change could be stored after the listener had cleared the cache.
  The first version of this decision (an owner-change counter, below) left two windows, reproduced by the second review
  round: `Notify` went to the well-known name, so an owner change after the capabilities were asked (kept or fresh) and
  before the bus routed `Notify` gave the new server a body escaped for the old one; and the counter only worked if the
  listener handled `NameOwnerChanged` before `caps()` resumed with the answer, while both wake from the same socket in an
  order the scheduler picks (6 of 6 runs used the old server's answer). These are the window D138 accepted between a
  `GetCapabilities` answer and `Notify` ("asking `GetCapabilities` before every send" rejected for a rare change).
- **Decision:**
  - `entry_for` subscribes to the three signals before it keeps or returns a new connection, the three together within
    one call's deadline (`BUS_TIMEOUT` and 0.5 s, as every call of the client; each `AddMatch` also waits at most
    `BUS_TIMEOUT` for its answer, the connection's method timeout: the subscriptions are one step of making the
    connection, as `session::bus::connect`'s handshake is); a failure or timeout fails the call like a connection that
    cannot be made, so no connection is used without its listener.
  - Capabilities belong to a server instance, not to the name. `GetCapabilities` goes to the well-known name (so D-Bus
    starts a server that is not running, as before); the answer's sender, the server's unique name, is kept with the
    answer, and `Notify` goes to that unique name with the body escaped and the buttons chosen for it. A unique name is
    never another connection's while the bus runs, and a call to one whose server has gone fails at the bus: a body
    escaped for one server reaches no other, whatever the order of the owner change, the answer and the listener. This
    closes D138's window between a `GetCapabilities` answer and `Notify`.
  - The listener forgets the kept capabilities at every owner change and records the new owner; an answer from a server
    other than the owner the listener has seen last is used for its own server and not kept, so a server that released
    the name but stays connected does not keep getting the notifications.
  - A `Notify` that cannot have been shown (the server has gone, also while the call waited, or refused it) asks the
    owner once more and, if another server answers, sends once more to that one, with its capabilities (a call to its
    unique name fails if it has gone too); if the same server answers, the send fails without another call, and keeps
    the connection (review round 6, below). Review round 5 bounds this for the whole send (below).
  - (Review rounds 3 and 4) Every timeout counts as one, and a call with an effect (`Notify`, `CloseNotification`) that
    timed out is never made again, to any server or on a new connection: a `Notify` may have been shown, so the send
    fails (as one the server did not take in time), and a close is false. The timeouts: the connection's method timeout
    (`BUS_TIMEOUT`, 2 s, set by `session::bus::connect` for every call on it), which ends a call without an answer first
    and comes back as an I/O error of kind `TimedOut`; `within`'s deadline 0.5 s later, which also bounds a call whose
    sending stalls; and the error answers `org.freedesktop.DBus.Error.Timeout` and `.TimedOut`. Before round 3, only
    `within`'s deadline counted, which never fired: a late `Notify` on an old connection was sent again to the same
    server on a new one, or to the next owner of the name after an owner change (both showed it, the send succeeded),
    and a late close on an old connection was made again.
  - (Review round 4) The server has gone when the bus answers `org.freedesktop.DBus.Error.ServiceUnknown` or
    `.NameHasNoOwner` (no owner) or `.NoReply` (the recipient disconnected without replying): the method timeout ends
    every wait long before the bus would give up on an answer itself, so `NoReply` comes from a server that left while
    the call waited, and its notifications went with it. A `Notify` answered so asks the owner again as above, and a
    `CloseNotification` answered so is true. Round 3 had counted `NoReply` as a timeout: a send whose server was replaced
    while it waited failed, and the new server got nothing.
  - (Review round 4) Every other failure on a connection that is not new, a timed-out `GetCapabilities` included (it
    has no effect), is tried once more on a new connection, as before round 3: a server that D-Bus starts on that call
    and that takes longer than its deadline gets the notification from the second try. Since review round 6 this holds
    only for a call that got no answer (`CallError::broken`, below); an answer fails the send and keeps the connection. The subscriptions (`AddMatch`)
    are made only on a new connection, so their failure is not tried again; `capabilities_on` does not retry either.
    Within the limits of one send (review round 5, below).
  - (Review round 5) One send (`send`, `send_to`, `desktop_sent`, and each of `desktop`'s) is bounded as a whole, across
    its connections and the servers it is handed to (`Tries`): at most two `Notify` calls; never two to one server (its
    bus's GUID and unique name); none after a `Notify` that may have been shown, which is one that timed out or that
    got an answer other than a refusal or the bus's word that the server has gone (a success, an answer that cannot be
    read, an error answer such as `Failed`). A refusal is an error answer that says the call was not carried out:
    `AccessDenied`, `LimitsExceeded`, `UnknownMethod`, `UnknownInterface`, `UnknownObject`, `InvalidArgs`,
    `InvalidSignature`, `NotSupported` (`REFUSALS`); a `Notify` answered so, or by `ServiceUnknown`, `NameHasNoOwner`
    or `NoReply`, or failed by the connection (an I/O error other than a timeout), goes on as above (the owner asked
    again, or a new connection when the one used was not new and failed, review round 6) within these limits. Round 4
    had bounded the hand-over per connection: a chain of servers that left during `Notify` got four calls in one send,
    and a server that answered `Notify` with an id that could not be read got it twice.
  - (Review round 5) A send has a deadline, `SENT_TIMEOUT` (10 s) from its start (`desktop_sent`'s call, or `send`'s
    and `send_to`'s), and its task on the notification runtime ends there (`tokio::time::timeout_at` inside the task,
    around the choice of the bus and the send), so nothing of it is shown after the caller got false. A `Notify` is
    started only while its whole wait (one call's 2.5 s) ends before the deadline, so the deadline never cuts off a
    `Notify` already written to the socket: the last one gets its answer, or its timeout, before the deadline; no new
    connection is made for a `Notify` that could not start. (Review round 6) The `Notify`'s wait ends at the time
    computed when it was let through (`within_until`), not 2.5 s after its own timer starts; on a timer tick shared
    with the deadline, the call's timeout is polled first. Before round 5 only `desktop_sent` had a deadline, and on
    the caller's side: the task went on after the caller got false, and could show the notification later.
    `desktop_sent` waits for the send's result until 1 s after the deadline (`SENT_GRACE`), so a send that ended by
    its deadline is always seen.
  - (Review round 6) A connection is dropped, and the call made on a new one where the rules above allow, only when a
    call on it got no answer (`CallError::broken`): an I/O error, the socket closed, a timeout (the bus or the server
    may hang; a timed-out `GetCapabilities` is asked again on a new connection, round 4). A `Notify` that `Tries` does
    not let go out (its error is marked as not tried and carries the last `Notify`'s text), and every answer, the
    server's or the bus's (a refusal, `Failed`, `ServiceUnknown`, `NoReply`, one that cannot be read, also of
    `GetCapabilities`), fail the send or the close and keep the connection and its listener: before round 6 every
    failure dropped it, which ended the listener, so `ActionInvoked` and `NotificationClosed` about notifications
    already shown on it were no longer passed on (a conflict notification's **Show** stopped working after a send
    refused by its deadline), and a refusal from the server that still owned the name made a new connection to ask it
    again. A `Notify` that failed with the connection (an I/O error other than a timeout) ends that connection's part
    of the send at once, so the send reports the `Notify`'s error rather than that of a `GetCapabilities` on the broken
    connection; on a new connection the same server is not sent to again (`Tries`). `close` and `capabilities_on` drop
    the connection by the same rule.
  - (Review round 7) A connection that zbus knows to be closed (`Connection::is_closed`: the bus disconnected this
    client, or zbus's reader ended on a message it could not read) is removed from the table and made again by
    `entry_for` before a call is made on it; one that another caller put in the table while this one connected, and
    that is closed by the time this one is ready, is replaced by this one too. Before, with capabilities kept, the
    next send's `Notify` went to the closed socket and failed unwritten (`Broken pipe`), `Tries` counted the server as
    tried, the send went on on a new connection, found the same server there and was refused: it failed although bus
    and server worked. A `Notify` that breaks while it is written or waits stays ambiguous (it may have reached the
    server) and is left to `Tries`. Every failed send still chooses its bus's route afresh (`after_failure`, review
    round 8, under Alternatives).
  - A `Handle` names the server too (the bus's GUID and the unique name): `CloseNotification` goes to that unique name,
    and `replaces_id` is used only on that server, since ids belong to one server and another server's id may be another
    program's notification. A server that has gone, from the bus or with its bus (a new bus at the same address has
    another GUID), has nothing left to close: `close` is true without a call there. Signals are passed on only for ids
    sent to the server that sends them (their sender).
  - Regression tests: `a_server_replaced_right_after_the_first_call_is_asked_again` holds the notification runtime's
    worker from the first answer until the new server owns the name (failed 20 of 20 runs alone without the
    subscriptions); `an_owner_change_after_the_capabilities_were_asked_reaches_no_other_server` (review round 2,
    finding 1) holds the worker between kept capabilities and the send while a markup server replaces a plain one, and
    `an_answer_and_an_owner_change_pending_together_reach_no_other_server` (finding 2) lets the old server's answer and
    the owner change wait together while the worker is held: both failed 5 of 5 runs with the counter and pass 20 of 20
    alone. `an_answer_from_before_an_owner_change_reaches_only_its_server`,
    `owner_changes_during_both_asks_fail_the_send`, `a_close_goes_only_to_the_server_that_showed_it`,
    `a_signal_from_another_server_about_the_same_id_is_not_passed_on` and
    `a_close_after_the_bus_was_replaced_closes_nothing_on_the_new_one` cover the rest. Review round 3:
    `a_notify_without_an_answer_is_a_timeout`, `a_late_notify_on_an_old_connection_is_not_sent_again`,
    `a_late_notify_during_an_owner_change_reaches_no_other_server` and
    `a_late_close_on_an_old_connection_is_not_sent_again` (servers that answer after 2.3 s, or 30 s) failed before the
    classification (two `Notify`, both servers, two closes) and pass after it. Review round 4:
    `a_server_that_leaves_during_notify_hands_it_to_the_next` (the new owner gets one `Notify`, the send succeeds),
    `a_server_that_leaves_during_a_close_has_nothing_left_to_close` (true) and
    `a_server_that_starts_slowly_is_asked_again_on_a_new_connection` (D-Bus activation of a stand-in that never takes
    the name; the test's server takes it after the first `GetCapabilities` timed out: one `Notify`) failed with round 3's
    classification (`NoReply` as a timeout; every timeout unretried) and pass after it. Review round 5, against a
    connection that is not new: `a_chain_of_leaving_servers_gets_two_notify_calls_at_most` (each server hands the name
    on and leaves during `Notify`; four calls to four servers before), `a_malformed_notify_answer_is_not_sent_again`
    (two calls to the same server before), `a_send_makes_two_notify_calls_at_most_whatever_the_servers_do` (chains of
    servers that refuse, answer `Failed`, or answer a string: now two, one and one calls; four for refusals before),
    `after_the_deadline_no_notify_reaches_any_server` (`GetCapabilities` held past a 1.5 s deadline and answered after
    it, then a successor takes the name: the held server got the `Notify` after the caller's timeout before) and
    `a_notify_that_could_outlast_the_deadline_is_not_started` (capabilities at once, a 2 s deadline: sent before)
    failed before and pass after it; `failed_calls_are_told_apart` (formerly `every_timeout_counts_as_one`) covers
    the classification. Review round 6: `a_send_not_tried_keeps_the_connection_and_its_signals` (a send with a 2 s
    deadline after one with an action, then `ActionInvoked` for the first: lost before) and
    `a_refusal_from_the_same_server_keeps_the_connection` (made again before) failed before and pass after it;
    `the_notify_limit_holds_across_connections` (a server leaves during `Notify`, its successor's first
    `GetCapabilities` times out, so the send goes on on a new connection: one `Notify` to each of two servers, none to
    the third) passes before and after, and fails with `Tries` made per connection (a `Notify` to each of three).
    Review round 7: `a_closed_connection_is_replaced_before_use` (a warm-up send, the client's connection closed, then
    a send: `Broken pipe` and no second `Notify` before) failed before and passes after it. Tests of round 6's rules,
    each failing against the change that breaks its rule: `a_notify_that_breaks_with_its_connection_reports_its_own_error`
    (the client's connection closed while `Notify` waits: the send reports `Notify`'s error, with one `Notify`; reported
    `GetCapabilities`' error without the exit on a broken `Notify`), `an_unreadable_capabilities_answer_keeps_the_connection`
    (two asks and a new connection with the answer counted as broken), `capabilities_answered_with_an_error_keep_the_connection`
    (`capabilities_on`; dropped with every failure dropping it) and `a_close_answered_with_an_error_keeps_the_connection`
    (false, one close, and `ActionInvoked` still passed on; lost with an error answer dropping the connection). The
    `Notify`'s end computed at `admit` (`within_until`) rather than at its own start changes its wait by microseconds:
    no test tells them apart. Review round 8: `a_closed_connection_put_in_the_table_meanwhile_is_replaced` (the bus
    reached through a socket the test forwards, and a closed connection put in the table once the client has connected
    to it and before a byte is forwarded: `entry_for` returned it as new, and the send failed with `Broken pipe`,
    with the check at its second look removed) passes, and fails against that mutant.
- **Alternatives:** (review round 3) removing the method timeout from the notification client's connection, so that
  `within` alone owns the deadline: rejected, as the bus's `NoReply` and a server's `TimedOut` answers would still be
  read as other failures, and the method timeout is `session::bus::connect`'s for every bus call. (Review round 8)
  Leaving out `after_failure` for a send that failed only because its `Notify` was not let go out, with no call of it
  failed before (added in round 7, since nothing on the bus failed): dropped by the user's choice, as it saved one bus
  check and no test could tell it apart; every failed send chooses its route afresh, as in round 6. (Review round 6)
  Keeping the connection after a timeout too: a bus that hangs would then never be connected to again while the kept
  capabilities send each `Notify` straight to it. A longer wait or
  `--test-threads=1` in the test (rejected: hides the race, which is also production's); a `oneshot` the spawned
  listener completes after subscribing (the same wait, with one more task handoff); asking
  `GetCapabilities` before every send (D138's rejected alternative, and still a window between that answer and `Notify`
  to the well-known name); the first version of this decision: the listener counted owner changes,
  and `caps()` kept and used an answer only if none came while it was asked, else asked once more and then sent with
  capabilities safe for any server (body escaped, no buttons). Not enough: it could not see an owner change after the
  answer was taken (finding 1), and it depended on the listener handling the signal before `caps()` resumed (finding 2);
  ordering the two through the socket's dispatch is not something zbus offers. `GetNameOwner` before `GetCapabilities`
  (one more call per ask; the answer's sender names the same server without it, and `GetNameOwner` does not start a
  server).
- **Consequences:** a send that crosses an owner change may go to the server that answered, if it is still connected
  after giving up the name (shown by it or not, as it decides), or fail when the owner changes again during the second
  ask (the counter's version sent with safe capabilities then); the next send asks the new owner. A close after the next
  login's bus took the address no longer reaches that bus's server (it closed an id that was not this process's there).
  A `Notify` that a server answers late fails the send (`desktop_sent` false) although the server may show it, and is
  not sent again; a server that showed a `Notify` and left before it answered took the notification with it, and the
  next owner shows it again (inference: a server's notifications go when it disconnects); a caller that tries again later (conflicts after their retry time) may show it twice, as before.
  What callers can rely on (review round 5): true means a server took the notification; false means no server shows
  it, except after a `Notify` that got no answer in time (its server may show it, also after the caller got false)
  or one whose server left without answering (shown there until it left, inference as above); nothing else of the
  send goes out after false. (Review round 6) Also after a `Notify` that failed by an I/O error (below). A timeout
  still drops the connection, and with it the listener: the signals about notifications shown on it before are lost
  then. `keywait`'s `notify_once` tries again at the next attempt after false, so in those cases the keyring notice
  may appear twice; `service/resume.rs` sends the "finished" follow-up only after true, so
  then "uploading" may stand without it. A send that the notification runtime cannot run for `SENT_GRACE` (1 s) can
  leave its result behind the caller (the runtime's one worker is never blocked outside tests). A `Notify` that failed
  by an I/O error may have reached a server that keeps running; a second one goes only to another server (inference:
  a connection usually breaks with its bus, whose servers and their notifications go with it; the client's own
  connection can also close while the bus runs, when the bus disconnects it or zbus's reader stops; review round 7
  replaces a connection known to zbus to be closed before a `Notify` is written to it, so this case remains only for
  a connection that breaks during its `Notify` or before zbus marks it closed, where the send fails rather than risk
  showing it twice). zbus marks a connection closed only once its reader has ended and failed the calls
  pending on it, and a failed write does not mark it: a send in the window between the socket's end and that mark,
  like one whose connection breaks during its `Notify`, still fails as before round 7. No new crate.
- **Refs:** docs/design/14-cli-socket-operations.md §14.4.3; D138; `crates/pdmount/src/notify/client.rs`.
