//! Starts the program the way the system does for a clicked link.

use std::process::{Command, Output, Stdio};

const PROGRAM: &str = env!("CARGO_BIN_EXE_viareto");

/// The program where it can show no windows. On Windows it is a copy without
/// the files of WinUI beside it.
fn without_windows(folder: &std::path::Path) -> std::path::PathBuf {
    if !cfg!(windows) {
        return PROGRAM.into();
    }
    let copy = folder.join("viareto.exe");
    if !copy.exists() {
        std::fs::copy(PROGRAM, &copy).unwrap();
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
fn nothing_after_the_switch_is_an_option() {
    let folder = tempfile::tempdir().unwrap();
    for text in ["--version", "--help", "--open-link", "javascript:alert(1)"] {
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
    use std::os::unix::fs::PermissionsExt as _;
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
            let mut command = Command::new(PROGRAM);
            command
                .args(arguments)
                .env("VIARETO_DATA_DIR", self.folder.path())
                .env("HOME", self.at("home"))
                .env("XDG_DATA_DIRS", self.at("share"))
                .env("XDG_CONFIG_HOME", self.at("config"))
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
        assert!(resident.0.wait().unwrap().success());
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
