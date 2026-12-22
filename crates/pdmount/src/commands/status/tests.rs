use super::*;

fn report(session: SessionState) -> String {
    report_with(session, MountState::NotMounted)
}

fn report_with(session: SessionState, mount: MountState) -> String {
    StatusReport {
        mount,
        profile: "default".into(),
        session,
        device: DeviceIdentity {
            id: pdmount_core::device::Uuid::nil(),
            name: "laptop".into(),
        },
        mountpoint: "/home/u/ProtonDrive".into(),
        orphaned: Vec::new(),
    }
    .to_string()
}

/// `login` without a daemon (D108): a working session is kept, a missing
/// or rejected one leads to the sign-in, anything else is an error.
#[test]
fn login_check_keeps_a_working_session() {
    let active = SessionState::Active {
        username: "user@example.com".into(),
        storage: "stored in keyring".into(),
        quota: None,
        unsaved: None,
    };
    assert_eq!(
        LoginCheck::of(Ok(active)),
        LoginCheck::SignedIn {
            account: "user@example.com".into(),
            unsaved: None,
        }
    );
    assert_eq!(
        LoginCheck::of(Ok(SessionState::NotLoggedIn)),
        LoginCheck::SignIn
    );
    let rejected = SessionState::NeedsLogin {
        reason: "refresh token expired".into(),
        sign_in: None,
    };
    assert_eq!(LoginCheck::of(Ok(rejected)), LoginCheck::SignIn);
    let offline =
        anyhow::anyhow!("connection refused").context("cannot reach Proton to check the session");
    assert_eq!(
        LoginCheck::of(Err(offline)),
        LoginCheck::Failed("cannot reach Proton to check the session: connection refused".into())
    );
}

#[test]
fn mounted_report_shows_the_oldest_change_and_the_event_stream() {
    let text = report_with(
        SessionState::NotLoggedIn,
        MountState::Mounted {
            pid: 7,
            queue_pending: 2,
            queue_parked: 1,
            queue_oldest_secs: Some(180),
            events_last_poll_secs: Some(12),
            events_refreshing: true,
            read_only: true,
            conflicts: 0,
            signatures: (0, 0),
            inodes: 1,
            cache_bytes: 0,
            cache_blocks: 0,
            cache_profile: None,
            pinned: None,
            connectivity: Connectivity::Online,
            connectivity_since: 0,
            incoming: Vec::new(),
            incoming_not_read: 0,
            desktop_bus: None,
            roots: Vec::new(),
        },
    );
    assert!(
        text.contains("Queue:      2 pending (oldest 3m), 1 parked"),
        "{text}"
    );
    assert!(
        text.contains("Events:     last poll 12 s ago, refreshing"),
        "{text}"
    );
    assert!(text.contains("(daemon pid 7, read-only)"), "{text}");
    assert!(!text.contains("Incoming:"), "{text}");
}

#[test]
fn mounted_report_shows_each_incoming_marker() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    let marker = |device: &str, entries| IncomingMarker {
        device_id: "0b5f6c1e-6a7d-4c2b-9f1e-2a3b4c5d6e7f".into(),
        device: Some(device.into()),
        time: now - 120,
        entries,
        bytes: 2048,
    };
    let text = report_with(
        SessionState::NotLoggedIn,
        MountState::Mounted {
            pid: 7,
            queue_pending: 0,
            queue_parked: 0,
            queue_oldest_secs: None,
            events_last_poll_secs: None,
            events_refreshing: false,
            read_only: false,
            conflicts: 0,
            signatures: (0, 0),
            inodes: 1,
            cache_bytes: 0,
            cache_blocks: 0,
            cache_profile: None,
            pinned: None,
            connectivity: Connectivity::Online,
            connectivity_since: 0,
            incoming: vec![marker("desk", 3), marker("tablet", 1)],
            incoming_not_read: 0,
            desktop_bus: None,
            roots: Vec::new(),
        },
    );
    let lines: Vec<&str> = text
        .lines()
        .skip_while(|line| !line.starts_with("Incoming:"))
        .take(2)
        .collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(
        lines[0].starts_with("Incoming:   desk: 3 changes (2.0 KiB), since "),
        "{text}"
    );
    assert!(lines[0].ends_with("(2m ago)"), "{text}");
    assert!(
        lines[1].starts_with("            tablet: 1 change (2.0 KiB), since "),
        "{text}"
    );
}

#[test]
fn active_report_shows_account_and_quota() {
    let text = report(SessionState::Active {
        username: "user@proton.me".into(),
        storage: "stored in keyring".into(),
        quota: Some(StorageInfo {
            used: 3 << 30,
            max: 500 << 30,
        }),
        unsaved: None,
    });
    assert!(text.contains("Account:    user@proton.me"));
    assert!(text.contains("Storage:    3.0 GiB used of 500.0 GiB (0.6 %)"));
    assert!(text.contains("Session:    active (stored in keyring)"));
    assert!(text.contains("Device:     laptop"));
    assert!(!text.contains("Tokens:"));
}

/// D106 amended: tokens the keyring did not take are shown.
#[test]
fn unsaved_tokens_are_shown() {
    let text = report(SessionState::Active {
        username: "user@proton.me".into(),
        storage: "stored in keyring".into(),
        quota: None,
        unsaved: Some("no reply".into()),
    });
    assert!(
        text.contains("Session:    active (stored in keyring)\nTokens:     not yet saved to the keyring (no reply)\n"),
        "{text}"
    );
}

#[test]
fn mount_states_are_reported() {
    let active = || SessionState::Active {
        username: "u".into(),
        storage: "stored in file".into(),
        quota: None,
        unsaved: None,
    };
    assert!(report(active()).contains("Mount:      not mounted"));
    assert!(report(active()).contains("Storage:    not fetched yet"));
    assert!(report_with(active(), MountState::Stale).contains("unmount --force"));
    let foreign = report_with(active(), MountState::Foreign(Some("work".into())));
    assert!(
        foreign.contains("Mount:      not mounted; another PdMount mount (profile work)"),
        "{foreign}"
    );
    let mounted = report_with(
        active(),
        MountState::Mounted {
            pid: 42,
            queue_pending: 2,
            queue_parked: 0,
            queue_oldest_secs: None,
            events_last_poll_secs: None,
            events_refreshing: false,
            read_only: false,
            conflicts: 0,
            signatures: (0, 0),
            inodes: 7,
            cache_bytes: 1 << 20,
            cache_blocks: 3,
            cache_profile: None,
            pinned: None,
            connectivity: Connectivity::Online,
            connectivity_since: 0,
            incoming: Vec::new(),
            incoming_not_read: 0,
            desktop_bus: None,
            roots: Vec::new(),
        },
    );
    assert!(mounted.contains("mounted (daemon pid 42)"));
    assert!(mounted.contains("Queue:      2 pending, 0 parked"));
    assert!(!mounted.contains("Conflicts:"));
    let conflicted = report_with(
        active(),
        MountState::Mounted {
            pid: 42,
            queue_pending: 0,
            queue_parked: 0,
            queue_oldest_secs: None,
            events_last_poll_secs: None,
            events_refreshing: false,
            read_only: false,
            conflicts: 3,
            signatures: (2, 1),
            inodes: 7,
            cache_bytes: 0,
            cache_blocks: 0,
            cache_profile: None,
            pinned: None,
            connectivity: Connectivity::Online,
            connectivity_since: 0,
            incoming: Vec::new(),
            incoming_not_read: 0,
            desktop_bus: None,
            roots: Vec::new(),
        },
    );
    assert!(conflicted.contains("Conflicts:  3 open (pdmount conflicts list)"));
    assert!(conflicted.contains("Signatures: 2 unverified, 1 refused (pdmount signatures list)"));
    assert!(!mounted.contains("Signatures:"));
    assert!(mounted.contains("Cache:      1.0 MiB in 3 blocks"));
    assert!(!mounted.contains("Cache cap:"));
}

#[test]
fn the_profile_cache_and_each_tree_are_shown_with_further_trees() {
    let profile = control::CacheProfileReply {
        bytes: 3 << 20,
        max_bytes: 10 << 30,
        trees: 2,
    };
    assert_eq!(
        cache_profile_line(&profile),
        "Cache cap:  3.0 MiB of 10.0 GiB for 2 trees together (My Files keeps at least 5.0 GiB)"
    );
    let lines = root_lines(&[control::RootReply {
        mountpoint: "/m".into(),
        kind: "test".into(),
        state: "mounted".into(),
        read_only: false,
        trees: vec![control::TreeReply {
            name: "work".into(),
            writable: true,
            pending: 0,
            parked: 0,
            events_last_poll_secs: Some(3),
            error: None,
            cache_bytes: 2 << 20,
            role: None,
            poll_interval_secs: None,
            detail: None,
            incoming: Vec::new(),
            incoming_not_read: 0,
            note: None,
            signatures_found: 0,
            signatures_refused: 0,
        }],
    }]);
    assert_eq!(
        lines[1],
        "  work: writable, 0 pending, 0 parked, last poll 3 s ago, cache 2.0 MiB"
    );
    let lines = root_lines(&[control::RootReply {
        mountpoint: "/s".into(),
        kind: "shared".into(),
        state: "mounted".into(),
        read_only: false,
        trees: vec![control::TreeReply {
            name: "Team (alice)".into(),
            writable: false,
            pending: 0,
            parked: 0,
            events_last_poll_secs: Some(3),
            error: None,
            cache_bytes: 0,
            role: Some("viewer".into()),
            poll_interval_secs: Some(600),
            detail: None,
            incoming: Vec::new(),
            incoming_not_read: 0,
            note: None,
            signatures_found: 0,
            signatures_refused: 0,
        }],
    }]);
    assert_eq!(
        lines[1],
        "  Team (alice): read-only (viewer), 0 pending, 0 parked, last poll 3 s ago, every 600 s, cache 0 B"
    );
    // A tree that lost write access, with another device's marker (D114).
    let lines = root_lines(&[control::RootReply {
        mountpoint: "/s".into(),
        kind: "shared".into(),
        state: "mounted".into(),
        read_only: false,
        trees: vec![control::TreeReply {
            name: "Team".into(),
            writable: false,
            pending: 0,
            parked: 2,
            events_last_poll_secs: Some(3),
            error: None,
            cache_bytes: 0,
            role: Some("editor".into()),
            poll_interval_secs: Some(30),
            incoming: vec![IncomingMarker {
                device_id: "0b5f6c1e-6a7d-4c2b-9f1e-2a3b4c5d6e7f".into(),
                device: None,
                time: 1_800_000_000,
                entries: 3,
                bytes: 2048,
            }],
            incoming_not_read: 7,
            note: Some("the server refused a change".into()),
            signatures_found: 0,
            signatures_refused: 0,
            detail: None,
        }],
    }]);
    assert_eq!(
        lines[1],
        "  Team: read-only (editor), 0 pending, 2 parked, last poll 3 s ago, every 30 s, cache 0 B"
    );
    assert_eq!(lines[2], "    the server refused a change");
    assert!(
        lines[3].starts_with("    Incoming: device 0b5f6c1e: 3 changes (2.0 KiB), since "),
        "{}",
        lines[3]
    );
    // The markers the engine's cap left out (D126).
    assert_eq!(lines[4], "    Incoming: +7 more");
    assert_eq!(lines.len(), 5, "{lines:?}");
}

/// Names from other users never put control characters (terminal
/// escapes) into `status` (D070).
#[test]
fn share_names_and_errors_are_printed_without_control_characters() {
    let tree = |name: &str, error: Option<&str>| control::TreeReply {
        name: name.into(),
        writable: false,
        pending: 0,
        parked: 0,
        events_last_poll_secs: None,
        error: error.map(str::to_owned),
        cache_bytes: 0,
        role: Some("viewer".into()),
        poll_interval_secs: None,
        detail: None,
        incoming: Vec::new(),
        incoming_not_read: 0,
        note: None,
        signatures_found: 0,
        signatures_refused: 0,
    };
    let lines = root_lines(&[control::RootReply {
        mountpoint: "/s".into(),
        kind: "shared".into(),
        state: "failed: share \u{1b}]0;x\u{7}".into(),
        read_only: false,
        trees: vec![
            tree("Team\u{1b}[2J", None),
            tree("Other", Some("cannot open \u{1b}[31mRed\u{1b}[0m\nline")),
        ],
    }]);
    assert!(
        lines.iter().all(|line| !line.chars().any(char::is_control)),
        "{lines:?}"
    );
    assert_eq!(lines[0], "Root:       /s (shared): failed: share ?]0;x?");
    assert!(
        lines[1].starts_with("  Team?[2J: read-only (viewer)"),
        "{}",
        lines[1]
    );
    assert_eq!(
        lines[2],
        "  Other: not opened: cannot open ?[31mRed?[0m?line"
    );

    use pdmount_core::engine::orphan::OrphanManifest;
    let dir = tempfile::tempdir().expect("tempdir");
    let export = dir.path().join("Team\u{1b}[2J (1)");
    std::fs::create_dir_all(&export).expect("dir");
    OrphanManifest::new("Team\u{1b}[2J", "the share was revoked", Vec::new())
        .write(&export)
        .expect("write");
    let lines = orphaned_lines(dir.path());
    assert!(
        lines[0].starts_with("0 changes of Team?[2J (the share"),
        "{}",
        lines[0]
    );
    assert!(!lines[0].chars().any(char::is_control), "{}", lines[0]);
}

#[test]
fn orphaned_changes_are_listed_from_their_manifests() {
    use pdmount_core::engine::orphan::{OrphanEntry, OrphanManifest};
    let dir = tempfile::tempdir().expect("tempdir");
    assert!(orphaned_lines(&dir.path().join("none")).is_empty());
    let entry = |path: &str, error: Option<&str>| OrphanEntry {
        path: path.into(),
        change: "upload".into(),
        file: None,
        error: error.map(str::to_owned),
    };
    let first = dir.path().join("Team (1)");
    std::fs::create_dir_all(&first).expect("dir");
    let mut manifest = OrphanManifest::new(
        "Team",
        "the share was revoked",
        vec![entry("/a", None), entry("/b", Some("gone"))],
    );
    manifest.time = 100;
    manifest.write(&first).expect("write");
    let second = dir.path().join("Docs (2)");
    std::fs::create_dir_all(&second).expect("dir");
    let mut manifest =
        OrphanManifest::new("Docs", "the share was revoked", vec![entry("/c", None)]);
    manifest.time = 200;
    manifest.write(&second).expect("write");
    // A directory without a manifest is not ours to report.
    std::fs::create_dir_all(dir.path().join("other")).expect("dir");
    let lines = orphaned_lines(dir.path());
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with("1 change of Docs (the share was revoked) in "),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].starts_with(
            "2 changes of Team (the share was revoked), 1 without their content (the raw state is in state/) in "
        ),
        "{}",
        lines[1]
    );
    let text = report_with_orphaned(lines);
    assert!(text.contains("\nOrphaned:   1 change of Docs"), "{text}");
}

fn report_with_orphaned(orphaned: Vec<String>) -> String {
    StatusReport {
        mount: MountState::NotMounted,
        profile: "default".into(),
        session: SessionState::NotLoggedIn,
        device: DeviceIdentity {
            id: pdmount_core::device::Uuid::nil(),
            name: "laptop".into(),
        },
        mountpoint: "/home/u/ProtonDrive".into(),
        orphaned,
    }
    .to_string()
}

#[test]
fn connection_line_follows_the_daemon() {
    let mounted = |connectivity| {
        report_with(
            SessionState::Active {
                username: "u".into(),
                storage: "stored in file".into(),
                quota: None,
                unsaved: None,
            },
            MountState::Mounted {
                pid: 1,
                queue_pending: 4,
                queue_parked: 0,
                queue_oldest_secs: None,
                events_last_poll_secs: None,
                events_refreshing: false,
                read_only: false,
                conflicts: 0,
                signatures: (0, 0),
                inodes: 1,
                cache_bytes: 0,
                cache_blocks: 0,
                cache_profile: None,
                pinned: None,
                connectivity,
                connectivity_since: 1_700_000_000,
                incoming: Vec::new(),
                incoming_not_read: 0,
                desktop_bus: None,
                roots: Vec::new(),
            },
        )
    };
    assert!(mounted(Connectivity::Online).contains("Connection: online\n"));
    let offline = mounted(Connectivity::Offline);
    assert!(offline.contains("Connection: offline since "));
    assert!(offline.contains("(4 pending)"));
    assert!(mounted(Connectivity::NeedsLogin).contains("Connection: needs login since "));
}

#[test]
fn locked_keyring_report_says_the_session_is_unknown() {
    let text = report(SessionState::KeyringLocked);
    assert!(
        text.contains("Session:    unknown (keyring locked; unlock it or run `pdmount login`)"),
        "{text}"
    );
    assert!(!SessionState::KeyringLocked.is_active());
}

#[test]
fn logged_out_report_tells_how_to_log_in() {
    assert!(report(SessionState::NotLoggedIn).contains("run `pdmount login`"));
    let waiting = report(SessionState::NeedsLogin {
        reason: "expired".into(),
        sign_in: Some(("https://account.proton.me/x".into(), "ABCD".into())),
    });
    assert!(waiting.contains("Session:    needs login"));
    assert!(waiting.contains("expired"));
    assert!(waiting.contains("Sign-in:    https://account.proton.me/x\nCode:       ABCD\n"));
    let idle = report(SessionState::NeedsLogin {
        reason: "expired".into(),
        sign_in: None,
    });
    assert!(!idle.contains("Sign-in:"));
}

#[test]
fn percent_handles_zero_quota() {
    assert_eq!(percent(1, 0), 0.0);
    assert_eq!(percent(1, 4), 25.0);
}
