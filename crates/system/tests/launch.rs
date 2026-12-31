//! Starts a fake browser through the real system and looks at what arrives.
//!
//! The fake writes each argument or link to a file, one per line. On macOS
//! the test needs a window session, because Launch Services starts apps
//! there; without one it says so and ends. `launch_windows.rs` is the same
//! test for Windows.

#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use viareto_core::link::Link;
use viareto_core::ports::fake::browser;
use viareto_core::ports::{Launcher as _, Place};
use viareto_core::target::{Family, OpenOptions};

/// Links with everything a shell or a launcher could trip over.
const AWKWARD: &[&str] = &[
    "https://a.example/a b?q=\"c d\"",
    "https://a.example/?q=$(id)&r=`id`;id|id&s='x'",
    "https://a.example/--flag%20with%20space/%22quoted%22?%u=%U",
    "https://a.example/#--new-window",
    "https://a.example/one%20two|three?next=https%3A%2F%2Fb.example%2F%3Fx%3D1",
    "https://a.example/?w=%PATH%^&!x!",
    "https://ü.example/ü%20[1]?a[]=1#b#c",
];

fn links(texts: &[&str]) -> Vec<Link> {
    texts
        .iter()
        .map(|text| Link::parse(text).expect("a link"))
        .collect()
}

/// Waits for this many lines and returns all there are.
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

fn place(path: PathBuf, id: &str, family: Family, private: bool) -> Place {
    let mut browser = browser(id, "Fake", family);
    browser.path = path;
    if private {
        Place::Private { browser }
    } else {
        Place::Browser {
            browser,
            profile: None,
        }
    }
}

const BEHIND: OpenOptions = OpenOptions {
    background: true,
    new_window: false,
    app_window: false,
    arguments: Vec::new(),
};

#[cfg(target_os = "macos")]
#[path = "../../../shared/macos/registered.rs"]
mod registered;

#[cfg(target_os = "macos")]
mod on {
    use super::*;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use viareto_core::ports::{Availability, Catalog as _, Session as _};
    use viareto_system::System;

    const REGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

    /// A bundle that ends with the test, and that Launch Services forgets.
    struct Bundle {
        path: PathBuf,
        needs_cleanup: bool,
    }

    impl Bundle {
        fn new(path: PathBuf) -> Self {
            Self {
                path,
                needs_cleanup: true,
            }
        }
    }

    impl Drop for Bundle {
        fn drop(&mut self) {
            if !self.needs_cleanup {
                return;
            }
            // The folder of the test has a random name, so no other program
            // has this path.
            let _ = Command::new("/usr/bin/pkill")
                .arg("-f")
                .arg(&self.path)
                .status();
            let _ = Command::new(REGISTER).arg("-u").arg(&self.path).status();
        }
    }

    fn has_windows() -> bool {
        let has = matches!(System::default().is_locked(), Availability::Available(_));
        if !has {
            eprintln!("skipped: there is no window session");
        }
        has
    }

    fn run(command: &mut Command) {
        let result = command.output().expect("the tool starts");
        assert!(result.status.success(), "{result:?}");
    }

    /// An app that writes down the links and the files it gets as events.
    fn takes_events(folder: &Path, log: &Path) -> Bundle {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let source = folder.join("fake.applescript");
        let log = log.display();
        fs::write(
            &source,
            format!(
                "on writeDown(theText)\n\
                 do shell script \"printf '%s\\\\n' \" & quoted form of theText & \" >> \" & quoted form of \"{log}\"\n\
                 end writeDown\n\
                 on open location theLink\n\
                 my writeDown(theLink)\n\
                 end open location\n\
                 on open theFiles\n\
                 repeat with theFile in theFiles\n\
                 my writeDown(\"file \" & POSIX path of theFile)\n\
                 end repeat\n\
                 end open\n\
                 on run\n\
                 end run\n",
            ),
        )
        .unwrap();
        let bundle = Bundle::new(folder.join("Fake Events.app"));
        // The app stays open, like a browser. One that ends when it has
        // nothing to do sometimes ends before the last link reaches it.
        run(Command::new("/usr/bin/osacompile")
            .args(["-s", "-o"])
            .arg(&bundle.path)
            .arg(&source));
        // osacompile gives both receivers the same name and no bundle ID.
        // Launch Services must keep them separate when the tests run together
        // and one quits while the other is still receiving links.
        let process = std::process::id();
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let id = format!("com.example.viareto.events.{process}.{number}");
        let info = bundle.path.join("Contents/Info.plist");
        run(Command::new("/usr/bin/plutil")
            .args(["-replace", "CFBundleIdentifier", "-string", &id])
            .arg(&info));
        run(Command::new("/usr/bin/plutil")
            .args(["-replace", "LSUIElement", "-bool", "true"])
            .arg(&info));
        run(Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&bundle.path));
        bundle
    }

    #[test]
    fn a_local_page_arrives_as_a_file() {
        if !has_windows() {
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let log = folder.path().join("log");
        let bundle = takes_events(folder.path(), &log);
        let place = place(
            bundle.path.clone(),
            "com.example.fake",
            Family::Other,
            false,
        );
        // AppleScript takes letters with accents apart, so there are none.
        let page = folder.path().join("z\u{142}oty \u{672c} #1 100%.html");
        fs::write(&page, "<p>a page").unwrap();
        // The same file under the name that the system uses for it.
        let page = page.canonicalize().unwrap();
        let link = Link::from_argument(page.to_str().unwrap()).unwrap();
        System::default().open(&place, &[link], &BEHIND).unwrap();
        assert_eq!(lines(&log, 1), [format!("file {}", page.display())]);

        // Here the system says it before a browser can.
        let gone = Link::parse("file:///no/such/page.html").unwrap();
        let error = System::default()
            .open(&place, &[gone], &BEHIND)
            .unwrap_err();
        assert!(error.error.0.contains("does not exist"), "{error:?}");
    }

    /// Without an argument the profile comes in a file, one for each link.
    #[cfg(feature = "mac-app-sandbox")]
    #[test]
    fn a_profile_arrives_in_a_file_that_the_browser_declares() {
        use viareto_core::target::ProfileId;

        if !has_windows() {
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let log = folder.path().join("log");
        let bundle = takes_events(folder.path(), &log);
        let place = |id: &str| {
            let mut browser = browser(id, "Fake", Family::Chromium);
            browser.path = bundle.path.clone();
            Place::Browser {
                browser,
                profile: Some(ProfileId::new("Profile 1")),
            }
        };
        let give = |id, links: &[Link]| System::default().open(&place(id), links, &BEHIND);
        let open = |links: &[Link]| give("com.google.Chrome", links);

        // This version of the browser knows nothing about such files.
        let error = open(&links(AWKWARD)).unwrap_err();
        assert_eq!(error.opened, 0);
        assert!(error.error.0.contains("App Sandbox"), "{error:?}");

        let kinds = r#"[{"CFBundleTypeRole": "Viewer", "LSHandlerRank": "None",
            "LSItemContentTypes": ["org.chromium.shortcut"]}]"#;
        run(Command::new("/usr/bin/plutil")
            .args(["-replace", "CFBundleDocumentTypes", "-json", kinds])
            .arg(bundle.path.join("Contents/Info.plist")));
        run(Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&bundle.path));

        // Edge would download the file, and nobody has tried the other one.
        for id in ["com.microsoft.edgemac", "com.example.fake"] {
            assert_eq!(give(id, &links(AWKWARD)).unwrap_err().opened, 0);
        }
        // The browser would pass over this one, and the link would be lost.
        let page = Link::parse("file:///tmp/page.html").unwrap();
        assert_eq!(open(&[page]).unwrap_err().opened, 0);
        assert!(!log.exists());

        let sent = links(AWKWARD);
        open(&sent).unwrap();
        let came = lines(&log, sent.len());
        // It has disappeared before it got anything, and nobody knows why.
        assert!(
            !came.is_empty(),
            "nothing arrived; the processes of the fake browser: {:?}",
            Command::new("/usr/bin/pgrep")
                .args(["-fl"])
                .arg(&bundle.path)
                .output()
        );
        let mut arrived = Vec::new();
        for line in came {
            let file = line.strip_prefix("file ").expect("a file");
            let content = plist::Value::from_file(file).unwrap();
            let fields = content.as_dictionary().unwrap();
            assert_eq!(fields["CrProfile"].as_string(), Some("Profile 1"));
            arrived.push(fields["URL"].as_string().unwrap().to_owned());
            // The test does not leave them for the next one to sweep.
            fs::remove_file(file).unwrap();
        }
        let expected: Vec<_> = sent.iter().map(Link::to_string).collect();
        assert_eq!(arrived, expected);
    }

    #[test]
    fn links_arrive_as_events_in_one_launch() {
        if !has_windows() {
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let log = folder.path().join("log");
        let bundle = takes_events(folder.path(), &log);
        let place = place(
            bundle.path.clone(),
            "com.example.fake",
            Family::Other,
            false,
        );
        System::default()
            .open(&place, &links(AWKWARD), &BEHIND)
            .unwrap();
        let mut arrived = lines(&log, AWKWARD.len());
        arrived.sort();
        // Characters that a link may not contain are escaped, and so is a
        // percent sign that starts no escape. Everything else stays.
        let mut wanted = [
            "https://a.example/a%20b?q=%22c%20d%22",
            "https://a.example/?q=$(id)&r=%60id%60;id%7Cid&s='x'",
            "https://a.example/--flag%20with%20space/%22quoted%22?%25u=%25U",
            "https://a.example/#--new-window",
            "https://a.example/one%20two%7Cthree?next=https%3A%2F%2Fb.example%2F%3Fx%3D1",
            "https://a.example/?w=%25PATH%25%5E&!x!",
            "https://xn--tda.example/%C3%BC%20%5B1%5D?a%5B%5D=1#b%23c",
        ];
        wanted.sort_unstable();
        assert_eq!(arrived, wanted);
    }

    /// The program that plays a browser that runs: this one, with this test
    /// only.
    #[test]
    #[ignore = "it only waits"]
    fn stays_open() {
        std::thread::sleep(Duration::from_secs(120));
    }

    /// An app that writes down its arguments. `more` goes into what it says
    /// about itself.
    fn takes_arguments(path: PathBuf, id: &str, more: &str, log: &Path) -> Bundle {
        let bundle = Bundle::new(path);
        let contents = bundle.path.join("Contents");
        fs::create_dir_all(contents.join("MacOS")).unwrap();
        fs::write(
            contents.join("Info.plist"),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>\
                 <key>CFBundleIdentifier</key><string>{id}</string>\
                 <key>CFBundlePackageType</key><string>APPL</string>\
                 <key>CFBundleExecutable</key><string>fake</string>\
                 <key>LSUIElement</key><true/>{more}</dict></plist>"
            ),
        )
        .unwrap();
        write_script(&contents.join("MacOS/fake"), log);
        bundle
    }

    #[test]
    fn a_page_opens_in_a_web_app_through_its_browser() {
        if !has_windows() {
            return;
        }
        let folder = registered::folder().unwrap();
        let log = folder.path().join("log");
        let app_log = folder.path().join("app.log");
        let number = std::process::id();
        let browser = format!("com.example.viareto-browser-{number}");
        let id = format!("{browser}.app.abc");
        let data = folder.path().join("Data");
        let own = data.join("-/Web Applications/_crx_abc");
        let more = format!(
            "<key>CrAppModeShortcutID</key><string>abc</string>\
             <key>CrAppModeShortcutURL</key><string>https://a.example/</string>\
             <key>CrBundleIdentifier</key><string>{browser}</string>\
             <key>CrAppModeUserDataDir</key><string>{}</string>",
            own.display()
        );
        let path = |name: &str| folder.path().join(name);
        let starts = takes_arguments(path("Browser.app"), &browser, "", &log);
        let page = takes_arguments(path("Page.app"), &id, &more, &app_log);
        for bundle in [&starts, &page] {
            run(Command::new(REGISTER).arg("-f").arg(&bundle.path));
        }
        let app = System::default()
            .app(&id.as_str().into())
            .expect("Launch Services lists the registered web app");
        assert!(app.is_web_app);
        let place = Place::app(app);
        let sent = links(&AWKWARD[..2]);

        // Without its profile the browser would open nothing.
        let error = System::default().open(&place, &sent, &BEHIND).unwrap_err();
        assert_eq!(error.opened, 0);
        if cfg!(feature = "mac-app-sandbox") {
            assert!(error.error.0.contains("App Sandbox"), "{error:?}");
            assert!(!log.exists() && !app_log.exists());
            return;
        }
        assert!(error.error.0.contains("Local State"), "{error:?}");
        fs::create_dir(&data).unwrap();
        let state = data.join("Local State");
        fs::write(&state, r#"{ "app_shims": {} }"#).unwrap();
        let error = System::default().open(&place, &sent, &BEHIND).unwrap_err();
        assert!(error.error.0.contains("no profile"), "{error:?}");

        let shims = r#"{ "app_shims": { "abc": { "installed_profiles": ["Profile 2"] } } }"#;
        fs::write(&state, shims).unwrap();
        System::default().open(&place, &sent, &BEHIND).unwrap();
        let mut expected = Vec::new();
        for link in &sent {
            expected.extend([
                "--profile-directory=Profile 2".to_owned(),
                "--app-id=abc".to_owned(),
                format!("--app-launch-url-for-shortcuts-menu-item={link}"),
            ]);
        }
        // Each link has its own start, and both write at the same time.
        let mut arrived = lines(&log, expected.len());
        arrived.sort();
        expected.sort();
        assert_eq!(arrived, expected);
        assert!(!app_log.exists(), "the app itself was started");
        // The second link is of another site and goes elsewhere.
        let mixed = links(&[AWKWARD[0], "https://b.example/"]);
        let error = System::default().open(&place, &mixed, &BEHIND).unwrap_err();
        assert_eq!(error.opened, 1);
        // Without a link the app starts as usual.
        System::default().open(&place, &[], &BEHIND).unwrap();
        for _ in 0..100 {
            if app_log.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("the app was not started");
    }

    #[test]
    fn options_arrive_as_arguments() {
        if !has_windows() {
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let log = folder.path().join("log");
        let mut bundle = takes_arguments(
            folder.path().join("Fake Arguments.app"),
            "com.example.viareto-fake-arguments",
            "",
            &log,
        );
        let contents = bundle.path.join("Contents");

        let place = place(
            bundle.path.clone(),
            "com.example.fake",
            Family::Firefox,
            true,
        );
        let result = System::default().open(&place, &links(&AWKWARD[..2]), &BEHIND);
        if cfg!(feature = "mac-app-sandbox") {
            let error = result.unwrap_err();
            assert_eq!(error.opened, 0);
            assert!(error.error.0.contains("App Sandbox"), "{error:?}");
            assert!(!log.exists());
            // The browser was neither started nor registered. The temporary
            // folder owns its files, and Launch Services has nothing to forget.
            bundle.needs_cleanup = false;
            return;
        }
        result.unwrap();
        let mut expected = vec![
            "--private-window",
            AWKWARD[0],
            "--private-window",
            AWKWARD[1],
        ];
        assert_eq!(lines(&log, 4), expected);

        // They take another way to an app that runs.
        let running = contents.join("MacOS/running");
        fs::copy(std::env::current_exe().unwrap(), &running).unwrap();
        let mut process = Command::new(&running)
            .args(["--ignored", "--exact", "on::stays_open"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(process.try_wait().unwrap().is_none(), "it stays open");
        let result = System::default().open(&place, &links(&AWKWARD[2..]), &BEHIND);
        for link in &AWKWARD[2..] {
            expected.extend(["--private-window", link]);
        }
        let arrived = lines(&log, expected.len());
        process.kill().unwrap();
        process.wait().unwrap();
        result.unwrap();
        assert_eq!(arrived, expected);
    }
}

#[cfg(unix)]
fn write_script(path: &Path, log: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    // One write, so that two starts at once do not mix their lines.
    let script = format!(
        "#!/bin/sh\n[ $# -gt 0 ] || set -- \"no arguments\"\nprintf '%s\\n' \"$@\" >> \"{}\"\n",
        log.display()
    );
    fs::write(path, script).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(target_os = "linux")]
mod on {
    use super::*;
    use viareto_core::ports::{Catalog as _, NotOpened};
    use viareto_system::System;

    #[test]
    fn a_desktop_entry_starts_with_its_links() {
        let folder = tempfile::tempdir().unwrap();
        let entries = folder.path().join("share/applications");
        fs::create_dir_all(&entries).unwrap();
        let log = folder.path().join("log");
        let program = folder.path().join("fake browser");
        write_script(&program, &log);
        let entry = |id: &str, exec: &str| {
            fs::write(
                entries.join(format!("{id}.desktop")),
                format!(
                    "[Desktop Entry]\nType=Application\nName=Fake\nExec={exec}\n\
                     MimeType=x-scheme-handler/https;\nCategories=WebBrowser;\n"
                ),
            )
            .unwrap();
        };
        let quoted = format!("\"{}\"", program.display());
        entry("firefox", &format!("{quoted} %u"));
        entry("single", &format!("{quoted} %u"));
        entry("list", &format!("{quoted} %U"));
        let web_app = "--profile-directory=Default --app-id=abc";
        entry("page", &format!("{quoted} {web_app}"));
        entry("fails", "/bin/false %u");
        entry("gone", "/no/such/program %u");
        let system = System::in_folders(vec![entries]);
        assert_eq!(system.browsers().unwrap().len(), 6);

        let place = |id: &str, family, private| super::place(PathBuf::new(), id, family, private);
        let open = |id: &str, family, private, links: &[Link]| -> Result<Vec<String>, NotOpened> {
            let _ = fs::remove_file(&log);
            system.open(&place(id, family, private), links, &BEHIND)?;
            Ok(lines(&log, links.len().max(1)))
        };
        // A local page arrives as a link too, also one that is not there: the
        // browser says so.
        let page = "/tmp/m\u{e1}j prvn\u{ed} #1 100%.html";
        let page = Link::from_argument(page).unwrap();
        assert_eq!(
            open("list", Family::Other, false, &[page]).unwrap(),
            ["file:///tmp/m%C3%A1j%20prvn%C3%AD%20%231%20100%25.html"]
        );
        let all = links(AWKWARD);
        assert_eq!(open("list", Family::Other, false, &all).unwrap(), AWKWARD);
        assert_eq!(open("single", Family::Other, false, &all).unwrap(), AWKWARD);
        assert_eq!(
            open("firefox", Family::Firefox, false, &all).unwrap(),
            AWKWARD
        );
        assert_eq!(
            open("firefox", Family::Firefox, true, &all[..1]).unwrap(),
            ["--private-window", AWKWARD[0]]
        );
        // The page of a web app is in a switch, and still one argument.
        let _ = fs::remove_file(&log);
        let app = place("page", Family::Other, false);
        system.open(&app, &all[..1], &BEHIND).unwrap();
        let switch = format!("--app-launch-url-for-shortcuts-menu-item={}", AWKWARD[0]);
        let expected: Vec<&str> = web_app.split(' ').chain([switch.as_str()]).collect();
        assert_eq!(lines(&log, 3), expected);
        assert_eq!(
            open("list", Family::Other, false, &[]).unwrap(),
            ["no arguments"]
        );
        for (id, why) in [
            ("fails", "exit status: 1"),
            ("gone", "was not found"),
            ("missing", "is not installed"),
        ] {
            let error = open(id, Family::Other, false, &all).unwrap_err();
            assert_eq!(error.opened, 0);
            assert!(error.error.0.contains(why), "{id}: {}", error.error);
        }
    }
}
