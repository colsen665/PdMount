# D148 — The notification client binds capabilities and calls to the server that answered; a send makes at most two `Notify` calls in 10 s, none after one that may have been shown
- **Status:** accepted (user, 2026-12-22)
- **Decided by:** claude
- **Date:** 2026-12-15; consolidated 2026-12-22
- **Context:** the client of D138 kept a server's capabilities per connection and cleared them on an owner change of
  the well-known name. A server that replaced another right after the first call was missed, because the listener
  subscribed to its signals only later; and `Notify` went to the well-known name, so an owner change between the
  answer and `Notify` gave the new server a body escaped for the old one (V-4 of D138 again). Reviews then found that
  a late `Notify` was sent again and shown twice, that one send could reach four servers or show the notification
  after its caller had been told it failed, and that any failure dropped the connection, with the actions of the
  notifications already shown on it.
- **Decision:**
  - **Subscribed first.** A new connection subscribes to `ActionInvoked`, `NotificationClosed` and the owner change
    before its first call; without them it is not used.
  - **Capabilities belong to a server, not to the name.** `GetCapabilities` goes to the well-known name, so that D-Bus
    starts a server; `Notify` goes to the unique name that answered. A unique name is never another connection's while
    the bus runs, so a body escaped for one server reaches no other, whatever the order of the signals. An answer from
    a server that is not the owner seen last is used for that server and not kept.
  - **A handle names the server** (the bus's GUID and the unique name): ids belong to one server. A close and a
    `replaces_id` go only there, signals count only from there, and a server that has gone has nothing left to close.
  - **A call with an effect that timed out is never made again** (`Notify`, `CloseNotification`): it may have acted.
    Every kind of timeout counts as one. `NoReply` is not one: the method timeout ends every wait before the bus gives
    up, so it comes from a server that left.
  - **One send is bounded as a whole,** across connections and servers: two `Notify` calls at most, never two to one
    server, none after one that may have been shown (it timed out, or got an answer other than a refusal or the bus's
    word that the server has gone). It ends 10 s after its start, on the notification runtime too, and starts a
    `Notify` only if that call's whole wait fits, so nothing goes out after the caller got false.
  - **Only a call without an answer drops the connection** (an I/O error, a timeout). An answer, also an error, came
    over a working connection, and a `Notify` that was not let go out says nothing about it: both keep it, and with it
    the listener. A connection zbus knows to be closed is replaced before a call: a `Notify` on it would fail
    unwritten and still count as its server's try.
  - Every failed send chooses its bus's route afresh (user: also one whose `Notify` was only not let go out; leaving
    that case out saved one bus check, and no test could tell it apart).
- **Alternatives:**
  - Counting owner changes in the listener, and asking again when one came during the ask (the first version): it does
    not see a change after the answer was taken, and it depends on the listener running before the asker, which zbus
    does not order.
  - `GetCapabilities` before every send: still a window before a `Notify` to the well-known name.
  - `GetNameOwner` before `GetCapabilities`: one more call, and it starts no server; the answer's sender names it.
  - No method timeout on this connection, so that one deadline owns the wait: the timeout errors would still need
    classifying, and the method timeout is every bus call's.
  - Keeping the connection after a timeout: a bus that hangs would never be connected to again.
  - A longer wait or one test thread in the test that found this: it hides a race that production has too.
- **Consequences:**
  - True means a server took the notification. False means no server shows it, except after a `Notify` that got no
    answer in time, whose server left without answering (shown until it left, inference), or that failed by an I/O
    error. A caller that tries again later may then show it twice (a conflict, the keyring notice), and "uploading"
    may stand without its "finished", which is sent only after true.
  - A send that crosses an owner change may go to the server that answered, if it is still connected, or fail when the
    owner changes again.
  - A timeout drops the connection and the listener: actions of notifications shown on it before are lost.
  - A connection that breaks during its `Notify`, or before zbus marks it closed, fails the send rather than risk
    showing it twice.
  - If the notification runtime cannot run for 1 s after the deadline, the caller gets false whatever the result (its
    one worker is never blocked outside tests).
- **Refs:** D070, D102, D138 (amended), D139, D140; `docs/security/2026-11-20-review/verification.md` V-4;
  `crates/pdmount/src/notify/client.rs` (`Tries`, `CallError`, `entry_for`).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.4.3.
