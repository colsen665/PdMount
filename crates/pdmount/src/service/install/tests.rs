use super::*;
use pdmount_core::paths::BaseDirs;

/// D102 amended: the window managers that do not run XDG autostart get
/// the line for their configuration; other desktops get nothing.
#[test]
fn desktops_without_xdg_autostart_get_the_attach_line() {
    let binary = "/usr/bin/pdmount";
    let i3 = attach_hint("i3", "work", binary).expect("i3");
    assert!(
        i3.ends_with("\n    exec --no-startup-id /usr/bin/pdmount --profile work session attach"),
        "{i3}"
    );
    assert!(i3.contains("~/.config/i3/config"), "{i3}");
    let sway = attach_hint("sway", "work", binary).expect("sway");
    assert!(
        sway.ends_with("\n    exec /usr/bin/pdmount --profile work session attach"),
        "{sway}"
    );
    // A list, in any case.
    assert!(attach_hint("X-Generic:SWAY", "work", binary).is_some());
    let unset = attach_hint("", "work", binary).expect("no desktop named");
    assert!(unset.contains("exec --no-startup-id /usr/bin/pdmount --profile work session attach"));
    for desktop in ["XFCE", "KDE", "GNOME", "ubuntu:GNOME", "LXQt"] {
        assert_eq!(attach_hint(desktop, "work", binary), None, "{desktop}");
    }
    // The binary is quoted for the shell that runs the line.
    let spaced = attach_hint("i3", "work", "/opt/pd mount/pdmount").expect("i3");
    assert!(
        spaced.ends_with(
            "exec --no-startup-id '/opt/pd mount/pdmount' --profile work session attach"
        ),
        "{spaced}"
    );
}

fn sample<'a>() -> Settings<'a> {
    Settings {
        profile: "work",
        binary: "/usr/bin/pdmount",
        secrets_flag: Some("--force-file-secrets"),
        stop_timeout: 120,
        mountpoint: "/home/user/ProtonDrive",
        log: "/home/user/.local/state/pdmount/work.log",
        backend: None,
    }
}

/// A test build's service on a fake drive whose path has a space.
fn fake<'a>() -> Settings<'a> {
    Settings {
        backend: Some("/tmp/fake drive"),
        ..sample()
    }
}

fn paths_in(root: &Path, profile: &str) -> ProfilePaths {
    ProfilePaths::new(
        profile.parse().expect("profile"),
        &BaseDirs {
            config: root.join("config"),
            data: root.join("data"),
            cache: root.join("cache"),
            state: root.join("state"),
            runtime: Some(root.join("run")),
        },
    )
}

fn golden(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Set `UPDATE_GOLDEN=1` to rewrite the files after a deliberate change.
fn assert_golden(name: &str, actual: &str) {
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden")
            .join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, actual).expect("write");
        return;
    }
    assert_eq!(
        actual,
        golden(name),
        "{name} differs; UPDATE_GOLDEN=1 rewrites it"
    );
}

#[test]
fn the_openrc_files_match_their_golden_files() {
    assert_golden("openrc-pdmount", &openrc_script("/usr/bin/pdmount"));
    assert_golden("openrc-conf-work", &openrc_conf(&sample()));
    let plain = Settings {
        secrets_flag: None,
        ..sample()
    };
    assert_golden("openrc-conf-plain", &openrc_conf(&plain));
    assert_golden("openrc-conf-fake", &openrc_conf(&fake()));
}

/// The script and conf.d file must parse as POSIX shell, which is what
/// `openrc-run` sources them with.
#[test]
fn the_openrc_files_parse_as_shell() {
    let dir = tempfile::tempdir().expect("tempdir");
    for (name, text) in [
        ("script", openrc_script("/opt/my tools/pd")),
        ("conf", openrc_conf(&sample())),
        ("conf-fake", openrc_conf(&fake())),
    ] {
        let file = dir.path().join(name);
        std::fs::write(&file, text).expect("write");
        let status = std::process::Command::new("sh")
            .arg("-n")
            .arg(&file)
            .status()
            .expect("sh");
        assert!(status.success(), "sh -n {name}");
    }
}

/// `supervise-daemon.sh` expands `$command` and `$output_log` unquoted
/// inside `eval`: the words must come out as the original strings.
#[test]
fn eval_quoting_survives_the_assignment_and_the_eval() {
    let dir = tempfile::tempdir().expect("tempdir");
    for original in [
        "/usr/bin/pdmount",
        "/opt/my tools/pd",
        "/opt/it's/$HOME/`id`/pd;x",
        "/a\"b\\c d",
    ] {
        let file = dir.path().join("vars");
        std::fs::write(&file, format!("command={}\n", eval_quote(original))).expect("write");
        let output = std::process::Command::new("sh")
            .arg("-c")
            .arg(". \"$1\"; eval 'printf \"<%s>\"' $command")
            .arg("sh")
            .arg(&file)
            .output()
            .expect("sh");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            format!("<{original}>"),
            "{original}"
        );
    }
}

#[test]
fn the_openrc_script_uses_the_profile_conf_and_a_link() {
    let script = openrc_script("/usr/bin/pdmount");
    assert!(script.starts_with("#!/sbin/openrc-run\n"));
    // The command line never names a profile or a secrets flag of its own;
    // `-v` logs at INFO, as a background `mount` does.
    assert!(
        script.contains(
            "--profile $profile $pdmount_secrets -v mount $pdmount_mount_args --foreground"
        )
    );
    let conf = openrc_conf(&sample());
    assert!(conf.contains("retry=\"TERM/120/KILL/5\""));
    assert!(conf.contains("pdmount_secrets=--force-file-secrets"));
    assert_eq!(openrc_conf_stop_timeout(&conf), Some(120));
    assert_eq!(openrc_conf_stop_timeout("nothing"), None);
}

#[test]
fn the_stop_timeout_is_the_grace_plus_the_margin() {
    assert_eq!(stop_timeout(Duration::from_secs(90)), 120);
    assert_eq!(stop_timeout(Duration::from_secs(30)), 60);
    assert_eq!(stop_timeout(Duration::from_millis(1500)), 32);
}

#[test]
fn control_characters_are_refused() {
    assert!(plain("x", "/a/b").is_ok());
    assert!(plain("x", "/a\nb").is_err());
    assert!(plain("x", "/a\u{7f}").is_err());
}

#[test]
fn the_manager_is_detected_from_run() {
    let dir = tempfile::tempdir().expect("tempdir");
    assert_eq!(detect_in(dir.path()), None);
    std::fs::create_dir(dir.path().join("openrc")).expect("mkdir");
    assert_eq!(detect_in(dir.path()), Some(Manager::OpenRc));
    std::fs::create_dir_all(dir.path().join("systemd/system")).expect("mkdir");
    assert_eq!(detect_in(dir.path()), Some(Manager::Systemd));
}

#[test]
fn timespans_parse_like_systemd() {
    let secs = |text| parse_timespan(text).map(|d| d.as_secs());
    assert_eq!(secs("5"), Some(5));
    assert_eq!(secs("180s"), Some(180));
    assert_eq!(secs("2min"), Some(120));
    assert_eq!(secs("1h 30min"), Some(5400));
    assert_eq!(secs("90 sec"), Some(90));
    assert_eq!(parse_timespan("infinity"), Some(Duration::MAX));
    assert_eq!(secs(""), None);
    assert_eq!(secs("fast"), None);
    assert_eq!(secs("5 parsecs"), None);
}

#[test]
fn logind_configuration_is_layered() {
    let dir = tempfile::tempdir().expect("tempdir");
    let main = dir.path().join("logind.conf");
    let low = dir.path().join("lib.d");
    let high = dir.path().join("etc.d");
    for d in [&low, &high] {
        std::fs::create_dir(d).expect("mkdir");
    }
    // Nothing there: no verdict.
    assert_eq!(
        inhibit_delay_in(&[dir.path().join("none")], &[dir.path().join("none.d")]),
        None
    );
    // A main file without the key: the default.
    std::fs::write(
        &main,
        "[Login]\n#InhibitDelayMaxSec=5\nHandleLidSwitch=ignore\n",
    )
    .expect("write");
    let limit = || inhibit_delay_in(std::slice::from_ref(&main), &[low.clone(), high.clone()]);
    assert_eq!(limit(), Some(Duration::from_secs(5)));
    std::fs::write(&main, "[Login]\nInhibitDelayMaxSec=20\n").expect("write");
    assert_eq!(limit(), Some(Duration::from_secs(20)));
    // A drop-in beats the main file; by file name, the later one wins.
    std::fs::write(low.join("50-a.conf"), "[Login]\nInhibitDelayMaxSec=30\n").expect("write");
    assert_eq!(limit(), Some(Duration::from_secs(30)));
    std::fs::write(low.join("60-b.conf"), "[Login]\nInhibitDelayMaxSec=40s\n").expect("write");
    assert_eq!(limit(), Some(Duration::from_secs(40)));
    // The same name in a higher directory replaces the lower file.
    std::fs::write(high.join("60-b.conf"), "[Login]\nInhibitDelayMaxSec=2min\n").expect("write");
    assert_eq!(limit(), Some(Duration::from_secs(120)));
    // Other sections do not count; an empty value resets to the default.
    std::fs::write(high.join("60-b.conf"), "[Other]\nInhibitDelayMaxSec=9\n").expect("write");
    assert_eq!(limit(), Some(Duration::from_secs(30)));
    std::fs::write(high.join("70-c.conf"), "[Login]\nInhibitDelayMaxSec=\n").expect("write");
    assert_eq!(limit(), Some(Duration::from_secs(5)));
}

#[test]
fn doctor_judges_the_stop_timeout_and_the_logind_delay() {
    assert_eq!(stop_timeout_check(Some(120), 120).level, Level::Ok);
    assert_eq!(stop_timeout_check(Some(60), 120).level, Level::Warn);
    assert_eq!(stop_timeout_check(None, 120).level, Level::Warn);
    let grace = Duration::from_secs(90);
    assert_eq!(logind_check(grace, None).level, Level::Ok);
    assert_eq!(
        logind_check(grace, Some(Duration::from_secs(180))).level,
        Level::Ok
    );
    let low = logind_check(grace, Some(Duration::from_secs(5)));
    assert_eq!(low.level, Level::Warn);
    assert!(
        low.detail.contains("InhibitDelayMaxSec=90"),
        "{}",
        low.detail
    );
}

#[test]
fn the_logind_drop_in_names_the_grace() {
    assert_eq!(
        elogind_drop_in(Duration::from_secs(90)),
        "[Login]\nInhibitDelayMaxSec=90\n"
    );
}

#[test]
fn the_systemd_files_match_their_golden_files() {
    assert_golden(
        "systemd-pdmount@.service",
        &systemd_template("/usr/bin/pdmount"),
    );
    assert_golden("systemd-dropin-work.conf", &systemd_dropin(&sample()));
    let plain = Settings {
        secrets_flag: None,
        ..sample()
    };
    assert_golden("systemd-dropin-plain.conf", &systemd_dropin(&plain));
    assert_golden("systemd-dropin-fake.conf", &systemd_dropin(&fake()));
}

/// `pdmount_mount_args` goes through the assignment in `conf.d`, then into
/// `command_args` (inside double quotes), then `supervise-daemon.sh` splits
/// it unquoted and `eval`s it: the words must come out as written, including
/// a path with two spaces in a row, and with no argument when it is empty.
#[test]
fn the_openrc_mount_args_survive_the_script_and_the_eval() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut cases = vec![(None, "<mount><--foreground>".to_owned())];
    for path in [
        "/tmp/fake drive",
        "/tmp/two  spaces/x",
        "/tmp/it's/$HOME/`id`/a;b",
        "/tmp/a\"b\\c d",
    ] {
        cases.push((
            Some(path),
            format!("<mount><--backend=fake:{path}><--foreground>"),
        ));
    }
    for (backend, expected) in cases {
        let settings = Settings {
            backend,
            ..sample()
        };
        let file = dir.path().join("conf");
        std::fs::write(&file, openrc_conf(&settings)).expect("write");
        // What the script does with the variable, then what supervise-daemon.sh does.
        let output = std::process::Command::new("sh")
            .arg("-c")
            .arg(
                ". \"$1\"; command_args=\"mount $pdmount_mount_args --foreground\"; \
                     eval 'printf \"<%s>\"' $command_args",
            )
            .arg("sh")
            .arg(&file)
            .output()
            .expect("sh");
        assert!(output.status.success(), "{backend:?}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
        // `install` refuses the paths with a quote or a backslash, so `show` reads
        // back only the others.
        if backend.is_none_or(|dir| check_backend_dir(dir).is_ok()) {
            assert_eq!(
                backend_of_openrc_conf(&openrc_conf(&settings)).as_deref(),
                backend.map(|dir| format!("fake:{dir}")).as_deref()
            );
        }
    }
}

#[test]
fn the_systemd_mount_args_are_quoted_for_environment_and_exec_start() {
    let plain = systemd_dropin(&Settings {
        backend: Some("/tmp/fake"),
        ..sample()
    });
    assert!(
        plain.contains("Environment=PDMOUNT_MOUNT_ARGS=--backend=fake:/tmp/fake\n"),
        "{plain}"
    );
    let spaced = systemd_dropin(&fake());
    assert!(
        spaced.contains(
            "Environment=\"PDMOUNT_MOUNT_ARGS=\\\"--backend=fake:/tmp/fake drive\\\"\"\n"
        ),
        "{spaced}"
    );
    assert_eq!(
        systemd_mount_args_line("--backend=fake:/tmp/100%"),
        "Environment=PDMOUNT_MOUNT_ARGS=--backend=fake:/tmp/100%%"
    );
    // Without a fake drive the drop-in has no such line.
    assert!(!systemd_dropin(&sample()).contains("PDMOUNT_MOUNT_ARGS"));
    for settings in [
        Settings {
            backend: Some("/tmp/fake"),
            ..sample()
        },
        fake(),
        Settings {
            backend: Some("/tmp/100%"),
            ..sample()
        },
    ] {
        let text = systemd_dropin(&settings);
        assert_eq!(
            backend_of_systemd_dropin(&text).as_deref(),
            settings.backend.map(|dir| format!("fake:{dir}")).as_deref(),
            "{text}"
        );
    }
    assert_eq!(backend_of_systemd_dropin(&systemd_dropin(&sample())), None);
}

#[test]
fn the_fake_drive_path_must_be_quotable() {
    assert!(check_backend_dir("/tmp/fake drive").is_ok());
    for bad in ["/tmp/a\"b", "/tmp/a'b", "/tmp/a\\b", "/tmp/a\nb"] {
        assert!(check_backend_dir(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn systemd_quoting_doubles_specifiers_and_quotes_what_it_must() {
    assert_eq!(systemd_quote("/usr/bin/pdmount"), "/usr/bin/pdmount");
    assert_eq!(systemd_quote("/opt/100%/pd"), "/opt/100%%/pd");
    assert_eq!(systemd_quote("/opt/$HOME/pd"), "/opt/$$HOME/pd");
    assert_eq!(systemd_quote("/opt/my tools/pd"), "\"/opt/my tools/pd\"");
    assert_eq!(systemd_quote("/a\"b\\c"), "\"/a\\\"b\\\\c\"");
    assert_eq!(systemd_quote("/a;b"), "\"/a;b\"");
    assert_eq!(systemd_quote("/it's"), "\"/it's\"");
    assert_eq!(systemd_quote("/a%b c"), "\"/a%%b c\"");
    // A quoted path is still one argument of the line.
    let line = systemd_stop_post("/usr/bin/pdmount", "/mnt/my drive/100%");
    assert_eq!(
        line,
        "ExecStopPost=-/usr/bin/pdmount --profile %i unmount --if-stale \"/mnt/my drive/100%%\""
    );
}

#[test]
fn the_template_uses_the_raw_instance_and_the_environment_flag() {
    let unit = systemd_template("/usr/bin/pdmount");
    assert!(
        unit.contains("--profile %i $PDMOUNT_SECRETS -v mount $PDMOUNT_MOUNT_ARGS --foreground"),
        "{unit}"
    );
    assert!(!unit.contains("%I"), "{unit}");
    for line in [
        "Type=notify",
        "Restart=on-failure",
        "RestartSec=5",
        "RestartPreventExitStatus=78",
        "After=dbus.socket dbus.service",
    ] {
        assert!(unit.lines().any(|l| l == line), "{line}");
    }
    // The stop timeout and the mountpoint are per profile, in the drop-in.
    assert!(!unit.contains("TimeoutStopSec") && !unit.contains("ExecStopPost"));
    let dropin = systemd_dropin(&sample());
    assert_eq!(systemd_dropin_stop_timeout(&dropin), Some(120));
    assert_eq!(systemd_dropin_stop_timeout("[Service]\n"), None);
    assert!(dropin.contains("Environment=PDMOUNT_SECRETS=--force-file-secrets\n"));
}

/// `systemd-analyze verify`, where it is installed.
#[test]
fn systemd_analyze_accepts_the_template() {
    let Ok(path) = std::env::var("PATH") else {
        return;
    };
    let analyze = path
        .split(':')
        .map(|dir| Path::new(dir).join("systemd-analyze"))
        .find(|candidate| candidate.is_file());
    let Some(analyze) = analyze else {
        eprintln!("systemd-analyze not installed; skipped");
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    // An executable that exists, so that ExecStart is accepted.
    let unit = dir.path().join("pdmount@work.service");
    std::fs::write(&unit, systemd_template("/bin/true")).expect("write");
    let output = std::process::Command::new(analyze)
        .arg("verify")
        .arg(&unit)
        .output()
        .expect("systemd-analyze");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_stop_limit_of_user_units_comes_from_their_unit_and_drop_ins() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lib = dir.path().join("lib");
    let etc = dir.path().join("etc");
    let dirs = [lib.clone(), etc.clone()];
    let names = ["user@.service.d".to_owned()];
    let limit = || user_unit_stop_limit_in(&dirs, &names);
    for d in [&lib, &etc] {
        std::fs::create_dir_all(d.join("user@.service.d")).expect("mkdir");
    }
    // Nothing says: 120 s, assumed.
    assert_eq!(limit(), (Duration::from_secs(120), true));
    std::fs::write(
        lib.join("user@.service"),
        "[Service]\nTimeoutStopSec=2min\n",
    )
    .expect("write");
    assert_eq!(limit(), (Duration::from_secs(120), false));
    std::fs::write(
        etc.join("user@.service.d/90-local.conf"),
        "[Service]\nTimeoutStopSec=300\n",
    )
    .expect("write");
    assert_eq!(limit(), (Duration::from_secs(300), false));
    std::fs::write(
        etc.join("user@.service.d/90-local.conf"),
        "[Service]\nTimeoutStopSec=infinity\n",
    )
    .expect("write");
    assert_eq!(limit(), (Duration::MAX, false));
    std::fs::write(
        etc.join("user@.service.d/90-local.conf"),
        "[Service]\nTimeoutStopSec=0\n",
    )
    .expect("write");
    assert_eq!(limit(), (Duration::MAX, false));
}

#[test]
fn doctor_compares_the_grace_with_the_stop_limit_of_user_units() {
    let ok = user_stop_check(120, (Duration::from_secs(120), false));
    assert_eq!(ok.level, Level::Ok);
    assert_eq!(
        user_stop_check(120, (Duration::MAX, false)).level,
        Level::Ok
    );
    let warn = user_stop_check(150, (Duration::from_secs(120), true));
    assert_eq!(warn.level, Level::Warn);
    assert!(warn.detail.contains("assumed"), "{}", warn.detail);
    assert!(warn.detail.contains("150 s"), "{}", warn.detail);
    let dropin = systemd_dropin(&sample());
    assert_eq!(
        mountpoint_check(&dropin, &systemd_stop_post_tail("/home/user/ProtonDrive")).level,
        Level::Ok
    );
    assert_eq!(
        mountpoint_check(&dropin, &systemd_stop_post_tail("/mnt/other")).level,
        Level::Warn
    );
    // A drop-in of the first M5.5 install detached any mount of the path.
    let old = "[Service]\nExecStopPost=-fusermount3 -uz /home/user/ProtonDrive\n";
    assert_eq!(
        mountpoint_check(old, &systemd_stop_post_tail("/home/user/ProtonDrive")).level,
        Level::Warn
    );
}

#[test]
fn a_service_of_another_manager_blocks_an_install() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = paths_in(dir.path(), "work");
    refuse_conflicts(&paths, Manager::Systemd).expect("nothing installed");
    let link = supervise::openrc_service_link(&paths);
    std::fs::create_dir_all(link.parent().expect("parent")).expect("mkdir");
    std::os::unix::fs::symlink("pdmount", &link).expect("symlink");
    refuse_conflicts(&paths, Manager::OpenRc).expect("same manager reinstalls");
    let error = refuse_conflicts(&paths, Manager::Systemd).expect_err("other manager");
    assert!(
        format!("{error:#}").contains("service uninstall"),
        "{error:#}"
    );
}
