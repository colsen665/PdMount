use super::*;

#[test]
fn an_unavailable_keyring_fails_only_without_a_flag() {
    let unavailable = KeyringState::Unavailable("no session bus".into());
    let level = |mode, state: &KeyringState| classify_keyring(mode, state, None, None).level;
    assert_eq!(level(SecretsMode::Keyring, &unavailable), Level::Fail);
    assert_eq!(level(SecretsMode::AllowFile, &unavailable), Level::Warn);
    assert_eq!(
        level(SecretsMode::Keyring, &KeyringState::Locked),
        Level::Warn
    );
    assert_eq!(
        level(SecretsMode::Keyring, &KeyringState::Unlocked),
        Level::Ok
    );
    assert_eq!(check_keyring(SecretsMode::ForceFile).0.level, Level::Ok);
}

#[test]
fn the_notifications_line_names_the_server_state() {
    use crate::session::bus::{NameState, OwnState};
    let state = |state| OwnState::State {
        address: "unix:path=/x".into(),
        state,
    };
    for (own, level) in [
        (state(NameState::Owned), Level::Ok),
        (state(NameState::Activatable), Level::Ok),
        (state(NameState::Absent), Level::Warn),
        (OwnState::NoBus, Level::Warn),
        (OwnState::Unreachable("gone".into()), Level::Warn),
    ] {
        let check = classify_notifications(&own);
        assert_eq!(check.level, level, "{own:?}");
        assert!(!check.detail.contains("notify-send"));
    }
}

#[test]
fn fuse_conf_option_must_be_uncommented() {
    assert!(fuse_conf_allows_other("user_allow_other\n"));
    assert!(fuse_conf_allows_other(
        "# comment\n  user_allow_other  # why\n"
    ));
    assert!(!fuse_conf_allows_other("#user_allow_other\n"));
    assert!(!fuse_conf_allows_other(
        "# user_allow_other - explanation\n"
    ));
    assert!(!fuse_conf_allows_other(""));
}

#[test]
fn fusermount_must_be_setuid_root() {
    let path = Path::new("/usr/bin/fusermount3");
    assert_eq!(
        classify_fusermount(Some(path), 0o104755, 0).level,
        Level::Ok
    );
    assert_eq!(
        classify_fusermount(Some(path), 0o100755, 0).level,
        Level::Fail
    );
    assert_eq!(
        classify_fusermount(Some(path), 0o104755, 1000).level,
        Level::Fail
    );
    assert_eq!(classify_fusermount(None, 0, 0).level, Level::Fail);
}

#[test]
fn missing_fuse_device_fails() {
    assert_eq!(
        check_fuse_device(Path::new("/nonexistent/fuse")).level,
        Level::Fail
    );
    assert_eq!(
        check_fuse_device(Path::new("/etc/hostname")).level,
        Level::Fail
    );
}

#[test]
fn low_space_and_clock_skew_warn() {
    let dir = Path::new("/x");
    assert_eq!(
        classify_free_space("data space", dir, 10 << 30).level,
        Level::Ok
    );
    assert_eq!(
        classify_free_space("data space", dir, 100 << 20).level,
        Level::Warn
    );
    assert_eq!(
        classify_clock_skew(chrono::TimeDelta::seconds(5)).level,
        Level::Ok
    );
    assert_eq!(
        classify_clock_skew(chrono::TimeDelta::seconds(-300)).level,
        Level::Warn
    );
}

/// D133: the clock line names the SDK's server time offset, the mount's when
/// a daemon runs, and warns when the mount's is more than a minute from what
/// this check measured.
#[test]
fn the_clock_line_shows_the_server_time_offset() {
    let skew = chrono::TimeDelta::seconds;
    let line = |skew, offset| {
        let check = classify_clock(skew, offset);
        (check.level, check.detail)
    };
    assert_eq!(
        line(skew(-3), SdkOffset::Mount(Some(3))),
        (
            Level::Ok,
            "3 s difference to the Proton API; the mount's server time offset +3 s".into()
        )
    );
    assert_eq!(
        line(skew(2), SdkOffset::Mount(None)),
        (
            Level::Ok,
            "2 s difference to the Proton API; the mount has adopted no server time offset \
                 (device clock)"
                .into()
        )
    );
    assert_eq!(
        line(skew(7_200), SdkOffset::Check(Some(-7_200))),
        (
            Level::Warn,
            "7200 s difference to the Proton API; sync the system clock; server time offset \
                 -7200 s"
                .into()
        )
    );
    assert_eq!(
        line(skew(-100_000), SdkOffset::Check(None)),
        (
            Level::Warn,
            "100000 s difference to the Proton API; sync the system clock; a server time \
                 offset this large is refused (device clock)"
                .into()
        )
    );
    // The mount holds an offset ten minutes off what this check sees.
    assert_eq!(
        line(skew(-1), SdkOffset::Mount(Some(601))),
        (
            Level::Warn,
            "1 s difference to the Proton API; the mount's server time offset +601 s, +1 s by \
                 this check"
                .into()
        )
    );
    assert_eq!(line(skew(-1), SdkOffset::Mount(Some(61))).0, Level::Ok);
    assert_eq!(line(skew(-1), SdkOffset::Mount(Some(62))).0, Level::Warn);
}

/// An older daemon's `status` reply has no offset.
#[test]
fn a_status_reply_without_an_offset_reads_as_none() {
    let reply: crate::control::StatusReply = serde_json::from_value(serde_json::json!({
        "pid": 1, "mountpoint": "/m", "queue_pending": 0, "queue_parked": 0,
        "queue_oldest_secs": null, "events_last_poll_secs": null, "events_refreshing": false,
        "read_only": false, "conflicts": 0, "connectivity": "online", "connectivity_since": 0,
        "sign_in_url": null, "sign_in_code": null, "sign_in_error": null, "username": "u",
        "credentials": "c", "quota_used": null, "quota_max": null, "inodes": 1,
        "cache_bytes": 0, "cache_blocks": 0, "pinned": null,
    }))
    .expect("an older reply decodes");
    assert_eq!(reply.server_time_offset, None);
}

#[test]
fn existing_ancestor_walks_up() {
    assert_eq!(
        existing_ancestor(Path::new("/nonexistent/a/b")),
        Path::new("/")
    );
    assert_eq!(existing_ancestor(Path::new("/etc")), Path::new("/etc"));
}

/// Profile paths and a home under `root`.
fn profile_in(root: &Path, profile: &str) -> ProfilePaths {
    ProfilePaths::new(
        profile.parse().expect("profile"),
        &pdmount_core::paths::BaseDirs {
            config: root.join("config"),
            data: root.join("data"),
            cache: root.join("cache"),
            state: root.join("state"),
            runtime: Some(root.join("run")),
        },
    )
}

fn write_config(paths: &ProfilePaths, profile: &str, text: &str) {
    std::fs::create_dir_all(&paths.config_dir).expect("mkdir");
    std::fs::write(paths.config_dir.join(format!("{profile}.toml")), text).expect("write");
}

fn load(paths: &ProfilePaths) -> Config {
    Config::load(&paths.config_file()).expect("config")
}

/// V-6 (D127): a profile with a data directory but no config uses the
/// default mountpoint, as does one whose config sets none; a root's
/// mountpoint counts too. Unreadable configs and other names are skipped.
#[test]
fn profiles_on_one_mountpoint_are_found() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("home");
    let work = profile_in(dir.path(), "work");
    let default = profile_in(dir.path(), "default");
    std::fs::create_dir_all(&default.data_dir).expect("data dir");
    std::fs::create_dir_all(dir.path().join("data/pdmount/Not A Profile")).expect("mkdir");
    write_config(&work, "work", "[cache]\nmax_bytes = \"1GiB\"\n");
    write_config(&work, "other", "mountpoint = \"~/Other\"\n");
    write_config(&work, "broken", "mountpoint = [\n");
    let sharing = profiles_sharing_a_mountpoint(&work, &load(&work), &home);
    assert_eq!(sharing, [("default".into(), home.join("ProtonDrive"))]);
    let text = sharing_text(&sharing);
    assert!(text.starts_with("profile default also uses "), "{text}");
    assert!(
        text.contains("give each profile its own `mountpoint`"),
        "{text}"
    );

    let other = profile_in(dir.path(), "other");
    assert!(profiles_sharing_a_mountpoint(&other, &load(&other), &home).is_empty());
    // A root of `other` at work's mountpoint.
    write_config(
        &work,
        "other",
        "mountpoint = \"~/Other\"\n[[roots]]\nkind = \"shared\"\nmountpoint = \"~/ProtonDrive\"\n",
    );
    let sharing = profiles_sharing_a_mountpoint(&work, &load(&work), &home);
    assert_eq!(sharing.len(), 2, "{sharing:?}");
    assert_eq!(sharing[1], ("other".into(), home.join("ProtonDrive")));
    let check = mountpoint_check(&work, &load(&work), &home);
    assert_eq!(check.level, Level::Warn, "{check}");
    let alone = profile_in(dir.path(), "alone");
    write_config(&alone, "alone", "mountpoint = \"~/Alone\"\n");
    assert_eq!(
        mountpoint_check(&alone, &load(&alone), &home).level,
        Level::Ok
    );
}

#[test]
fn a_root_mountpoint_must_be_a_usable_directory() {
    let dir = tempfile::tempdir().expect("tempdir");
    let check = |path: &Path, others: &[&Path]| root_check("work", "shared", path, others, None);
    let empty = dir.path().join("empty");
    std::fs::create_dir(&empty).expect("mkdir");
    let line = check(&empty, &[]);
    assert_eq!(line.level, Level::Ok, "{line}");
    assert!(line.to_string().starts_with(&format!(
        "[ok  ] root         shared at {}: empty directory",
        empty.display()
    )));
    let missing = dir.path().join("a/b");
    assert_eq!(check(&missing, &[]).level, Level::Ok);
    assert!(check(&missing, &[]).detail.contains("created at the mount"));
    let file = dir.path().join("file");
    std::fs::write(&file, "x").expect("write");
    assert_eq!(check(&file, &[]).level, Level::Fail);
    assert_eq!(check(&file.join("below"), &[]).level, Level::Fail);
    let full = dir.path().join("full");
    std::fs::create_dir(&full).expect("mkdir");
    std::fs::write(full.join("x"), "x").expect("write");
    assert_eq!(check(&full, &[]).level, Level::Warn);
    // Overlapping My Files' mountpoint or another root's, either way.
    let line = check(&empty, &[dir.path()]);
    assert_eq!(line.level, Level::Fail, "{line}");
    assert!(line.detail.contains("overlaps"), "{line}");
    assert_eq!(check(dir.path(), &[&empty]).level, Level::Fail);
    assert_eq!(check(&empty, &[&full]).level, Level::Ok);
}

#[test]
fn the_thumbnail_folder_must_be_writable_and_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("tempdir");
    let mountpoint = dir.path().join("photos");
    let thumbnails = dir.path().join("thumbnails");
    let check = || root_check("work", "photos", &mountpoint, &[], Some(&thumbnails));
    let chmod = |path: &Path, mode: u32| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("chmod");
    };
    // Missing: made at the first thumbnail.
    assert_eq!(check().level, Level::Ok, "{}", check());
    std::fs::create_dir(&thumbnails).expect("mkdir");
    chmod(&thumbnails, 0o700);
    let line = check();
    assert_eq!(line.level, Level::Ok, "{line}");
    assert!(line.detail.contains("writable and private"), "{line}");
    chmod(&thumbnails, 0o755);
    let line = check();
    assert_eq!(line.level, Level::Warn, "{line}");
    assert!(line.detail.contains("(755)"), "{line}");
    chmod(&thumbnails, 0o700);
    let large = thumbnails.join("large");
    std::fs::create_dir(&large).expect("mkdir");
    chmod(&large, 0o750);
    let line = check();
    assert_eq!(line.level, Level::Warn, "{line}");
    assert!(
        line.detail.contains(&format!("{} (750)", large.display())),
        "{line}"
    );
    chmod(&large, 0o700);
    chmod(&thumbnails, 0o500);
    let line = check();
    assert_eq!(line.level, Level::Warn, "{line}");
    assert!(line.detail.contains("not writable"), "{line}");
    chmod(&thumbnails, 0o700);
}

/// One line per root, none without roots; the thumbnail folder only for
/// a Photos root with `photos.thumbnail_cache` on.
#[test]
fn doctor_has_a_line_per_root() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("home");
    let paths = profile_in(dir.path(), "work");
    write_config(&paths, "work", "mountpoint = \"~/Drive\"\n");
    assert!(root_checks(&paths, &load(&paths), &home).is_empty());
    write_config(
        &paths,
        "work",
        "mountpoint = \"~/Drive\"\n\
             [[roots]]\nkind = \"shared\"\nmountpoint = \"~/Shared\"\n\
             [[roots]]\nkind = \"photos\"\nmountpoint = \"~/Drive/Photos\"\n",
    );
    let lines = root_checks(&paths, &load(&paths), &home);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0].level, Level::Ok, "{}", lines[0]);
    assert!(!lines[0].detail.contains("thumbnails"), "{}", lines[0]);
    assert_eq!(lines[1].level, Level::Fail, "{}", lines[1]);
    assert!(lines[1].detail.contains("overlaps"), "{}", lines[1]);
    assert!(lines[1].detail.contains("thumbnails: "), "{}", lines[1]);
    write_config(
        &paths,
        "work",
        "[photos]\nthumbnail_cache = false\n\
             [[roots]]\nkind = \"photos\"\nmountpoint = \"~/Photos\"\n",
    );
    let lines = root_checks(&paths, &load(&paths), &home);
    assert!(!lines[0].detail.contains("thumbnails"), "{}", lines[0]);
}

#[test]
fn checks_render_with_their_level() {
    let check = Check::new("login", Level::Warn, "not logged in");
    assert_eq!(check.to_string(), "[WARN] login        not logged in");
}
