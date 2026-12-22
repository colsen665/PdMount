use super::*;
use crate::Config;
use crate::conflicts::system_clock;
use crate::device::{DeviceIdentity, Uuid};
use crate::engine::EngineOptions;
use crate::metrics::Op;
use crate::units::HumanDuration;
use bytes::Bytes;
use pdmount_backend::fake::{FakeBackend, FakeOp, FakeRole};
use pdmount_backend::{Backend, FileMeta, LinkId, UploadSource};
use std::time::UNIX_EPOCH;

#[test]
fn backoff_follows_the_official_steps_and_honours_retry_after() {
    let interval = Duration::from_secs(30);
    let other = CoreError::Internal("x".into());
    let steps: Vec<u64> = (0..9)
        .map(|failures| backoff(interval, failures, &other).as_secs())
        .collect();
    assert_eq!(steps, [30, 30, 60, 90, 150, 240, 390, 390, 390]);
    let limited = CoreError::Backend(BackendError::RateLimited {
        retry_after: Some(Duration::from_secs(600)),
    });
    assert_eq!(backoff(interval, 0, &limited), Duration::from_secs(600));
}

/// Parity E1: every wait after a successful pass is the interval plus
/// 0–1 s at random, as the official `EventScheduler`; a test interval
/// under 30 s gains at most a thirtieth of it.
#[test]
fn every_wait_has_up_to_a_second_of_jitter() {
    for interval in [Duration::from_secs(30), OTHER_VOLUME_INTERVAL] {
        assert_eq!(pass_wait(interval, 0.0), interval);
        assert_eq!(pass_wait(interval, 0.5), interval + JITTER / 2);
        assert!(pass_wait(interval, 1.0) <= interval + JITTER);
        let waits: Vec<Duration> = (0..1000)
            .map(|_| pass_wait(interval, rand::random::<f64>()))
            .collect();
        for wait in &waits {
            assert!(*wait >= interval && *wait < interval + JITTER, "{wait:?}");
        }
        // Spread over the second, not a constant.
        let spread = *waits.iter().max().expect("waits") - *waits.iter().min().expect("waits");
        assert!(spread > JITTER / 2, "{spread:?}");
    }
    let short = Duration::from_millis(300);
    for _ in 0..1000 {
        let wait = pass_wait(short, rand::random::<f64>());
        assert!(wait >= short && wait < short + short / 30, "{wait:?}");
    }
    // The back-off keeps the jitter.
    let other = CoreError::Internal("x".into());
    let interval = Duration::from_secs(30);
    let delay = backoff(interval, 0, &other);
    assert!(delay >= interval && delay < interval + JITTER, "{delay:?}");
}

#[tokio::test]
async fn other_volumes_poll_every_ten_minutes_unless_in_use() {
    let cadence = Arc::new(Cadence::default());
    let own = Poller::new("mine", true, Arc::clone(&cadence));
    let other = Poller::new("theirs", false, Arc::clone(&cadence));
    let third = Poller::new("third", false, Arc::clone(&cadence));
    let base = Duration::from_secs(30);
    assert_eq!(own.interval(base), base);
    assert_eq!(other.interval(base), OTHER_VOLUME_INTERVAL);
    // The volume used last polls like the own one; one at a time.
    VolumeUse::new(Arc::clone(&cadence), "theirs").touch();
    assert_eq!(other.interval(base), base);
    assert_eq!(third.interval(base), OTHER_VOLUME_INTERVAL);
    VolumeUse::new(Arc::clone(&cadence), "third").touch();
    assert_eq!(other.interval(base), OTHER_VOLUME_INTERVAL);
    assert_eq!(third.interval(base), base);
    // Using the own volume changes nothing for the others.
    assert_eq!(own.interval(base), base);
    assert_eq!(cadence.foreground().as_deref(), Some("third"));
}

/// D112, parity E2: the volume in use goes back to the long interval
/// once the quiet period passes without a touch, as the official
/// `setBackground`; touches within it keep it, and a touch after it
/// brings it forward again.
#[tokio::test]
async fn the_volume_in_use_goes_back_after_the_quiet_period() {
    let quiet = Duration::from_millis(400);
    let cadence = Arc::new(Cadence::with_quiet_period(quiet));
    let other = Poller::new("theirs", false, Arc::clone(&cadence));
    let own = Poller::new("mine", true, Arc::clone(&cadence));
    let base = Duration::from_secs(30);
    let theirs = VolumeUse::new(Arc::clone(&cadence), "theirs");
    assert_eq!(QUIET_PERIOD, Duration::from_secs(300));
    assert_eq!(other.interval(base), OTHER_VOLUME_INTERVAL);
    theirs.touch();
    assert_eq!(other.interval(base), base);
    // Touched more often than the quiet period: it stays in use.
    for _ in 0..4 {
        tokio::time::sleep(quiet / 4).await;
        theirs.touch();
    }
    assert_eq!(other.interval(base), base);
    assert_eq!(cadence.foreground().as_deref(), Some("theirs"));
    // Quiet: back to the long interval, none in use.
    tokio::time::sleep(quiet + Duration::from_millis(100)).await;
    assert_eq!(other.interval(base), OTHER_VOLUME_INTERVAL);
    assert_eq!(cadence.foreground(), None);
    assert_eq!(own.interval(base), base, "the own volume never goes back");
    // A touch brings it forward again.
    let mut woken = cadence.subscribe();
    woken.mark_unchanged();
    theirs.touch();
    assert!(
        woken.has_changed().expect("cadence"),
        "the pollers are woken"
    );
    assert_eq!(other.interval(base), base);
    assert_eq!(cadence.foreground().as_deref(), Some("theirs"));
}

/// The same through a running poller on the fake: a volume not in use
/// waits the long interval; a touch polls it at once and then at the
/// short one while touched; after the quiet period it stops polling, and
/// a touch polls it at once again.
#[tokio::test(flavor = "multi_thread")]
async fn a_running_poller_follows_the_volume_in_use() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::new();
    let share = fake
        .add_root("Team", Some("owner@example.test"), Some(FakeRole::Editor))
        .expect("share");
    let mut config = Config::default();
    config.sync.poll_interval = HumanDuration(Duration::from_millis(100));
    let team = open_with(
        fake.tree(&share.volume, share.root.clone()),
        dir.path(),
        config,
    )
    .await;
    // No pacing of background turns: the polls come at the interval.
    team.gate.set_interval(Duration::ZERO);
    let quiet = Duration::from_millis(600);
    let cadence = Arc::new(Cadence::with_quiet_period(quiet));
    let poller = Poller::new(&share.volume, false, Arc::clone(&cadence));
    poller.add(Arc::clone(&team));
    let task = tokio::spawn(Arc::clone(&poller).run());
    let in_use = VolumeUse::new(Arc::clone(&cadence), &share.volume);

    // The pass at the start, then the long interval.
    let started = wait_for_polls(&team, 1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(polls(&team), started, "not in use: the long interval");
    // A touch polls at once, then every 100 ms while touched.
    in_use.touch();
    let forward = wait_for_polls(&team, started + 1).await;
    for _ in 0..12 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        in_use.touch();
    }
    assert!(
        polls(&team) >= forward + 4,
        "in use: the short interval ({} polls)",
        polls(&team) - forward
    );
    // Quiet: once a pass in flight is done, no more polls.
    tokio::time::sleep(quiet + Duration::from_millis(300)).await;
    assert_eq!(cadence.foreground(), None);
    let quiet_count = polls(&team);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(polls(&team), quiet_count, "back to the long interval");
    // A touch brings it forward again, polled at once.
    in_use.touch();
    wait_for_polls(&team, quiet_count + 1).await;
    task.abort();
}

/// A tree added before the poller runs is polled once at the start, not a
/// second time right after; one added while the poller waits, or during a
/// pass that has already taken its trees, still gets a pass at once.
#[tokio::test(flavor = "multi_thread")]
async fn an_added_tree_starts_one_pass() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::new();
    let laptop = fake.add_root("Laptop", None, None).expect("device");
    let desktop = fake.add_root("Desktop", None, None).expect("device");
    // The default interval, 30 s or more: no pass comes from it here.
    let lead = open(fake.clone(), &dir.path().join("a")).await;
    let laptop = open(
        fake.tree(&laptop.volume, laptop.root.clone()),
        &dir.path().join("b"),
    )
    .await;
    let desktop = open(
        fake.tree(&desktop.volume, desktop.root.clone()),
        &dir.path().join("c"),
    )
    .await;
    // No pacing of background turns: a second pass would follow at once.
    lead.gate.set_interval(Duration::ZERO);
    let poller = Poller::new("volume", true, Arc::new(Cadence::default()));
    poller.add(Arc::clone(&lead));
    let task = tokio::spawn(Arc::clone(&poller).run());
    wait_for_polls(&lead, 1).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(polls(&lead), 1, "one pass at the start");

    // The first pass and the refresh it starts take the lead's cursor too:
    // both have ended, so the next holder is the next pass.
    for _ in 0..500 {
        if !lead.events_refreshing() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!lead.events_refreshing(), "the first refresh ends");
    drop(lead.event_cursor.lock().await);

    // Added during the wait: one pass at once.
    let held = laptop.event_cursor.lock().await;
    poller.add(Arc::clone(&laptop));
    // That pass has taken its trees once it holds the lead's cursor, and
    // stops at the laptop's: a tree added now is not in it.
    for _ in 0..500 {
        if lead.event_cursor.try_lock().is_err() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(lead.event_cursor.try_lock().is_err(), "the pass started");
    poller.add(Arc::clone(&desktop));
    drop(held);
    // The held pass, then one for the tree added meanwhile, and no more.
    wait_for_polls(&lead, 3).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(polls(&lead), 3, "one pass for each tree added");
    assert!(desktop.event_cursor.lock().await.is_some());
    task.abort();
}

/// A volume not in use whose poll failed waits the long interval's back-off;
/// a touch shortens that wait to the short interval's, but not below a
/// server's `Retry-After`.
#[tokio::test(flavor = "multi_thread")]
async fn a_touch_shortens_the_wait_after_a_failed_poll() {
    for (error, retried) in [
        (BackendError::Transient("503".into()), true),
        (
            BackendError::RateLimited {
                retry_after: Some(Duration::from_secs(60)),
            },
            false,
        ),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let fake = FakeBackend::new();
        let share = fake
            .add_root("Team", Some("owner@example.test"), Some(FakeRole::Editor))
            .expect("share");
        let mut config = Config::default();
        config.sync.poll_interval = HumanDuration(Duration::from_millis(100));
        let team = open_with(
            fake.tree(&share.volume, share.root.clone()),
            dir.path(),
            config,
        )
        .await;
        team.gate.set_interval(Duration::ZERO);
        let cadence = Arc::new(Cadence::default());
        let poller = Poller::new(&share.volume, false, Arc::clone(&cadence));
        fake.inject_failure(FakeOp::PollEvents, error);
        poller.add(Arc::clone(&team));
        let task = tokio::spawn(Arc::clone(&poller).run());
        let failed = wait_for_polls(&team, 1).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(polls(&team), failed, "not in use: no retry yet");
        VolumeUse::new(Arc::clone(&cadence), &share.volume).touch();
        if retried {
            wait_for_polls(&team, failed + 1).await;
        } else {
            tokio::time::sleep(Duration::from_millis(500)).await;
            assert_eq!(polls(&team), failed, "Retry-After holds");
        }
        task.abort();
    }
}

/// Waits (at most 5 s, far below the long interval) until `engine` has
/// polled `count` times; the count then.
async fn wait_for_polls(engine: &Engine, count: u64) -> u64 {
    for _ in 0..500 {
        let now = polls(engine);
        if now >= count {
            return now;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{count} polls expected, {} made", polls(engine));
}

fn meta() -> FileMeta {
    FileMeta {
        mtime: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        mode: Some(0o600),
        media_type: "application/octet-stream".into(),
        sha1: None,
    }
}

async fn open(backend: FakeBackend, dir: &std::path::Path) -> Arc<Engine> {
    open_with(backend, dir, Config::default()).await
}

async fn open_with(backend: FakeBackend, dir: &std::path::Path, config: Config) -> Arc<Engine> {
    let options = EngineOptions::in_dir(
        dir,
        config,
        DeviceIdentity {
            id: Uuid::from_u128(7),
            name: "poller-test".into(),
        },
        system_clock(),
    );
    let (engine, _invalidations) = Engine::open(Arc::new(backend), options)
        .await
        .expect("engine");
    engine
}

fn polls(engine: &Engine) -> u64 {
    engine
        .metrics()
        .snapshot_latency()
        .into_iter()
        .find(|(op, _)| *op == Op::BackendPollEvents.as_str())
        .map_or(0, |(_, summary)| summary.count)
}

/// The names in a tree's root.
fn names(engine: &Arc<Engine>) -> Vec<String> {
    let (handle, _) = engine.opendir(crate::vfs::ROOT_INO).expect("opendir");
    let entries = engine.dir_snapshot(handle).expect("entries");
    engine.releasedir(handle);
    entries
        .iter()
        .map(|entry| entry.name.clone())
        .filter(|name| name != "." && name != "..")
        .collect()
}

async fn upload(backend: &FakeBackend, parent: &LinkId, name: &str) {
    backend
        .upload_new(
            parent,
            name,
            UploadSource::Bytes(Bytes::from_static(b"data")),
            meta(),
        )
        .await
        .expect("upload");
}

/// Two trees on one volume (My Files and a device's root) get every
/// page of one poll; a tree on another volume has its own stream.
#[tokio::test(flavor = "multi_thread")]
async fn one_poll_per_volume_reaches_every_tree_on_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::new();
    let device = fake.add_root("Laptop", None, None).expect("device");
    let share = fake
        .add_root("Team", Some("owner@example.test"), Some(FakeRole::Editor))
        .expect("share");
    let my_files = open(fake.clone(), &dir.path().join("a")).await;
    let laptop = open(
        fake.tree(&device.volume, device.root.clone()),
        &dir.path().join("b"),
    )
    .await;
    let team = open(
        fake.tree(&share.volume, share.root.clone()),
        &dir.path().join("c"),
    )
    .await;
    for engine in [&my_files, &laptop, &team] {
        engine
            .ensure_listed(crate::vfs::ROOT_INO)
            .await
            .expect("list");
    }
    let main_root = fake.root().await.expect("root").link_id;
    upload(&fake, &main_root, "in-my-files").await;
    upload(&fake, &device.root, "on-the-laptop").await;
    upload(&fake, &share.root, "shared").await;

    let before = polls(&my_files) + polls(&laptop);
    sync_trees("volume", &[Arc::clone(&my_files), Arc::clone(&laptop)])
        .await
        .expect("sync");
    // One poll for the volume, made by the first tree.
    assert_eq!(polls(&my_files) + polls(&laptop) - before, 1);
    assert_eq!(polls(&laptop), 0);
    assert_eq!(names(&my_files), ["in-my-files"]);
    assert_eq!(names(&laptop), ["on-the-laptop"]);
    // The share's volume has not been polled yet.
    assert!(names(&team).is_empty());
    sync_trees("team", std::slice::from_ref(&team))
        .await
        .expect("sync");
    assert_eq!(names(&team), ["shared"]);
    // Both trees of the volume keep the same cursor in their stores.
    let cursor = |engine: &Arc<Engine>| crate::events::load_cursor(&engine.store).expect("cursor");
    assert_eq!(cursor(&my_files), cursor(&laptop));
}

/// A retired tree (a gone share whose removal waits for the pass, D114)
/// gets nothing from a pass that took it before its removal: its cursor
/// and listing stay, the other trees go on. The removal's wait for the
/// pass ends once a pass holding the tree has.
#[tokio::test(flavor = "multi_thread")]
async fn a_pass_leaves_a_retired_tree_alone() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::new();
    let device = fake.add_root("Laptop", None, None).expect("device");
    let my_files = open(fake.clone(), &dir.path().join("a")).await;
    let laptop = open(
        fake.tree(&device.volume, device.root.clone()),
        &dir.path().join("b"),
    )
    .await;
    for engine in [&my_files, &laptop] {
        engine
            .ensure_listed(crate::vfs::ROOT_INO)
            .await
            .expect("list");
    }
    upload(&fake, &device.root, "after-the-removal").await;
    let main_root = fake.root().await.expect("root").link_id;
    upload(&fake, &main_root, "in-my-files").await;
    let before = laptop.event_cursor.lock().await.clone();
    // A pass that holds the laptop's cursor: the removal waits for it.
    let held = laptop.event_cursor.lock().await;
    laptop.retire();
    let waited = tokio::spawn({
        let laptop = Arc::clone(&laptop);
        async move { laptop.wait_for_event_pass().await }
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!waited.is_finished(), "a pass still holds the tree");
    drop(held);
    waited.await.expect("the wait ends with the pass");

    sync_trees("volume", &[Arc::clone(&my_files), Arc::clone(&laptop)])
        .await
        .expect("sync");
    assert_eq!(names(&my_files), ["in-my-files"]);
    assert!(names(&laptop).is_empty(), "the retired tree changed");
    assert_eq!(*laptop.event_cursor.lock().await, before);
    assert!(!laptop.events_refreshing());
    // A volume with only retired trees is not polled.
    let polled = polls(&laptop);
    sync_trees("volume", std::slice::from_ref(&laptop))
        .await
        .expect("sync");
    assert_eq!(polls(&laptop), polled);
}

/// A tree whose cursor differs from its volume's (added later, or a
/// crash between two stores) refreshes from the common one.
#[tokio::test(flavor = "multi_thread")]
async fn a_tree_with_another_cursor_lists_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::new();
    let device = fake.add_root("Laptop", None, None).expect("device");
    let my_files = open(fake.clone(), &dir.path().join("a")).await;
    let main_root = fake.root().await.expect("root").link_id;
    upload(&fake, &main_root, "first").await;
    // Opened after that upload: its cursor is a newer one.
    let laptop = open(
        fake.tree(&device.volume, device.root.clone()),
        &dir.path().join("b"),
    )
    .await;
    upload(&fake, &main_root, "second").await;
    let differ = *my_files.event_cursor.lock().await != *laptop.event_cursor.lock().await;
    assert!(differ, "the cursors differ");
    sync_trees("volume", &[Arc::clone(&my_files), Arc::clone(&laptop)])
        .await
        .expect("sync");
    assert_eq!(
        *my_files.event_cursor.lock().await,
        *laptop.event_cursor.lock().await
    );
    // The refresh of the device's tree runs in the background.
    for _ in 0..200 {
        if !laptop.events_refreshing() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!laptop.events_refreshing());
    assert!(!my_files.events_refreshing());
    my_files
        .ensure_listed(crate::vfs::ROOT_INO)
        .await
        .expect("list");
    assert_eq!(names(&my_files), ["first", "second"]);
}

#[test]
fn only_permanent_backend_errors_count_against_a_page() {
    for passing in [
        BackendError::Transient("HTTP 502".into()),
        BackendError::RateLimited { retry_after: None },
        BackendError::Offline("connect".into()),
        BackendError::Unauthorized,
    ] {
        assert!(
            !is_page_error(&CoreError::Backend(passing.clone())),
            "{passing}"
        );
    }
    for page in [
        BackendError::Other("a node does not decrypt".into()),
        BackendError::NotFound,
        BackendError::Integrity("signature".into()),
        BackendError::PermissionDenied,
    ] {
        assert!(is_page_error(&CoreError::Backend(page.clone())), "{page}");
    }
    assert!(!is_page_error(&CoreError::Store("busy".into())));
    assert!(!is_page_error(&CoreError::Timeout));
}

/// A tree with a file uploaded behind its cursor, in its listed root.
async fn tree_with_a_page(dir: &std::path::Path) -> (FakeBackend, Arc<Engine>, Option<EventId>) {
    let fake = FakeBackend::new();
    let engine = open(fake.clone(), dir).await;
    engine
        .ensure_listed(crate::vfs::ROOT_INO)
        .await
        .expect("list");
    let root = fake.root().await.expect("root").link_id;
    upload(&fake, &root, "behind-the-page").await;
    let before = engine.event_cursor.lock().await.clone();
    assert!(before.is_some());
    (fake, engine, before)
}

/// Fails the next sync of `engine` with `error` from `get_nodes`, and
/// checks that the page stays where it was.
async fn fails_at(
    fake: &FakeBackend,
    engine: &Arc<Engine>,
    before: &Option<EventId>,
    error: BackendError,
) {
    fake.inject_failure(FakeOp::GetNodes, error.clone());
    let failed = sync_trees("volume", std::slice::from_ref(engine))
        .await
        .expect_err("the page fails");
    assert_eq!(failed.to_string(), CoreError::Backend(error).to_string());
    assert_eq!(*engine.event_cursor.lock().await, *before);
    assert!(!engine.events_refreshing());
}

async fn wait_for_refresh(engine: &Arc<Engine>) {
    for _ in 0..500 {
        if !engine.events_refreshing() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the refresh did not finish");
}

/// M6.0.3 V-3: a page that fails for every tree with an error that is
/// not transient (a node that cannot be decrypted, say) was replayed at
/// every poll for ever. The third failure gives it up: the trees list
/// again from a fresh cursor, which is stored once that is done.
#[tokio::test(flavor = "multi_thread")]
async fn a_page_that_keeps_failing_is_given_up_for_a_refresh() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (fake, engine, before) = tree_with_a_page(dir.path()).await;
    let broken = || BackendError::Other("a node does not decrypt".into());
    for _ in 1..STUCK_PAGE_LIMIT {
        fails_at(&fake, &engine, &before, broken()).await;
    }
    assert!(names(&engine).is_empty());

    fake.inject_failure(FakeOp::GetNodes, broken());
    sync_trees("volume", std::slice::from_ref(&engine))
        .await
        .expect("the page is given up");
    let after = engine.event_cursor.lock().await.clone();
    assert_ne!(after, before, "the cursor moves on");
    wait_for_refresh(&engine).await;
    assert_eq!(names(&engine), ["behind-the-page"]);
    engine.store.flush().await.expect("flush");
    assert_eq!(
        crate::events::load_cursor(&engine.store).expect("cursor"),
        after
    );
    assert!(engine.stuck_page.lock().is_none());
}

/// D132 (fork P26): the refresh after a page is given up lists the
/// trees again; a child that does not decrypt comes back degraded in
/// that listing instead of failing it, so the refresh finishes, and a
/// known child that became degraded stays.
#[tokio::test(flavor = "multi_thread")]
async fn a_refresh_with_a_degraded_child_finishes_and_keeps_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fake = FakeBackend::new();
    let root = fake.root().await.expect("root").link_id;
    upload(&fake, &root, "known").await;
    let engine = open(fake.clone(), dir.path()).await;
    engine
        .ensure_listed(crate::vfs::ROOT_INO)
        .await
        .expect("list");
    upload(&fake, &root, "behind-the-page").await;
    let before = engine.event_cursor.lock().await.clone();
    let known = fake
        .list_children(&root)
        .await
        .expect("list")
        .into_iter()
        .find(|node| node.name == "known")
        .expect("known")
        .link_id;
    fake.set_degraded(&known, true);

    let broken = || BackendError::Other("a node does not decrypt".into());
    for _ in 1..STUCK_PAGE_LIMIT {
        fails_at(&fake, &engine, &before, broken()).await;
    }
    fake.inject_failure(FakeOp::GetNodes, broken());
    sync_trees("volume", std::slice::from_ref(&engine))
        .await
        .expect("the page is given up");
    wait_for_refresh(&engine).await;
    assert_eq!(names(&engine), ["behind-the-page", "known"]);
    assert_ne!(*engine.event_cursor.lock().await, before);
}

/// Transient failures (transport, 429, 5xx) never give a page up, and
/// neither count nor reset the failures of a page that is broken.
#[tokio::test(flavor = "multi_thread")]
async fn transient_failures_do_not_give_a_page_up() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (fake, engine, before) = tree_with_a_page(dir.path()).await;
    let transient = [
        BackendError::Transient("HTTP 502".into()),
        BackendError::RateLimited { retry_after: None },
        BackendError::Transient("connection reset".into()),
        BackendError::RateLimited { retry_after: None },
    ];
    for error in transient.clone() {
        fails_at(&fake, &engine, &before, error).await;
    }
    assert!(engine.stuck_page.lock().is_none());

    let broken = || BackendError::Other("a node does not decrypt".into());
    fails_at(&fake, &engine, &before, broken()).await;
    for error in transient {
        fails_at(&fake, &engine, &before, error).await;
    }
    fails_at(&fake, &engine, &before, broken()).await;
    // The third page error, after any number of transient ones.
    fake.inject_failure(FakeOp::GetNodes, broken());
    sync_trees("volume", std::slice::from_ref(&engine))
        .await
        .expect("the page is given up");
    assert_ne!(*engine.event_cursor.lock().await, before);
    wait_for_refresh(&engine).await;
    assert_eq!(names(&engine), ["behind-the-page"]);
}

/// Without injected failures the same page applies at once, through
/// the events: the tests above fail because of the injections only.
#[tokio::test(flavor = "multi_thread")]
async fn the_page_applies_without_failures() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (_fake, engine, before) = tree_with_a_page(dir.path()).await;
    sync_trees("volume", std::slice::from_ref(&engine))
        .await
        .expect("sync");
    assert_ne!(*engine.event_cursor.lock().await, before);
    assert!(!engine.events_refreshing());
    assert_eq!(names(&engine), ["behind-the-page"]);
}
