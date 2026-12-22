use super::*;

/// The tests that change the process's attach state ([`ATTACHED`],
/// [`SAVED_FILE`]) take this.
static GLOBAL: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

#[test]
fn only_local_unix_sockets_are_accepted() {
    for good in [
        "unix:path=/run/user/1000/bus",
        "unix:abstract=/tmp/dbus-AbCdEf,guid=0123456789abcdef0123456789abcdef",
        "unix:path=/tmp/dbus-x,guid=0123456789abcdef0123456789abcdef",
    ] {
        assert_eq!(validate(good), Ok(()), "{good}");
    }
    for bad in [
        "",
        "tcp:host=localhost,port=1234",
        "unixexec:path=/bin/sh,argv1=-c",
        "autolaunch:",
        "unix:tmpdir=/tmp",
        "unix:runtime=yes",
        "unix:path=relative/bus",
        "unix:path=/a,abstract=/b",
        "unix:guid=0123456789abcdef0123456789abcdef",
        "unix:path=/run/user/1000/bus;tcp:host=x,port=1",
        "unix:path=/run/user/1000/bus\n",
        "unix:path=/a b",
        "unix:abstract=",
        "unix:path",
    ] {
        assert!(validate(bad).is_err(), "{bad:?} was accepted");
    }
    assert!(validate(&format!("unix:path=/{}", "a".repeat(MAX_ADDRESS))).is_err());
}

#[test]
fn a_gone_bus_is_dropped_only_if_still_attached() {
    let _global = GLOBAL.lock();
    let gone = "unix:path=/nonexistent/pdmount-test-bus";
    let display = Display::from([("DISPLAY".to_owned(), ":9".to_owned())]);
    remember_display(&display);
    set_attached(Some(gone.to_owned()));
    drop_if_gone(gone);
    assert_eq!(attached(), None);
    assert_eq!(desktop_display(), None, "the display goes with its bus");
    // A later attach of another bus is not undone by a late check.
    remember_display(&display);
    set_attached(Some("unix:path=/other".to_owned()));
    assert!(!detach(gone));
    assert_eq!(attached().as_deref(), Some("unix:path=/other"));
    assert_eq!(desktop_display(), Some(display), "nor is its display");
    // The check before a child runs drops an address that fails it.
    set_attached(Some(gone.to_owned()));
    assert_eq!(block_on(attached_verified()), Ok(None));
    assert_eq!(attached(), None);
    assert_eq!(block_on(attached_verified()), Ok(None), "nothing attached");
    // So does the choice of a service's bus: back to the own bus.
    set_attached(Some(gone.to_owned()));
    assert_eq!(route_blocking(Service::Keyring), Route::Default);
    assert_eq!(attached(), None);
    assert_eq!(route_blocking(Service::Notifications), Route::Default);
    assert_eq!(chosen(Service::Keyring), Choice::Own);
    set_attached(None);
}

/// Every watcher sees each change of the attached address, not only one
/// of them.
#[test]
fn every_watcher_sees_an_attach_change() {
    let _global = GLOBAL.lock();
    let (mut first, mut second) = (attach_changes(), attach_changes());
    set_attached(Some("unix:path=/nonexistent/pdmount-watch".to_owned()));
    assert!(first.has_changed().expect("open"));
    assert!(second.has_changed().expect("open"));
    first.mark_unchanged();
    second.mark_unchanged();
    assert!(detach("unix:path=/nonexistent/pdmount-watch"));
    assert!(first.has_changed().expect("open"));
    assert!(second.has_changed().expect("open"));
}

/// D102: only a bus whose socket peer is this user is used. Running a bus
/// as another user needs a second account, so the decision is tested here
/// and the uid check runs on every connection of X13 and the keyring tests.
#[test]
fn only_a_bus_of_this_user_is_used() {
    let address = "unix:abstract=/tmp/dbus-AbCdEf";
    assert_eq!(owned_by_us(address, Some(1000), 1000), Ok(()));
    let error = owned_by_us(address, Some(1001), 1000).expect_err("another user");
    assert!(error.contains("another user (uid 1001)"), "{error}");
    assert!(
        owned_by_us(address, Some(0), 1000).is_err(),
        "not even root's"
    );
    assert!(owned_by_us(address, None, 1000).is_err(), "unknown peer");
}

/// D102 amended: every combination of a name's state on the attached
/// bus and on the own bus, `None` for a bus that is missing (no attach,
/// no own address) or could not be asked.
#[test]
fn owned_beats_activatable_and_attached_beats_own() {
    use NameState::{Absent, Activatable, Owned};
    let states = [None, Some(Owned), Some(Activatable), Some(Absent)];
    for attached in states {
        for own in states {
            let expected = match (attached, own) {
                (Some(Owned), _) => Choice::Attached,
                (_, Some(Owned)) => Choice::Own,
                (Some(Activatable), _) => Choice::Attached,
                (_, Some(Activatable)) => Choice::Own,
                _ => Choice::None,
            };
            assert_eq!(choose(attached, own), expected, "{attached:?} {own:?}");
        }
    }
    // The cases of the two Gentoo layouts, spelled out.
    assert_eq!(
        choose(Some(Activatable), Some(Owned)),
        Choice::Own,
        "a keyring PAM started on the service's bus beats an activation on the desktop's"
    );
    assert_eq!(
        choose(Some(Owned), Some(Activatable)),
        Choice::Attached,
        "a keyring on the desktop's bus beats an activation on the service's"
    );
    assert_eq!(choose(Some(Owned), Some(Owned)), Choice::Attached);
    assert_eq!(
        choose(Some(Activatable), Some(Activatable)),
        Choice::Attached
    );
    assert_eq!(choose(Some(Absent), Some(Absent)), Choice::None);
    assert_eq!(choose(None, Some(Owned)), Choice::Own, "no attached bus");
    assert_eq!(choose(None, Some(Activatable)), Choice::Own);
    assert_eq!(choose(None, Some(Absent)), Choice::None);
    assert_eq!(choose(None, None), Choice::None);
    assert_eq!(choose(Some(Activatable), None), Choice::Attached);
}

/// D102 amended 2026-11-14: without an attached bus, every combination
/// of the name's state on the own bus and on the service's (`None`: no
/// second bus, the same bus, or one that could not be asked).
#[test]
fn without_an_attach_owned_beats_activatable_and_own_beats_service() {
    use NameState::{Absent, Activatable, Owned};
    let states = [None, Some(Owned), Some(Activatable), Some(Absent)];
    for own in states {
        for service in states {
            let expected = match (own, service) {
                (Some(Owned), _) => Choice::Own,
                (_, Some(Owned)) => Choice::Service,
                (Some(Activatable), _) => Choice::Own,
                (_, Some(Activatable)) => Choice::Service,
                _ => Choice::None,
            };
            assert_eq!(
                choose_without_attach(own, service),
                expected,
                "{own:?} {service:?}"
            );
        }
    }
    assert_eq!(
        choose_without_attach(Some(Activatable), Some(Owned)),
        Choice::Service,
        "the Gentoo/i3 case: PAM's keyring on the service's bus beats the desktop's activation"
    );
    assert_eq!(choose_without_attach(Some(Owned), Some(Owned)), Choice::Own);
    assert_eq!(choose_without_attach(None, None), Choice::None);
    assert_eq!(choose_without_attach(Some(Absent), None), Choice::None);
    assert_eq!(
        choose_without_attach(None, Some(Activatable)),
        Choice::Service
    );
}

/// D102 amended: `session attach` sends only the display variables that
/// are set with a usable value.
#[test]
fn the_client_sends_only_set_display_variables() {
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |name: &str| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        }
    };
    let display = display_from(env(&[
        ("DISPLAY", ":0"),
        ("XAUTHORITY", "/home/u/.Xauthority"),
        ("HOME", "/home/u"),
    ]));
    assert_eq!(
        display.into_iter().collect::<Vec<_>>(),
        [
            ("DISPLAY".to_owned(), ":0".to_owned()),
            ("XAUTHORITY".to_owned(), "/home/u/.Xauthority".to_owned()),
        ]
    );
    let display = display_from(env(&[
        ("DISPLAY", ""),
        ("WAYLAND_DISPLAY", "wayland-1"),
        ("XAUTHORITY", "/a\nb"),
    ]));
    assert_eq!(
        display.into_iter().collect::<Vec<_>>(),
        [("WAYLAND_DISPLAY".to_owned(), "wayland-1".to_owned())]
    );
    assert!(display_from(env(&[])).is_empty());
}

/// D102 amended: the daemon keeps only the three names with a checked
/// value, and names what it refused.
#[test]
fn the_daemon_checks_the_display_it_is_given() {
    let given: Display = [
        ("DISPLAY", ":1"),
        ("WAYLAND_DISPLAY", "/run/user/1000/wayland-0"),
        ("XAUTHORITY", "/tmp/x\0y"),
        ("LD_PRELOAD", "/tmp/evil.so"),
        ("PATH", "/tmp"),
    ]
    .into_iter()
    .map(|(n, v)| (n.to_owned(), v.to_owned()))
    .collect();
    let (kept, refused) = checked_display(given);
    assert_eq!(
        kept.keys().map(String::as_str).collect::<Vec<_>>(),
        ["DISPLAY", "WAYLAND_DISPLAY"]
    );
    assert_eq!(refused.len(), 3, "{refused:?}");
    assert!(refused.iter().any(|r| r.contains("LD_PRELOAD")));
    assert!(
        refused
            .iter()
            .any(|r| r.contains("XAUTHORITY: holds a control"))
    );
    for (value, ok) in [
        ("x".repeat(MAX_DISPLAY_VALUE), true),
        ("x".repeat(MAX_DISPLAY_VALUE + 1), false),
        (String::new(), false),
        ("a\rb".to_owned(), false),
        ("localhost:10.0".to_owned(), true),
    ] {
        let (kept, _) = checked_display(Display::from([("DISPLAY".to_owned(), value)]));
        assert_eq!(kept.len() == 1, ok);
    }
}

#[test]
fn the_display_goes_to_the_own_bus_only_when_a_service_uses_it() {
    use Choice::{Attached, None as Neither, Own};
    assert!(display_for_own_bus(false, Own, Attached));
    assert!(display_for_own_bus(false, Attached, Own));
    assert!(display_for_own_bus(false, Neither, Own));
    assert!(!display_for_own_bus(false, Attached, Attached));
    assert!(!display_for_own_bus(false, Neither, Attached));
    assert!(!display_for_own_bus(false, Neither, Neither));
    assert!(
        !display_for_own_bus(true, Own, Own),
        "the same bus: a no-op"
    );
    // An attached bus dropped while the route was chosen: the own bus.
    assert!(display_for_own_bus(
        false,
        Route::Default.choice(),
        Attached
    ));
}

/// A private `dbus-daemon`, stopped when dropped.
pub(crate) struct PrivateBus {
    child: std::process::Child,
    pub(crate) address: String,
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Starts a session bus listening in `dir`, with `dir/services` as its
/// service directory and its messages in `dir/bus.log`.
pub(crate) fn private_bus(dbus_daemon: &std::path::Path, dir: &std::path::Path) -> PrivateBus {
    let socket = dir.join("bus");
    let config = dir.join("bus.conf");
    std::fs::write(
        &config,
        format!(
            r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:path={}</listen>
  <auth>EXTERNAL</auth>
  <servicedir>{}</servicedir>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
"#,
            socket.display(),
            dir.join("services").display()
        ),
    )
    .expect("bus config");
    let log = dir.join("bus.log");
    let child = std::process::Command::new(dbus_daemon)
        .arg(format!("--config-file={}", config.display()))
        .args(["--nofork", "--nopidfile"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::fs::File::create(&log).expect("bus log"))
        .spawn()
        .expect("start dbus-daemon");
    let bus = PrivateBus {
        child,
        address: format!("unix:path={}", socket.display()),
    };
    let start = Instant::now();
    while !socket.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "dbus-daemon did not listen: {}",
            std::fs::read_to_string(&log).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    bus
}

/// D102 amended: a program the bus starts after the update gets the
/// display; a variable missing from a later update keeps its value.
#[tokio::test]
async fn the_own_bus_starts_programs_on_the_given_display() {
    let Some(dbus_daemon) = crate::commands::doctor::find_in_path("dbus-daemon") else {
        eprintln!("dbus-daemon not installed; skipped");
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let services = dir.path().join("services");
    std::fs::create_dir(&services).expect("mkdir");
    let probe = dir.path().join("probe.sh");
    let out = dir.path().join("display.out");
    crate::test_support::write_executable(
        &probe,
        &format!(
            "#!/bin/sh\nprintf '%s %s' \"$DISPLAY\" \"$XAUTHORITY\" >'{}.tmp' && mv '{0}.tmp' '{0}'\n",
            out.display()
        ),
    );
    let name = "org.pdmount.Test.DisplayProbe";
    std::fs::write(
        services.join(format!("{name}.service")),
        // Through sh: the temporary directory may be mounted noexec.
        format!(
            "[D-BUS Service]\nName={name}\nExec=/bin/sh {}\n",
            probe.display()
        ),
    )
    .expect("service file");
    let bus = private_bus(&dbus_daemon, dir.path());

    let display = |pairs: &[(&str, &str)]| -> Display {
        pairs
            .iter()
            .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
            .collect()
    };
    update_activation_environment(
        &bus.address,
        &display(&[("DISPLAY", ":41"), ("XAUTHORITY", "/x/.Xauthority")]),
    )
    .await
    .expect("first update");
    update_activation_environment(&bus.address, &display(&[("DISPLAY", ":42")]))
        .await
        .expect("second update");

    // The probe exits without taking its name, so the start reports an
    // error; what counts is what the probe wrote.
    let connection = connect(&bus.address).await.expect("connect");
    let proxy = DBusProxy::new(&connection).await.expect("proxy");
    let _ = proxy
        .start_service_by_name(zbus::names::WellKnownName::try_from(name).expect("name"), 0)
        .await;
    let start = Instant::now();
    while !out.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the probe did not run"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        std::fs::read_to_string(&out).expect("read"),
        ":42 /x/.Xauthority"
    );

    let error = update_activation_environment(
        "unix:path=/nonexistent/pdmount-test-bus",
        &display(&[("DISPLAY", ":1")]),
    )
    .await
    .expect_err("no bus there");
    assert!(error.contains("cannot connect"), "{error}");
}

/// A private bus whose `services` directory holds the activation file
/// of `org.freedesktop.secrets` with `exec` (no file: no provider).
fn secrets_bus(
    dbus_daemon: &std::path::Path,
    exec: Option<&str>,
) -> (tempfile::TempDir, PrivateBus) {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(dir.path().join("services")).expect("mkdir");
    if let Some(exec) = exec {
        std::fs::write(
            dir.path().join("services/org.freedesktop.secrets.service"),
            format!("[D-BUS Service]\nName=org.freedesktop.secrets\nExec={exec}\n"),
        )
        .expect("service file");
    }
    let bus = private_bus(dbus_daemon, dir.path());
    (dir, bus)
}

/// D101: the ownership check on a private bus with no provider, with an
/// activation file whose command never claims the name, and (when
/// gnome-keyring is installed) with a Secret Service that runs.
#[tokio::test]
async fn the_secret_service_is_absent_activatable_or_owned() {
    let Some(dbus_daemon) = crate::commands::doctor::find_in_path("dbus-daemon") else {
        eprintln!("dbus-daemon not installed; skipped");
        return;
    };
    let limit = Duration::from_secs(5);
    let state = |address: &str| {
        let address = address.to_owned();
        async move { state_on(Some(address), Service::Keyring, limit).await }
    };
    let is = |state: &OwnState, wanted: NameState| matches!(state, OwnState::State { state, .. } if *state == wanted);

    // No provider at all.
    let (_none_dir, none) = secrets_bus(&dbus_daemon, None);
    let answer = state(&none.address).await;
    assert!(is(&answer, NameState::Absent), "{answer:?}");

    // Activatable, and the command (through sh: the directory may be
    // noexec) never claims the name.
    let (dir, never) = secrets_bus(&dbus_daemon, Some("/bin/sh -c 'sleep 30'"));
    let started = Instant::now();
    let answer = state(&never.address).await;
    assert!(is(&answer, NameState::Activatable), "{answer:?}");
    // The check starts nothing and waits for nothing.
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(
        activation_command_in("org.freedesktop.secrets", &[dir.path().join("services")]).as_deref(),
        Some("/bin/sh -c 'sleep 30'")
    );

    // A bus that does not exist.
    let answer = state("unix:path=/nonexistent/pdmount-test-bus").await;
    assert!(matches!(answer, OwnState::Unreachable(_)), "{answer:?}");

    // gnome-keyring on a bus of its own.
    let Some(gnome_keyring) = crate::commands::doctor::find_in_path("gnome-keyring-daemon") else {
        eprintln!("gnome-keyring-daemon not installed; the owned case is skipped");
        return;
    };
    let (home, bus) = secrets_bus(&dbus_daemon, None);
    let mut keyring = KillOnDrop(
        std::process::Command::new(gnome_keyring)
            .args(["--foreground", "--components=secrets"])
            .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
            .env("HOME", home.path())
            .env("XDG_RUNTIME_DIR", home.path())
            .env("XDG_DATA_HOME", home.path().join("data"))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("start gnome-keyring-daemon"),
    );
    let start = Instant::now();
    loop {
        invalidate();
        let answer = state(&bus.address).await;
        if is(&answer, NameState::Owned) {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "gnome-keyring never owned its name: {answer:?}"
        );
        assert!(keyring.0.try_wait().expect("wait").is_none(), "it exited");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let names = describe_names(&bus.address).await;
    assert!(names.contains("the Secret Service owned"), "{names}");
}

/// gnome-keyring on the bus at `address`, with its files in `home`;
/// waits until it owns its name. `None` when it is not installed.
async fn gnome_keyring_on(address: &str, home: &std::path::Path) -> Option<KillOnDrop> {
    let gnome_keyring = crate::commands::doctor::find_in_path("gnome-keyring-daemon")?;
    let mut keyring = KillOnDrop(
        std::process::Command::new(gnome_keyring)
            .args(["--foreground", "--components=secrets"])
            .env("DBUS_SESSION_BUS_ADDRESS", address)
            .env("HOME", home)
            .env("XDG_RUNTIME_DIR", home)
            .env("XDG_DATA_HOME", home.join("data"))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("start gnome-keyring-daemon"),
    );
    let start = Instant::now();
    loop {
        invalidate();
        let answer = state_on(
            Some(address.to_owned()),
            Service::Keyring,
            Duration::from_secs(5),
        )
        .await;
        if matches!(
            answer,
            OwnState::State {
                state: NameState::Owned,
                ..
            }
        ) {
            return Some(keyring);
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "gnome-keyring never owned its name: {answer:?}"
        );
        assert!(keyring.0.try_wait().expect("wait").is_none(), "it exited");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// D102 amended 2026-11-14: a process without an attached bus whose own
/// bus A only has an activatable Secret Service that never answers
/// takes the service's bus B where gnome-keyring runs; with B the same
/// bus as A, or without a Secret Service, it stays on A.
#[tokio::test]
async fn without_an_attach_the_keyring_on_the_services_bus_wins() {
    let Some(dbus_daemon) = crate::commands::doctor::find_in_path("dbus-daemon") else {
        eprintln!("dbus-daemon not installed; skipped");
        return;
    };
    let limit = Duration::from_secs(5);
    let (a_dir, a) = secrets_bus(&dbus_daemon, Some("/bin/sh -c 'sleep 30'"));
    let (b_dir, b) = secrets_bus(&dbus_daemon, None);
    let activatable_a = |buses: &KeyringBuses| {
        matches!(
            buses.own,
            OwnState::State {
                state: NameState::Activatable,
                ..
            }
        )
    };

    // B without a Secret Service: A's activation, which never answers,
    // is all there is.
    let buses = keyring_buses(Some(a.address.clone()), Some(b.address.clone()), limit).await;
    assert!(activatable_a(&buses), "{buses:?}");
    assert_eq!(
        buses.service,
        Some(SecondBus {
            address: b.address.clone(),
            state: Ok(NameState::Absent)
        })
    );
    assert_eq!(buses.choice, Choice::Own);
    // The service's bus under the own bus's address is not a second bus.
    let buses = keyring_buses(Some(a.address.clone()), Some(a.address.clone()), limit).await;
    assert_eq!((buses.service, buses.choice), (None, Choice::Own));
    // A service's bus without a socket is no candidate; one that does
    // not answer is not chosen.
    let gone = "unix:path=/nonexistent/pdmount-test-bus".to_owned();
    let buses = keyring_buses(Some(a.address.clone()), Some(gone), limit).await;
    assert_eq!((buses.service, buses.choice), (None, Choice::Own));
    let silent = a_dir.path().join("silent");
    let _listener = std::os::unix::net::UnixListener::bind(&silent).expect("bind");
    let silent = format!("unix:path={}", silent.display());
    let buses = keyring_buses(Some(a.address.clone()), Some(silent), limit).await;
    assert!(
        matches!(&buses.service, Some(SecondBus { state: Err(_), .. })),
        "{buses:?}"
    );
    assert_eq!(buses.choice, Choice::Own);

    let Some(_keyring) = gnome_keyring_on(&b.address, b_dir.path()).await else {
        eprintln!("gnome-keyring-daemon not installed; the owned case is skipped");
        return;
    };
    invalidate();
    let buses = keyring_buses(Some(a.address.clone()), Some(b.address.clone()), limit).await;
    assert!(activatable_a(&buses), "{buses:?}");
    assert_eq!(
        buses.service,
        Some(SecondBus {
            address: b.address.clone(),
            state: Ok(NameState::Owned)
        })
    );
    assert_eq!(buses.choice, Choice::Service);
    // From the cache: the same choice.
    let again = keyring_buses(Some(a.address.clone()), Some(b.address.clone()), limit).await;
    assert_eq!(again, buses);
    // The other way round, the own bus owns it: B is not asked.
    let buses = keyring_buses(Some(b.address.clone()), Some(a.address.clone()), limit).await;
    assert_eq!((buses.service, buses.choice), (None, Choice::Own));
}

/// Stops the child when dropped.
struct KillOnDrop(std::process::Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn the_activation_command_comes_from_the_file_that_names_the_service() {
    let dir = tempfile::tempdir().expect("tempdir");
    let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
    write(
        "a.service",
        "[D-BUS Service]\nName=org.example.Other\nExec=/bin/other\n",
    );
    write(
        "b.service",
        "[D-BUS Service]\nName = org.freedesktop.secrets\nExec = /usr/bin/gnome-keyring-daemon --start\n",
    );
    write(
        "c.txt",
        "Name=org.freedesktop.secrets\nExec=/bin/not-a-service-file\n",
    );
    let dirs = [
        std::path::PathBuf::from("/nonexistent"),
        dir.path().to_owned(),
    ];
    assert_eq!(
        activation_command_in("org.freedesktop.secrets", &dirs).as_deref(),
        Some("/usr/bin/gnome-keyring-daemon --start")
    );
    assert_eq!(activation_command_in("org.example.Missing", &dirs), None);
}

/// D100: the line for the same bus, another bus that is attached, and
/// one that is not, from the IDs of two private buses.
#[tokio::test]
async fn the_desktop_bus_line_follows_the_bus_ids() {
    use crate::commands::doctor::{Attach, Level, classify_desktop_bus};
    let Some(dbus_daemon) = crate::commands::doctor::find_in_path("dbus-daemon") else {
        eprintln!("dbus-daemon not installed; skipped");
        return;
    };
    let (_a_dir, a) = secrets_bus(&dbus_daemon, None);
    let (_b_dir, b) = secrets_bus(&dbus_daemon, None);
    let (_c_dir, c) = secrets_bus(&dbus_daemon, None);
    let id = |address: &str| {
        let address = address.to_owned();
        async move { id_of(&address).await }
    };
    let (service, desktop, other) = (
        id(&a.address).await,
        id(&b.address).await,
        id(&c.address).await,
    );
    assert!(service.is_ok() && desktop.is_ok() && other.is_ok());
    assert_ne!(service, desktop);
    let line = |terminal: &Result<String, String>, attach: Attach| {
        classify_desktop_bus(terminal.clone(), service.clone(), &attach, None)
    };

    // One bus under two names (the same address twice) is the same bus.
    let same = line(&id(&a.address).await, Attach::NoDaemon);
    assert_eq!(
        (same.level, same.detail.starts_with("same as the service's")),
        (Level::Ok, true),
        "{same}"
    );
    // Another bus, handed over, is attached; the daemon's other desktop
    // bus, an unreachable one, none, and no daemon are warnings.
    let attached = line(&desktop, Attach::Attached(desktop.clone()));
    assert_eq!(attached.level, Level::Ok, "{attached}");
    assert!(attached.detail.starts_with("attached"), "{attached}");
    for attach in [
        Attach::Attached(other.clone()),
        Attach::Attached(Err("gone".into())),
        Attach::NotAttached,
        Attach::NoDaemon,
    ] {
        let check = line(&desktop, attach);
        assert_eq!(check.level, Level::Warn, "{check}");
        assert!(check.detail.starts_with("not attached"), "{check}");
    }
    let not_attached = line(&desktop, Attach::NotAttached);
    assert!(
        not_attached.detail.contains("pdmount session attach"),
        "{not_attached}"
    );
    // A bus that cannot be asked is a warning that says so.
    let gone = id("unix:path=/nonexistent/pdmount-test-bus").await;
    let check = classify_desktop_bus(gone, service.clone(), &Attach::NotAttached, None);
    assert_eq!(check.level, Level::Warn, "{check}");
    assert!(
        check.detail.contains("this terminal's session bus"),
        "{check}"
    );
    let check = classify_desktop_bus(
        desktop.clone(),
        Err("no answer".into()),
        &Attach::NotAttached,
        None,
    );
    assert!(
        check.detail.contains("the service's session bus"),
        "{check}"
    );
}

#[tokio::test]
async fn an_unreachable_bus_has_no_id() {
    let error = id_of("unix:path=/nonexistent/pdmount-test-bus")
        .await
        .expect_err("no bus there");
    assert!(error.contains("cannot connect"), "{error}");
    assert!(!has_notification_server("unix:path=/nonexistent/pdmount-test-bus").await);
}

fn saved(address: &str) -> Saved {
    Saved {
        address: address.to_owned(),
        display: Display::from([("DISPLAY".to_owned(), ":7".to_owned())]),
    }
}

/// D102 amended: the saved attach is written privately and read back.
#[test]
fn a_saved_attach_round_trips_privately() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("pdmount").join("p.attach");
    assert_eq!(read_saved(&path), Ok(None), "none saved");
    let one = saved("unix:path=/run/user/1000/bus-a");
    write_saved(&path, &one).expect("write");
    let mode = std::fs::metadata(&path).expect("stat").permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(read_saved(&path), Ok(Some(one)));
    // A second save replaces the first; no temporary file is left.
    let two = Saved {
        address: "unix:abstract=/tmp/dbus-x".to_owned(),
        display: Display::new(),
    };
    write_saved(&path, &two).expect("write");
    assert_eq!(read_saved(&path), Ok(Some(two)));
    let names: Vec<_> = std::fs::read_dir(path.parent().expect("dir"))
        .expect("list")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert_eq!(names, ["p.attach"]);
    // The display may be missing from a file written by hand.
    std::fs::write(&path, r#"{"address":"unix:path=/b"}"#).expect("write");
    assert_eq!(
        read_saved(&path),
        Ok(Some(Saved {
            address: "unix:path=/b".to_owned(),
            display: Display::new()
        }))
    );
}

/// D102 amended: only a regular file of this user, not a symlink, of at
/// most 16 KiB and holding a saved attach is read; a symlink is removed
/// itself, its target stays.
#[test]
fn a_saved_attach_that_is_not_a_small_regular_json_file_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("p.attach");
    let target = dir.path().join("target");
    write_saved(&target, &saved("unix:path=/b")).expect("write");
    std::os::unix::fs::symlink(&target, &path).expect("symlink");
    let error = read_saved(&path).expect_err("a symlink");
    assert!(error.contains("symlink"), "{error}");
    remove_saved(&path);
    assert!(
        std::fs::symlink_metadata(&path).is_err(),
        "the link is gone"
    );
    assert!(target.exists(), "its target stays");

    std::fs::write(&path, vec![b' '; MAX_SAVED as usize + 1]).expect("write");
    let error = read_saved(&path).expect_err("too large");
    assert!(error.contains("larger than 16384"), "{error}");
    // At the limit it is read (and here refused as no JSON object).
    std::fs::write(&path, vec![b' '; MAX_SAVED as usize]).expect("write");
    let error = read_saved(&path).expect_err("blank");
    assert!(error.contains("not a saved attach"), "{error}");
    std::fs::write(&path, "unix:path=/b\n").expect("write");
    let error = read_saved(&path).expect_err("not JSON");
    assert!(error.contains("not a saved attach"), "{error}");
    std::fs::write(&path, r#"{"display":{}}"#).expect("write");
    assert!(read_saved(&path).is_err(), "no address");

    std::fs::remove_file(&path).expect("rm");
    nix::unistd::mkfifo(&path, nix::sys::stat::Mode::from_bits_truncate(0o600)).expect("mkfifo");
    let error = read_saved(&path).expect_err("a FIFO");
    assert!(error.contains("not a regular file"), "{error}");
    std::fs::remove_file(&path).expect("rm");
    std::fs::create_dir(&path).expect("mkdir");
    assert!(read_saved(&path).is_err(), "a directory");
}

/// D102 amended: an attach that keeps an address saves it; one of the own
/// bus and a dropped address remove it; a late drop of an older address
/// leaves a newer attach's file; a file that cannot be read is removed.
#[test]
fn the_saved_attach_follows_the_kept_address() {
    let _global = GLOBAL.lock();
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("p.attach");
    save_attaches_in(Some(path.clone()));
    let first = "unix:path=/nonexistent/pdmount-test-bus-1";
    let display = Display::from([("DISPLAY".to_owned(), ":7".to_owned())]);
    keep(first.to_owned(), &display);
    assert_eq!(attached().as_deref(), Some(first));
    assert_eq!(
        read_saved(&path),
        Ok(Some(Saved {
            address: first.to_owned(),
            display: display.clone()
        }))
    );
    // An attach of the daemon's own bus.
    set_attached(None);
    assert!(!path.exists(), "removed with the kept address");
    // The kept bus is gone.
    keep(first.to_owned(), &display);
    drop_if_gone(first);
    assert_eq!(attached(), None);
    assert!(!path.exists(), "removed when the bus is gone");
    // A late check of an older address leaves the newer attach.
    let second = "unix:path=/nonexistent/pdmount-test-bus-2";
    keep(second.to_owned(), &Display::new());
    assert!(!detach(first));
    assert_eq!(
        read_saved(&path).map(|s| s.map(|s| s.address)),
        Ok(Some(second.to_owned()))
    );
    // The start: a usable file is taken and stays; a broken one is removed.
    assert_eq!(take_saved().map(|s| s.address), Some(second.to_owned()));
    assert!(path.exists());
    std::fs::write(&path, "garbage").expect("write");
    assert_eq!(take_saved(), None);
    assert!(!path.exists(), "a broken file is removed");
    assert_eq!(take_saved(), None, "none saved");
    // Without a path (another process), nothing is saved.
    save_attaches_in(None);
    keep(second.to_owned(), &Display::new());
    assert!(!path.exists());
    set_attached(None);
}

fn runtime_paths(dir: &std::path::Path) -> pdmount_core::ProfilePaths {
    let base = pdmount_core::paths::BaseDirs {
        config: dir.join("config"),
        data: dir.join("data"),
        cache: dir.join("cache"),
        state: dir.join("state"),
        runtime: Some(dir.join("run")),
    };
    pdmount_core::ProfilePaths::new("restore".parse().expect("profile"), &base)
}

/// D102 amended: at the start a saved attach of a live bus of this user
/// is kept again; one of a bus that is gone, or with an address of
/// another transport, is removed.
#[test]
fn a_start_takes_the_saved_attach_of_a_live_bus_only() {
    let _global = GLOBAL.lock();
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = runtime_paths(dir.path());
    // On a thread of its own: the lock above is not held across an await.
    let restore = || {
        let paths = paths.clone();
        block_on(async move { crate::session::keywait::restore_saved_attach(&paths).await })
            .expect("restore");
    };
    let file = paths.attach_file().expect("runtime dir");

    // A file pointing at a socket nobody listens on.
    write_saved(&file, &saved("unix:path=/nonexistent/pdmount-test-bus")).expect("write");
    restore();
    assert_eq!(attached(), None);
    assert!(!file.exists(), "a dead bus's file is removed");
    // A transport that is never used.
    write_saved(&file, &saved("tcp:host=localhost,port=1")).expect("write");
    restore();
    assert_eq!(attached(), None);
    assert!(!file.exists(), "a refused address's file is removed");
    // No file: nothing happens.
    restore();
    assert_eq!(attached(), None);

    if let Some(dbus_daemon) = crate::commands::doctor::find_in_path("dbus-daemon") {
        let bus_dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir(bus_dir.path().join("services")).expect("mkdir");
        let bus = private_bus(&dbus_daemon, bus_dir.path());
        // No display: the test's own session bus, if any, is not changed.
        let live = Saved {
            address: bus.address.clone(),
            display: Display::new(),
        };
        write_saved(&file, &live).expect("write");
        restore();
        assert_eq!(attached().as_deref(), Some(bus.address.as_str()));
        assert_eq!(read_saved(&file), Ok(Some(live)), "a used file stays");
    } else {
        eprintln!("dbus-daemon not installed; the live part is skipped");
    }
    save_attaches_in(None);
    set_attached(None);
}

/// D102 amended 2026-11-14: `session attach` without a daemon saves the
/// desktop's bus for the next start, and that start takes it; nothing is
/// saved for the service's own bus or without a runtime directory.
#[test]
fn an_attach_without_a_daemon_is_taken_at_the_next_start() {
    let _global = GLOBAL.lock();
    let Some(dbus_daemon) = crate::commands::doctor::find_in_path("dbus-daemon") else {
        eprintln!("dbus-daemon not installed; skipped");
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = runtime_paths(dir.path());
    let file = paths.attach_file().expect("runtime dir");
    let (_desktop_dir, desktop) = secrets_bus(&dbus_daemon, None);
    let display = Display::from([("DISPLAY".to_owned(), ":5".to_owned())]);
    let save = |address: &str, service: Option<String>, file: Option<std::path::PathBuf>| {
        let (address, display) = (address.to_owned(), display.clone());
        block_on(async move {
            crate::session::keywait::save_for_next_start(
                &address,
                service.as_deref(),
                file.as_deref(),
                &display,
            )
            .await
            .map_err(|error| format!("{error:#}"))
        })
        .expect("thread")
    };

    // The desktop's bus is the service's: nothing to save.
    assert_eq!(
        save(
            &desktop.address,
            Some(desktop.address.clone()),
            Some(file.clone())
        ),
        Ok(false)
    );
    assert!(!file.exists());
    // No runtime directory: nothing to save.
    assert_eq!(save(&desktop.address, None, None), Ok(false));
    // A desktop's bus that does not answer is refused.
    let error = save(
        "unix:path=/nonexistent/pdmount-test-bus",
        None,
        Some(file.clone()),
    )
    .expect_err("a dead bus");
    assert!(error.contains("cannot use that bus"), "{error}");
    assert!(!file.exists());
    // Another bus, the service's not answering (not up yet): saved.
    let service = service_address_in(&dir.path().join("run"));
    assert_eq!(
        save(&desktop.address, service, Some(file.clone())),
        Ok(true)
    );
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&file).expect("stat").permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(
        read_saved(&file),
        Ok(Some(Saved {
            address: desktop.address.clone(),
            display: display.clone()
        }))
    );
    // The daemon's start takes it. Saved again without a display: the
    // restore may pass one to this test's own session bus, if it has one.
    let service = service_address_in(&dir.path().join("run"));
    let no_display = Display::new();
    let saved_again = block_on({
        let (address, file) = (desktop.address.clone(), file.clone());
        async move {
            crate::session::keywait::save_for_next_start(
                &address,
                service.as_deref(),
                Some(&file),
                &no_display,
            )
            .await
            .map_err(|error| format!("{error:#}"))
        }
    })
    .expect("thread");
    assert_eq!(saved_again, Ok(true));
    let restore = {
        let paths = paths.clone();
        move || {
            let paths = paths.clone();
            block_on(async move { crate::session::keywait::restore_saved_attach(&paths).await })
                .expect("restore");
        }
    };
    restore();
    assert_eq!(attached().as_deref(), Some(desktop.address.as_str()));
    assert!(file.exists(), "a used file stays");
    save_attaches_in(None);
    set_attached(None);
}
