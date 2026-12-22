use super::*;
use crate::notify::stub::{Options, connect};
use crate::session::bus::tests::{PrivateBus, private_bus};

#[test]
fn events_inside_the_gap_are_held_and_announced_together() {
    let mut notices = Coalescer::default();
    let start = Instant::now();
    assert_eq!(notices.add_n(start, 1), Some(1));
    assert_eq!(notices.deadline(), None);
    assert_eq!(notices.add_n(start + Duration::from_secs(5), 1), None);
    assert_eq!(notices.add_n(start + Duration::from_secs(29), 1), None);
    assert_eq!(notices.deadline(), Some(start + MIN_GAP));
    assert_eq!(notices.flush(start + Duration::from_secs(29)), None);
    assert_eq!(notices.flush(start + MIN_GAP), Some(2));
    assert_eq!(notices.flush(start + MIN_GAP), None, "nothing is held");
    assert_eq!(
        notices.add_n(start + Duration::from_secs(31), 1),
        None,
        "the gap restarted"
    );
}

/// Three of their own per 30 s; the rest wait and go out as one, which
/// counts against the next window too.
#[test]
fn a_burst_lets_three_through_and_sums_the_rest() {
    let gap = Duration::from_secs(30);
    let mut burst = Burst::new(3, gap);
    let start = Instant::now();
    assert!(burst.admit(start));
    assert!(burst.admit(start + Duration::from_secs(1)));
    assert_eq!(burst.deadline(), None);
    assert!(burst.admit(start + Duration::from_secs(2)));
    assert!(!burst.admit(start + Duration::from_secs(3)));
    assert!(!burst.admit(start + Duration::from_secs(4)));
    burst.hold(2);
    assert_eq!(burst.deadline(), Some(start + gap));
    assert_eq!(burst.flush(start + Duration::from_secs(29)), None);
    assert_eq!(burst.flush(start + gap), Some(4));
    assert_eq!(burst.flush(start + gap), None, "nothing is held");

    // The summary took the first one's place: two more fit until 31 s.
    let later = start + gap;
    assert!(!burst.admit(later), "the window is full again");
    assert_eq!(burst.deadline(), Some(start + Duration::from_secs(31)));
    assert_eq!(burst.flush(start + Duration::from_secs(31)), Some(1));
    // Once the window empties, single ones go out again.
    assert!(burst.admit(start + Duration::from_secs(70)));
}

/// A send the server did not take leaves its place in the window.
#[test]
fn a_retracted_send_leaves_the_window() {
    let mut burst = Burst::new(2, Duration::from_secs(30));
    let start = Instant::now();
    assert!(burst.admit(start));
    burst.retract();
    assert!(burst.admit(start));
    assert!(burst.admit(start));
    assert!(!burst.admit(start), "two sent are two sent");
}

#[test]
fn markup_characters_are_escaped() {
    assert_eq!(
        escape_markup("a & b <i>c</i> > d"),
        "a &amp; b &lt;i&gt;c&lt;/i&gt; &gt; d"
    );
    assert_eq!(escape_markup("plain `code`"), "plain `code`");
}

/// Names cannot split or reorder the text: control, separator and
/// bidirectional formatting characters become U+FFFD; the rest stays.
#[test]
fn names_are_cleaned_of_breaking_and_bidi_characters() {
    assert_eq!(
        clean_name("invoice\u{202e}fdp.exe"),
        "invoice\u{fffd}fdp.exe"
    );
    let all = "\u{0}\n\t\u{1b}\u{7f}\u{85}\u{2028}\u{2029}\u{061c}\u{200e}\u{200f}\
                   \u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}";
    assert_eq!(clean_name(all), "\u{fffd}".repeat(all.chars().count()));
    let kept = "Bericht für Café <b>&.odt \u{05d0}\u{0627} \u{1f600} \u{2764}\u{fe0f}";
    assert_eq!(clean_name(kept), kept);
}

/// Invisible characters, blanks that are letters and slash look-alikes
/// are replaced too (M6.5 V-3): a name cannot hide its end or read as a
/// path.
#[test]
fn names_are_cleaned_of_invisible_blank_and_slash_like_characters() {
    let all = "\u{ad}\u{34f}\u{115f}\u{1160}\u{180b}\u{180e}\u{200b}\u{200c}\u{200d}\
                   \u{2044}\u{2060}\u{206a}\u{206f}\u{2215}\u{2800}\u{29f8}\u{3164}\u{feff}\
                   \u{ff0f}\u{ffa0}\u{fff9}\u{fffb}\u{e0001}\u{e0041}\u{e007f}\u{e0100}\u{e01ef}";
    assert_eq!(clean_name(all), "\u{fffd}".repeat(all.chars().count()));
    assert_eq!(
        clean_name("Documents\u{2215}taxes\u{ff0f}2026.pdf"),
        "Documents\u{fffd}taxes\u{fffd}2026.pdf"
    );
    assert_eq!(
        clean_name(&format!("report.pdf{}.exe", "\u{3164}".repeat(40))),
        format!("report.pdf{}.exe", "\u{fffd}".repeat(40))
    );
}

/// A private bus in a temporary directory, or `None` without dbus-daemon.
fn bus() -> Option<(tempfile::TempDir, PrivateBus)> {
    let Some(dbus_daemon) = crate::commands::doctor::find_in_path("dbus-daemon") else {
        eprintln!("dbus-daemon not installed; skipped");
        return None;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let bus = private_bus(&dbus_daemon, dir.path());
    Some((dir, bus))
}

/// The limits of one send ([`Tries`]), as [`send_to`] sets them.
fn one_send() -> Tries {
    Tries::new(Instant::now() + SENT_TIMEOUT)
}

/// The log's lines as JSON, of one op.
fn lines(log: &std::path::Path, op: &str) -> Vec<serde_json::Value> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|line| line["op"] == op)
        .collect()
}

#[tokio::test]
async fn a_notification_carries_its_actions_and_an_escaped_body() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    let notification = Notification::new("Conflict", "a & b <c>.txt")
        .action("show", "Show")
        .action("later", "Later");
    let handle = send_to(&bus.address, &notification).await.expect("sent");
    assert_eq!(handle.bus, bus.address);
    let sent = lines(&log, "notify");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["app"], "PdMount");
    assert_eq!(sent[0]["summary"], "Conflict");
    assert_eq!(sent[0]["body"], "a &amp; b &lt;c&gt;.txt");
    assert_eq!(
        sent[0]["actions"],
        serde_json::json!(["show", "Show", "later", "Later"])
    );
    assert_eq!(sent[0]["id"], handle.id);
    assert_eq!(
        capabilities_on(&bus.address).await,
        Some(Caps {
            actions: true,
            markup: true
        })
    );

    // The same text replaces the first notification.
    let again = Notification::new("Conflict", "two").replacing(&handle);
    let second = send_to(&bus.address, &again).await.expect("sent");
    assert_eq!(second.id, handle.id);
    assert_eq!(lines(&log, "notify")[1]["replaces_id"], handle.id);
}

#[tokio::test]
async fn a_server_without_actions_or_markup_gets_neither() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let options = Options {
        no_actions: true,
        no_markup: true,
        ..Options::default()
    };
    let _stub = connect(Some(&bus.address), &log, options)
        .await
        .expect("stub");
    let notification = Notification::new("s", "a & b").action("show", "Show");
    send_to(&bus.address, &notification).await.expect("sent");
    let sent = lines(&log, "notify");
    assert_eq!(sent[0]["body"], "a & b");
    assert_eq!(sent[0]["actions"], serde_json::json!([]));
    assert_eq!(
        capabilities_on(&bus.address).await,
        Some(Caps {
            actions: false,
            markup: false
        })
    );
}

/// A server that takes the name over from one without `body-markup` is
/// asked again: its bodies are escaped (M6.5 V-4).
#[tokio::test]
async fn another_server_is_asked_for_its_capabilities_again() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let plain = Options {
        no_markup: true,
        ..Options::default()
    };
    let first = connect(Some(&bus.address), &log, plain)
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("s", "a & b"))
        .await
        .expect("sent");
    assert_eq!(lines(&log, "notify")[0]["body"], "a & b");
    drop(first);
    let _second = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    let deadline = Instant::now() + Duration::from_secs(5);
    while capabilities_on(&bus.address)
        .await
        .is_none_or(|caps| !caps.markup)
    {
        assert!(Instant::now() < deadline, "the old capabilities stayed");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    send_to(&bus.address, &Notification::new("s", "a & b"))
        .await
        .expect("sent");
    let sent = lines(&log, "notify");
    assert_eq!(sent.last().expect("sent")["body"], "a &amp; b");
}

/// A server replaced right after the first call is asked again (D148): the
/// notification runtime's one worker is held from the first answer until
/// the new server owns the name, so a listener that subscribed only after
/// the first call returned would miss both owner changes.
#[tokio::test]
async fn a_server_replaced_right_after_the_first_call_is_asked_again() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let plain = Options {
        no_markup: true,
        ..Options::default()
    };
    let first = connect(Some(&bus.address), &log, plain)
        .await
        .expect("stub");
    let tests = tokio::runtime::Handle::current();
    let address = bus.address.clone();
    let _second = on_runtime(async move {
        let (entry, _) = entry_for(&address).await.expect("connected");
        let caps = entry.caps().await.map_err(|error| error.message);
        assert!(!caps.expect("asked").markup);
        // Blocking, not awaiting: nothing else runs on this runtime until
        // the stub on the test's runtime has been replaced.
        let (done, replaced) = std::sync::mpsc::channel();
        tests.spawn(async move {
            drop(first);
            let second = connect(Some(&address), &log, Options::default()).await;
            let _ = done.send(second);
        });
        replaced.recv().expect("replaced").expect("stub")
    })
    .await
    .expect("ran");
    let deadline = Instant::now() + Duration::from_secs(5);
    while capabilities_on(&bus.address)
        .await
        .is_none_or(|caps| !caps.markup)
    {
        assert!(Instant::now() < deadline, "the old capabilities stayed");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// A notification server whose `GetCapabilities` answers only when `go` is
/// notified; each call is reported on `asked` first.
struct HeldServer {
    markup: bool,
    asked: tokio::sync::mpsc::UnboundedSender<()>,
    go: Arc<tokio::sync::Notify>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl HeldServer {
    async fn get_capabilities(&self) -> Vec<String> {
        let _ = self.asked.send(());
        self.go.notified().await;
        let mut caps = vec!["body".to_owned(), "actions".to_owned()];
        if self.markup {
            caps.push("body-markup".to_owned());
        }
        caps
    }
}

/// A [`HeldServer`] owning the name on `address`: its connection, the
/// calls it was asked, and what lets each answer go.
async fn held_server(
    address: &str,
    markup: bool,
) -> (
    zbus::Connection,
    tokio::sync::mpsc::UnboundedReceiver<()>,
    Arc<tokio::sync::Notify>,
) {
    let (asked, asked_rx) = tokio::sync::mpsc::unbounded_channel();
    let go = Arc::new(tokio::sync::Notify::new());
    let server = HeldServer {
        markup,
        asked,
        go: go.clone(),
    };
    let connection = zbus::connection::Builder::address(address)
        .expect("address")
        .serve_at(crate::notify::stub::PATH, server)
        .expect("served")
        .name(crate::notify::stub::NAME)
        .expect("name")
        .build()
        .await
        .expect("held server");
    (connection, asked_rx, go)
}

/// Waits until the listener of the connection to `address` has seen the
/// name taken by a server other than `old` (a unique name).
async fn owner_moves_from(address: &str, old: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let entry = ENTRIES.lock().await.get(address).cloned();
        if entry.is_some_and(
            |entry| matches!(&entry.caps.lock().owner, Some(Some(owner)) if owner != old),
        ) {
            return;
        }
        assert!(Instant::now() < deadline, "owner change not seen");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Hands the name from `old` to a new owner: `old` releases it, then
/// `next` takes it; returns once the client's listener saw the new owner.
async fn hand_over<T>(
    address: &str,
    old: &zbus::Connection,
    next: impl std::future::Future<Output = T>,
) -> T {
    old.release_name(crate::notify::stub::NAME)
        .await
        .expect("released");
    let next = next.await;
    let old = old.unique_name().expect("unique name").to_string();
    owner_moves_from(address, &old).await;
    next
}

/// `<b>x</b> & y` escaped, as a server with `body-markup` must get it.
const MARKUP_BODY: &str = "<b>x</b> & y";
const MARKUP_BODY_ESCAPED: &str = "&lt;b&gt;x&lt;/b&gt; &amp; y";

/// An answer to `GetCapabilities` asked before an owner change is the old
/// server's: it is used only for that server, never for the new one, and
/// not kept (D148). The old server answers only after the listener has seen
/// the change; it answers no `Notify` (as a server that has gone), so the
/// send asks the new owner and goes to it, escaped.
#[tokio::test]
async fn an_answer_from_before_an_owner_change_reaches_only_its_server() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let (old, mut asked, go) = held_server(&bus.address, false).await;
    let address = bus.address.clone();
    let sent = tokio::spawn(on_runtime(async move {
        let (entry, _) = entry_for(&address).await.expect("connected");
        entry
            .send(&Notification::new("s", MARKUP_BODY), &mut one_send())
            .await
            .map(|_| ())
            .map_err(|error| error.message)
    }));
    asked.recv().await.expect("asked");
    let _new = hand_over(
        &bus.address,
        &old,
        connect(Some(&bus.address), &log, Options::default()),
    )
    .await
    .expect("stub");
    go.notify_one();
    sent.await.expect("joined").expect("ran").expect("sent");
    let sent = lines(&log, "notify");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["body"], MARKUP_BODY_ESCAPED);
    // Not kept: the next call asks the server that owns the name now.
    assert_eq!(
        capabilities_on(&bus.address).await,
        Some(Caps {
            actions: true,
            markup: true
        })
    );
}

/// When the owner changes during the second ask too, the send fails: no
/// server gets a body escaped for another (D148), and the answers are not
/// kept.
#[tokio::test]
async fn owner_changes_during_both_asks_fail_the_send() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let (first, mut first_asked, first_go) = held_server(&bus.address, false).await;
    let address = bus.address.clone();
    let sent = tokio::spawn(on_runtime(async move {
        let (entry, _) = entry_for(&address).await.expect("connected");
        entry
            .send(&Notification::new("s", MARKUP_BODY), &mut one_send())
            .await
            .map(|_| ())
            .map_err(|error| error.message)
    }));
    first_asked.recv().await.expect("asked");
    let (second, mut second_asked, second_go) =
        hand_over(&bus.address, &first, held_server(&bus.address, false)).await;
    first_go.notify_one();
    tokio::time::timeout(Duration::from_secs(5), second_asked.recv())
        .await
        .expect("the new owner was not asked")
        .expect("asked again");
    let _third = hand_over(
        &bus.address,
        &second,
        connect(Some(&bus.address), &log, Options::default()),
    )
    .await
    .expect("stub");
    second_go.notify_one();
    let sent = sent.await.expect("joined").expect("ran");
    assert!(sent.is_err(), "sent: {sent:?}");
    assert!(lines(&log, "notify").is_empty());
    assert_eq!(
        capabilities_on(&bus.address).await,
        Some(Caps {
            actions: true,
            markup: true
        })
    );
}

/// Review round 2, finding 1: the owner changes after the capabilities
/// were asked (kept from an earlier send) and before `Notify` reaches the
/// bus; the notification runtime's one worker is held until the new server
/// owns the name, so the listener cannot clear them first. `Notify` goes to
/// the server whose capabilities were used, which has gone, so the new one
/// is asked and gets an escaped body (D148). Failed every run (5 of 5) with
/// `Notify` addressed to the well-known name.
#[tokio::test]
async fn an_owner_change_after_the_capabilities_were_asked_reaches_no_other_server() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let plain = Options {
        no_markup: true,
        ..Options::default()
    };
    let first = connect(Some(&bus.address), &log, plain)
        .await
        .expect("stub");
    let tests = tokio::runtime::Handle::current();
    let address = bus.address.clone();
    let stub_log = log.clone();
    let (_second, sent) = on_runtime(async move {
        let (entry, _) = entry_for(&address).await.expect("connected");
        let caps = entry.caps().await.map_err(|error| error.message);
        assert!(!caps.expect("asked").markup);
        // Blocking, not awaiting: nothing else runs on this runtime until
        // the stub on the test's runtime has been replaced.
        let (done, replaced) = std::sync::mpsc::channel();
        let stub_address = address.clone();
        tests.spawn(async move {
            drop(first);
            let second = connect(Some(&stub_address), &stub_log, Options::default()).await;
            let _ = done.send(second);
        });
        let second = replaced.recv().expect("replaced").expect("stub");
        let sent = entry
            .send(&Notification::new("s", MARKUP_BODY), &mut one_send())
            .await
            .map(|_| ())
            .map_err(|error| error.message);
        (second, sent)
    })
    .await
    .expect("ran");
    sent.expect("sent");
    let sent = lines(&log, "notify");
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0]["body"], MARKUP_BODY_ESCAPED,
        "the markup server got an unescaped body"
    );
}

/// Review round 2, finding 2: the old server's answer and the owner change
/// both wait while the notification runtime's worker is held, so whether
/// the listener sees the change before the answer is used is up to the
/// scheduler. The answer belongs to the old server whatever the order: the
/// send goes to it alone (it answers no `Notify`, as a server that has
/// gone), then to the new owner, escaped (D148). Failed every run (5 of 5)
/// with the owner-change counter of D148's first version.
#[tokio::test]
async fn an_answer_and_an_owner_change_pending_together_reach_no_other_server() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let (old, mut asked, go) = held_server(&bus.address, false).await;
    let address = bus.address.clone();
    let sent = tokio::spawn(on_runtime(async move {
        let (entry, _) = entry_for(&address).await.expect("connected");
        entry
            .send(&Notification::new("s", MARKUP_BODY), &mut one_send())
            .await
            .map(|_| ())
            .map_err(|error| error.message)
    }));
    asked.recv().await.expect("asked");
    let (started, worker_held) = std::sync::mpsc::channel::<()>();
    let (release, released) = std::sync::mpsc::channel::<()>();
    runtime().spawn(async move {
        let _ = started.send(());
        let _ = released.recv();
    });
    worker_held.recv().expect("worker held");
    old.release_name(crate::notify::stub::NAME)
        .await
        .expect("released");
    let _new = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    go.notify_one();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let _ = release.send(());
    sent.await.expect("joined").expect("ran").expect("sent");
    let sent = lines(&log, "notify");
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0]["body"], MARKUP_BODY_ESCAPED,
        "the markup server got an unescaped body"
    );
}

/// A close goes to the server that showed the notification, by its unique
/// name: once that server has gone, the next owner of the name is not asked
/// to close an id that is not its own (D148).
#[tokio::test]
async fn a_close_goes_only_to_the_server_that_showed_it() {
    let Some((dir, bus)) = bus() else { return };
    let first_log = dir.path().join("first.log");
    let first = connect(Some(&bus.address), &first_log, Options::default())
        .await
        .expect("stub");
    let handle = send_to(&bus.address, &Notification::new("a", "b"))
        .await
        .expect("sent");
    let log = dir.path().join("stub.log");
    let _second = hand_over(
        &bus.address,
        &first,
        connect(Some(&bus.address), &log, Options::default()),
    )
    .await
    .expect("stub");
    drop(first);
    let other = send_to(&bus.address, &Notification::new("c", "d"))
        .await
        .expect("sent");
    assert_eq!(other.id, handle.id, "both stubs count from 1");
    assert!(close(&handle).await, "a server that has gone is no error");
    assert!(lines(&log, "close").is_empty());
    assert!(close(&other).await);
    assert_eq!(lines(&log, "close").len(), 1);
}

/// A signal about an id this process got from another server is not
/// passed on: ids belong to one server (D148).
#[tokio::test]
async fn a_signal_from_another_server_about_the_same_id_is_not_passed_on() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let first = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    let mut events = subscribe();
    let handle = send_to(&bus.address, &Notification::new("a", "b"))
        .await
        .expect("sent");
    let _second = hand_over(
        &bus.address,
        &first,
        connect(Some(&bus.address), &log, Options::default()),
    )
    .await
    .expect("stub");
    drop(first);
    // The new server's id `handle.id` is not this process's.
    crate::notify::stub::emit(
        Some(bus.address.clone()),
        handle.id,
        Some("other".into()),
        0,
    )
    .await
    .expect("emit");
    let mine = send_to(
        &bus.address,
        &Notification::new("c", "d").action("show", "Show"),
    )
    .await
    .expect("sent");
    assert_eq!(mine.id, handle.id, "both stubs count from 1");
    crate::notify::stub::emit(Some(bus.address.clone()), mine.id, Some("show".into()), 0)
        .await
        .expect("emit");
    assert_eq!(
        next_on(&mut events, &bus.address).await,
        Event::Action {
            handle: mine,
            key: "show".into()
        }
    );
}

/// The next event about a notification on `address`: the receivers
/// are process-wide, and other tests send on their own buses meanwhile.
async fn next_on(events: &mut broadcast::Receiver<Event>, address: &str) -> Event {
    let next = async {
        loop {
            let event = events.recv().await.expect("open");
            let (Event::Action { handle, .. } | Event::Closed { handle, .. }) = &event;
            if handle.bus == address {
                return event;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(5), next)
        .await
        .expect("an event")
}

#[tokio::test]
async fn actions_and_closes_of_sent_notifications_reach_subscribers() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    let mut events = subscribe();
    let first = send_to(
        &bus.address,
        &Notification::new("a", "b").action("show", "Show"),
    )
    .await
    .expect("sent");

    // A signal about an id this process did not send is not passed on.
    crate::notify::stub::emit(
        Some(bus.address.clone()),
        first.id + 100,
        Some("x".into()),
        0,
    )
    .await
    .expect("emit");
    crate::notify::stub::emit(Some(bus.address.clone()), first.id, Some("show".into()), 0)
        .await
        .expect("emit");
    let event = next_on(&mut events, &bus.address).await;
    assert_eq!(
        event,
        Event::Action {
            handle: first.clone(),
            key: "show".into()
        }
    );

    assert!(close(&first).await);
    let event = next_on(&mut events, &bus.address).await;
    assert_eq!(
        event,
        Event::Closed {
            handle: first.clone(),
            reason: 3
        }
    );
    assert_eq!(lines(&log, "close")[0]["id"], first.id);
}

/// No server: nothing fails, nothing waits long, and once a server owns
/// the name the next call connects again.
#[tokio::test]
async fn without_a_server_nothing_is_sent_and_the_next_call_recovers() {
    let Some((dir, bus)) = bus() else { return };
    let start = Instant::now();
    let error = send_to(&bus.address, &Notification::new("a", "b"))
        .await
        .expect_err("no server");
    assert!(start.elapsed() < Duration::from_secs(5), "{error}");
    assert_eq!(capabilities_on(&bus.address).await, None);

    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("a", "b"))
        .await
        .expect("sent once the server runs");
}

/// A server that stops answering is given up on after the deadline.
#[tokio::test]
async fn a_hung_server_is_cut_off() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let options = Options {
        delay: Duration::from_secs(30),
        ..Options::default()
    };
    let _stub = connect(Some(&bus.address), &log, options)
        .await
        .expect("stub");
    let start = Instant::now();
    assert!(
        send_to(&bus.address, &Notification::new("a", "b"))
            .await
            .is_err()
    );
    assert!(start.elapsed() < Duration::from_secs(5));
}

/// A bus that takes its time to connect does not hold up a send on
/// another: the connection is made outside the lock.
#[tokio::test]
async fn a_slow_bus_does_not_hold_up_another() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    // A socket that takes the connection and never answers: the
    // handshake waits for its deadline.
    let silent = dir.path().join("silent");
    let _listener = std::os::unix::net::UnixListener::bind(&silent).expect("listener");
    let address = format!("unix:path={}", silent.display());
    let slow = tokio::spawn(async move { send_to(&address, &Notification::new("a", "b")).await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let start = Instant::now();
    send_to(&bus.address, &Notification::new("a", "b"))
        .await
        .expect("sent");
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "the send waited {:?}",
        start.elapsed()
    );
    assert!(slow.await.expect("the slow send").is_err());
}

/// A close on the connection to a bus that has gone, whose address the
/// next bus took (a new login), is tried on a new connection, and finds the
/// server that showed the notification gone with its bus: nothing to close,
/// and the next bus's server is not asked to close an id that is not its
/// own (D148).
#[tokio::test]
async fn a_close_after_the_bus_was_replaced_closes_nothing_on_the_new_one() {
    let Some(dbus_daemon) = crate::commands::doctor::find_in_path("dbus-daemon") else {
        eprintln!("dbus-daemon not installed; skipped");
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let first = private_bus(&dbus_daemon, dir.path());
    let log = dir.path().join("stub.log");
    let stub = connect(Some(&first.address), &log, Options::default())
        .await
        .expect("stub");
    let handle = send_to(&first.address, &Notification::new("a", "b"))
        .await
        .expect("sent");
    drop(stub);
    drop(first);
    let _ = std::fs::remove_file(dir.path().join("bus"));
    let second = private_bus(&dbus_daemon, dir.path());
    assert_eq!(second.address, handle.bus);
    let _stub = connect(Some(&second.address), &log, Options::default())
        .await
        .expect("stub again");
    assert!(close(&handle).await, "a server that has gone is no error");
    assert!(lines(&log, "close").is_empty());
    // The new connection is used: a notification sent on it is closed there.
    let other = send_to(&second.address, &Notification::new("a", "b"))
        .await
        .expect("sent");
    assert!(close(&other).await);
    assert_eq!(lines(&log, "close").len(), 1);
}

/// A bus address nobody listens on: an error, at once.
#[tokio::test]
async fn an_unreachable_bus_is_an_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let address = format!("unix:path={}", dir.path().join("none").display());
    assert!(
        send_to(&address, &Notification::new("a", "b"))
            .await
            .is_err()
    );
    assert!(
        !close(&Handle {
            bus: address,
            id: 1,
            server: Server {
                bus_guid: String::new(),
                name: ":1.1".into(),
            },
        })
        .await
    );
}

/// Answers after the connection's method timeout (2 s) and before
/// [`within`]'s deadline (2.5 s): the call ends by the former.
const LATE: Duration = Duration::from_millis(2300);

/// Review round 3: a `Notify` that gets no answer counts as a timeout,
/// also when the connection's method timeout ends it before [`within`]
/// does. Failed with the timeout read as another failure.
#[tokio::test]
async fn a_notify_without_an_answer_is_a_timeout() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let options = Options {
        delay: Duration::from_secs(30),
        ..Options::default()
    };
    let _stub = connect(Some(&bus.address), &log, options)
        .await
        .expect("stub");
    let address = bus.address.clone();
    let (timed_out, message) = on_runtime(async move {
        let (entry, _) = entry_for(&address).await.expect("connected");
        let error = entry
            .send(&Notification::new("s", "b"), &mut one_send())
            .await
            .expect_err("no answer");
        (error.timed_out, error.message)
    })
    .await
    .expect("ran");
    assert!(timed_out, "not a timeout: {message}");
}

/// Review round 3: a server that answers `Notify` late, on a connection
/// that is not new, gets it once: a timeout is not tried again on a new
/// connection (it may have been shown), and the send fails, as one the
/// server did not take in time. Failed with `Notify` sent twice, the send
/// failing after 4 s.
#[tokio::test]
async fn a_late_notify_on_an_old_connection_is_not_sent_again() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let first = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("warm", "up"))
        .await
        .expect("sent");
    let late_log = dir.path().join("late.log");
    let options = Options {
        delay: LATE,
        ..Options::default()
    };
    let _late = hand_over(
        &bus.address,
        &first,
        connect(Some(&bus.address), &late_log, options),
    )
    .await
    .expect("late stub");
    let start = Instant::now();
    let result = send_to(&bus.address, &Notification::new("s", "b")).await;
    let elapsed = start.elapsed();
    tokio::time::sleep(LATE).await;
    assert_eq!(lines(&late_log, "notify").len(), 1, "{result:?}");
    assert!(result.is_err(), "sent: {result:?}");
    assert!(elapsed < Duration::from_secs(3), "failed after {elapsed:?}");
}

/// Review round 3: the owner changes while a `Notify` waits for its late
/// answer; the timeout fails the send, and the new owner does not get it
/// too (D148). Failed with both servers showing it and the send succeeding.
#[tokio::test]
async fn a_late_notify_during_an_owner_change_reaches_no_other_server() {
    let Some((dir, bus)) = bus() else { return };
    let late_log = dir.path().join("late.log");
    let options = Options {
        delay: LATE,
        ..Options::default()
    };
    let late = connect(Some(&bus.address), &late_log, options)
        .await
        .expect("late stub");
    let address = bus.address.clone();
    let sent = tokio::spawn(on_runtime(async move {
        let (entry, _) = entry_for(&address).await.expect("connected");
        entry
            .send(&Notification::new("s", "b"), &mut one_send())
            .await
            .map(|_| ())
            .map_err(|error| (error.timed_out, error.message))
    }));
    tokio::time::sleep(Duration::from_millis(800)).await;
    let log = dir.path().join("stub.log");
    let _new = hand_over(
        &bus.address,
        &late,
        connect(Some(&bus.address), &log, Options::default()),
    )
    .await
    .expect("stub");
    let sent = sent.await.expect("joined").expect("ran");
    tokio::time::sleep(LATE).await;
    assert_eq!(lines(&late_log, "notify").len(), 1);
    assert!(lines(&log, "notify").is_empty(), "{sent:?}");
    assert!(matches!(sent, Err((true, _))), "{sent:?}");
}

/// A notification server whose `CloseNotification` answers [`LATE`]; the
/// closes are counted.
struct LateCloser {
    closes: Arc<std::sync::atomic::AtomicU32>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl LateCloser {
    fn get_capabilities(&self) -> Vec<String> {
        vec!["body".to_owned()]
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        _app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        _summary: String,
        _body: String,
        _actions: Vec<String>,
        _hints: HashMap<String, zbus::zvariant::OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        1
    }

    async fn close_notification(&self, _id: u32) {
        self.closes.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(LATE).await;
    }
}

/// Review round 3: a close that gets no answer in time, on a connection
/// that is not new, is false and not made again on a new connection.
/// Failed with `CloseNotification` sent twice.
#[tokio::test]
async fn a_late_close_on_an_old_connection_is_not_sent_again() {
    let Some((_dir, bus)) = bus() else { return };
    let closes = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let server = LateCloser {
        closes: closes.clone(),
    };
    let _server = zbus::connection::Builder::address(bus.address.as_str())
        .expect("address")
        .serve_at(crate::notify::stub::PATH, server)
        .expect("served")
        .name(crate::notify::stub::NAME)
        .expect("name")
        .build()
        .await
        .expect("late closer");
    let handle = send_to(&bus.address, &Notification::new("a", "b"))
        .await
        .expect("sent");
    let start = Instant::now();
    let closed = close(&handle).await;
    let elapsed = start.elapsed();
    tokio::time::sleep(LATE).await;
    assert_eq!(closes.load(Ordering::SeqCst), 1);
    assert!(!closed, "a close without an answer");
    assert!(elapsed < Duration::from_secs(3), "failed after {elapsed:?}");
}

/// How failed calls are classified (review rounds 3 to 6): every timeout
/// counts as one (the connection's method timeout and the timeout errors
/// `Timeout` and `TimedOut`), and only a call with an effect that timed out
/// is not made again; `NoReply` (a server that disconnected without
/// answering) is a server that has gone, as `ServiceUnknown` is; an error
/// answer in [`REFUSALS`] is a refusal. A `Notify` may have been shown
/// after a timeout or an answer that is neither; only a call that got no
/// answer drops the connection (D148).
#[test]
fn failed_calls_are_told_apart() {
    use zbus::fdo::Error as Fdo;
    let io = std::io::Error::new(std::io::ErrorKind::TimedOut, "timed out");
    let method_timeout = CallError::call("GetCapabilities", zbus::Error::from(io));
    assert!(method_timeout.timed_out && method_timeout.may_repeat());
    assert!(method_timeout.may_have_shown());
    assert!(method_timeout.broken());
    assert!(!method_timeout.with_effect().may_repeat());
    for timeout in [Fdo::Timeout("x".into()), Fdo::TimedOut("x".into())] {
        let error = CallError::call("Notify", zbus::Error::FDO(Box::new(timeout)));
        assert!(error.timed_out && !error.gone, "{}", error.message);
        assert!(error.may_have_shown(), "{}", error.message);
        assert!(!error.with_effect().may_repeat());
    }
    for gone in [
        Fdo::NoReply("x".into()),
        Fdo::ServiceUnknown("x".into()),
        Fdo::NameHasNoOwner("x".into()),
    ] {
        let error = CallError::call("Notify", zbus::Error::FDO(Box::new(gone))).with_effect();
        assert!(error.gone && !error.timed_out, "{}", error.message);
        assert!(error.may_repeat() && !error.may_have_shown());
    }
    for refused in [
        Fdo::UnknownMethod("x".into()),
        Fdo::NotSupported("x".into()),
        Fdo::AccessDenied("x".into()),
    ] {
        let error = CallError::call("Notify", zbus::Error::FDO(Box::new(refused))).with_effect();
        assert!(error.refused && !error.gone, "{}", error.message);
        assert!(error.may_repeat() && !error.may_have_shown());
    }
    let failed = CallError::call(
        "Notify",
        zbus::Error::FDO(Box::new(Fdo::Failed("x".into()))),
    );
    assert!(!failed.gone && !failed.timed_out && !failed.refused);
    assert!(failed.may_have_shown());
    assert!(CallError::unreadable("Notify", "x").may_have_shown());
    let broken = std::io::Error::new(std::io::ErrorKind::BrokenPipe, "broken pipe");
    let broken = CallError::call("Notify", zbus::Error::from(broken));
    assert!(!broken.timed_out && !broken.may_have_shown());
    // Review round 6: only a call without an answer drops the connection.
    assert!(broken.broken());
    assert!(!failed.broken() && !CallError::unreadable("Notify", "x").broken());
    let gone = CallError::call(
        "Notify",
        zbus::Error::FDO(Box::new(Fdo::NoReply("x".into()))),
    );
    assert!(!gone.broken());
    let not_tried = CallError::not_tried(Some(&broken));
    assert!(!not_tried.broken() && not_tried.message == broken.message);
}

/// A notification server whose `Notify` or `CloseNotification` (`hang`)
/// never answers, as one that leaves before it does; each call of those two
/// is reported on `called` first. `Notify` answers 1 otherwise.
struct Leaving {
    hang: &'static str,
    called: tokio::sync::mpsc::UnboundedSender<&'static str>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Leaving {
    fn get_capabilities(&self) -> Vec<String> {
        vec!["body".to_owned()]
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        _app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        _summary: String,
        _body: String,
        _actions: Vec<String>,
        _hints: HashMap<String, zbus::zvariant::OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        let _ = self.called.send("Notify");
        if self.hang == "Notify" {
            std::future::pending::<()>().await;
        }
        1
    }

    async fn close_notification(&self, _id: u32) {
        let _ = self.called.send("CloseNotification");
        if self.hang == "CloseNotification" {
            std::future::pending::<()>().await;
        }
    }
}

/// A [`Leaving`] server owning the name on `address`, and its calls.
async fn leaving_server(
    address: &str,
    hang: &'static str,
) -> (
    zbus::Connection,
    tokio::sync::mpsc::UnboundedReceiver<&'static str>,
) {
    let (called, called_rx) = tokio::sync::mpsc::unbounded_channel();
    let connection = zbus::connection::Builder::address(address)
        .expect("address")
        .serve_at(crate::notify::stub::PATH, Leaving { hang, called })
        .expect("served")
        .name(crate::notify::stub::NAME)
        .expect("name")
        .build()
        .await
        .expect("leaving server");
    (connection, called_rx)
}

/// Review round 4: a server that disconnects while a `Notify` waits for its
/// answer has gone (the bus answers `NoReply`): the owner is asked again
/// and the new server gets the notification, once, and the send succeeds
/// (D148). Failed with `NoReply` read as a timeout: the send failed, and
/// the new server got nothing.
#[tokio::test]
async fn a_server_that_leaves_during_notify_hands_it_to_the_next() {
    let Some((dir, bus)) = bus() else { return };
    let (leaving, mut called) = leaving_server(&bus.address, "Notify").await;
    let address = bus.address.clone();
    let sent = tokio::spawn(async move { send_to(&address, &Notification::new("s", "b")).await });
    assert_eq!(called.recv().await, Some("Notify"));
    let log = dir.path().join("stub.log");
    let _new = hand_over(
        &bus.address,
        &leaving,
        connect(Some(&bus.address), &log, Options::default()),
    )
    .await
    .expect("stub");
    let left = leaving.unique_name().expect("unique name").to_string();
    leaving.close().await.expect("closed");
    let handle = sent
        .await
        .expect("joined")
        .expect("sent to the next server");
    assert_ne!(handle.server.name, left);
    assert_eq!(lines(&log, "notify").len(), 1);
    assert!(
        called.try_recv().is_err(),
        "sent twice to the server that left"
    );
}

/// Review round 4: a server that disconnects while a `CloseNotification`
/// waits for its answer has gone, and its notifications with it: the close
/// is true, and the next owner is not asked. Failed with `NoReply` read as
/// a timeout (false).
#[tokio::test]
async fn a_server_that_leaves_during_a_close_has_nothing_left_to_close() {
    let Some((dir, bus)) = bus() else { return };
    let (leaving, mut called) = leaving_server(&bus.address, "CloseNotification").await;
    let handle = send_to(&bus.address, &Notification::new("a", "b"))
        .await
        .expect("sent");
    assert_eq!(called.recv().await, Some("Notify"));
    let closing = tokio::spawn(async move { close(&handle).await });
    assert_eq!(called.recv().await, Some("CloseNotification"));
    let log = dir.path().join("stub.log");
    let _new = hand_over(
        &bus.address,
        &leaving,
        connect(Some(&bus.address), &log, Options::default()),
    )
    .await
    .expect("stub");
    leaving.close().await.expect("closed");
    assert!(
        closing.await.expect("joined"),
        "a server that left is no error"
    );
    assert!(lines(&log, "close").is_empty());
}

/// Stops the process whose pid is in the file, when dropped (a test's
/// end, also a failed one).
struct StopsAtTheEnd(std::path::PathBuf);

impl Drop for StopsAtTheEnd {
    fn drop(&mut self) {
        if let Some(pid) = std::fs::read_to_string(&self.0)
            .ok()
            .and_then(|pid| pid.trim().parse().ok())
        {
            let pid = nix::unistd::Pid::from_raw(pid);
            let _ = nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGTERM);
        }
    }
}

/// Review round 4: a server that exited when idle is started by D-Bus on
/// the next `GetCapabilities`, and takes longer than the call's deadline:
/// on a connection that is not new, the timed-out `GetCapabilities` (no
/// effect) is asked again on a new one, and the notification goes out once.
/// The bus starts a stand-in (`sleep`) that never takes the name; the test
/// takes it after the first ask timed out, and stops the stand-in at its
/// end. Failed with the timeout failing the send.
#[tokio::test]
async fn a_server_that_starts_slowly_is_asked_again_on_a_new_connection() {
    let finder = crate::commands::doctor::find_in_path;
    let (Some(dbus_daemon), Some(sh), Some(sleep)) =
        (finder("dbus-daemon"), finder("sh"), finder("sleep"))
    else {
        eprintln!("dbus-daemon, sh or sleep not installed; skipped");
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let services = dir.path().join("services");
    std::fs::create_dir(&services).expect("services");
    // The stand-in writes its pid, so that the test can stop it.
    let pid_file = dir.path().join("stand-in.pid");
    let stand_in = dir.path().join("stand-in");
    std::fs::write(
        &stand_in,
        format!(
            "#!{}\necho $$ > '{}'\nexec '{}' 6\n",
            sh.display(),
            pid_file.display(),
            sleep.display()
        ),
    )
    .expect("stand-in");
    std::fs::set_permissions(
        &stand_in,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .expect("executable");
    let _stand_in = StopsAtTheEnd(pid_file);
    std::fs::write(
        services.join("org.freedesktop.Notifications.service"),
        format!(
            "[D-BUS Service]\nName={}\nExec={}\n",
            crate::notify::stub::NAME,
            stand_in.display()
        ),
    )
    .expect("service file");
    let bus = private_bus(&dbus_daemon, dir.path());
    let first_log = dir.path().join("first.log");
    let first = connect(Some(&bus.address), &first_log, Options::default())
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("warm", "up"))
        .await
        .expect("sent");
    // The server exits: the name has no owner, the kept capabilities go.
    let gone = first.unique_name().expect("unique name").to_string();
    drop(first);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let entry = ENTRIES.lock().await.get(&bus.address).cloned();
        if entry.is_some_and(|entry| matches!(&entry.caps.lock().owner, Some(None))) {
            break;
        }
        assert!(Instant::now() < deadline, "{gone} not seen leaving");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let address = bus.address.clone();
    let start = Instant::now();
    let sent = tokio::spawn(async move { send_to(&address, &Notification::new("s", "b")).await });
    // The server owns the name once the first ask has timed out.
    tokio::time::sleep(BUS_TIMEOUT + Duration::from_millis(300)).await;
    let log = dir.path().join("stub.log");
    let _server = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    let result = sent.await.expect("joined");
    assert!(result.is_ok(), "not sent: {result:?}");
    assert!(start.elapsed() < SENT_TIMEOUT, "took {:?}", start.elapsed());
    assert_eq!(lines(&log, "notify").len(), 1);
    assert_eq!(lines(&first_log, "notify").len(), 1);
}

/// How a [`Chained`] server answers `Notify`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    /// Never: the server leaves instead (the bus answers `NoReply`).
    Leave,
    /// `NotSupported`: an error answer that says the call was not carried
    /// out.
    Refuse,
    /// `Failed`: an error answer that does not say so.
    Fail,
    /// A string instead of an id: the server acted, the answer cannot be
    /// read.
    Malformed,
}

/// A notification server that reports each `Notify` (its index) on
/// `called` and answers only when `go` is notified, as `answer` says.
struct Chained {
    index: usize,
    answer: Answer,
    called: tokio::sync::mpsc::UnboundedSender<usize>,
    go: Arc<tokio::sync::Notify>,
}

impl Chained {
    async fn called(&self) {
        let _ = self.called.send(self.index);
        self.go.notified().await;
        if self.answer == Answer::Leave {
            std::future::pending::<()>().await;
        }
    }
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Chained {
    fn get_capabilities(&self) -> Vec<String> {
        vec!["body".to_owned()]
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        _app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        _summary: String,
        _body: String,
        _actions: Vec<String>,
        _hints: HashMap<String, zbus::zvariant::OwnedValue>,
        _expire_timeout: i32,
    ) -> zbus::fdo::Result<u32> {
        self.called().await;
        match self.answer {
            Answer::Refuse => Err(zbus::fdo::Error::NotSupported("refused".into())),
            _ => Err(zbus::fdo::Error::Failed("failed".into())),
        }
    }
}

/// A [`Chained`] server whose `Notify` answers a string, not an id.
struct ChainedMalformed(Chained);

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl ChainedMalformed {
    fn get_capabilities(&self) -> Vec<String> {
        vec!["body".to_owned()]
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        _app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        _summary: String,
        _body: String,
        _actions: Vec<String>,
        _hints: HashMap<String, zbus::zvariant::OwnedValue>,
        _expire_timeout: i32,
    ) -> String {
        self.0.called().await;
        "x".to_owned()
    }
}

/// The `index`th [`Chained`] server on `address`, owning the name: its
/// connection and what lets its `Notify` answer.
async fn chained_server(
    address: &str,
    index: usize,
    answer: Answer,
    called: tokio::sync::mpsc::UnboundedSender<usize>,
) -> (zbus::Connection, Arc<tokio::sync::Notify>) {
    let go = Arc::new(tokio::sync::Notify::new());
    let server = Chained {
        index,
        answer,
        called,
        go: go.clone(),
    };
    let builder = zbus::connection::Builder::address(address).expect("address");
    let builder = match answer {
        Answer::Malformed => builder.serve_at(crate::notify::stub::PATH, ChainedMalformed(server)),
        _ => builder.serve_at(crate::notify::stub::PATH, server),
    };
    let connection = builder
        .expect("served")
        .name(crate::notify::stub::NAME)
        .expect("name")
        .build()
        .await
        .expect("chained server");
    (connection, go)
}

/// One send on a connection that is not new, to a chain of [`Chained`]
/// servers that answer `answer`: each one that gets a `Notify` hands the
/// name to the next before it answers (or leaves). The `Notify` calls each
/// server got, by index, and the send's result.
async fn chain(answer: Answer) -> (Vec<usize>, Result<Handle, String>) {
    let Some((dir, bus)) = bus() else {
        return (Vec::new(), Err("skipped".into()));
    };
    let log = dir.path().join("stub.log");
    let warm = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("warm", "up"))
        .await
        .expect("sent");
    let (called, mut calls) = tokio::sync::mpsc::unbounded_channel();
    let (first, go) = hand_over(
        &bus.address,
        &warm,
        chained_server(&bus.address, 0, answer, called.clone()),
    )
    .await;
    drop(warm);
    let mut servers = vec![(first, go)];
    let address = bus.address.clone();
    let mut sent =
        tokio::spawn(async move { send_to(&address, &Notification::new("s", "b")).await });
    let mut counts = vec![0; 8];
    let result = loop {
        tokio::select! {
            index = calls.recv() => {
                let index = index.expect("open");
                counts[index] += 1;
                if index + 1 == servers.len() && servers.len() < counts.len() {
                    let next = hand_over(
                        &bus.address,
                        &servers[index].0,
                        chained_server(&bus.address, index + 1, answer, called.clone()),
                    )
                    .await;
                    servers.push(next);
                }
                match answer {
                    Answer::Leave => servers[index].0.clone().close().await.expect("closed"),
                    _ => servers[index].1.notify_one(),
                }
            }
            result = &mut sent => break result.expect("joined"),
        }
    };
    // Nothing more after the send ended.
    tokio::time::sleep(Duration::from_millis(500)).await;
    while let Ok(index) = calls.try_recv() {
        counts[index] += 1;
    }
    counts.truncate(servers.len());
    (counts, result)
}

/// Review round 4, finding 1: every server leaves during its `Notify` and
/// hands the name to the next. One send makes two `Notify` calls at most,
/// to two servers, and fails (D148, review round 5). Failed with four
/// `Notify` calls to four servers.
#[tokio::test]
async fn a_chain_of_leaving_servers_gets_two_notify_calls_at_most() {
    let (counts, result) = chain(Answer::Leave).await;
    if counts.is_empty() {
        return;
    }
    assert_eq!(counts.iter().sum::<usize>(), 2, "{counts:?}");
    assert!(counts.iter().all(|&count| count <= 1), "{counts:?}");
    assert!(result.is_err(), "sent: {result:?}");
}

/// A send makes two `Notify` calls at most, never two to one server,
/// whatever the servers answer; one that answered with anything but a
/// refusal (an error answer that says the call was not carried out) is
/// the last (D148, review round 5). Failed with four calls each.
#[tokio::test]
async fn a_send_makes_two_notify_calls_at_most_whatever_the_servers_do() {
    for (answer, calls) in [
        (Answer::Refuse, 2),
        (Answer::Fail, 1),
        (Answer::Malformed, 1),
    ] {
        let (counts, result) = chain(answer).await;
        if counts.is_empty() {
            return;
        }
        assert_eq!(
            counts.iter().sum::<usize>(),
            calls,
            "{answer:?}: {counts:?}"
        );
        assert!(
            counts.iter().all(|&count| count <= 1),
            "{answer:?}: {counts:?}"
        );
        assert!(result.is_err(), "{answer:?}: sent: {result:?}");
    }
}

/// Review round 4, finding 2: a server answers `Notify` with something
/// that is not an id, on a connection that is not new. It answered, so it
/// acted: it gets the `Notify` once, and the send fails (D148, review
/// round 5). Failed with two `Notify` calls to the same server.
#[tokio::test]
async fn a_malformed_notify_answer_is_not_sent_again() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let warm = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("warm", "up"))
        .await
        .expect("sent");
    let (called, mut calls) = tokio::sync::mpsc::unbounded_channel();
    let (_server, go) = hand_over(
        &bus.address,
        &warm,
        chained_server(&bus.address, 0, Answer::Malformed, called),
    )
    .await;
    // Every `Notify` answers at once.
    let answering = tokio::spawn(async move {
        loop {
            go.notify_one();
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    let result = send_to(&bus.address, &Notification::new("s", "b")).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    answering.abort();
    let mut count = 0;
    while calls.try_recv().is_ok() {
        count += 1;
    }
    assert_eq!(count, 1, "{result:?}");
    assert!(result.is_err(), "sent: {result:?}");
}

/// A notification server whose `GetCapabilities` answers only when `go`
/// is notified (each call reported on `asked` first) and whose `Notify`
/// calls are reported on `notified`.
struct SlowToAsk {
    asked: tokio::sync::mpsc::UnboundedSender<()>,
    go: Arc<tokio::sync::Notify>,
    notified: tokio::sync::mpsc::UnboundedSender<()>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl SlowToAsk {
    async fn get_capabilities(&self) -> Vec<String> {
        let _ = self.asked.send(());
        self.go.notified().await;
        vec!["body".to_owned()]
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        _app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        _summary: String,
        _body: String,
        _actions: Vec<String>,
        _hints: HashMap<String, zbus::zvariant::OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        let _ = self.notified.send(());
        1
    }
}

/// A [`SlowToAsk`] server on `address`, owning the name once the warm-up
/// stub it replaces has sent one notification (the connection is not new):
/// the bus, its directory, the server, and its `asked`, `go` and `notified`.
struct SlowSetup {
    dir: tempfile::TempDir,
    bus: PrivateBus,
    _server: zbus::Connection,
    asked: tokio::sync::mpsc::UnboundedReceiver<()>,
    go: Arc<tokio::sync::Notify>,
    notified: tokio::sync::mpsc::UnboundedReceiver<()>,
}

async fn slow_to_ask() -> Option<SlowSetup> {
    let (dir, bus) = bus()?;
    let log = dir.path().join("warm.log");
    let warm = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("warm", "up"))
        .await
        .expect("sent");
    let (asked, asked_rx) = tokio::sync::mpsc::unbounded_channel();
    let (notified, notified_rx) = tokio::sync::mpsc::unbounded_channel();
    let go = Arc::new(tokio::sync::Notify::new());
    let server = SlowToAsk {
        asked,
        go: go.clone(),
        notified,
    };
    let next = async {
        zbus::connection::Builder::address(bus.address.as_str())
            .expect("address")
            .serve_at(crate::notify::stub::PATH, server)
            .expect("served")
            .name(crate::notify::stub::NAME)
            .expect("name")
            .build()
            .await
            .expect("slow server")
    };
    let server = hand_over(&bus.address, &warm, next).await;
    drop(warm);
    Some(SlowSetup {
        dir,
        bus,
        _server: server,
        asked: asked_rx,
        go,
        notified: notified_rx,
    })
}

/// Review round 4, finding 3: the send's task ends at its deadline, so no
/// `Notify` reaches any server after the caller got false (D148, review
/// round 5). The server holds `GetCapabilities` past the deadline, answers
/// after it, and a successor takes the name. Failed with the caller's
/// timeout alone: the held server got the `Notify` after it.
#[tokio::test]
async fn after_the_deadline_no_notify_reaches_any_server() {
    let Some(mut setup) = slow_to_ask().await else {
        return;
    };
    let address = setup.bus.address.clone();
    let start = Instant::now();
    let deadline = start + Duration::from_millis(1500);
    let result = send_to_until(&address, &Notification::new("s", "b"), deadline).await;
    let elapsed = start.elapsed();
    assert!(result.is_err(), "sent: {result:?}");
    assert!(elapsed < Duration::from_secs(2), "ended after {elapsed:?}");
    assert_eq!(setup.asked.recv().await, Some(()));
    // The held ask answers now, and another server takes the name.
    setup.go.notify_waiters();
    let log = setup.dir.path().join("stub.log");
    let _next = hand_over(
        &address,
        &setup._server,
        connect(Some(&address), &log, Options::default()),
    )
    .await
    .expect("stub");
    tokio::time::sleep(LATE + Duration::from_millis(700)).await;
    assert!(
        setup.notified.try_recv().is_err(),
        "shown after the deadline"
    );
    assert!(lines(&log, "notify").is_empty(), "shown after the deadline");
}

/// A `Notify` is started only when its whole wait ([`within`]'s deadline)
/// ends before the send's deadline (D148, review round 5): the server's
/// capabilities arrive at once, but a `Notify`'s 2.5 s would end after the
/// send's 2 s, so the send fails at once without one. Failed with the
/// `Notify` sent.
#[tokio::test]
async fn a_notify_that_could_outlast_the_deadline_is_not_started() {
    let Some(mut setup) = slow_to_ask().await else {
        return;
    };
    let address = setup.bus.address.clone();
    let start = Instant::now();
    let deadline = start + Duration::from_secs(2);
    let notification = Notification::new("s", "b");
    let sending = send_to_until(&address, &notification, deadline);
    let releasing = async {
        assert_eq!(setup.asked.recv().await, Some(()));
        setup.go.notify_one();
    };
    let (result, ()) = tokio::join!(sending, releasing);
    assert!(result.is_err(), "sent: {result:?}");
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "ended after {:?}",
        start.elapsed()
    );
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(setup.notified.try_recv().is_err(), "a Notify was started");
}

/// Whether the connection to `address` is still `before`.
async fn same_connection(address: &str, before: &Arc<Entry>) -> bool {
    ENTRIES
        .lock()
        .await
        .get(address)
        .is_some_and(|after| Arc::ptr_eq(before, after))
}

/// Review round 6, finding 1: a send that [`Tries`] does not let start (its
/// `Notify` could outlast the deadline) fails on nothing on the bus: the
/// connection stays, and with it its listener, so an action on a
/// notification shown before is still passed on (D148). Failed with the
/// connection dropped and its listener ended: the action was lost.
#[tokio::test]
async fn a_send_not_tried_keeps_the_connection_and_its_signals() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    let mut events = subscribe();
    let first = send_to(
        &bus.address,
        &Notification::new("a", "b").action("show", "Show"),
    )
    .await
    .expect("sent");
    let before = ENTRIES
        .lock()
        .await
        .get(&bus.address)
        .cloned()
        .expect("a connection");
    let deadline = Instant::now() + Duration::from_secs(2);
    let result = send_to_until(&bus.address, &Notification::new("c", "d"), deadline).await;
    assert!(result.is_err(), "sent: {result:?}");
    let kept = same_connection(&bus.address, &before).await;
    // The connection lives on only if the table keeps it.
    drop(before);
    crate::notify::stub::emit(Some(bus.address.clone()), first.id, Some("show".into()), 0)
        .await
        .expect("emit");
    let event = next_on(&mut events, &bus.address).await;
    assert_eq!(
        event,
        Event::Action {
            handle: first,
            key: "show".into()
        }
    );
    assert!(kept, "the connection was made again");
    assert_eq!(lines(&log, "notify").len(), 1);
}

/// Review round 6, finding 1: a server that refuses `Notify` and still owns
/// the name answers the second ask: the send fails, with one `Notify`, and
/// the connection, which works, stays (D148). Failed with the connection
/// dropped and made again to ask the same server once more.
#[tokio::test]
async fn a_refusal_from_the_same_server_keeps_the_connection() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let warm = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("warm", "up"))
        .await
        .expect("sent");
    let (called, mut calls) = tokio::sync::mpsc::unbounded_channel();
    let (_server, go) = hand_over(
        &bus.address,
        &warm,
        chained_server(&bus.address, 0, Answer::Refuse, called),
    )
    .await;
    drop(warm);
    let before = ENTRIES
        .lock()
        .await
        .get(&bus.address)
        .cloned()
        .expect("a connection");
    // Every `Notify` answers at once.
    let answering = tokio::spawn(async move {
        loop {
            go.notify_one();
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    let result = send_to(&bus.address, &Notification::new("s", "b")).await;
    answering.abort();
    assert!(result.is_err(), "sent: {result:?}");
    let mut count = 0;
    while calls.try_recv().is_ok() {
        count += 1;
    }
    assert_eq!(count, 1, "{result:?}");
    assert!(
        same_connection(&bus.address, &before).await,
        "the connection was made again"
    );
}

/// A notification server whose `Notify` reports its index on `called` and
/// never answers (the test makes it leave: the bus answers `NoReply`), and
/// whose first `GetCapabilities` answers only after [`LATE`] when
/// `slow_ask` (the connection's method timeout ends that ask first).
struct SlowThenLeaving {
    index: usize,
    slow_ask: AtomicBool,
    called: tokio::sync::mpsc::UnboundedSender<usize>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl SlowThenLeaving {
    async fn get_capabilities(&self) -> Vec<String> {
        if self.slow_ask.swap(false, Ordering::SeqCst) {
            tokio::time::sleep(LATE).await;
        }
        vec!["body".to_owned()]
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        _app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        _summary: String,
        _body: String,
        _actions: Vec<String>,
        _hints: HashMap<String, zbus::zvariant::OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        let _ = self.called.send(self.index);
        std::future::pending::<u32>().await
    }
}

/// The `index`th [`SlowThenLeaving`] server on `address`, owning the name.
async fn slow_then_leaving(
    address: &str,
    index: usize,
    slow_ask: bool,
    called: tokio::sync::mpsc::UnboundedSender<usize>,
) -> zbus::Connection {
    let server = SlowThenLeaving {
        index,
        slow_ask: slow_ask.into(),
        called,
    };
    zbus::connection::Builder::address(address)
        .expect("address")
        .serve_at(crate::notify::stub::PATH, server)
        .expect("served")
        .name(crate::notify::stub::NAME)
        .expect("name")
        .build()
        .await
        .expect("server")
}

/// Review round 6, finding 2: the limit of two `Notify` calls holds for the
/// send across its connections. The first server leaves during `Notify`
/// and hands the name to a second, whose first `GetCapabilities` times out
/// on the old connection: the send goes on on a new one, where the second
/// server gets the second `Notify`, leaves too and hands the name to a
/// third, which gets none. Failed against [`Tries`] made per connection
/// (a `Notify` to each of the three).
#[tokio::test]
async fn the_notify_limit_holds_across_connections() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let warm = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("warm", "up"))
        .await
        .expect("sent");
    let (called, mut calls) = tokio::sync::mpsc::unbounded_channel();
    let first = hand_over(
        &bus.address,
        &warm,
        slow_then_leaving(&bus.address, 0, false, called.clone()),
    )
    .await;
    drop(warm);
    let mut servers = vec![first];
    let address = bus.address.clone();
    let mut sent =
        tokio::spawn(async move { send_to(&address, &Notification::new("s", "b")).await });
    let mut counts = vec![0; 6];
    let result = loop {
        tokio::select! {
            index = calls.recv() => {
                let index = index.expect("open");
                counts[index] += 1;
                if index + 1 == servers.len() && servers.len() < counts.len() {
                    let next = hand_over(
                        &bus.address,
                        &servers[index],
                        slow_then_leaving(&bus.address, index + 1, index == 0, called.clone()),
                    )
                    .await;
                    servers.push(next);
                }
                servers[index].clone().close().await.expect("closed");
            }
            result = &mut sent => break result.expect("joined"),
        }
    };
    // Nothing more after the send ended.
    tokio::time::sleep(Duration::from_millis(500)).await;
    while let Ok(index) = calls.try_recv() {
        counts[index] += 1;
    }
    counts.truncate(servers.len());
    assert_eq!(counts, [1, 1, 0], "{result:?}");
    assert!(result.is_err(), "sent: {result:?}");
}

/// The connection to `address` in the table.
async fn current(address: &str) -> Arc<Entry> {
    ENTRIES
        .lock()
        .await
        .get(address)
        .cloned()
        .expect("a connection")
}

/// Review round 7: a connection that zbus knows to be closed (the bus
/// disconnected the client, or zbus's reader ended on a message it could
/// not read) is replaced before a call is made on it, so the send reaches
/// the server that works. Failed with the kept capabilities sending
/// `Notify` on the closed socket (`Broken pipe`, never written), `Tries`
/// recording the server, and the send failing on the new connection
/// without a second `Notify`.
#[tokio::test]
async fn a_closed_connection_is_replaced_before_use() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("warm", "up"))
        .await
        .expect("sent");
    let before = current(&bus.address).await;
    // `close` marks the connection closed before it returns.
    before.connection.clone().close().await.expect("closed");
    let result = send_to(&bus.address, &Notification::new("s", "b")).await;
    assert!(result.is_ok(), "not sent: {result:?}");
    assert_eq!(lines(&log, "notify").len(), 2);
    assert!(
        !same_connection(&bus.address, &before).await,
        "the closed connection was kept"
    );
}

/// Review round 8: a connection that another caller put in the table while
/// this one connected, and that zbus knows to be closed by the time this
/// one is ready, is replaced by this one rather than returned. The other
/// caller is played by the test: the bus is reached through a socket the
/// test forwards to it, and the closed connection is put in the table once
/// the client has connected to that socket (past `entry_for`'s first look at
/// the table) and before a byte is forwarded (before its second). Failed
/// with that check removed: the closed connection was returned as new and
/// the send failed on it.
#[tokio::test]
async fn a_closed_connection_put_in_the_table_meanwhile_is_replaced() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("warm", "up"))
        .await
        .expect("sent");
    let closed = current(&bus.address).await;
    closed.connection.clone().close().await.expect("closed");
    let forwarded = dir.path().join("forwarded");
    let listener = tokio::net::UnixListener::bind(&forwarded).expect("listener");
    let address = format!("unix:path={}", forwarded.display());
    let sending = {
        let address = address.clone();
        tokio::spawn(async move { send_to(&address, &Notification::new("s", "b")).await })
    };
    // Bounded, so a send that ends or stalls before it connects fails the
    // test instead of hanging it.
    let (mut client, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
        .await
        .unwrap_or_else(|_| {
            panic!(
                "the client did not connect (send ended: {})",
                sending.is_finished()
            )
        })
        .expect("the client connects");
    ENTRIES.lock().await.insert(address.clone(), closed.clone());
    let mut to_bus = tokio::net::UnixStream::connect(dir.path().join("bus"))
        .await
        .expect("the bus");
    let forwarding = tokio::spawn(async move {
        let _ = tokio::io::copy_bidirectional(&mut client, &mut to_bus).await;
    });
    let result = sending.await.expect("joined");
    assert!(result.is_ok(), "not sent: {result:?}");
    assert_eq!(lines(&log, "notify").len(), 2);
    assert!(
        !same_connection(&address, &closed).await,
        "the closed connection was kept"
    );
    ENTRIES.lock().await.remove(&address);
    forwarding.abort();
}

/// Review round 6: a `Notify` that fails with the connection (the client's
/// connection closes while the call waits: an I/O error) ends the send at
/// once with that `Notify`'s error, rather than asking `GetCapabilities` on
/// the broken connection and reporting its failure; the server gets the
/// `Notify` once (D148). Failed with the exit on a broken connection
/// removed: the send reported `GetCapabilities`' error.
#[tokio::test]
async fn a_notify_that_breaks_with_its_connection_reports_its_own_error() {
    let Some((_dir, bus)) = bus() else { return };
    let (_server, mut called) = leaving_server(&bus.address, "Notify").await;
    let address = bus.address.clone();
    let sent = tokio::spawn(async move { send_to(&address, &Notification::new("s", "b")).await });
    assert_eq!(called.recv().await, Some("Notify"));
    current(&bus.address)
        .await
        .connection
        .clone()
        .close()
        .await
        .expect("closed");
    let start = Instant::now();
    let result = sent.await.expect("joined");
    let elapsed = start.elapsed();
    let error = result.expect_err("sent");
    assert!(error.starts_with("Notify: "), "{error}");
    assert!(elapsed < Duration::from_secs(1), "failed after {elapsed:?}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(called.try_recv().is_err(), "a second Notify");
}

/// A notification server whose `GetCapabilities` answers an error
/// (`Failed`), or, when `malformed`, a string, which is not a list of
/// capabilities; each ask is counted.
struct Faulty {
    malformed: bool,
    asks: Arc<std::sync::atomic::AtomicU32>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Faulty {
    fn get_capabilities(&self) -> zbus::fdo::Result<String> {
        self.asks.fetch_add(1, Ordering::SeqCst);
        if self.malformed {
            Ok("body".to_owned())
        } else {
            Err(zbus::fdo::Error::Failed("no capabilities".into()))
        }
    }
}

/// A [`Faulty`] server owning the name on a bus whose connection is not new
/// (the warm-up stub it replaces has sent one notification): the bus, its
/// directory, the server, its count of asks, and the connection.
async fn faulty(
    malformed: bool,
) -> Option<(
    tempfile::TempDir,
    PrivateBus,
    zbus::Connection,
    Arc<std::sync::atomic::AtomicU32>,
    Arc<Entry>,
)> {
    let (dir, bus) = bus()?;
    let log = dir.path().join("warm.log");
    let warm = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    send_to(&bus.address, &Notification::new("warm", "up"))
        .await
        .expect("sent");
    let asks = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let server = Faulty {
        malformed,
        asks: asks.clone(),
    };
    let next = async {
        zbus::connection::Builder::address(bus.address.as_str())
            .expect("address")
            .serve_at(crate::notify::stub::PATH, server)
            .expect("served")
            .name(crate::notify::stub::NAME)
            .expect("name")
            .build()
            .await
            .expect("faulty server")
    };
    let server = hand_over(&bus.address, &warm, next).await;
    drop(warm);
    let entry = current(&bus.address).await;
    Some((dir, bus, server, asks, entry))
}

/// Review round 6: an answer to `GetCapabilities` that cannot be read came
/// over a working connection: the send fails with one ask, and the
/// connection stays (D148). Failed with the unreadable answer counted as
/// a broken connection: dropped, and the same server asked again on a new
/// one.
#[tokio::test]
async fn an_unreadable_capabilities_answer_keeps_the_connection() {
    let Some((_dir, bus, _server, asks, before)) = faulty(true).await else {
        return;
    };
    let result = send_to(&bus.address, &Notification::new("s", "b")).await;
    let error = result.expect_err("sent");
    assert!(error.starts_with("GetCapabilities: "), "{error}");
    assert_eq!(asks.load(Ordering::SeqCst), 1, "{error}");
    assert!(
        same_connection(&bus.address, &before).await,
        "the connection was made again"
    );
}

/// Review round 6: `capabilities_on` keeps the connection when the server
/// answers, also with an error (D148). Failed with the connection dropped
/// after every failure.
#[tokio::test]
async fn capabilities_answered_with_an_error_keep_the_connection() {
    let Some((_dir, bus, _server, asks, before)) = faulty(false).await else {
        return;
    };
    assert_eq!(capabilities_on(&bus.address).await, None);
    assert_eq!(asks.load(Ordering::SeqCst), 1);
    assert!(
        same_connection(&bus.address, &before).await,
        "the connection was dropped"
    );
}

/// A notification server whose `CloseNotification` answers an error
/// (`Failed`); the closes are counted.
struct FailingCloser {
    closes: Arc<std::sync::atomic::AtomicU32>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl FailingCloser {
    fn get_capabilities(&self) -> Vec<String> {
        vec!["body".to_owned(), "actions".to_owned()]
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        _app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        _summary: String,
        _body: String,
        _actions: Vec<String>,
        _hints: HashMap<String, zbus::zvariant::OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        7
    }

    fn close_notification(&self, _id: u32) -> zbus::fdo::Result<()> {
        self.closes.fetch_add(1, Ordering::SeqCst);
        Err(zbus::fdo::Error::Failed("not closed".into()))
    }
}

/// Review round 6: a close that the server answers with an error is false,
/// made once, and keeps the connection, whose listener passes on the
/// signals about the notifications shown on it (D148). Failed with the
/// connection dropped on an error answer.
#[tokio::test]
async fn a_close_answered_with_an_error_keeps_the_connection() {
    let Some((_dir, bus)) = bus() else { return };
    let closes = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let server = FailingCloser {
        closes: closes.clone(),
    };
    let server = zbus::connection::Builder::address(bus.address.as_str())
        .expect("address")
        .serve_at(crate::notify::stub::PATH, server)
        .expect("served")
        .name(crate::notify::stub::NAME)
        .expect("name")
        .build()
        .await
        .expect("failing closer");
    let mut events = subscribe();
    let handle = send_to(
        &bus.address,
        &Notification::new("a", "b").action("show", "Show"),
    )
    .await
    .expect("sent");
    let before = current(&bus.address).await;
    assert!(!close(&handle).await, "closed");
    assert_eq!(closes.load(Ordering::SeqCst), 1);
    let kept = same_connection(&bus.address, &before).await;
    // The connection lives on only if the table keeps it.
    drop(before);
    server
        .emit_signal(
            None::<&str>,
            crate::notify::stub::PATH,
            "org.freedesktop.Notifications",
            "ActionInvoked",
            &(handle.id, "show"),
        )
        .await
        .expect("emitted");
    let event = next_on(&mut events, &bus.address).await;
    assert_eq!(
        event,
        Event::Action {
            handle,
            key: "show".into()
        }
    );
    assert!(kept, "the connection was dropped");
}
