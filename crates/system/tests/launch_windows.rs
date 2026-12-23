//! Starts a fake browser through the Windows launcher and looks at what
//! arrives.
//!
//! The fake is a copy of this program: under the name `fake browser.exe` it
//! writes its arguments to a file beside itself, one per line. It is
//! registered below a key of its own, so no other app sees it.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    on::main()
}

#[cfg(windows)]
mod on {
    use std::fs::{self, OpenOptions as FileOptions};
    use std::io::Write as _;
    use std::path::{Path, PathBuf};
    use std::process::{Command, ExitCode};
    use std::time::{Duration, Instant};

    use viareto_core::link::Link;
    use viareto_core::ports::fake::browser;
    use viareto_core::ports::{Catalog as _, Launcher as _, NotOpened, Place};
    use viareto_core::target::{AppId, Family, OpenOptions};
    use viareto_system::System;
    use windows_registry::CURRENT_USER;

    const FAKE: &str = "fake browser";
    /// Under this name it stays open until a file `stop` is beside it.
    const LASTING: &str = "lasting browser";
    const LASTS: Duration = Duration::from_secs(20);
    /// Names the key with the browsers. With it this program opens a link and
    /// ends, as the command-line program does.
    const OPENS: &str = "VIARETO_TEST_OPENS";

    /// Links with everything a command line could trip over.
    const AWKWARD: &[&str] = &[
        r#"https://a.example/?q="a b"&x=\"#,
        r#"https://a.example/\\"c d\" --new-window"#,
        "https://a.example/?w=%PATH%^&!x!|more>out",
        "https://a.example/?u=%1&l=%L",
        "file:///C:/m%C3%A1j%20prvn%C3%AD%20%231%20100%25.html",
    ];

    struct Registration(String);

    impl Drop for Registration {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(&self.0);
        }
    }

    impl Registration {
        fn set(&self, path: &str, name: &str, text: &str) {
            CURRENT_USER
                .create(format!(r"{}\Software\{path}", self.0))
                .and_then(|key| key.set_string(name, text))
                .expect("the registry takes a value");
        }

        fn browser(&self, id: &str, command: &str) {
            let path = format!(r"Clients\StartMenuInternet\{id}");
            self.set(&path, "", id);
            self.set(&format!(r"{path}\shell\open\command"), "", command);
        }
    }

    fn record(program: &Path) {
        let mut text = String::new();
        for argument in std::env::args().skip(1) {
            text.push_str(&argument);
            text.push('\n');
        }
        if text.is_empty() {
            text.push_str("no arguments\n");
        }
        let log = program.with_file_name("log");
        FileOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .expect("the log takes the arguments");
    }

    fn lines(log: &Path, count: usize) -> Vec<String> {
        let start = Instant::now();
        loop {
            let text = fs::read_to_string(log).unwrap_or_default();
            let lines: Vec<String> = text.lines().map(str::to_owned).collect();
            if lines.len() >= count || start.elapsed() > Duration::from_secs(30) {
                return lines;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn last(program: &Path) {
        let start = Instant::now();
        while !program.with_file_name("stop").exists() && start.elapsed() < LASTS {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn open_one(key: String) {
        let mut browser = browser(LASTING, LASTING, Family::Firefox);
        browser.path = PathBuf::new();
        let place = Place::Browser {
            browser,
            profile: None,
        };
        let link = Link::parse("https://a.example/").expect("a link");
        System::in_key(key)
            .open(&place, &[link], OpenOptions::default())
            .expect("the browser starts");
        println!("opened");
    }

    /// Whoever reads the output of a program gets its end when the program
    /// ends, not when the browser is closed.
    fn a_browser_does_not_hold_the_output(root: &Registration, program: &Path, folder: &Path) {
        let folder = folder.join("lasting");
        fs::create_dir(&folder).unwrap();
        let lasting = folder.join(format!("{LASTING}.exe"));
        fs::copy(program, &lasting).unwrap();
        root.browser(LASTING, &format!("\"{}\"", lasting.display()));
        let start = Instant::now();
        let output = Command::new(program).env(OPENS, &root.0).output().unwrap();
        let took = start.elapsed();
        // A program that runs cannot be removed.
        let still_runs = fs::remove_file(&lasting).is_err();
        fs::write(folder.join("stop"), "").unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "opened\n");
        assert!(took < LASTS / 2, "the output was open for {took:?}");
        assert!(still_runs);
        while fs::remove_file(&lasting).is_err() && start.elapsed() < LASTS {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Windows itself starts the app for a scheme, so this one is registered
    /// for the user of the test.
    fn an_app_opens_links_of_its_own(system: &System, program: &Path, log: &Path) {
        let scheme = format!("viareto-test-{}", std::process::id());
        assert_eq!(system.apps_for(&scheme), []);
        let class = Registration(format!(r"Software\Classes\{scheme}"));
        let set = |path: &str, name: &str, text: &str| {
            CURRENT_USER
                .create(format!("{}{path}", class.0))
                .and_then(|key| key.set_string(name, text))
                .expect("the registry takes a value");
        };
        set("", "", "URL:A chat");
        set("", "URL Protocol", "");
        let command = format!("\"{}\" --own \"%1\"", program.display());
        set(r"\shell\open\command", "", &command);

        let [app] = &system.apps_for(&scheme)[..] else {
            panic!("{:?}", system.apps_for(&scheme));
        };
        assert_eq!(app.path, program);
        assert!(!app.name.is_empty());
        assert_eq!(system.app(&app.id).as_ref(), Some(app));

        let link = |text: &str| Link::parse(text).expect("a link");
        let place = Place::App { app: app.clone() };
        for (sent, arrives) in [
            (
                "//team/room/1?id=1&name=a%20b",
                "//team/room/1?id=1&name=a%20b",
            ),
            (
                "track:4uLU6hMCjMI75M1A2tKUQC",
                "track:4uLU6hMCjMI75M1A2tKUQC",
            ),
            // Windows writes the empty path out.
            ("//join?id=1&name=a%20b", "//join/?id=1&name=a%20b"),
        ] {
            let _ = fs::remove_file(log);
            system
                .open(
                    &place,
                    &[link(&format!("{scheme}:{sent}"))],
                    OpenOptions::default(),
                )
                .unwrap();
            assert_eq!(
                lines(log, 2),
                ["--own".to_owned(), format!("{scheme}:{arrives}")]
            );
        }

        // It never gets a link that it did not register for.
        let own = link(&format!("{scheme}://join/1"));
        let web = link("https://a.example/");
        let error = system.open(&place, &[own, web], OpenOptions::default());
        assert_eq!(error.unwrap_err().opened, 1);
    }

    /// Windows keeps the files of a packaged browser in a folder of the
    /// package, and the browser finds them in the usual one.
    fn a_packaged_browser_has_its_profiles(root: &Registration, program: &Path, folder: &Path) {
        struct Package(PathBuf);
        impl Drop for Package {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        let folder = folder.join("package");
        fs::create_dir(&folder).unwrap();
        let fake = folder.join(format!("{FAKE}.exe"));
        fs::copy(program, &fake).unwrap();
        let family = format!("Mozilla.Firefox_viaretotest{}", std::process::id());
        let id = format!("{family}!App");
        root.set("RegisteredApplications", "AppX1", r"Software\AppX1");
        root.set("AppX1", "ApplicationName", "A Packaged Browser");
        root.set(r"AppX1\URLAssociations", "https", "AppX2");
        root.set(r"Classes\AppX2\Application", "AppUserModelID", &id);
        let command = format!("\"{}\" -osint -url \"%1\"", fake.display());
        root.set(r"Classes\AppX2\shell\open\command", "", &command);
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("a user"));
        let package = Package(local.join("Packages").join(family));
        let data = package.0.join(r"LocalCache\Roaming\Mozilla\Firefox");
        fs::create_dir_all(&data).unwrap();
        fs::write(
            data.join("profiles.ini"),
            "[Profile0]\nName=work\nIsRelative=1\nPath=Profiles/abc.work\n",
        )
        .unwrap();

        let system = System::in_key(root.0.clone());
        let browser = system
            .browsers()
            .unwrap()
            .into_iter()
            .find(|browser| browser.id == AppId::new(id.as_str()))
            .expect("the packaged browser is listed");
        assert_eq!(browser.family, Family::Firefox);
        let [profile] = &browser.profiles[..] else {
            panic!("{:?}", browser.profiles);
        };
        assert_eq!(profile.name, "work");
        let profile = Some(profile.id.clone());
        let link = Link::parse(AWKWARD[0]).expect("a link");
        let sent = link.to_string();
        system
            .open(
                &Place::Browser { browser, profile },
                &[link],
                OpenOptions::default(),
            )
            .unwrap();
        let usual = PathBuf::from(std::env::var_os("APPDATA").expect("a user"));
        let usual = usual.join(r"Mozilla\Firefox\Profiles\abc.work");
        assert_eq!(
            lines(&folder.join("log"), 3),
            ["--profile".to_owned(), usual.display().to_string(), sent]
        );
    }

    fn powershell(script: &str) -> String {
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .expect("PowerShell runs");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    /// The shortcut in the start menu says how a browser starts an app that it
    /// made from a page. Only the user of the test sees it, for a moment.
    fn a_page_opens_in_a_web_app(system: &System, program: &Path, folder: &Path) {
        struct Shortcut(PathBuf);
        impl Drop for Shortcut {
            fn drop(&mut self) {
                let _ = fs::remove_file(&self.0);
            }
        }

        let folder = folder.join("web app");
        fs::create_dir(&folder).unwrap();
        let fake = folder.join(format!("{FAKE}.exe"));
        fs::copy(program, &fake).unwrap();
        let log = folder.join("log");
        let name = format!("Viareto Test {}", std::process::id());
        let menu = PathBuf::from(std::env::var_os("APPDATA").expect("a user"))
            .join(r"Microsoft\Windows\Start Menu\Programs");
        let shortcut = Shortcut(menu.join(format!("{name}.lnk")));
        powershell(&format!(
            "$l = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); \
             $l.TargetPath = '{}'; \
             $l.Arguments = ' --profile-directory=\"Profile 2\" --app-id=abc \
             --app-url=https://chat.example/app/ --app-launch-source=4'; $l.Save()",
            shortcut.0.display(),
            fake.display()
        ));
        assert!(shortcut.0.is_file());
        // The shell needs a moment to see it.
        let id = powershell(&format!(
            "foreach ($n in 1..60) {{ \
             $all = (New-Object -ComObject Shell.Application).NameSpace('shell:AppsFolder').Items(); \
             $app = $all | Where-Object Name -eq '{name}'; if ($app) {{ $app.Path; break }}; \
             Start-Sleep -Milliseconds 500 }}"
        ));
        assert!(!id.is_empty(), "the start menu does not show {name}");

        let app = system
            .app_at(&Path::new("shell:AppsFolder").join(&id))
            .expect("the app is installed");
        assert_eq!((app.id.as_str(), &app.name), (id.as_str(), &name));
        assert!(app.is_web_app);
        assert_eq!(system.app(&app.id).as_ref(), Some(&app));

        let place = Place::App { app };
        let link = |text: &str| Link::parse(text).expect("a link");
        let open = |links: &[Link], count| {
            let _ = fs::remove_file(&log);
            system
                .open(&place, links, OpenOptions::default())
                .map(|()| lines(&log, count))
        };
        let start = ["--profile-directory=Profile 2", "--app-id=abc"];
        assert_eq!(open(&[], 2).unwrap(), start);
        let pages = [
            "https://chat.example/a?q=\"a b\"&x=\\",
            "https://chat.example/b",
        ];
        let expected: Vec<String> = pages
            .iter()
            .flat_map(|page| {
                let page = format!("--app-launch-url-for-shortcuts-menu-item={page}");
                [start[0].to_owned(), start[1].to_owned(), page]
            })
            .collect();
        assert_eq!(open(&pages.map(link), 6).unwrap(), expected);
        let error = open(&[link(pages[1]), link("https://b.example/")], 0).unwrap_err();
        assert_eq!(error.opened, 1);
        assert_eq!(error.error.0, "it opens only pages of https://chat.example");
    }

    pub fn main() -> ExitCode {
        let program = std::env::current_exe().expect("this program has a path");
        if program.file_stem().is_some_and(|name| name == FAKE) {
            record(&program);
            return ExitCode::SUCCESS;
        }
        if program.file_stem().is_some_and(|name| name == LASTING) {
            last(&program);
            return ExitCode::SUCCESS;
        }
        if let Ok(key) = std::env::var(OPENS) {
            open_one(key);
            return ExitCode::SUCCESS;
        }

        let folder = tempfile::tempdir().unwrap();
        let fake = folder.path().join(format!("{FAKE}.exe"));
        fs::copy(&program, &fake).unwrap();
        let log = folder.path().join("log");
        let root = Registration(format!(r"Software\ViaretoTest-{}", std::process::id()));
        let quoted = format!("\"{}\"", fake.display());
        root.browser("Firefox", &quoted);
        // Without quotes, as old installers write it.
        root.browser("Chromium", &fake.display().to_string());
        root.browser("Gone", r"C:\no\such\program.exe");
        root.set(
            "RegisteredApplications",
            "Reader",
            r"Software\Reader\Capabilities",
        );
        root.set(r"Reader\Capabilities", "ApplicationName", "A Reader");
        root.set(
            r"Reader\Capabilities\URLAssociations",
            "https",
            "Reader.Url",
        );
        let copy = folder.path().join("copy");
        fs::create_dir(&copy).unwrap();
        let reader = copy.join(format!("{FAKE}.exe"));
        fs::copy(&program, &reader).unwrap();
        root.set(
            r"Classes\Reader.Url\shell\open\command",
            "",
            &format!("\"{}\" --open \"%1\"", reader.display()),
        );

        let system = System::in_key(root.0.clone());
        let listed: Vec<(String, bool)> = system
            .browsers()
            .unwrap()
            .into_iter()
            .map(|browser| (browser.name, browser.is_browser))
            .collect();
        // The two browsers share a program here, so one of them is left out,
        // and the one without a program is not installed.
        assert_eq!(listed.len(), 2, "{listed:?}");
        assert_eq!(listed[0], ("A Reader".to_owned(), false));

        let links: Vec<Link> = AWKWARD
            .iter()
            .map(|text| Link::parse(text).expect("a link"))
            .collect();
        let sent: Vec<String> = links.iter().map(ToString::to_string).collect();
        let open = |id: &str, family, private, links: &[Link], log: &Path, count| {
            let _ = fs::remove_file(log);
            let mut browser = browser(id, id, family);
            browser.path = PathBuf::new();
            let place = if private {
                Place::Private { browser }
            } else {
                Place::Browser {
                    browser,
                    profile: None,
                }
            };
            system.open(&place, links, OpenOptions::default())?;
            Ok::<_, NotOpened>(lines(log, count))
        };

        let known = system.browsers().unwrap()[1].id.to_string();
        assert_eq!(
            open(&known, Family::Firefox, false, &links, &log, 4).unwrap(),
            sent
        );
        assert_eq!(
            open(&known, Family::Firefox, true, &links[..1], &log, 2).unwrap(),
            ["--private-window", sent[0].as_str()]
        );
        assert_eq!(
            open(&known, Family::Firefox, false, &[], &log, 1).unwrap(),
            ["no arguments"]
        );
        let expected: Vec<&str> = sent.iter().flat_map(|link| ["--open", link]).collect();
        assert_eq!(
            open("Reader", Family::Other, false, &links, &copy.join("log"), 8).unwrap(),
            expected
        );
        let error = open("Missing", Family::Other, false, &links, &log, 0).unwrap_err();
        assert!(error.error.0.contains("is not installed"), "{error:?}");
        let error = open("Gone", Family::Other, false, &links, &log, 0).unwrap_err();
        assert_eq!(error.opened, 0);

        an_app_opens_links_of_its_own(&system, &reader, &copy.join("log"));
        a_browser_does_not_hold_the_output(&root, &program, folder.path());
        a_packaged_browser_has_its_profiles(&root, &program, folder.path());
        a_page_opens_in_a_web_app(&system, &program, folder.path());
        println!("the fake browser got every link unchanged");
        ExitCode::SUCCESS
    }
}
