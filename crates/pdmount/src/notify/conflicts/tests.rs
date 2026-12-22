use super::*;
use crate::notify::stub::{Options as StubOptions, connect, connect_file_manager};
use crate::session::bus::tests::{PrivateBus, private_bus};
use std::collections::HashMap;

fn view(kind: ConflictKind, path: Option<&str>, other: Option<&str>) -> ConflictView {
    ConflictView {
        id: 7,
        kind,
        state: kind.initial_state(),
        path: path.map(str::to_owned),
        other_path: other.map(str::to_owned),
        orig_name: "report.odt".into(),
        conflict_name: Some("report (conflict laptop 2026-11-20 10-00-00 UTC).odt".into()),
        local_rev: None,
        remote_rev: None,
        local_device: "laptop".into(),
        created_at: 0,
        detail: None,
    }
}

const COPY: &str = "/docs/report (conflict laptop 2026-11-20 10-00-00 UTC).odt";

#[test]
fn the_body_names_the_file_and_says_what_happened() {
    let mine = Place::my_files(Path::new("/m"), false);
    let edit = view(ConflictKind::EditEdit, Some(COPY), Some("/docs/report.odt"));
    assert_eq!(
        body(&mine, &edit, true),
        "/docs/report.odt\nChanged here and on another device; both copies kept."
    );
    assert_eq!(
        body(&mine, &edit, false),
        "Changed here and on another device; both copies kept.",
        "conflict_names = false leaves the file out"
    );
    let several = Place::my_files(Path::new("/m"), true);
    assert!(body(&several, &edit, true).starts_with("My Files: /docs/report.odt\n"));
    let team = Place::folder("Team", Path::new("/s"));
    assert!(body(&team, &edit, true).starts_with("Team: /docs/report.odt\n"));
    assert!(!body(&team, &edit, false).contains("Team"));

    let create = view(
        ConflictKind::CreateCreate,
        Some("/report (conflict x).odt"),
        None,
    );
    assert_eq!(
        body(&mine, &create, true),
        "/report.odt\nCreated here and on another device; both copies kept."
    );
    let back = view(
        ConflictKind::LocalDeleteRemoteEdit,
        None,
        Some("/a/report.odt"),
    );
    assert_eq!(
        body(&mine, &back, true),
        "/a/report.odt\nDeleted here but changed on another device; the changed file was brought back."
    );
    let taken = view(ConflictKind::NameTaken, Some(COPY), None);
    assert!(body(&mine, &taken, true).starts_with("/docs/report.odt\nAnother device created"));
    // Both copies gone: the name alone.
    let gone = view(ConflictKind::EditEdit, None, None);
    assert!(body(&mine, &gone, true).starts_with("report.odt\n"));
    // A shared file: its name, which is the label.
    let file = Place::file("plan.txt", PathBuf::from("/s/Shared files/plan.txt"));
    assert!(body(&file, &edit, true).starts_with("plan.txt\n"));
}

#[test]
fn names_from_other_devices_cannot_break_the_text() {
    let mine = Place::my_files(Path::new("/m"), false);
    let mut odd = view(ConflictKind::EditEdit, Some("/a\nb/x"), None);
    odd.orig_name = "evil\u{202e}txt.exe\u{1b}[31m".into();
    let text = body(&mine, &odd, true);
    let first = text.lines().next().expect("a line");
    assert_eq!(first, "/a\u{fffd}b/evil\u{fffd}txt.exe\u{fffd}[31m");
    assert_eq!(text.lines().count(), 2);
}

#[test]
fn show_targets_the_copy_in_its_mount() {
    let mine = Place::my_files(Path::new("/m"), false);
    let edit = view(ConflictKind::EditEdit, Some(COPY), Some("/docs/report.odt"));
    assert_eq!(
        target(&mine, &edit),
        Some(PathBuf::from(
            "/m/docs/report (conflict laptop 2026-11-20 10-00-00 UTC).odt"
        ))
    );
    let team = Place::folder("Team", Path::new("/s"));
    assert_eq!(
        target(&team, &view(ConflictKind::CreateCreate, Some("/x"), None)),
        Some(PathBuf::from("/s/Team/x"))
    );
    // A mount's only tree is at the mountpoint, named all the same.
    let alone = Place::alone("Team", Path::new("/s"));
    assert_eq!(
        target(&alone, &view(ConflictKind::CreateCreate, Some("/x"), None)),
        Some(PathBuf::from("/s/x"))
    );
    assert!(body(&alone, &edit, true).starts_with("Team: /docs/report.odt\n"));
    let back = view(ConflictKind::LocalDeleteRemoteEdit, None, Some("/a/b"));
    assert_eq!(target(&mine, &back), Some(PathBuf::from("/m/a/b")));
    assert_eq!(
        target(&mine, &view(ConflictKind::EditEdit, None, None)),
        None
    );
    assert_eq!(
        file_uri(Path::new("/m/a <b>&/x y%.txt")),
        "file:///m/a%20%3Cb%3E%26/x%20y%25.txt"
    );
    assert_eq!(file_uri(Path::new("/m/ä")), "file:///m/%C3%A4");
}

#[test]
fn the_sum_says_how_many() {
    assert_eq!(
        more_body(1),
        "1 more conflict; see `pdmount conflicts list`"
    );
    assert_eq!(
        more_body(5),
        "5 more conflicts; see `pdmount conflicts list`"
    );
}

// ---- On a private bus with the stub ----

fn bus() -> Option<(tempfile::TempDir, PrivateBus)> {
    let Some(dbus_daemon) = crate::commands::doctor::find_in_path("dbus-daemon") else {
        eprintln!("dbus-daemon not installed; skipped");
        return None;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let bus = private_bus(&dbus_daemon, dir.path());
    Some((dir, bus))
}

fn lines(log: &Path, op: &str) -> Vec<serde_json::Value> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|line| line["op"] == op)
        .collect()
}

async fn wait_lines(log: &Path, op: &str, count: usize) -> Vec<serde_json::Value> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let found = lines(log, op);
        if found.len() >= count || Instant::now() > deadline {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// The ids a fixed tree was told were shown.
type Marks = Arc<parking_lot::Mutex<Vec<i64>>>;

/// A tree's conflicts, by id; a test may add one later.
type Views = Arc<parking_lot::Mutex<HashMap<i64, ConflictView>>>;

/// A tree of fixed conflicts, by id, and the ids marked as shown.
fn fixed_tree(root: &Path, views: Vec<ConflictView>) -> (Arc<Tree>, Marks) {
    let (tree, marks, _) = growing_tree(root, views);
    (tree, marks)
}

/// [`fixed_tree`], with the conflicts, to which a test adds.
fn growing_tree(root: &Path, views: Vec<ConflictView>) -> (Arc<Tree>, Marks, Views) {
    let views: Views = Arc::new(parking_lot::Mutex::new(
        views.into_iter().map(|v| (v.id, v)).collect(),
    ));
    let marks = Marks::default();
    let (for_waiting, for_mark, for_view) =
        (Arc::clone(&views), Arc::clone(&marks), Arc::clone(&views));
    let marked = Arc::clone(&marks);
    let tree = Arc::new(Tree {
        place: Place::my_files(root, false),
        view: Box::new(move |id| for_view.lock().get(&id).cloned()),
        waiting: Box::new(move || {
            let marks = marked.lock();
            let mut ids: Vec<i64> = for_waiting
                .lock()
                .values()
                .filter(|v| v.state == ConflictState::Open && !marks.contains(&v.id))
                .map(|v| v.id)
                .collect();
            ids.sort_unstable();
            Some(ids)
        }),
        mark: Box::new(move |ids| for_mark.lock().extend_from_slice(ids)),
    });
    (tree, marks, views)
}

/// A tree of fixed conflicts, by id.
fn tree(root: &Path, views: Vec<ConflictView>) -> Arc<Tree> {
    fixed_tree(root, views).0
}

fn numbered(id: i64, kind: ConflictKind, path: &str) -> ConflictView {
    ConflictView {
        id,
        ..view(kind, Some(path), None)
    }
}

fn options(bus: &PrivateBus, opener: PathBuf, names: bool) -> Options {
    Options {
        settings: Settings {
            enabled: true,
            names,
        },
        burst: 3,
        gap: Duration::from_secs(2),
        bus: Bus::Fixed(bus.address.clone()),
        opener,
        watch: None,
        retry: Duration::from_millis(500),
    }
}

/// `options`, watching `bus` for the service every 100 ms.
fn watching(bus: &PrivateBus) -> Options {
    Options {
        watch: Some((
            watch::Target::Fixed(bus.address.clone()),
            Duration::from_millis(100),
        )),
        ..options(bus, PathBuf::from("false"), true)
    }
}

async fn marked(marks: &Marks, count: usize) -> Vec<i64> {
    let deadline = Instant::now() + Duration::from_secs(10);
    while marks.lock().len() < count && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut ids = marks.lock().clone();
    ids.sort_unstable();
    ids
}

fn follow(announcer: &Announcer, tree: &Arc<Tree>) {
    announcer
        .items
        .send(Item::Follow(Arc::clone(tree)))
        .expect("the announcer runs");
}

/// Open ones are named (escaped), notices are not shown, the fourth and
/// fifth are summed after the gap, and Show reaches the file manager.
#[tokio::test]
async fn open_conflicts_are_announced_three_at_a_time_and_shown() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub");
    let fm_log = dir.path().join("fm.log");
    let _fm = connect_file_manager(Some(&bus.address), &fm_log)
        .await
        .expect("file manager");
    let root = dir.path().join("mnt");
    let tree = tree(
        &root,
        vec![
            ConflictView {
                orig_name: "a <b>&.txt".into(),
                ..numbered(1, ConflictKind::EditEdit, "/a <b>& (conflict x).txt")
            },
            numbered(2, ConflictKind::RemoteDeleteLocalEdit, "/notice"),
            numbered(3, ConflictKind::CreateCreate, "/c3 (conflict x)"),
            numbered(4, ConflictKind::CreateCreate, "/c4 (conflict x)"),
            numbered(5, ConflictKind::CreateCreate, "/c5 (conflict x)"),
            numbered(6, ConflictKind::CreateCreate, "/c6 (conflict x)"),
        ],
    );
    let announcer = Announcer::start_with(options(&bus, PathBuf::from("false"), true));
    for id in 1..=6 {
        announcer.conflict(&tree, id);
    }
    let sent = wait_lines(&log, "notify", 3).await;
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert_eq!(sent[0]["summary"], SUMMARY);
    assert_eq!(
        sent[0]["body"],
        "/a &lt;b&gt;&amp;.txt\nChanged here and on another device; both copies kept."
    );
    assert_eq!(sent[0]["actions"], serde_json::json!(["show", "Show"]));
    assert!(sent[1]["body"].as_str().unwrap().contains("Created here"));

    // After the gap: 5 and 6 in one.
    let sent = wait_lines(&log, "notify", 4).await;
    assert_eq!(sent.len(), 4, "{sent:?}");
    assert_eq!(sent[3]["summary"], SUMMARY_MORE);
    assert_eq!(sent[3]["body"], more_body(2));
    assert_eq!(sent[3]["actions"], serde_json::json!([]));

    // Show on the first: the file manager gets the copy's URI.
    let id = u32::try_from(sent[0]["id"].as_u64().unwrap()).unwrap();
    crate::notify::stub::emit(Some(bus.address.clone()), id, Some(SHOW.into()), 0)
        .await
        .expect("emit");
    let shown = wait_lines(&fm_log, "show_items", 1).await;
    assert_eq!(
        shown[0]["uris"],
        serde_json::json!([file_uri(&root.join("a <b>& (conflict x).txt"))])
    );
}

/// A name with bidirectional formatting characters reaches the server
/// with them replaced (`notify::client::clean_name`), and escaped.
#[tokio::test]
async fn a_bidi_name_is_cleaned_on_the_bus() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub");
    let tree = tree(
        &dir.path().join("mnt"),
        vec![ConflictView {
            orig_name: "<i>invoice\u{202e}fdp\u{2066}.exe".into(),
            ..numbered(1, ConflictKind::EditEdit, "/d\u{200f}ir/x (conflict x)")
        }],
    );
    let announcer = Announcer::start_with(options(&bus, PathBuf::from("false"), true));
    announcer.conflict(&tree, 1);
    let sent = wait_lines(&log, "notify", 1).await;
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(
        sent[0]["body"],
        "/d\u{fffd}ir/&lt;i&gt;invoice\u{fffd}fdp\u{fffd}.exe\n\
             Changed here and on another device; both copies kept."
    );
}

/// Without a file manager, Show runs the opener on the copy's folder
/// with the notification's bus; a closed notification no longer shows.
#[tokio::test]
async fn show_falls_back_to_the_opener() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub");
    let opened = dir.path().join("opened");
    let opener = dir.path().join("opener");
    std::fs::write(
        &opener,
        format!(
            "#!/bin/sh\nprintf '%s %s\\n' \"$1\" \"$DBUS_SESSION_BUS_ADDRESS\" >>'{}'\n",
            opened.display()
        ),
    )
    .expect("opener");
    std::fs::set_permissions(&opener, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("mode");
    let root = dir.path().join("mnt");
    let tree = tree(
        &root,
        vec![
            numbered(1, ConflictKind::EditEdit, "/d/one (conflict x)"),
            numbered(2, ConflictKind::EditEdit, "/d/two (conflict x)"),
        ],
    );
    let announcer = Announcer::start_with(options(&bus, opener, false));
    announcer.conflict(&tree, 1);
    announcer.conflict(&tree, 2);
    let sent = wait_lines(&log, "notify", 2).await;
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0]["body"], "Changed here and on another device; both copies kept.",
        "no names"
    );
    let first = u32::try_from(sent[0]["id"].as_u64().unwrap()).unwrap();
    let second = u32::try_from(sent[1]["id"].as_u64().unwrap()).unwrap();
    // The second is closed: its Show is forgotten.
    crate::notify::stub::emit(Some(bus.address.clone()), second, None, 2)
        .await
        .expect("emit");
    tokio::time::sleep(Duration::from_millis(300)).await;
    crate::notify::stub::emit(Some(bus.address.clone()), second, Some(SHOW.into()), 0)
        .await
        .expect("emit");
    // Twice: the second opens nothing (once per notification).
    for _ in 0..2 {
        crate::notify::stub::emit(Some(bus.address.clone()), first, Some(SHOW.into()), 0)
            .await
            .expect("emit");
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    while !opened.exists() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let text = std::fs::read_to_string(&opened).expect("the opener ran");
    assert_eq!(
        text,
        format!("{} {}\n", root.join("d").display(), bus.address),
        "only the open one's folder, once"
    );
}

/// A file manager whose `ShowItems` never answers.
struct Hung;

#[zbus::interface(name = "org.freedesktop.FileManager1")]
impl Hung {
    async fn show_items(&self, _uris: Vec<String>, _startup_id: String) {
        std::future::pending::<()>().await;
    }
}

/// An opener that appends its argument to `opened`.
fn opener_in(dir: &Path, opened: &Path) -> PathBuf {
    let opener = dir.join("opener");
    std::fs::write(
        &opener,
        format!("#!/bin/sh\necho \"$1\" >>'{}'\n", opened.display()),
    )
    .expect("opener");
    std::fs::set_permissions(&opener, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("mode");
    opener
}

/// A call that runs out of time is no answer: the bus may be gone (a
/// logout), so no opener starts with its address (M6.5 V-6).
#[tokio::test]
async fn show_opens_nothing_when_the_bus_does_not_answer() {
    let Some((dir, bus)) = bus() else { return };
    let _hung = zbus::connection::Builder::address(bus.address.as_str())
        .expect("address")
        .serve_at(FILE_MANAGER_PATH, Hung)
        .expect("serve")
        .name(FILE_MANAGER)
        .expect("name")
        .build()
        .await
        .expect("file manager");
    let opened = dir.path().join("opened");
    let opener = opener_in(dir.path(), &opened);
    show_within(
        &dir.path().join("d/copy"),
        &bus.address,
        &opener,
        Duration::from_millis(300),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!opened.exists(), "the opener ran");
}

/// Only an error reply counts as the bus's answer.
#[test]
fn only_an_error_reply_is_an_answer() {
    let unknown = zbus::Error::FDO(Box::new(zbus::fdo::Error::ServiceUnknown("x".into())));
    assert!(answered(&unknown));
    let closed = zbus::Error::InputOutput(Arc::new(std::io::Error::from(
        std::io::ErrorKind::BrokenPipe,
    )));
    assert!(!answered(&closed));
}

/// A bare opener name is looked up in absolute `PATH` entries only; a
/// path is taken as it is.
#[test]
fn the_opener_comes_from_an_absolute_path_directory() {
    let given = Path::new("/usr/bin/xdg-open");
    assert_eq!(resolve_opener(given).as_deref(), Some(given));
    let relative = Path::new("./opener");
    assert_eq!(resolve_opener(relative).as_deref(), Some(relative));
    // `sh` is in an absolute directory of the test's PATH.
    let sh = resolve_opener(Path::new("sh")).expect("sh");
    assert!(sh.is_absolute(), "{}", sh.display());
    assert_eq!(resolve_opener(Path::new("pdmount-no-such-opener")), None);
}

/// A bus that cannot be used (unreachable here; another user's is the
/// same error kind, `bus::connect`) gets no `xdg-open` with its address.
#[tokio::test]
async fn show_runs_nothing_on_a_bus_it_cannot_use() {
    let dir = tempfile::tempdir().expect("tempdir");
    let opened = dir.path().join("opened");
    let opener = dir.path().join("opener");
    std::fs::write(
        &opener,
        format!("#!/bin/sh\necho \"$1\" >>'{}'\n", opened.display()),
    )
    .expect("opener");
    std::fs::set_permissions(&opener, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("mode");
    let address = format!("unix:path={}", dir.path().join("none").display());
    show(&dir.path().join("d/copy"), &address, &opener).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!opened.exists(), "the opener ran");
}

/// A notification the service did not answer (a call lost while it
/// runs) is tried again after the retry time, with no restart of the
/// service to set it off.
#[tokio::test]
async fn a_send_the_service_dropped_is_tried_again() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let stub_options = StubOptions {
        drop_first: 1,
        ..StubOptions::default()
    };
    let _stub = connect(Some(&bus.address), &log, stub_options)
        .await
        .expect("stub");
    let (tree, marks) = fixed_tree(
        dir.path(),
        vec![numbered(1, ConflictKind::EditEdit, "/a (conflict x)")],
    );
    let announcer = Announcer::start_with(options(&bus, PathBuf::from("false"), true));
    follow(&announcer, &tree);
    announcer.conflict(&tree, 1);
    // The first call times out (2 s, the connection's method timeout), the
    // retry comes 0.5 s later.
    assert_eq!(marked(&marks, 1).await, [1]);
    assert_eq!(lines(&log, "dropped").len(), 1);
    let sent = lines(&log, "notify");
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0]["body"].as_str().unwrap().contains("Changed here"));
}

/// A sum the service did not take keeps its conflicts and the missed
/// count: they go out together once the service is back.
#[tokio::test]
async fn a_sum_the_service_did_not_take_is_kept() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub");
    let views = (1..=3)
        .map(|id| numbered(id, ConflictKind::EditEdit, &format!("/f{id} (conflict x)")))
        .collect();
    let (tree, marks) = fixed_tree(dir.path(), views);
    let announcer = Announcer::start_with(Options {
        burst: 1,
        gap: Duration::from_secs(1),
        ..options(&bus, PathBuf::from("false"), true)
    });
    for id in 1..=3 {
        announcer.conflict(&tree, id);
    }
    assert_eq!(marked(&marks, 1).await, [1]);
    // The service stops before the sum of 2 and 3 (and 2 missed) is due.
    drop(stub);
    announcer.items.send(Item::Missed(2)).expect("runs");
    tokio::time::sleep(Duration::from_millis(1800)).await;
    assert_eq!(*marks.lock(), [1], "the sum did not go out");
    let _stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub again");
    let sent = wait_lines(&log, "notify", 2).await;
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[1]["summary"], SUMMARY_MORE);
    assert_eq!(sent[1]["body"], more_body(4));
    assert_eq!(marked(&marks, 3).await, [1, 2, 3]);
}

/// Missed ones caught up while the window is full wait for it, summed
/// in one notification.
#[tokio::test]
async fn missed_ones_wait_for_a_full_window() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub");
    let live = tree(
        dir.path(),
        (1..=3)
            .map(|id| numbered(id, ConflictKind::EditEdit, &format!("/l{id} (conflict x)")))
            .collect(),
    );
    let (missed, marks) = fixed_tree(
        dir.path(),
        (1..=5)
            .map(|id| numbered(id, ConflictKind::EditEdit, &format!("/m{id} (conflict x)")))
            .collect(),
    );
    let announcer = Announcer::start_with(watching(&bus));
    tokio::time::sleep(Duration::from_millis(500)).await;
    for id in 1..=3 {
        announcer.conflict(&live, id);
    }
    assert_eq!(wait_lines(&log, "notify", 3).await.len(), 3);
    follow(&announcer, &missed);
    let sent = wait_lines(&log, "notify", 4).await;
    assert_eq!(sent.len(), 4, "{sent:?}");
    assert_eq!(sent[3]["body"], more_body(5));
    assert_eq!(marked(&marks, 5).await, [1, 2, 3, 4, 5]);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(lines(&log, "notify").len(), 4);
}

/// `notify.conflicts = false` and a lagging receiver: the conflicts it
/// missed are marked too, so turning the setting on shows none of them.
#[tokio::test]
async fn turned_off_marks_the_conflicts_a_lag_missed() {
    let Some((dir, bus)) = bus() else { return };
    let (tree, marks, views) = growing_tree(
        dir.path(),
        vec![numbered(1, ConflictKind::EditEdit, "/x (conflict x)")],
    );
    let mut options = options(&bus, PathBuf::from("false"), true);
    options.settings.enabled = false;
    let announcer = Announcer::start_with(options);
    follow(&announcer, &tree);
    assert_eq!(marked(&marks, 1).await, [1]);
    views
        .lock()
        .insert(2, numbered(2, ConflictKind::EditEdit, "/y (conflict x)"));
    announcer.items.send(Item::Missed(1)).expect("runs");
    assert_eq!(marked(&marks, 2).await, [1, 2]);
}

/// `notify.conflicts = false`: nothing is sent; the conflicts, new or
/// there at the start, are marked, so turning it on shows nothing old.
#[tokio::test]
async fn turned_off_sends_nothing_and_marks() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub");
    let (tree, marks) = fixed_tree(
        dir.path(),
        vec![
            numbered(1, ConflictKind::EditEdit, "/x (conflict x)"),
            numbered(2, ConflictKind::EditEdit, "/y (conflict x)"),
            numbered(3, ConflictKind::RemoteDeleteLocalEdit, "/notice"),
        ],
    );
    let mut options = watching(&bus);
    options.settings.enabled = false;
    let announcer = Announcer::start_with(options);
    follow(&announcer, &tree);
    assert_eq!(marked(&marks, 2).await, [1, 2]);
    announcer.conflict(&tree, 1);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(lines(&log, "notify").is_empty());
    assert_eq!(*marks.lock(), [1, 2], "each marked once");
}

/// M6.3: conflicts there before the service ran are shown once it
/// does; a resolved one and a notice are not; the next appearance of the
/// service shows nothing again.
#[tokio::test]
async fn missed_conflicts_are_shown_when_the_service_appears() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let (tree, marks) = fixed_tree(
        dir.path(),
        vec![
            numbered(1, ConflictKind::EditEdit, "/a (conflict x)"),
            ConflictView {
                state: ConflictState::Resolved,
                ..numbered(2, ConflictKind::EditEdit, "/b (conflict x)")
            },
            numbered(3, ConflictKind::CreateCreate, "/c (conflict x)"),
            numbered(4, ConflictKind::RenameRename, "/notice"),
        ],
    );
    let announcer = Announcer::start_with(watching(&bus));
    follow(&announcer, &tree);
    // No service: nothing goes out, nothing is marked.
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert!(marks.lock().is_empty());
    let stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub");
    let sent = wait_lines(&log, "notify", 2).await;
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert!(sent[0]["body"].as_str().unwrap().contains("Changed here"));
    assert!(sent[1]["body"].as_str().unwrap().contains("Created here"));
    assert_eq!(marked(&marks, 2).await, [1, 3]);
    // The service restarts: the same conflicts are not shown again.
    drop(stub);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let _stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub again");
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert_eq!(lines(&log, "notify").len(), 2);
    assert_eq!(*marks.lock(), [1, 3]);
}

/// Conflicts that arrive while the service is absent do not use up the
/// window: once it runs they are shown one by one, not summed.
#[tokio::test]
async fn failed_sends_do_not_use_up_the_window() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let views = (1..=3)
        .map(|id| numbered(id, ConflictKind::EditEdit, &format!("/f{id} (conflict x)")))
        .collect();
    let (tree, marks) = fixed_tree(dir.path(), views);
    let announcer = Announcer::start_with(watching(&bus));
    follow(&announcer, &tree);
    for id in 1..=3 {
        announcer.conflict(&tree, id);
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(marks.lock().is_empty());
    let _stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub");
    let sent = wait_lines(&log, "notify", 3).await;
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert!(sent.iter().all(|line| line["summary"] == SUMMARY));
    assert_eq!(marked(&marks, 3).await, [1, 2, 3]);
}

/// More than three missed are summed in one notification, the other
/// way round too: the service runs before the tree is followed.
#[tokio::test]
async fn many_missed_conflicts_are_summed() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let _stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub");
    let views = (1..=5)
        .map(|id| numbered(id, ConflictKind::EditEdit, &format!("/f{id} (conflict x)")))
        .collect();
    let (tree, marks) = fixed_tree(dir.path(), views);
    let announcer = Announcer::start_with(watching(&bus));
    // The watcher has seen the service before the tree arrives.
    tokio::time::sleep(Duration::from_millis(500)).await;
    follow(&announcer, &tree);
    let sent = wait_lines(&log, "notify", 1).await;
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0]["summary"], SUMMARY_MORE);
    assert_eq!(sent[0]["body"], missed_body(5));
    assert_eq!(marked(&marks, 5).await, [1, 2, 3, 4, 5]);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(lines(&log, "notify").len(), 1);
}

/// Two trees: each is marked in its own, and three missed in all are
/// shown one by one.
#[tokio::test]
async fn each_tree_marks_its_own_conflicts() {
    let Some((dir, bus)) = bus() else { return };
    let log = dir.path().join("stub.log");
    let (first, first_marks) = fixed_tree(
        dir.path(),
        vec![numbered(1, ConflictKind::EditEdit, "/a (conflict x)")],
    );
    let (second, second_marks) = fixed_tree(
        dir.path(),
        vec![
            numbered(1, ConflictKind::EditEdit, "/b (conflict x)"),
            numbered(2, ConflictKind::EditEdit, "/c (conflict x)"),
        ],
    );
    let announcer = Announcer::start_with(watching(&bus));
    follow(&announcer, &first);
    follow(&announcer, &second);
    let _stub = connect(Some(&bus.address), &log, StubOptions::default())
        .await
        .expect("stub");
    assert_eq!(wait_lines(&log, "notify", 3).await.len(), 3);
    assert_eq!(marked(&first_marks, 1).await, [1]);
    assert_eq!(marked(&second_marks, 2).await, [1, 2]);
}
