//! The program on Windows with its real windows, a fake browser and clicks as
//! the system sends them.
//!
//! The fake is a copy of this program: under the name `fake browser` it writes
//! its arguments to a file beside itself, one per line. Windows has one list
//! of browsers for all programs of a user, and the windows are on the screen,
//! so the test needs `VIARETO_TEST_SCREEN`.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    on::main();
}

#[cfg(windows)]
mod on {
    use std::fs::{self, File, OpenOptions};
    use std::io::{Read as _, Write as _};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Output, Stdio};
    use std::thread;
    use std::time::{Duration, Instant};

    use windows_registry::CURRENT_USER;

    const FAKE: &str = "fake browser";
    const PROGRAM: &str = env!("CARGO_BIN_EXE_viareto");
    const SETTINGS: &str = r#"{
      "schema_version": 1,
      "primary": { "type": "browser", "browser": "Waterfox" },
      "links": { "expand": false },
      "rules": [
        { "id": "a", "name": "Private",
          "matchers": [{ "type": "domain", "values": ["secret.example"] }],
          "target": { "type": "private", "app": "Waterfox" } },
        { "id": "b", "name": "Ask",
          "matchers": [{ "type": "domain", "values": ["ask.example"] }],
          "target": { "type": "prompt" } }
      ]
    }"#;

    /// Asks the window that Windows talks to whether the session may end, and
    /// says then that it does.
    const END_OF_SESSION: &str = r#"
        $ErrorActionPreference = "Stop"
        Add-Type -Namespace Viareto -Name Window -MemberDefinition '
          [DllImport("user32.dll", CharSet = CharSet.Unicode)]
          public static extern IntPtr FindWindow(string kind, IntPtr title);
          [DllImport("user32.dll", CharSet = CharSet.Unicode)]
          public static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr wide, IntPtr narrow);'
        $window = [Viareto.Window]::FindWindow("ViaretoTray", [IntPtr]::Zero)
        if ($window -eq [IntPtr]::Zero) { throw "no window" }
        $may = [Viareto.Window]::SendMessage($window, 0x11, [IntPtr]::Zero, [IntPtr]::Zero)
        if ($may -ne [IntPtr]1) { throw "it wants to stay" }
        [void][Viareto.Window]::SendMessage($window, 0x16, [IntPtr]1, [IntPtr]::Zero)
    "#;

    pub fn main() {
        let program = std::env::current_exe().expect("this program has a path");
        if program.file_stem().is_some_and(|name| name == FAKE) {
            record(&program);
            return;
        }
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
            eprintln!("skipped: it needs VIARETO_TEST_SCREEN");
            return;
        }
        let cases: [(&str, fn()); 6] = [
            ("a link opens without windows", a_link_opens_without_windows),
            (
                "a click starts the application",
                a_click_starts_the_application,
            ),
            (
                "it stays from the start of the session",
                it_stays_from_the_start,
            ),
            (
                "a local page opens by the rules",
                a_local_page_opens_by_the_rules,
            ),
            ("a copied link gets tidy", a_copied_link_gets_tidy),
            ("it ends while it starts", it_ends_while_it_starts),
        ];
        for (name, case) in cases {
            case();
            println!("ok: {name}");
        }
    }

    fn record(program: &Path) {
        let mut text = String::new();
        for argument in std::env::args().skip(1) {
            text.push_str(&argument);
            text.push('\n');
        }
        // One launch can contribute several lines. On Windows a handle
        // opened for append alone cannot lock the file.
        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(program.with_file_name("log"))
            .unwrap();
        file.lock().unwrap();
        file.write_all(text.as_bytes())
            .expect("the log takes the arguments");
    }

    /// A folder with Viareto's data and one browser registration of its own.
    struct Desk {
        home: tempfile::TempDir,
        browser: String,
        key: String,
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            // Leave a registration alone if another program replaced it.
            let name = CURRENT_USER
                .open(&self.key)
                .and_then(|key| key.get_string(""));
            if name.is_ok_and(|name| name == self.label()) {
                let _ = CURRENT_USER.remove_tree(&self.key);
            }
        }
    }

    impl Desk {
        fn new() -> Desk {
            // A suffix in this format still identifies a Firefox-family
            // browser. Never borrow the actual Waterfox key, even briefly.
            let home = tempfile::Builder::new()
                .prefix("Viareto")
                .rand_bytes(14)
                .tempdir()
                .unwrap();
            let suffix = home.path().file_name().unwrap().to_str().unwrap();
            assert!(suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
            let browser = format!("Waterfox-{suffix}");
            let key = format!(r"Software\Clients\StartMenuInternet\{browser}");
            let error = CURRENT_USER
                .open(&key)
                .expect_err("the test needs its own registration");
            assert_eq!(
                std::io::Error::from(error).kind(),
                std::io::ErrorKind::NotFound
            );
            let desk = Desk { home, browser, key };
            let fake = desk.at(&format!("{FAKE}.exe"));
            fs::copy(std::env::current_exe().unwrap(), &fake).unwrap();
            let set = |path: &str, text: &str| {
                CURRENT_USER
                    .create(format!("{}{path}", desk.key))
                    .and_then(|key| key.set_string("", text))
                    .expect("the registry takes a value");
            };
            set("", &desk.label());
            set(r"\shell\open\command", &format!("\"{}\"", fake.display()));
            fs::write(desk.at("settings.json"), desk.settings()).unwrap();
            fs::write(desk.at("memory.json"), r#"{ "welcomed": true }"#).unwrap();
            desk
        }

        fn label(&self) -> String {
            format!("Viareto Test Browser {}", self.browser)
        }

        fn settings(&self) -> String {
            SETTINGS.replace("Waterfox", &self.browser)
        }

        fn at(&self, path: &str) -> PathBuf {
            self.home.path().join(path)
        }

        fn command(&self, program: impl AsRef<Path>, arguments: &[&str]) -> Command {
            let mut command = Command::new(program.as_ref());
            command
                .args(arguments)
                .env("VIARETO_DATA_DIR", self.home.path())
                .env("APPDATA", self.home.path())
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            command
        }

        /// Starts the program and waits for its end.
        fn run(&self, arguments: &[&str]) -> Output {
            let child = self.command(PROGRAM, arguments).spawn().unwrap();
            finished(child, arguments)
        }

        fn got(&self) -> Vec<String> {
            let mut file = match File::open(self.at("log")) {
                Ok(file) => file,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
                Err(error) => panic!("cannot read the test browser's log: {error}"),
            };
            file.lock_shared().unwrap();
            let mut log = String::new();
            file.read_to_string(&mut log).unwrap();
            log.lines().map(str::to_owned).collect()
        }

        /// Compare the application's reports with the independent browser
        /// record. Order can vary. A repeated URL cannot stand in for a
        /// missing one, even if the total is right.
        fn check_burst(&self, wanted: &[String]) {
            use viareto_core::{history, waiting};
            use viareto_system::store::FileStore;

            let store = FileStore::in_folder(self.home.path());
            let start = Instant::now();
            let mut wanted = wanted.to_vec();
            wanted.sort_unstable();
            loop {
                let mut browser = self.got();
                let mut opened: Vec<_> = history::read(&store)
                    .unwrap()
                    .into_iter()
                    .map(|entry| entry.link.as_str().to_owned())
                    .collect();
                opened.sort_unstable();
                browser.sort_unstable();
                if browser == wanted && opened == wanted {
                    return;
                }
                if start.elapsed() >= Duration::from_secs(30)
                    || (browser.len() >= wanted.len() && opened.len() >= wanted.len())
                {
                    // Report only the paths of this test's synthetic links.
                    let paths = |links: &[String]| {
                        links
                            .iter()
                            .map(|link| {
                                link.strip_prefix("https://a.example/")
                                    .unwrap_or("other")
                                    .to_owned()
                            })
                            .collect::<Vec<_>>()
                    };
                    let pending = waiting::List::read(&store).len();
                    panic!(
                        "expected {:?}, application history {:?}, test browser {:?}, {pending} pending",
                        paths(&wanted),
                        paths(&opened),
                        paths(&browser)
                    );
                }
                thread::sleep(Duration::from_millis(50));
            }
        }

        /// What the browser got, once there is this much.
        fn wait_for(&self, count: usize) -> Vec<String> {
            let start = Instant::now();
            loop {
                let got = self.got();
                if got.len() >= count {
                    return got;
                }
                assert!(start.elapsed() < Duration::from_secs(30), "{got:?}");
                thread::sleep(Duration::from_millis(50));
            }
        }
    }

    /// Waits for a program that has to end by itself.
    #[track_caller]
    fn finished(mut child: Child, what: &[&str]) -> Output {
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if start.elapsed() > Duration::from_secs(30) {
                let _ = child.kill();
                panic!("{what:?} does not end");
            }
            thread::sleep(Duration::from_millis(20));
        }
        child.wait_with_output().unwrap()
    }

    #[track_caller]
    fn is_fine(output: &Output) {
        let is_silent = output.stdout.is_empty() && output.stderr.is_empty();
        assert!(output.status.success() && is_silent, "{output:?}");
    }

    /// The application that stays. It ends with the test.
    struct Resident(Option<Child>);

    impl Resident {
        fn start(desk: &Desk, arguments: &[&str]) -> Resident {
            let child = desk.command(PROGRAM, arguments).spawn().unwrap();
            let mut resident = Resident(Some(child));
            let start = Instant::now();
            while !desk.at("run/links.sock").exists() {
                let status = resident.0.as_mut().unwrap().try_wait().unwrap();
                assert_eq!(status, None, "it has ended");
                assert!(start.elapsed() < Duration::from_secs(30));
                thread::sleep(Duration::from_millis(20));
            }
            resident
        }

        /// Tells it that the session ends, as Windows does, and waits for
        /// its end.
        fn end(mut self) -> Output {
            let told = Command::new("powershell")
                .args(["-NoProfile", "-Command", END_OF_SESSION])
                .output()
                .unwrap();
            assert!(told.status.success(), "{told:?}");
            finished(self.0.take().unwrap(), &["the application"])
        }
    }

    impl Drop for Resident {
        fn drop(&mut self) {
            if let Some(child) = &mut self.0 {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    /// The files of WinUI are beside the program that was built, and not
    /// beside this copy.
    fn a_link_opens_without_windows() {
        let desk = Desk::new();
        let alone = desk.at("viareto.exe");
        fs::copy(PROGRAM, &alone).unwrap();
        // The program does not wait for the browser, so the second link waits
        // until the first one has arrived.
        for (link, lines) in [
            ("https://a.example/?utm_source=x&b=1", 1),
            ("https://secret.example/", 3),
        ] {
            let child = desk
                .command(&alone, &["--open-link", link])
                .spawn()
                .unwrap();
            is_fine(&finished(child, &[link]));
            desk.wait_for(lines);
        }
        let wanted = [
            "https://a.example/?b=1",
            "--private-window",
            "https://secret.example/",
        ];
        assert_eq!(desk.got(), wanted);
        // Nobody can be asked, and the link opens all the same.
        let link = "https://ask.example/";
        let child = desk
            .command(&alone, &["--open-link", link])
            .spawn()
            .unwrap();
        let output = finished(child, &[link]);
        assert!(output.status.success(), "{output:?}");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(said.contains("the picker"), "{said}");
        assert_eq!(desk.wait_for(4)[3], link);
    }

    fn a_click_starts_the_application() {
        let desk = Desk::new();
        let first = "https://a.example/first";
        let resident = Resident::start(&desk, &["--open-link", first]);
        assert_eq!(desk.wait_for(1), [first]);
        takes_every_click_once(&desk, 1);

        // A second start shows the settings of the first and ends.
        is_fine(&desk.run(&[]));
        // A link for the picker waits for the user and opens nowhere. When the
        // session ends, nobody has chosen a place for it.
        is_fine(&desk.run(&["--open-link", "https://ask.example/"]));
        thread::sleep(Duration::from_secs(1));
        assert_eq!(desk.got().len(), 9);
        is_fine(&resident.end());
        assert_eq!(desk.got().len(), 9);
        assert!(!desk.at("run").exists(), "it leaves files behind");

        // The next click finds nothing in its way. It can be a command too.
        let command = |link| format!("viareto:open?url={link}&app={}", desk.browser);
        let late = "https://a.example/late";
        let resident = Resident::start(&desk, &["--open-link", &command(late)]);
        assert_eq!(desk.wait_for(10)[9], late);
        let later = "https://ask.example/later";
        is_fine(&desk.run(&["--open-link", &command(later)]));
        assert_eq!(desk.wait_for(11)[10], later);
        is_fine(&resident.end());
    }

    /// The Explorer passes the path of a page.
    fn a_local_page_opens_by_the_rules() {
        let desk = Desk::new();
        let private = desk.settings().replace(
            r#""values": ["secret.example"]"#,
            r#""values": ["secret.example"] },
               { "type": "prefix", "values": ["file:///C:/private/"]"#,
        );
        fs::write(desk.at("settings.json"), private).unwrap();
        let resident = Resident::start(&desk, &["--resident"]);
        let mut wanted: Vec<&str> = Vec::new();
        for (path, page) in [
            (
                "C:\\pages\\z\u{142}oty \u{672c} #1 100%.html",
                "file:///C:/pages/z%C5%82oty%20%E6%9C%AC%20%231%20100%25.html",
            ),
            (
                r"C:\private\a & b.xhtml",
                "file:///C:/private/a%20&%20b.xhtml",
            ),
        ] {
            is_fine(&desk.run(&["--open-link", path]));
            if page.contains("private") {
                wanted.push("--private-window");
            }
            wanted.push(page);
            assert_eq!(desk.wait_for(wanted.len()), wanted);
        }
        is_fine(&resident.end());
    }

    /// The application looks at the clipboard when Windows tells about it.
    fn a_copied_link_gets_tidy() {
        if std::env::var_os("VIARETO_TEST_CLIPBOARD").is_none() {
            eprintln!("skipped: it needs VIARETO_TEST_CLIPBOARD");
            return;
        }
        let desk = Desk::new();
        let clean = r#""clipboard": { "clean": true }, "rules""#;
        let settings = desk.settings().replace("\"rules\"", clean);
        fs::write(desk.at("settings.json"), settings).unwrap();
        let resident = Resident::start(&desk, &["--resident"]);
        let powershell = |script: &str| {
            let mut command = Command::new("powershell");
            let output = command.args(["-NoProfile", "-Command", script]).output();
            String::from_utf8(output.unwrap().stdout).unwrap()
        };
        for number in 1..=2 {
            let link = format!("https://a.example/?id={number}");
            powershell(&format!("Set-Clipboard '{link}&utm_source=x'"));
            let start = Instant::now();
            while powershell("Get-Clipboard").trim_end() != link {
                assert!(start.elapsed() < Duration::from_secs(20));
            }
        }
        is_fine(&resident.end());
    }

    /// An installer can come at any moment, also before there is a window that
    /// could hear it.
    fn it_ends_while_it_starts() {
        let desk = Desk::new();
        for pause in [0, 50, 200, 500, 1000, 3000] {
            let resident = desk.command(PROGRAM, &["--resident"]).spawn().unwrap();
            let mut resident = Resident(Some(resident));
            thread::sleep(Duration::from_millis(pause));
            is_fine(&desk.run(&["--before-update"]));
            let mut child = resident.0.take().unwrap();
            let status = child.try_wait().unwrap();
            assert!(status.is_some(), "it still runs after {pause} ms");
            is_fine(&child.wait_with_output().unwrap());
        }
    }

    /// Eight programs at once bring a link each.
    fn takes_every_click_once(desk: &Desk, before: usize) -> Vec<String> {
        let links: Vec<String> = (0..8)
            .map(|number| format!("https://a.example/{number}"))
            .collect();
        let clicks: Vec<Child> = links
            .iter()
            .map(|link| {
                let mut command = desk.command(PROGRAM, &["--open-link", link]);
                command.spawn().unwrap()
            })
            .collect();
        for click in clicks {
            is_fine(&finished(click, &["a click"]));
        }
        let mut got = desk.wait_for(before + 8).split_off(before);
        got.sort_unstable();
        assert_eq!(got, links);
        links
    }

    fn it_stays_from_the_start() {
        let desk = Desk::new();
        let settings = desk
            .settings()
            .replace("\"rules\"", r#""history": { "keep": true }, "rules""#);
        fs::write(desk.at("settings.json"), settings).unwrap();
        let resident = Resident::start(&desk, &["--resident"]);
        let mut wanted = takes_every_click_once(&desk, 0);
        // A program starts for each click, so it has to be quick.
        for number in 0..5 {
            let link = format!("https://a.example/quick/{number}");
            let start = Instant::now();
            let mut click = desk.command(PROGRAM, &["--open-link", &link]);
            is_fine(&click.output().unwrap());
            println!("a click is handed over in {:.0?}", start.elapsed());
            wanted.push(link);
        }
        desk.check_burst(&wanted);
        let second = desk.run(&["--resident"]);
        assert_eq!(second.status.code(), Some(1), "{second:?}");
        is_fine(&resident.end());
        // Also catch a duplicate that arrived while the session was ending.
        desk.check_burst(&wanted);
    }
}
