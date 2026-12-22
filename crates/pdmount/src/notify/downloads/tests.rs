use super::*;

const A: FileKey = (1, 10);

fn held(waits: &[u64]) -> Show {
    Show::Sum(waits.iter().map(|&n| (n, (1, n))).collect())
}

#[test]
fn a_file_is_named_once_per_ten_minutes() {
    let mut policy = Policy::new(WINDOW);
    let start = Instant::now();
    assert_eq!(policy.began(start, 1, A), Show::One);
    policy.ended(1);
    assert_eq!(
        policy.began(start + Duration::from_secs(60), 2, A),
        Show::Nothing
    );
    assert_eq!(policy.began(start + PER_FILE, 3, A), Show::One);
}

/// Three in the window, the sum one of them: the fourth file waits for
/// the window, and the sum takes a place in the next one.
#[test]
fn three_per_window_the_sum_included() {
    let mut policy = Policy::new(WINDOW);
    let start = Instant::now();
    for n in 0..3 {
        assert_eq!(policy.began(start, n, (1, n)), Show::One, "file {n}");
    }
    for n in 3..7 {
        assert_eq!(policy.began(start, n, (1, n)), Show::Nothing, "file {n}");
    }
    policy.ended(6);
    assert_eq!(policy.deadline(), Some(start + WINDOW));
    assert_eq!(policy.due(start + Duration::from_secs(10)), Show::Nothing);
    assert_eq!(
        policy.due(start + WINDOW),
        held(&[3, 4, 5]),
        "the ended one is not counted"
    );
    // The next window holds the sum: two more of their own.
    let next = start + WINDOW;
    assert_eq!(policy.began(next, 7, (1, 7)), Show::One);
    assert_eq!(policy.began(next, 8, (1, 8)), Show::One);
    assert_eq!(policy.began(next, 9, (1, 9)), Show::Nothing);
    assert_eq!(policy.deadline(), Some(next + WINDOW));
}

#[test]
fn a_sum_whose_waits_all_ended_is_not_sent_and_takes_no_place() {
    let mut policy = Policy::new(WINDOW);
    let start = Instant::now();
    for n in 0..4 {
        policy.began(start, n, (1, n));
    }
    policy.ended(3);
    assert_eq!(policy.due(start + WINDOW), Show::Nothing);
    assert_eq!(policy.deadline(), None);
    let next = start + WINDOW;
    for n in 4..7 {
        assert_eq!(policy.began(next, n, (1, n)), Show::One, "file {n}");
    }
}

/// A held wait that ended does not hold back the next file once the
/// window has room.
#[test]
fn an_empty_hold_does_not_hold_the_next_file() {
    let mut policy = Policy::new(WINDOW);
    let start = Instant::now();
    for n in 0..4 {
        policy.began(start, n, (1, n));
    }
    policy.ended(3);
    assert_eq!(policy.began(start + WINDOW, 4, (1, 4)), Show::One);
}

/// A send the server did not take neither names the file nor uses up
/// the window; neither does a sum.
#[test]
fn sends_not_taken_leave_no_trace() {
    let mut policy = Policy::new(WINDOW);
    let start = Instant::now();
    assert_eq!(policy.began(start, 0, (1, 0)), Show::One);
    policy.not_taken((1, 0));
    assert_eq!(policy.began(start, 1, (1, 0)), Show::One, "named again");
    for n in 2..4 {
        assert_eq!(policy.began(start, n, (1, n)), Show::One, "file {n}");
    }
    assert_eq!(policy.began(start, 4, (1, 4)), Show::Nothing);
    let Show::Sum(waits) = policy.due(start + WINDOW) else {
        panic!("a sum is due");
    };
    policy.sum_not_taken(waits.into_values());
    assert_eq!(policy.began(start + WINDOW, 5, (1, 4)), Show::One);
}

#[test]
fn missed_reports_drop_the_hold() {
    let mut policy = Policy::new(WINDOW);
    let start = Instant::now();
    for n in 0..5 {
        policy.began(start, n, (1, n));
    }
    policy.lagged();
    assert_eq!(policy.due(start + WINDOW), Show::Nothing);
}

#[test]
fn texts_name_the_file_and_its_size() {
    assert_eq!(size_text(512), "512 B");
    assert_eq!(size_text(633 << 20), "633 MiB");
    assert_eq!(size_text((49 << 30) / 10), "4.9 GiB");
    let note = one("clip\n.mp4", 633 << 20);
    assert_eq!(note.summary, "PdMount: downloading");
    assert_eq!(
        note.body,
        "clip\u{fffd}.mp4 (633 MiB) is downloading; it opens as its blocks arrive."
    );
    assert_eq!(
        one("invoice\u{202e}fdp.exe", 1).body,
        "invoice\u{fffd}fdp.exe (1 B) is downloading; it opens as its blocks arrive."
    );
    assert_eq!(
        sum(2).body,
        "2 more files downloading; they open as their blocks arrive."
    );
    assert_eq!(
        sum(1).body,
        "1 more file downloading; it opens as its blocks arrive."
    );
}

// ---- On a private bus with the stub ----

use crate::notify::stub::{Options, connect};
use crate::session::bus::tests::{PrivateBus, private_bus};

fn bus() -> Option<(tempfile::TempDir, PrivateBus)> {
    let Some(dbus_daemon) = crate::commands::doctor::find_in_path("dbus-daemon") else {
        eprintln!("dbus-daemon not installed; skipped");
        return None;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let bus = private_bus(&dbus_daemon, dir.path());
    Some((dir, bus))
}

fn lines(log: &std::path::Path, op: &str) -> Vec<serde_json::Value> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|line| line["op"] == op)
        .collect()
}

async fn wait_lines(log: &std::path::Path, op: &str, count: usize) -> Vec<serde_json::Value> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let found = lines(log, op);
        if found.len() >= count || Instant::now() > deadline {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn began(wait: u64, file: FileKey, name: &str) -> SlowRead {
    SlowRead::Began {
        wait,
        file,
        name: name.into(),
        size: 8 << 20,
    }
}

/// A slow read is named, escaped, and closed when it ends; a second
/// report of the file sends nothing.
#[tokio::test]
async fn a_report_is_shown_escaped_and_closed_at_its_end() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    let (sender, events) = broadcast::channel(16);
    let (_stop, stop) = oneshot::channel();
    let task = tokio::spawn(announce_on(Some(bus.address.clone()), WINDOW, events, stop));
    sender.send(began(1, A, "<b>&.mp4")).expect("send");
    sender.send(SlowRead::Ended { wait: 1 }).expect("send");
    sender.send(began(2, A, "<b>&.mp4")).expect("send");
    sender.send(SlowRead::Ended { wait: 2 }).expect("send");
    let closes = wait_lines(&log, "close", 1).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let notes = lines(&log, "notify");
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0]["summary"], "PdMount: downloading");
    assert_eq!(
        notes[0]["body"],
        "&lt;b&gt;&amp;.mp4 (8.0 MiB) is downloading; it opens as its blocks arrive."
    );
    assert_eq!(closes.len(), 1);
    assert_eq!(closes[0]["id"], notes[0]["id"]);
    task.abort();
}

/// Five files at once: three named (a bidi name cleaned), the other two
/// summed when the window has room; the sum is closed when both of its
/// waits have ended.
#[tokio::test]
async fn a_burst_is_named_then_summed_and_the_sum_closed() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    let (sender, events) = broadcast::channel(16);
    let (_stop, stop) = oneshot::channel();
    let window = Duration::from_secs(1);
    let task = tokio::spawn(announce_on(Some(bus.address.clone()), window, events, stop));
    sender
        .send(began(0, (1, 0), "invoice\u{202e}fdp.exe"))
        .expect("send");
    for n in 1..5 {
        sender
            .send(began(n, (1, n), &format!("f{n}.bin")))
            .expect("send");
    }
    let notes = wait_lines(&log, "notify", 3).await;
    assert_eq!(notes.len(), 3, "{notes:?}");
    assert_eq!(
        notes[0]["body"],
        "invoice\u{fffd}fdp.exe (8.0 MiB) is downloading; it opens as its blocks arrive."
    );
    assert_eq!(
        notes[2]["body"],
        "f2.bin (8.0 MiB) is downloading; it opens as its blocks arrive."
    );
    tokio::time::sleep(window / 2).await;
    assert_eq!(
        lines(&log, "notify").len(),
        3,
        "the sum waits for the window"
    );
    let notes = wait_lines(&log, "notify", 4).await;
    assert_eq!(notes.len(), 4, "{notes:?}");
    assert_eq!(
        notes[3]["body"],
        "2 more files downloading; they open as their blocks arrive."
    );
    sender.send(SlowRead::Ended { wait: 3 }).expect("send");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        lines(&log, "close").is_empty(),
        "one wait of the sum goes on"
    );
    sender.send(SlowRead::Ended { wait: 4 }).expect("send");
    let closes = wait_lines(&log, "close", 1).await;
    assert_eq!(closes.len(), 1, "{closes:?}");
    assert_eq!(closes[0]["id"], notes[3]["id"]);
    task.abort();
}

/// The stop closes every notification still open; missed reports close
/// the open ones too.
#[tokio::test]
async fn the_stop_and_missed_reports_close_what_is_open() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, Options::default())
        .await
        .expect("stub");
    // Lagged: two reports fit; the task reads nothing while the test
    // sends (a current-thread runtime).
    let (sender, events) = broadcast::channel(2);
    let (_stop, stop) = oneshot::channel();
    let task = tokio::spawn(announce_on(Some(bus.address.clone()), WINDOW, events, stop));
    sender.send(began(1, (1, 1), "a.bin")).expect("send");
    let notes = wait_lines(&log, "notify", 1).await;
    assert_eq!(notes.len(), 1, "{notes:?}");
    for wait in 100..105 {
        sender.send(SlowRead::Ended { wait }).expect("send");
    }
    let closes = wait_lines(&log, "close", 1).await;
    assert_eq!(closes.len(), 1, "{closes:?}");
    assert_eq!(closes[0]["id"], notes[0]["id"]);
    task.abort();

    // The stop: three files of their own and a sum of one are open.
    let (sender, events) = broadcast::channel(16);
    let (stop_tx, stop) = oneshot::channel();
    let task = tokio::spawn(announce_on(
        Some(bus.address.clone()),
        Duration::from_secs(1),
        events,
        stop,
    ));
    for n in 2..6 {
        sender.send(began(n, (1, n), "b.bin")).expect("send");
    }
    let notes = wait_lines(&log, "notify", 5).await;
    assert_eq!(notes.len(), 5, "{notes:?}");
    assert_eq!(
        notes[4]["body"],
        "1 more file downloading; it opens as its blocks arrive."
    );
    stop_tx.send(()).expect("the task runs");
    tokio::time::timeout(Duration::from_secs(10), task)
        .await
        .expect("the task ends at the stop")
        .expect("no panic");
    let closes = lines(&log, "close");
    assert_eq!(closes.len(), 5, "{closes:?}");
    let mut closed: Vec<_> = closes[1..].iter().map(|line| line["id"].clone()).collect();
    let mut sent: Vec<_> = notes[1..].iter().map(|line| line["id"].clone()).collect();
    closed.sort_by_key(|id| id.as_u64());
    sent.sort_by_key(|id| id.as_u64());
    assert_eq!(closed, sent);
}
