use super::*;
use pdmount_core::paths::BaseDirs;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// In-memory keyring; `available = false` simulates an unavailable one
/// (no Secret Service, or a dismissed unlock prompt).
#[derive(Default)]
struct MemoryStore {
    available: bool,
    entries: RefCell<HashMap<String, String>>,
    calls: Cell<usize>,
    /// The next this many writes fail (a slow keyring, D106 amended).
    failing_sets: Cell<usize>,
}

impl MemoryStore {
    fn available() -> Self {
        Self {
            available: true,
            ..Default::default()
        }
    }

    fn check(&self) -> Result<(), Unavailable> {
        self.calls.set(self.calls.get() + 1);
        if self.available {
            Ok(())
        } else {
            Err(Unavailable("unlock prompt was dismissed".into()))
        }
    }
}

impl SecretStore for &MemoryStore {
    fn get(&self, key: &str) -> Result<Option<String>, Unavailable> {
        self.check()?;
        Ok(self.entries.borrow().get(key).cloned())
    }
    fn set(&self, key: &str, value: &str) -> Result<(), Unavailable> {
        self.check()?;
        if self.failing_sets.get() > 0 {
            self.failing_sets.set(self.failing_sets.get() - 1);
            return Err(Unavailable("no reply within 2 s".into()));
        }
        self.entries.borrow_mut().insert(key.into(), value.into());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<(), Unavailable> {
        self.check()?;
        self.entries.borrow_mut().remove(key);
        Ok(())
    }
}

fn paths(dir: &Path) -> ProfilePaths {
    ProfilePaths::new(
        "test".parse().expect("profile"),
        &BaseDirs {
            config: dir.join("config"),
            data: dir.join("data"),
            cache: dir.join("cache"),
            state: dir.join("state"),
            runtime: None,
        },
    )
}

fn sample_for(username: &str) -> StoredCredentials {
    StoredCredentials::new(
        "sid".into(),
        username.into(),
        "uid".into(),
        "access".into(),
        "refresh".into(),
        vec!["full".into()],
        false,
        proton_drive_sdk::proton_sdk_rs2::PasswordMode::Single,
    )
}

fn sample() -> StoredCredentials {
    sample_for("user@example.test")
}

fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

fn storage_of(credentials: &Credentials<'_, &MemoryStore>) -> Option<Storage> {
    credentials
        .load()
        .expect("load")
        .map(|(_, storage)| storage)
}

/// D101: what the own bus's answer means for a call.
#[test]
fn the_own_bus_gate_names_what_the_call_waits_for() {
    use crate::session::bus::{NameState, OwnState};
    let state = |state| OwnState::State {
        address: "unix:path=/run/user/1/bus".into(),
        state,
    };
    let refused = |own| gate(own, || None).expect_err("refused");
    assert!(refused(OwnState::NoBus).contains("no session bus"));
    assert!(refused(OwnState::Unreachable("no answer".into())).contains("does not answer"));
    let none = refused(state(NameState::Absent));
    assert!(
        none.starts_with("no Secret Service on the session bus"),
        "{none}"
    );
    assert!(none.contains("unix:path=/run/user/1/bus"), "{none}");

    assert_eq!(gate(state(NameState::Owned), || None), Ok(Wait::Prompt));
    let starting = gate(state(NameState::Activatable), || {
        Some("/usr/bin/gnome-keyring-daemon --start".into())
    })
    .expect("allowed");
    assert!(
        starting
            .note()
            .contains("D-Bus is starting the Secret Service")
    );
    assert!(Wait::Prompt.note().contains("unlock dialog"));
    // A call that fails after it was only activatable says so, with the
    // bus and the command; one on a running service keeps its error.
    let error = starting.explain("Did not receive a reply".into());
    assert!(
        error.starts_with("the Secret Service did not start"),
        "{error}"
    );
    assert!(error.contains("unix:path=/run/user/1/bus"), "{error}");
    assert!(
        error.contains("`/usr/bin/gnome-keyring-daemon --start`"),
        "{error}"
    );
    assert!(error.contains("Did not receive a reply"), "{error}");
    assert_eq!(Wait::Prompt.explain("boom".into()), "boom");

    // D102 amended 2026-11-14: "none" names the service's bus too.
    use crate::session::bus::SecondBus;
    assert_eq!(none_found("own".into(), None), "own");
    let absent = SecondBus {
        address: "unix:path=/run/user/1/bus".into(),
        state: Ok(NameState::Absent),
    };
    assert_eq!(
        none_found("own".into(), Some(&absent)),
        "own; nor on the service's session bus unix:path=/run/user/1/bus"
    );
    let silent = SecondBus {
        state: Err("no answer".into()),
        ..absent
    };
    assert!(none_found("own".into(), Some(&silent)).contains("does not answer (no answer)"));
}

#[test]
fn a_locked_keyring_blocks_display_reads_but_force_mode_never_probes() {
    let probed = Cell::new(0);
    let probe = |state: KeyringState| {
        let probed = &probed;
        move || {
            probed.set(probed.get() + 1);
            state
        }
    };
    assert!(read_would_prompt(
        SecretsMode::Keyring,
        probe(KeyringState::Locked)
    ));
    assert!(read_would_prompt(
        SecretsMode::AllowFile,
        probe(KeyringState::Locked)
    ));
    assert!(!read_would_prompt(
        SecretsMode::Keyring,
        probe(KeyringState::Unlocked)
    ));
    assert!(!read_would_prompt(
        SecretsMode::Keyring,
        probe(KeyringState::Unavailable("no session bus".into()))
    ));
    assert_eq!(probed.get(), 4);
    assert!(!read_would_prompt(
        SecretsMode::ForceFile,
        probe(KeyringState::Locked)
    ));
    assert_eq!(probed.get(), 4, "force mode must not call the keyring");
}

fn script(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    crate::test_support::write_executable(&path, text);
    path
}

#[test]
fn helper_messages_round_trip_and_never_show_the_secret() {
    let request = HelperRequest::Set {
        key: "p:session".into(),
        value: "s3cret".into(),
    };
    let text = serde_json::to_string(&request).expect("encode");
    assert_eq!(text, r#"{"op":"set","key":"p:session","value":"s3cret"}"#);
    assert_eq!(
        serde_json::from_str::<HelperRequest>(&text).expect("decode"),
        request
    );
    assert!(!format!("{request:?}").contains("s3cret"));
    let reply = HelperReply::Found {
        value: "s3cret".into(),
    };
    let text = serde_json::to_string(&reply).expect("encode");
    assert_eq!(text, r#"{"reply":"found","value":"s3cret"}"#);
    assert!(!format!("{reply:?}").contains("s3cret"));
    assert_eq!(
        serde_json::to_string(&HelperReply::State { locked: true }).expect("encode"),
        r#"{"reply":"state","locked":true}"#
    );
}

#[test]
fn the_helper_answers_an_unreadable_request_with_a_failure() {
    let mut out = Vec::new();
    assert!(!keyring_helper(&b"{\"op\":\"steal\"}"[..], &mut out));
    match serde_json::from_slice::<HelperReply>(&out).expect("a reply") {
        HelperReply::Failed { error } => assert!(error.contains("unreadable"), "{error}"),
        other => panic!("{other:?}"),
    }
}

/// The parent's side of D102's helper: the request goes over stdin, the
/// bus into the environment, nothing but the subcommand into argv.
#[test]
fn the_helper_gets_the_secret_on_stdin_and_the_bus_in_its_environment() {
    let dir = tempfile::tempdir().expect("tempdir");
    let stub = script(
        dir.path(),
        "helper",
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >\"$0.argv\"\n\
             printf '%s\\n' \"$DBUS_SESSION_BUS_ADDRESS\" >\"$0.bus\"\n\
             cat >\"$0.in\"\nprintf '{\"reply\":\"done\"}'\n",
    );
    let request = HelperRequest::Set {
        key: "p:session".into(),
        value: "s3cret".into(),
    };
    let bus = "unix:path=/run/user/1000/desktop-bus";
    let reply = run_helper(&stub, bus, &request, Duration::from_secs(10)).expect("reply");
    assert_eq!(reply, HelperReply::Done);
    let read = |suffix: &str| {
        std::fs::read_to_string(format!("{}.{suffix}", stub.display())).expect("read")
    };
    assert_eq!(read("argv"), "keyring-helper\n");
    assert_eq!(read("bus"), format!("{bus}\n"));
    assert_eq!(
        serde_json::from_str::<HelperRequest>(&read("in")).expect("request"),
        request
    );
}

#[test]
fn a_helper_that_answers_nonsense_or_nothing_fails() {
    let dir = tempfile::tempdir().expect("tempdir");
    let nonsense = script(dir.path(), "nonsense", "#!/bin/sh\necho hello\n");
    let silent = script(dir.path(), "silent", "#!/bin/sh\nexit 3\n");
    for stub in [nonsense, silent] {
        let error = run_helper(
            &stub,
            "unix:path=/x",
            &HelperRequest::State,
            Duration::from_secs(10),
        )
        .expect_err("no reply");
        assert!(error.contains("no answer it could read"), "{error}");
    }
    let error = run_helper(
        &dir.path().join("missing"),
        "unix:path=/x",
        &HelperRequest::State,
        Duration::from_secs(10),
    )
    .expect_err("no program");
    assert!(error.contains("cannot start"), "{error}");
}

#[test]
fn a_hung_helper_is_killed_at_the_timeout() {
    let dir = tempfile::tempdir().expect("tempdir");
    let hang = script(
        dir.path(),
        "hang",
        "#!/bin/sh\necho $$ >\"$0.pid\"\nexec sleep 60\n",
    );
    let start = std::time::Instant::now();
    let error = run_helper(
        &hang,
        "unix:path=/x",
        &HelperRequest::State,
        Duration::from_secs(1),
    )
    .expect_err("timeout");
    assert!(error.contains("no answer within 1 s"), "{error}");
    assert!(start.elapsed() < Duration::from_secs(10));
    let pid = std::fs::read_to_string(format!("{}.pid", hang.display())).expect("pid");
    assert!(
        !Path::new(&format!("/proc/{}", pid.trim())).exists(),
        "the helper was not killed and reaped"
    );
}

#[test]
fn an_unavailable_keyring_is_found_in_the_error_chain() {
    let error = anyhow::Error::new(Unavailable("no Secret Service".into())).context("start");
    assert_eq!(unavailable_in(&error).as_deref(), Some("no Secret Service"));
    assert_eq!(unavailable_in(&anyhow::anyhow!("other")), None);
}

#[test]
fn a_strict_load_does_not_take_an_unavailable_keyring_for_no_session() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let unavailable = MemoryStore::default();
    let credentials = Credentials::with_store(&paths, &unavailable, SecretsMode::AllowFile);
    assert!(credentials.load().expect("load").is_none());
    let error = credentials.load_strict().expect_err("unavailable");
    assert!(unavailable_in(&error).is_some());
    // The cache key with caches present keeps the cause too.
    std::fs::create_dir_all(&paths.data_dir).expect("mkdir");
    std::fs::write(paths.sdk_secret_cache(), b"sealed").expect("write");
    let error = credentials.cache_master_key().expect_err("unavailable");
    assert!(unavailable_in(&error).is_some(), "{error:#}");
}

fn json(credentials: &StoredCredentials) -> String {
    serde_json::to_string(credentials).expect("json")
}

fn sample_with_tokens(access: &str) -> StoredCredentials {
    StoredCredentials::new(
        "sid".into(),
        "user@example.test".into(),
        "uid".into(),
        access.into(),
        "refresh".into(),
        vec!["full".into()],
        false,
        proton_drive_sdk::proton_sdk_rs2::PasswordMode::Single,
    )
}

/// D106 amended, rule 1: a resume whose tokens did not change writes
/// nothing, so a slow keyring cannot fail it.
#[test]
fn an_unchanged_session_is_not_written() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let store = MemoryStore::available();
    let credentials = Credentials::with_store(&paths, &store, SecretsMode::Keyring);
    credentials.save(&sample()).expect("save");
    let calls = store.calls.get();
    store.failing_sets.set(1);
    assert_eq!(
        credentials.save_changed(&json(&sample()), &sample()),
        SessionWrite::Unchanged
    );
    assert_eq!(store.calls.get(), calls, "the keyring was not called");
    assert_eq!(store.failing_sets.get(), 1);
    // Refreshed tokens are written.
    store.failing_sets.set(0);
    let refreshed = sample_with_tokens("access-2");
    assert_eq!(
        credentials.save_changed(&json(&sample()), &refreshed),
        SessionWrite::Saved(Storage::Keyring)
    );
    assert_eq!(store.entries.borrow()["test:session"], json(&refreshed));
}

/// D106 amended, rule 2: a failed write after the server accepted the
/// session is reported with the keyring's reason, not an error; the
/// keyring keeps what it had.
#[test]
fn a_failed_write_of_new_tokens_is_reported_not_an_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let store = MemoryStore::available();
    let credentials = Credentials::with_store(&paths, &store, SecretsMode::Keyring);
    credentials.save(&sample()).expect("save");
    store.failing_sets.set(1);
    let refreshed = sample_with_tokens("access-2");
    match credentials.save_changed(&json(&sample()), &refreshed) {
        SessionWrite::Failed(reason) => {
            assert_eq!(reason, "no reply within 2 s");
            assert!(!reason.contains("access-2"));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(store.entries.borrow()["test:session"], json(&sample()));
    // The next write goes through: a failed write blocks nothing.
    assert_eq!(
        credentials.save_changed(&json(&sample()), &refreshed),
        SessionWrite::Saved(Storage::Keyring)
    );
}

/// D106 amended, rule 2: only reads (and probes) stop later keyring
/// calls of the process; a write does not.
#[test]
fn a_failed_write_does_not_latch_the_keyring() {
    assert!(!latches("write"));
    for operation in ["read", "probe", "delete"] {
        assert!(latches(operation), "{operation}");
    }
}

/// D106 amended, rule 3: a write that timed out is read back.
#[test]
fn a_timed_out_write_is_read_back_and_retried_once() {
    #[derive(Debug, PartialEq)]
    enum Fault {
        NoReply,
        Denied,
    }
    let pause = Duration::ZERO;
    let run = |sets: Vec<Result<(), Fault>>, reads: Vec<Option<&str>>| {
        let (sets, reads) = (RefCell::new(sets), RefCell::new(reads));
        let (set_calls, get_calls) = (Cell::new(0), Cell::new(0));
        let result = checked_write(
            "new",
            pause,
            || {
                set_calls.set(set_calls.get() + 1);
                sets.borrow_mut().remove(0)
            },
            || {
                get_calls.set(get_calls.get() + 1);
                Ok(reads.borrow_mut().remove(0).map(str::to_owned))
            },
            |fault| *fault == Fault::NoReply,
        );
        (result, set_calls.get(), get_calls.get())
    };
    assert_eq!(run(vec![Ok(())], vec![]), (Ok(Checked::Written), 1, 0));
    // The keyring finished the write after the client gave up.
    assert_eq!(
        run(vec![Err(Fault::NoReply)], vec![Some("new")]),
        (Ok(Checked::ReadBack), 1, 1)
    );
    // It did not: one more write.
    assert_eq!(
        run(vec![Err(Fault::NoReply), Ok(())], vec![Some("old")]),
        (Ok(Checked::Rewritten), 2, 1)
    );
    assert_eq!(
        run(
            vec![Err(Fault::NoReply), Err(Fault::NoReply)],
            vec![None, Some("new")]
        ),
        (Ok(Checked::Rewritten), 2, 2)
    );
    assert_eq!(
        run(
            vec![Err(Fault::NoReply), Err(Fault::NoReply)],
            vec![None, Some("old")]
        ),
        (Err(Fault::NoReply), 2, 2)
    );
    // Any other error fails at once, unread.
    assert_eq!(
        run(vec![Err(Fault::Denied)], vec![]),
        (Err(Fault::Denied), 1, 0)
    );
    assert_eq!(
        run(vec![Err(Fault::NoReply), Err(Fault::Denied)], vec![None]),
        (Err(Fault::Denied), 2, 1)
    );
}

#[test]
fn keyring_mode_uses_the_keyring() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let store = MemoryStore::available();
    let credentials = Credentials::with_store(&paths, &store, SecretsMode::Keyring);
    assert_eq!(credentials.save(&sample()).expect("save"), Storage::Keyring);
    assert!(!paths.credentials_file().exists());
    let (loaded, storage) = credentials.load().expect("load").expect("present");
    assert_eq!(storage, Storage::Keyring);
    assert_eq!(loaded.username(), "user@example.test");
    assert!(store.entries.borrow().contains_key("test:session"));
}

#[test]
fn keyring_mode_fails_instead_of_using_files() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let store = MemoryStore::default();
    let credentials = Credentials::with_store(&paths, &store, SecretsMode::Keyring);
    let error = credentials.save(&sample()).expect_err("save must fail");
    assert!(format!("{error:#}").contains("--allow-file-secrets"));
    assert!(!paths.credentials_file().exists());
    // A dismissed prompt is not "not logged in", and creates no cache key.
    assert!(credentials.load().is_err());
    assert!(credentials.cache_master_key().is_err());
    assert!(!paths.cache_key_file().exists());
}

#[test]
fn allow_mode_falls_back_and_migrates_later() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let unavailable = MemoryStore::default();
    let credentials = Credentials::with_store(&paths, &unavailable, SecretsMode::AllowFile);
    assert_eq!(credentials.save(&sample()).expect("save"), Storage::File);
    assert_eq!(mode(&paths.credentials_file()), 0o600);
    assert_eq!(mode(&paths.data_dir), 0o700);
    assert_eq!(storage_of(&credentials), Some(Storage::File));

    // A later run without a flag moves the file into the keyring.
    let available = MemoryStore::available();
    let migrated = Credentials::with_store(&paths, &available, SecretsMode::Keyring);
    assert_eq!(storage_of(&migrated), Some(Storage::Keyring));
    assert!(!paths.credentials_file().exists());
}

#[test]
fn keyring_mode_with_a_file_and_no_keyring_fails() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let available = MemoryStore::available();
    let forced = Credentials::with_store(&paths, &available, SecretsMode::ForceFile);
    forced.save(&sample()).expect("save");
    let unavailable = MemoryStore::default();
    let credentials = Credentials::with_store(&paths, &unavailable, SecretsMode::Keyring);
    assert!(credentials.load().is_err());
    assert!(paths.credentials_file().exists());
}

#[test]
fn force_mode_never_calls_the_keyring() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let store = MemoryStore::available();
    let credentials = Credentials::with_store(&paths, &store, SecretsMode::ForceFile);
    assert_eq!(credentials.save(&sample()).expect("save"), Storage::File);
    assert_eq!(storage_of(&credentials), Some(Storage::File));
    let key = credentials.cache_master_key().expect("cache key");
    assert_eq!(credentials.cache_master_key().expect("cache key"), key);
    credentials.remove().expect("remove");
    assert!(credentials.load().expect("load").is_none());
    assert_eq!(store.calls.get(), 0);
}

#[test]
fn the_file_is_newer_than_the_keyring() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let store = MemoryStore::available();
    Credentials::with_store(&paths, &store, SecretsMode::Keyring)
        .save(&sample_for("old@example.test"))
        .expect("save");
    Credentials::with_store(&paths, &store, SecretsMode::ForceFile)
        .save(&sample_for("new@example.test"))
        .expect("save");
    let (loaded, storage) = Credentials::with_store(&paths, &store, SecretsMode::Keyring)
        .load()
        .expect("load")
        .expect("present");
    assert_eq!(
        (loaded.username(), storage),
        ("new@example.test", Storage::Keyring)
    );
    assert!(!paths.credentials_file().exists());
    assert!(store.entries.borrow()["test:session"].contains("new@example.test"));
}

#[test]
fn files_stay_while_another_daemon_runs() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let store = MemoryStore::available();
    Credentials::with_store(&paths, &store, SecretsMode::ForceFile)
        .save(&sample())
        .expect("save");
    let credentials = Credentials::with_store(&paths, &store, SecretsMode::Keyring).read_only();
    assert_eq!(storage_of(&credentials), Some(Storage::File));
    assert!(paths.credentials_file().exists());
    assert_eq!(store.calls.get(), 0);
}

#[test]
fn a_new_cache_key_deletes_the_old_caches() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let block = paths.blocks_dir().join("00").join("block");
    std::fs::create_dir_all(block.parent().expect("parent")).expect("mkdir");
    std::fs::write(&block, b"sealed").expect("write");
    std::fs::create_dir_all(&paths.data_dir).expect("mkdir");
    std::fs::write(paths.sdk_secret_cache(), b"sealed").expect("write");
    let store = MemoryStore::available();
    let credentials = Credentials::with_store(&paths, &store, SecretsMode::Keyring);
    let key = credentials.cache_master_key().expect("create");
    assert!(!block.exists());
    assert!(!paths.sdk_secret_cache().exists());

    // An existing key keeps the caches.
    std::fs::write(paths.sdk_secret_cache(), b"sealed").expect("write");
    assert_eq!(credentials.cache_master_key().expect("read"), key);
    assert!(paths.sdk_secret_cache().exists());
}

/// Review finding 2 (D106): a daemon whose caches are open (the one that
/// waited for the keyring, or a sign-in through it) never makes a key, so
/// it never deletes the caches under its own mount.
#[test]
fn a_daemon_with_open_caches_never_makes_a_cache_key() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let block = paths.blocks_dir().join("00").join("block");
    std::fs::create_dir_all(block.parent().expect("parent")).expect("mkdir");
    std::fs::write(&block, b"sealed").expect("write");
    std::fs::create_dir_all(&paths.data_dir).expect("mkdir");
    std::fs::write(paths.sdk_key_store(), b"sealed").expect("write");
    let store = MemoryStore::available();
    for mode in [SecretsMode::Keyring, SecretsMode::AllowFile] {
        let credentials = Credentials::with_store(&paths, &store, mode).existing_cache_key_only();
        let error = credentials.cache_master_key().expect_err("no key");
        assert!(
            error.chain().any(|cause| cause.is::<NoCacheKey>()),
            "{error:#}"
        );
    }
    // Without caches either: the running mount has its index open.
    let fresh = tempfile::tempdir().expect("tempdir");
    let fresh_paths = super::tests::paths(fresh.path());
    let unavailable = MemoryStore::default();
    let error = Credentials::with_store(&fresh_paths, &unavailable, SecretsMode::AllowFile)
        .existing_cache_key_only()
        .cache_master_key()
        .expect_err("no key");
    assert!(unavailable_in(&error).is_some(), "{error:#}");
    assert!(!fresh_paths.cache_key_file().exists());
    assert!(block.exists(), "the blocks stay");
    assert!(paths.sdk_key_store().exists(), "sdk-keys.db stays");
    assert!(store.entries.borrow().is_empty(), "no key was stored");
    // Once the key is back it is read as usual.
    let key = Credentials::with_store(&paths, &store, SecretsMode::Keyring)
        .cache_master_key()
        .expect("create");
    let credentials =
        Credentials::with_store(&paths, &store, SecretsMode::Keyring).existing_cache_key_only();
    assert_eq!(credentials.cache_master_key().expect("read"), key);
}

#[test]
fn an_unavailable_keyring_is_not_a_missing_cache_key() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fresh = tempfile::tempdir().expect("tempdir");
    let fresh_paths = paths(fresh.path());
    let paths = paths(dir.path());
    let store = MemoryStore::available();
    let key = Credentials::with_store(&paths, &store, SecretsMode::Keyring)
        .cache_master_key()
        .expect("create");
    std::fs::create_dir_all(&paths.data_dir).expect("mkdir");
    std::fs::write(paths.sdk_secret_cache(), b"sealed").expect("write");

    // Allow mode with the keyring down: the key may be there, so neither a
    // new key nor deleted caches.
    let unavailable = MemoryStore::default();
    let credentials = Credentials::with_store(&paths, &unavailable, SecretsMode::AllowFile);
    assert!(credentials.cache_master_key().is_err());
    assert!(paths.sdk_secret_cache().exists());
    assert!(!paths.cache_key_file().exists());
    let back = Credentials::with_store(&paths, &store, SecretsMode::Keyring);
    assert_eq!(back.cache_master_key().expect("read"), key);

    // Without caches there is nothing to lose: the key goes to a file.
    let credentials = Credentials::with_store(&fresh_paths, &unavailable, SecretsMode::AllowFile);
    credentials.cache_master_key().expect("create");
    assert!(fresh_paths.cache_key_file().exists());
}

#[test]
fn remove_reports_keyring_entries_it_could_not_delete() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let store = MemoryStore::default();
    Credentials::with_store(&paths, &store, SecretsMode::AllowFile)
        .save(&sample())
        .expect("save");
    let credentials = Credentials::with_store(&paths, &store, SecretsMode::AllowFile);
    assert!(credentials.remove().is_err());
    assert!(!paths.credentials_file().exists());
    assert!(credentials.load().expect("load").is_none());
}

#[test]
fn corrupt_session_is_an_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    write_private_file(&paths.credentials_file(), b"{not json").expect("write");
    let store = MemoryStore::default();
    let credentials = Credentials::with_store(&paths, &store, SecretsMode::ForceFile);
    assert!(credentials.load().is_err());
}

#[test]
fn cache_key_is_stable_per_profile() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths(dir.path());
    let store = MemoryStore::default();
    let credentials = Credentials::with_store(&paths, &store, SecretsMode::ForceFile);
    let first = credentials.cache_master_key().expect("create");
    assert_eq!(first.len(), 32);
    assert_eq!(mode(&paths.cache_key_file()), 0o600);
    assert_eq!(credentials.cache_master_key().expect("read"), first);
    assert_eq!(decode_key(&encode_key(&first)).expect("decode"), first);
    assert!(decode_key("zz").is_err());
}

/// Keyring tests against a real Secret Service (D024, D029), driven by
/// `scripts/repro/keyring-d024.sh` inside a private D-Bus session.
/// Environment: `PDMOUNT_REPRO_DIR` (profile directory),
/// `PDMOUNT_REPRO_MODE` (`keyring`, `allow` or `force`), optionally
/// `PDMOUNT_REPRO_PROFILE` (default `test`) and, for `save`,
/// `PDMOUNT_REPRO_USER`. Results are printed as `REPRO key=value` lines.
mod repro_d024 {
    use super::*;
    use std::time::Instant;

    fn repro_paths() -> ProfilePaths {
        let dir = std::env::var_os("PDMOUNT_REPRO_DIR").expect("PDMOUNT_REPRO_DIR is not set");
        let _ = tracing_subscriber::fmt()
            .with_writer(std::io::stderr)
            .with_ansi(false)
            .try_init();
        set_mode(match std::env::var("PDMOUNT_REPRO_MODE").as_deref() {
            Ok("allow") => SecretsMode::AllowFile,
            Ok("force") => SecretsMode::ForceFile,
            _ => SecretsMode::Keyring,
        });
        let mut paths = paths(Path::new(&dir));
        // The keyring entries are named after the profile (`<profile>:session`).
        if let Ok(profile) = std::env::var("PDMOUNT_REPRO_PROFILE") {
            paths.profile = profile.parse().expect("profile");
        }
        paths
    }

    fn report<T: std::fmt::Display>(
        name: &str,
        start: Instant,
        result: anyhow::Result<T>,
        paths: &ProfilePaths,
    ) {
        let outcome = match result {
            Ok(value) => value.to_string(),
            Err(error) => format!("error({error:#})"),
        };
        println!(
            "REPRO {name}={outcome} elapsed_s={} session_file={} key_file={}",
            start.elapsed().as_secs(),
            paths.credentials_file().exists(),
            paths.cache_key_file().exists()
        );
    }

    /// The keyring crate alone, without PdMount's timeout.
    #[test]
    #[ignore = "needs the D024 harness"]
    fn raw_set_password() {
        let start = Instant::now();
        let result = keyring::Entry::new("pdmount-repro", "raw")
            .and_then(|entry| entry.set_password("throwaway"));
        println!(
            "REPRO raw_result={:?} elapsed_s={}",
            result.map_err(|e| e.to_string()),
            start.elapsed().as_secs()
        );
    }

    #[test]
    #[ignore = "needs the D024 harness"]
    fn save() {
        let paths = repro_paths();
        let user =
            std::env::var("PDMOUNT_REPRO_USER").unwrap_or_else(|_| "user@example.test".into());
        let start = Instant::now();
        let result = Credentials::new(&paths).save(&sample_for(&user));
        report("save", start, result, &paths);
    }

    #[test]
    #[ignore = "needs the D024 harness"]
    fn load() {
        let paths = repro_paths();
        let start = Instant::now();
        let result = Credentials::new(&paths).load().map(|loaded| {
            loaded.map_or_else(
                || "none".to_owned(),
                |(stored, storage)| format!("{}@{storage}", stored.username()),
            )
        });
        report("load", start, result, &paths);
    }

    /// Prints the first bytes of the (throwaway) cache key, to show
    /// whether repeated runs see the same key.
    #[test]
    #[ignore = "needs the D024 harness"]
    fn cache_key() {
        let paths = repro_paths();
        let start = Instant::now();
        let result = Credentials::new(&paths)
            .cache_master_key()
            .map(|key| encode_key(&key[..4]));
        report("cache_key", start, result, &paths);
    }

    /// D102: this process runs on a bus without a Secret Service, the
    /// keyring is on `PDMOUNT_REPRO_ATTACH`'s bus, reached through the
    /// helper (`PDMOUNT_BIN`). Saves, reads, probes and removes there.
    #[test]
    #[ignore = "needs the D024 harness"]
    fn attached() {
        let paths = repro_paths();
        let bus = std::env::var("PDMOUNT_REPRO_ATTACH").expect("PDMOUNT_REPRO_ATTACH");
        let binary = std::env::var_os("PDMOUNT_BIN").expect("PDMOUNT_BIN");
        let _ = TEST_HELPER.set(binary.into());
        let start = Instant::now();
        let direct = keyring_state();
        println!("REPRO direct_state={direct:?}");
        crate::session::bus::set_attached(Some(bus));
        let user = std::env::var("PDMOUNT_REPRO_USER").unwrap_or_else(|_| "h1@example.test".into());
        let credentials = Credentials::new(&paths);
        let result = (|| {
            let state = keyring_state();
            let storage = credentials.save(&sample_for(&user))?;
            let loaded = credentials
                .load()?
                .map(|(stored, storage)| format!("{}@{storage}", stored.username()));
            credentials.remove()?;
            let after = credentials.load()?.is_none();
            anyhow::Ok(format!(
                "state:{state:?},saved:{storage},loaded:{},removed:{after}",
                loaded.unwrap_or_else(|| "none".into())
            ))
        })();
        report("attached", start, result, &paths);
    }

    #[test]
    #[ignore = "needs the D024 harness"]
    fn remove() {
        let paths = repro_paths();
        let start = Instant::now();
        let result = Credentials::new(&paths)
            .remove()
            .map(|()| "ok")
            .map_err(anyhow::Error::from);
        report("remove", start, result, &paths);
    }
}
