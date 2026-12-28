//! Starts the program the way the system does for a clicked link.

use std::process::{Command, Output, Stdio};

fn program() -> &'static str {
    // The test desktop has these two binaries side by side. The build
    // machine's Cargo target directory does not exist in the container.
    #[cfg(all(target_os = "linux", feature = "plasma", not(feature = "gtk")))]
    if std::env::var_os("VIARETO_TEST_PACKED").is_some() {
        return "/checks/viareto";
    }
    env!("CARGO_BIN_EXE_viareto")
}

/// The program where it can show no windows. On Windows it is a copy without
/// the files of WinUI beside it.
fn without_windows(folder: &std::path::Path) -> std::path::PathBuf {
    if !cfg!(windows) {
        return program().into();
    }
    let copy = folder.join("viareto.exe");
    if !copy.exists() {
        std::fs::copy(program(), &copy).unwrap();
    }
    copy
}

fn start(folder: &std::path::Path, arguments: &[&str]) -> Output {
    Command::new(without_windows(folder))
        .args(arguments)
        .env("VIARETO_DATA_DIR", folder)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn the_help_keeps_the_two_commands_on_separate_lines() {
    let folder = tempfile::tempdir().unwrap();
    let output = start(folder.path(), &["--help"]);
    assert!(output.status.success(), "{output:?}");
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("\n\nUsage: viareto [LINK...]\n\n"), "{help}");
    assert!(help.ends_with(
        "\n  viareto-cli features    what is planned and built on each platform\n  viareto-cli --help      every command\n"
    ), "{help}");
}

#[test]
fn nothing_after_the_switch_is_an_option() {
    let folder = tempfile::tempdir().unwrap();
    for text in [
        "--version",
        "--help",
        "--open-link",
        #[cfg(all(target_os = "linux", feature = "plasma"))]
        viareto_platform_kde::CHECK_DISPLAY,
        "javascript:alert(1)",
    ] {
        let output = start(folder.path(), &["--open-link", text]);
        assert_eq!(output.status.code(), Some(1), "{text}: {output:?}");
        assert!(output.stdout.is_empty(), "{text}: {output:?}");
    }
}

#[test]
fn a_refused_command_is_a_failure_with_a_reason() {
    let folder = tempfile::tempdir().unwrap();
    for (text, why) in [
        ("viareto:erase", "no command \"erase\""),
        (
            "viareto:open?url=https://a.example/&app=/bin/sh",
            "\"/bin/sh\"",
        ),
        ("viareto:open?url=viareto:start", "inside"),
    ] {
        let output = start(folder.path(), &["--open-link", text]);
        assert_eq!(output.status.code(), Some(1), "{text}: {output:?}");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(said.contains(why), "{text}: {said}");
    }
}

#[cfg(target_os = "linux")]
mod with_a_fake_browser {
    use super::*;
    use std::fs;
    use std::io::{BufRead as _, BufReader};
    use std::os::unix::fs::PermissionsExt as _;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::process::Child;
    use std::thread;
    use std::time::{Duration, Instant};

    const SETTINGS: &str = r#"{
      "schema_version": 1,
      "primary": { "type": "browser", "browser": "firefox" },
      "rules": [
        { "id": "a", "name": "Private",
          "matchers": [{ "type": "domain", "values": ["secret.example"] }],
          "target": { "type": "private", "app": "firefox" } },
        { "id": "b", "name": "Ask",
          "matchers": [{ "type": "domain", "values": ["ask.example"] }],
          "target": { "type": "prompt" } }
      ]
    }"#;

    /// A desk with one browser, which writes down its arguments.
    struct Desk {
        folder: tempfile::TempDir,
    }

    impl Desk {
        fn new(settings: &str) -> Desk {
            let desk = Desk {
                folder: tempfile::tempdir().unwrap(),
            };
            fs::create_dir_all(desk.at("share/applications")).unwrap();
            let program = desk.at("firefox");
            fs::write(
                &program,
                format!(
                    "#!/bin/sh\nprintf '%s\\n' \"$@\" \"token=$XDG_ACTIVATION_TOKEN\" >> \"{}\"\n",
                    desk.text("log")
                ),
            )
            .unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
            fs::write(
                desk.at("share/applications/firefox.desktop"),
                format!(
                    "[Desktop Entry]\nType=Application\nName=Firefox\nExec={} %u\n\
                     MimeType=x-scheme-handler/https;\nCategories=WebBrowser;\n",
                    desk.text("firefox")
                ),
            )
            .unwrap();
            fs::write(desk.at("settings.json"), settings).unwrap();
            desk
        }

        fn at(&self, path: &str) -> PathBuf {
            self.folder.path().join(path)
        }

        fn text(&self, path: &str) -> String {
            self.at(path).to_str().unwrap().to_owned()
        }

        /// Without a screen the program has no windows.
        fn command(&self, arguments: &[&str]) -> Command {
            let mut command = self.command_on_screen(arguments);
            command.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
            command
        }

        fn command_on_screen(&self, arguments: &[&str]) -> Command {
            let mut command = Command::new(program());
            command
                .args(arguments)
                .env("VIARETO_DATA_DIR", self.folder.path())
                .env("HOME", self.at("home"))
                .env("XDG_DATA_DIRS", self.at("share"))
                .env("XDG_CONFIG_HOME", self.at("config"))
                // As on a system without a bus for screen readers.
                .env("GTK_A11Y", "test")
                .env_remove("XDG_ACTIVATION_TOKEN")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            command
        }

        /// The lines the browser wrote, once there are this many.
        fn wait_for(&self, count: usize) -> Vec<String> {
            let start = Instant::now();
            loop {
                let log = fs::read_to_string(self.at("log")).unwrap_or_default();
                if log.lines().count() >= count {
                    return log.lines().map(str::to_owned).collect();
                }
                assert!(start.elapsed() < Duration::from_secs(20), "{log}");
                thread::sleep(Duration::from_millis(20));
            }
        }
    }

    /// Opens the links and returns what the browser got and what the program
    /// said.
    fn open(settings: &str, links: &[&str]) -> (Vec<String>, String) {
        let desk = Desk::new(settings);
        let mut arguments = vec!["--open-link"];
        arguments.extend(links);
        let output = desk.command(&arguments).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let mut got = desk.wait_for(1);
        got.retain(|line| line != "token=");
        (got, String::from_utf8(output.stderr).unwrap())
    }

    /// The application that stays, ended with the test.
    struct Resident(Child);

    impl Drop for Resident {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn stay(desk: &Desk) -> Resident {
        wait_for_resident(desk, desk.command(&["--resident"]))
    }

    fn wait_for_resident(desk: &Desk, mut command: Command) -> Resident {
        let _ = fs::remove_file(desk.at("run/links.sock"));
        let resident = Resident(command.spawn().unwrap());
        let start = Instant::now();
        while !desk.at("run/links.sock").exists() {
            assert!(start.elapsed() < Duration::from_secs(20));
            thread::sleep(Duration::from_millis(10));
        }
        resident
    }

    #[cfg(all(feature = "plasma", not(feature = "gtk")))]
    #[test]
    fn a_failed_plasma_start_leaves_the_link_with_the_parent() {
        let desk = Desk::new(SETTINGS);
        // Qt can initialize this plugin, but it cannot show a real picker.
        // Leave the display named so the parent actually runs its check.
        let run = |args: &[&str]| {
            desk.command(args)
                .env("DISPLAY", ":test")
                .env("QT_QPA_PLATFORM", "offscreen")
                .output()
                .unwrap()
        };
        let check = run(&[viareto_platform_kde::CHECK_DISPLAY]);
        assert_eq!(check.status.code(), Some(1), "{check:?}");
        assert!(!desk.at("run").exists());
        let link = "https://secret.example/only-once";
        let click = run(&["--open-link", link]);
        assert!(click.status.success(), "{click:?}");
        assert_eq!(desk.wait_for(3), ["--private-window", link, "token="]);
        assert!(!desk.at("run/links.sock").exists());
    }

    #[test]
    fn the_history_is_written_only_when_it_is_on() {
        for (keep, is_there) in [(true, true), (false, false)] {
            let desk = Desk::new(&SETTINGS.replace(
                "\"rules\"",
                &format!("\"history\": {{ \"keep\": {keep} }}, \"rules\""),
            ));
            let output = desk
                .command(&["--open-link", "https://a.example/"])
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert_eq!(desk.at("history.json").exists(), is_there);
        }
    }

    /// The one who waits for it is another process.
    #[test]
    fn a_test_link_is_noted_and_opens_nowhere() {
        use viareto_core::ports::Trials as _;

        let desk = Desk::new(SETTINGS);
        let sender = viareto_system::Surroundings::at(&desk.at("run"));
        let mut resident = None;
        for count in 1..=2 {
            let trial = sender.begin().unwrap();
            let output = desk
                .command(&["--open-link", trial.link().as_str(), "https://a.example/"])
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(sender.wait(&trial, Duration::from_secs(20)).is_some());
            sender.end(&trial);
            let mut links = desk.wait_for(count * 2);
            links.retain(|line| line != "token=");
            assert_eq!(links, vec!["https://a.example/"; count]);
            // Then the same with the running application.
            resident.get_or_insert_with(|| stay(&desk));
        }
    }

    /// Nobody could look at the rules first, and a browser would show their
    /// text.
    #[test]
    fn a_file_with_rules_opens_no_browser() {
        let desk = Desk::new(SETTINGS);
        let output = desk
            .command(&["--open-link", "/tmp/Some.viareto-rules"])
            .output()
            .unwrap();
        assert!(!output.status.success());
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(said.contains("viareto-cli rules import"), "{said}");
        assert!(!desk.at("log").exists());
    }

    /// The file manager passes the path of a page.
    #[test]
    fn a_local_page_opens_by_the_rules() {
        let desk = Desk::new(&SETTINGS.replace(
            r#""values": ["secret.example"]"#,
            r#""values": ["secret.example"] },
               { "type": "prefix", "values": ["file:///srv/private/"]"#,
        ));
        for (path, expected) in [
            (
                "/tmp/m\u{e1}j #1.html?a=1",
                vec!["file:///tmp/m%C3%A1j%20%231.html%3Fa=1"],
            ),
            (
                "/srv/private/a.html",
                vec!["--private-window", "file:///srv/private/a.html"],
            ),
        ] {
            let _ = fs::remove_file(desk.at("log"));
            let output = desk.command(&["--open-link", path]).output().unwrap();
            assert!(output.status.success(), "{output:?}");
            let mut got = desk.wait_for(expected.len() + 1);
            got.retain(|line| line != "token=");
            assert_eq!(got, expected);
        }
    }

    #[test]
    fn the_running_program_opens_every_click_once() {
        let desk = Desk::new(SETTINGS);
        let resident = stay(&desk);
        opens_every_click_once(&desk);

        // After it ended, the program that gets the click does the work.
        drop(resident);
        let output = desk
            .command(&["--open-link", "https://a.example/late"])
            .output()
            .unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{output:?}"
        );
        assert!(
            desk.wait_for(18)
                .contains(&"https://a.example/late".to_owned())
        );
        // And the next one finds nothing in its way.
        let _resident = stay(&desk);
        let output = desk
            .command(&["--open-link", "https://a.example/again"])
            .output()
            .unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{output:?}"
        );
        assert!(
            desk.wait_for(20)
                .contains(&"https://a.example/again".to_owned())
        );
    }

    /// The application with its windows shows them, so it needs a screen that
    /// nobody uses.
    #[test]
    fn the_application_with_windows_does_the_same() {
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
            return;
        }
        let desk = Desk::new(SETTINGS);
        // A click starts the application, and opens in it.
        let link = "https://a.example/first";
        let command = desk.command_on_screen(&["--open-link", link]);
        let mut resident = wait_for_resident(&desk, command);
        assert_eq!(desk.wait_for(2)[0], link);
        fs::remove_file(desk.at("log")).unwrap();
        opens_every_click_once(&desk);

        // A second start shows the window of the first and ends. The list of
        // apps starts the command for links without one.
        for arguments in [&[][..], &["--open-link"]] {
            let second = desk.command_on_screen(arguments).output().unwrap();
            assert!(
                second.status.success() && second.stderr.is_empty(),
                "{second:?}"
            );
        }
        // A link for the picker waits for the user and opens nowhere.
        let asked = desk
            .command(&["--open-link", "https://ask.example/"])
            .output()
            .unwrap();
        assert!(asked.status.success(), "{asked:?}");
        thread::sleep(Duration::from_millis(500));
        assert_eq!(desk.wait_for(16).len(), 16);

        // It ends when the session does.
        let process = resident.0.id().to_string();
        let killed = Command::new("kill").arg(process).status().unwrap();
        assert!(killed.success());
        let ended = resident.0.wait().unwrap();
        assert!(ended.success(), "{ended:?}");
    }

    /// A session that was started from a console may have no bus.
    #[test]
    fn the_application_needs_no_bus() {
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
            return;
        }
        let desk = Desk::new(SETTINGS);
        let mut command = desk.command_on_screen(&["--resident"]);
        let nowhere = format!("unix:path={}", desk.text("no-bus"));
        command.env("DBUS_SESSION_BUS_ADDRESS", nowhere);
        let mut resident = wait_for_resident(&desk, command);
        opens_every_click_once(&desk);
        assert!(resident.0.try_wait().unwrap().is_none());
    }

    /// The user clicks while the application ends. The program for a click
    /// after that does the work itself.
    #[test]
    fn no_click_is_lost_when_the_application_ends() {
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
            return;
        }
        for round in 0..5 {
            let desk = Desk::new(SETTINGS);
            let mut resident = wait_for_resident(&desk, desk.command_on_screen(&["--resident"]));
            let link = |index| format!("https://a.example/{round}/{index}");
            // This one is answered when the application has started. Before
            // that the signal would end it at once.
            let first = desk.command(&["--open-link", &link(0)]).output().unwrap();
            assert!(first.status.success(), "{first:?}");
            let mut clicks = Vec::new();
            for index in 1..30 {
                let mut click = desk.command(&["--open-link", &link(index)]);
                clicks.push(click.spawn().unwrap());
                if index == 10 {
                    let process = resident.0.id().to_string();
                    assert!(
                        Command::new("kill")
                            .arg(process)
                            .status()
                            .unwrap()
                            .success()
                    );
                }
                thread::sleep(Duration::from_millis(3));
            }
            for click in clicks {
                let output = click.wait_with_output().unwrap();
                assert!(output.status.success(), "{output:?}");
            }
            let ended = resident.0.wait().unwrap();
            assert!(ended.success(), "{ended:?}");
            thread::sleep(Duration::from_millis(300));
            let mut got = desk.wait_for(1);
            got.retain(|line| line != "token=");
            got.sort_unstable();
            let mut wanted: Vec<String> = (0..30).map(link).collect();
            wanted.sort_unstable();
            assert_eq!(got, wanted, "round {round}");
        }
    }

    /// Sway without a screen, in a folder of its own. It ends with the test.
    struct Compositor {
        process: Child,
        runtime: PathBuf,
    }

    impl Drop for Compositor {
        fn drop(&mut self) {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }

    impl Compositor {
        /// `None` where Sway is not installed.
        fn start(desk: &Desk) -> Option<Compositor> {
            let runtime = desk.at("compositor");
            fs::create_dir_all(&runtime).unwrap();
            fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
            let settings = desk.at("sway");
            fs::write(&settings, "xwayland disable\n").unwrap();
            let process = Command::new("sway")
                .arg("--config")
                .arg(settings)
                .env("XDG_RUNTIME_DIR", &runtime)
                .env("SWAYSOCK", runtime.join("sway.sock"))
                .env("WLR_BACKENDS", "headless")
                .env("WLR_LIBINPUT_NO_DEVICES", "1")
                .env("WLR_RENDERER", "pixman")
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()?;
            let compositor = Compositor { process, runtime };
            let start = Instant::now();
            while !compositor.runtime.join("wayland-1").exists() {
                assert!(start.elapsed() < Duration::from_secs(20));
                thread::sleep(Duration::from_millis(20));
            }
            Some(compositor)
        }

        fn tell(&self, command: &[&str]) {
            let output = Command::new("swaymsg")
                .arg("--socket")
                .arg(self.runtime.join("sway.sock"))
                .args(command)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
        }
    }

    /// Exercise the shipped entry point. GTK's protocol adapter needs
    /// the program's linker order. Qt has to keep a picker that can
    /// arrive on the socket before its QML controller is ready.
    #[test]
    fn the_picker_is_a_surface_above_the_windows() {
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
            return;
        }
        let desk = Desk::new(SETTINGS);
        let Some(compositor) = Compositor::start(&desk) else {
            assert!(std::env::var_os("CI").is_none(), "CI needs Sway");
            return;
        };
        // Some versions of Sway end when a normal window comes while there is no
        // output, and the welcome window would be one.
        fs::write(desk.at("memory.json"), r#"{ "welcomed": true }"#).unwrap();
        let mut command = desk.command_on_screen(&["--resident"]);
        command
            .env("XDG_RUNTIME_DIR", &compositor.runtime)
            .env("WAYLAND_DISPLAY", "wayland-1")
            .env("GDK_BACKEND", "wayland")
            .env("QT_QPA_PLATFORM", "wayland")
            .env("QT_QUICK_BACKEND", "software")
            .env("GSK_RENDERER", "cairo")
            // Every request goes to the standard error.
            .env("WAYLAND_DEBUG", "client")
            .stderr(fs::File::create(desk.at("requests")).unwrap());
        let mut resident = wait_for_resident(&desk, command);
        // Counts the pickers that the compositor has shown.
        let wait_for_pickers = |count: usize| {
            let start = Instant::now();
            loop {
                let requests = fs::read_to_string(desk.at("requests")).unwrap();
                let made = |line: &&str| {
                    line.contains("get_layer_surface(") && line.contains("\"viareto-picker\"")
                };
                let made = requests.lines().filter(made);
                // `new id zwlr_layer_surface_v1#51, wl_surface#48, …`
                let shown = made.filter(|line| {
                    let surface = line.split(['#', '@', ',']).find_map(|part| {
                        let number = part.trim();
                        (!number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
                            .then_some(number)
                    });
                    let surface = surface.unwrap_or_default();
                    ["#", "@"].iter().any(|mark| {
                        requests.contains(&format!(
                            "-> zwlr_layer_surface_v1{mark}{surface}.ack_configure("
                        ))
                    })
                });
                if shown.count() >= count {
                    return;
                }
                assert!(start.elapsed() < Duration::from_secs(20), "{requests}");
                thread::sleep(Duration::from_millis(50));
            }
        };
        let asked = desk
            .command(&["--open-link", "https://ask.example/"])
            .output()
            .unwrap();
        assert!(asked.status.success(), "{asked:?}");
        wait_for_pickers(1);

        // The question does not go with the screen that it was on.
        compositor.tell(&["output", "*", "disable"]);
        thread::sleep(Duration::from_millis(500));
        compositor.tell(&["output", "*", "enable"]);
        wait_for_pickers(2);
        assert!(!desk.at("log").exists());
        assert!(resident.0.try_wait().unwrap().is_none());
    }

    /// What the bus knows about the screen.
    #[derive(Clone, Copy, PartialEq)]
    enum Screen {
        Known,
        /// The bus does not know the only one.
        Hidden,
        /// There are several, and the bus knows none.
        Several,
    }

    /// A session bus of its own, which can start Viareto. It ends with the
    /// test.
    struct Bus {
        daemon: Child,
        address: String,
        _compositors: Vec<UnixListener>,
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
        }
    }

    impl Bus {
        fn start(desk: &Desk, screen: Screen) -> Bus {
            // Not the compositor of the person who runs the test.
            let runtime = desk.at("runtime");
            fs::create_dir_all(&runtime).unwrap();
            // Without a variable GTK asks `wayland-0`, and nobody answers here.
            let count = if screen == Screen::Several { 2 } else { 0 };
            let compositors = (1..=count)
                .map(|number| {
                    UnixListener::bind(runtime.join(format!("wayland-{number}"))).unwrap()
                })
                .collect();
            let services = desk.at("home/.local/share/dbus-1/services");
            fs::create_dir_all(&services).unwrap();
            fs::write(
                services.join("com.stokaro.viareto.service"),
                format!(
                    "[D-BUS Service]\nName=com.stokaro.viareto\nExec='{}' --dbus-service\n",
                    program()
                ),
            )
            .unwrap();
            // What it starts has its variables.
            let like = match screen {
                Screen::Known => desk.command_on_screen(&[]),
                Screen::Hidden | Screen::Several => desk.command(&[]),
            };
            let mut command = Command::new("dbus-daemon");
            for (name, value) in like.get_envs() {
                match value {
                    Some(value) => command.env(name, value),
                    None => command.env_remove(name),
                };
            }
            command
                .args(["--session", "--nofork", "--print-address"])
                .env("XDG_DATA_HOME", desk.at("home/.local/share"));
            if screen != Screen::Known {
                command.env("XDG_RUNTIME_DIR", &runtime);
            }
            let mut daemon = command
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(fs::File::create(desk.at("bus.log")).unwrap())
                .spawn()
                .expect("dbus-daemon is installed");
            let mut address = String::new();
            BufReader::new(daemon.stdout.take().unwrap())
                .read_line(&mut address)
                .unwrap();
            let address = address.trim().to_owned();
            Bus {
                daemon,
                address,
                _compositors: compositors,
            }
        }

        fn call(&self, name: &str, path: &str, method: &str, arguments: &[&str]) -> Child {
            Command::new("gdbus")
                .args(["call", "--address", &self.address, "--dest", name])
                .args(["--object-path", path, "--method", method])
                .args(arguments)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("gdbus is installed")
        }

        fn viareto(&self, method: &str, arguments: &[&str]) -> Child {
            let method = format!("org.freedesktop.Application.{method}");
            self.call(
                "com.stokaro.viareto",
                "/com/stokaro/viareto",
                &method,
                arguments,
            )
        }

        /// The number of the process that has the name.
        fn process(&self) -> String {
            let answer = is_answered(self.call(
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus.GetConnectionUnixProcessID",
                &["com.stokaro.viareto"],
            ));
            // It looks like "(uint32 4711,)".
            let number = answer.trim().trim_end_matches(",)").rsplit(' ').next();
            number.unwrap().to_owned()
        }

        /// Ends the application as the end of a session does.
        fn end_viareto(&self) {
            let process = self.process();
            let killed = Command::new("kill").arg(&process).status().unwrap();
            assert!(killed.success());
            wait_for_end(&process);
        }

        /// The bus ends before the program that it started.
        fn end(mut self, desk: &Desk) {
            let process = self.process();
            self.daemon.kill().unwrap();
            wait_for_end(&process);
            let said = fs::read_to_string(desk.at("bus.log")).unwrap();
            assert!(!said.contains("panicked"), "{said}");
        }

        fn open(&self, link: &str, token: &str) -> Child {
            let about = format!("{{'activation-token': <'{token}'>}}");
            self.viareto("Open", &[&format!("['{link}']"), &about])
        }
    }

    fn wait_for_end(process: &str) {
        let start = Instant::now();
        // A program that has ended has no command any more.
        while fs::read(format!("/proc/{process}/cmdline")).is_ok_and(|line| !line.is_empty()) {
            assert!(start.elapsed() < Duration::from_secs(20), "it stays");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn is_answered(call: Child) -> String {
        let output = call.wait_with_output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    /// Four links at once, the first of which starts the program.
    fn opens_every_call_once(desk: &Desk, bus: &Bus) {
        let link = |index| format!("https://a.example/{index}");
        let calls: Vec<Child> = (0..4)
            .map(|index| bus.open(&link(index), &format!("token-{index}")))
            .collect();
        for call in calls {
            is_answered(call);
        }
        desk.wait_for(8);
        thread::sleep(Duration::from_millis(300));
        let got = desk.wait_for(8);
        assert_eq!(got.len(), 8, "{got:?}");
        for index in 0..4 {
            assert!(got.contains(&link(index)), "{got:?}");
            assert!(got.contains(&format!("token=token-{index}")), "{got:?}");
        }
        fs::remove_file(desk.at("log")).unwrap();
    }

    #[test]
    fn a_link_over_the_bus_opens_without_windows() {
        let desk = Desk::new(SETTINGS);
        let bus = Bus::start(&desk, Screen::Several);
        opens_every_call_once(&desk, &bus);
        // A resident application that is not on the bus gets the links.
        let _resident = stay(&desk);
        opens_every_call_once(&desk, &bus);
        bus.end(&desk);
    }

    #[test]
    fn a_link_over_the_bus_starts_the_application() {
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
            return;
        }
        let desk = Desk::new(SETTINGS);
        let bus = Bus::start(&desk, Screen::Known);
        opens_every_call_once(&desk, &bus);
        opens_every_call_once(&desk, &bus);
        is_answered(bus.viareto("Activate", &["{}"]));
        // The program on the command line finds the same application.
        let link = "https://a.example/late";
        let late = desk.command(&["--open-link", link]).output().unwrap();
        assert!(late.status.success() && late.stderr.is_empty(), "{late:?}");
        assert_eq!(desk.wait_for(2), [link, "token="]);

        bus.end_viareto();
        assert!(!desk.at("run").exists());
        // The next link starts it once more.
        fs::remove_file(desk.at("log")).unwrap();
        is_answered(bus.open("https://secret.example/", "t"));
        assert_eq!(
            desk.wait_for(3),
            ["--private-window", "https://secret.example/", "token=t"]
        );
        bus.end(&desk);
    }

    #[test]
    fn a_program_of_the_bus_finds_the_only_screen() {
        // A server for X11, and no compositor of Wayland.
        let has_server = std::env::var_os("DISPLAY").is_some();
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none() || !has_server {
            return;
        }
        let servers = fs::read_dir("/tmp/.X11-unix").unwrap().flatten();
        let answering = servers.filter(|server| UnixStream::connect(server.path()).is_ok());
        assert_eq!(answering.count(), 1, "this test needs the only X server");
        let desk = Desk::new(SETTINGS);
        let bus = Bus::start(&desk, Screen::Hidden);
        opens_every_call_once(&desk, &bus);
        let environment = fs::read(format!("/proc/{}/environ", bus.process())).unwrap();
        let screen = format!("DISPLAY={}", std::env::var("DISPLAY").unwrap());
        assert!(
            environment
                .split(|byte| *byte == 0)
                .any(|entry| entry == screen.as_bytes()),
            "{}",
            String::from_utf8_lossy(&environment)
        );
        bus.end(&desk);
    }

    fn opens_every_click_once(desk: &Desk) {
        // A second one does not start.
        let second = desk.command(&["--resident"]).output().unwrap();
        assert_eq!(second.status.code(), Some(1), "{second:?}");

        let clicks: Vec<(Child, String)> = (0..8)
            .map(|index| {
                let link = format!("https://a.example/{index}");
                let child = desk
                    .command(&["--open-link", &link])
                    .env("XDG_ACTIVATION_TOKEN", format!("token-{index}"))
                    .spawn()
                    .unwrap();
                (child, link)
            })
            .collect();
        for (child, _) in clicks {
            let output = child.wait_with_output().unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(output.stderr.is_empty(), "{output:?}");
        }
        let got = desk.wait_for(16);
        assert_eq!(got.len(), 16, "{got:?}");
        for index in 0..8 {
            // Each browser got the link with the token of its own click.
            let at = got
                .iter()
                .position(|line| *line == format!("https://a.example/{index}"))
                .unwrap();
            assert!(
                got[at..].contains(&format!("token=token-{index}")),
                "{got:?}"
            );
        }
    }

    #[test]
    fn a_link_takes_the_whole_way() {
        let (got, said) = open(SETTINGS, &["https://a.example/?utm_source=x&b=1"]);
        assert_eq!(got, ["https://a.example/?b=1"]);
        assert_eq!(said, "");
        let (got, _) = open(SETTINGS, &["https://secret.example/"]);
        assert_eq!(got, ["--private-window", "https://secret.example/"]);
    }

    #[test]
    fn a_command_takes_the_whole_way() {
        let (got, said) = open(
            SETTINGS,
            &["viareto:open?url=https%3A%2F%2Fa.example%2F%3Fb%3D1&app=firefox&private"],
        );
        assert_eq!(got, ["--private-window", "https://a.example/?b=1"]);
        assert_eq!(said, "");
    }

    #[test]
    fn a_link_opens_whatever_is_wrong() {
        let (got, said) = open(SETTINGS, &["https://ask.example/"]);
        assert_eq!(got, ["https://ask.example/"]);
        assert!(said.contains("the picker"), "{said}");
        let (got, said) = open("{ broken", &["https://a.example/"]);
        assert_eq!(got, ["https://a.example/"]);
        assert!(said.contains("settings"), "{said}");
    }
}
