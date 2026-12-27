//! Opens links and starts browsers with the built program and a fake browser.
//!
//! The fake is a copy of this program: under the name `fake browser` it
//! writes its arguments to a file beside itself, one per line. On Linux only
//! the test sees it. macOS and Windows have one list of browsers for all
//! programs of a user, so there the test needs `VIARETO_TEST_SCREEN`.

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use viareto_system::handover::{Click, Resident};

const FAKE: &str = "fake browser";
const NAME: &str = "Viareto Test Browser";
/// Makes the fake read the context of an automation.
const AS_AUTOMATION: &str = "--as-automation";
/// A relative of Firefox takes a private window as an argument on every
/// platform.
const ID: &str = if cfg!(target_os = "macos") {
    "net.waterfox.waterfox"
} else if cfg!(windows) {
    "Waterfox"
} else {
    "waterfox"
};

fn main() {
    let program = std::env::current_exe().expect("this program has a path");
    if program.file_stem().is_some_and(|name| name == FAKE) {
        record(&program);
        return;
    }
    if !cfg!(target_os = "linux") && std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
        eprintln!("skipped: it needs VIARETO_TEST_SCREEN");
        return;
    }
    let tests: &[(&str, fn())] = &[
        (
            "links_open_where_the_rules_say",
            links_open_where_the_rules_say,
        ),
        (
            "a_link_that_a_rule_keeps_closed_is_no_failure",
            a_link_that_a_rule_keeps_closed_is_no_failure,
        ),
        (
            "an_automation_gets_the_link_or_the_browser_does",
            an_automation_gets_the_link_or_the_browser_does,
        ),
        (
            "a_named_browser_wins_over_the_rules",
            a_named_browser_wins_over_the_rules,
        ),
        (
            "a_place_that_is_not_there_opens_nothing",
            a_place_that_is_not_there_opens_nothing,
        ),
        (
            "without_the_application_nobody_is_asked",
            without_the_application_nobody_is_asked,
        ),
        ("the_running_application_asks", the_running_application_asks),
        (
            "browsers_start_without_a_link",
            browsers_start_without_a_link,
        ),
        ("an_app_is_no_primary_browser", an_app_is_no_primary_browser),
        (
            "the_two_browsers_can_be_changed",
            the_two_browsers_can_be_changed,
        ),
        (
            "several_browsers_can_share_a_place",
            several_browsers_can_share_a_place,
        ),
        (
            "a_focus_changes_the_primary_browser_for_a_while",
            a_focus_changes_the_primary_browser_for_a_while,
        ),
        (
            "a_mode_changes_the_two_browsers",
            a_mode_changes_the_two_browsers,
        ),
        (
            "the_list_has_the_places_to_choose",
            the_list_has_the_places_to_choose,
        ),
        (
            "a_file_of_the_user_describes_a_browser",
            a_file_of_the_user_describes_a_browser,
        ),
        (
            "nothing_is_written_while_the_history_is_off",
            nothing_is_written_while_the_history_is_off,
        ),
        #[cfg(target_os = "linux")]
        (
            "the_default_browser_is_set_and_given_back",
            the_default_browser_is_set_and_given_back,
        ),
        #[cfg(not(target_os = "linux"))]
        ("the_default_browser_is_named", the_default_browser_is_named),
    ];
    for (name, test) in tests {
        test();
        println!("{name}: ok");
    }
}

fn record(program: &Path) {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [first, file] = arguments.as_slice()
        && first == AS_AUTOMATION
    {
        let context: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        if context["link"].as_str().unwrap().ends_with("/fail") {
            eprintln!("it is full");
            std::process::exit(3);
        }
        write(program, &format!("{file}\n{}\n", context["link"]));
        return;
    }
    let mut text: String = arguments.into_iter().map(|text| text + "\n").collect();
    if text.is_empty() {
        text.push_str("no arguments\n");
    }
    write(program, &text);
}

fn write(program: &Path, text: &str) {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(program.with_file_name("log"))
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .expect("the log takes the arguments");
}

/// A folder with the settings and the fake browser.
struct Desk {
    folder: tempfile::TempDir,
    /// The program that plays the browser.
    fake: PathBuf,
}

impl Desk {
    fn new(settings: &Value) -> Desk {
        let folder = platform::folder().unwrap();
        let mut settings = settings.clone();
        settings["schema_version"] = json!(1);
        settings["primary"] = json!({ "type": "browser", "browser": ID });
        // The screen of a test machine can be locked.
        settings["picker"] = json!({ "skip_when_locked": false });
        settings["history"] = json!({ "keep": true });
        fs::write(folder.path().join("settings.json"), settings.to_string()).unwrap();
        let fake = platform::install(folder.path());
        Desk { folder, fake }
    }

    /// A link that goes to another browser by mistake can wait forever for
    /// somebody who allows that browser to start.
    fn run(&self, arguments: &[&str]) -> Output {
        let child = Command::new(env!("CARGO_BIN_EXE_viareto-cli"))
            .args(arguments)
            .env("VIARETO_DATA_DIR", self.folder.path())
            .env("XDG_DATA_DIRS", self.folder.path().join("share"))
            .env("XDG_DATA_HOME", self.folder.path().join("home"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the program starts");
        let (done, output) = mpsc::channel();
        thread::spawn(move || done.send(child.wait_with_output()));
        output
            .recv_timeout(Duration::from_secs(60))
            .unwrap_or_else(|_| panic!("{arguments:?} does not end"))
            .expect("the program ends")
    }

    /// Runs a command that succeeds and returns its document.
    fn json(&self, arguments: &[&str]) -> Value {
        let output = self.run(&[arguments, &["--json"]].concat());
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        let document: Value = serde_json::from_slice(&output.stdout).expect("valid JSON");
        assert_eq!(document["schema_version"], 1);
        document
    }

    /// Runs a command that fails with this status and returns its message.
    fn fails(&self, status: i32, arguments: &[&str]) -> String {
        let output = self.run(arguments);
        assert_eq!(
            output.status.code(),
            Some(status),
            "{arguments:?}: {output:?}"
        );
        String::from_utf8(output.stderr).unwrap()
    }

    /// What the browser got, once there are this many lines. It gets a new
    /// log for the next call.
    fn got(&self, count: usize) -> Vec<String> {
        let log = self.fake.with_file_name("log");
        let start = Instant::now();
        loop {
            let text = fs::read_to_string(&log).unwrap_or_default();
            if text.lines().count() >= count || start.elapsed() > Duration::from_secs(30) {
                let _ = fs::remove_file(&log);
                return text.lines().map(str::to_owned).collect();
            }
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn got_nothing(&self) -> bool {
        thread::sleep(Duration::from_millis(500));
        !self.fake.with_file_name("log").exists()
    }

    fn history(&self) -> Vec<Value> {
        let text = fs::read_to_string(self.folder.path().join("history.json"));
        let text = text.unwrap_or_else(|_| r#"{"links": []}"#.to_owned());
        let history: Value = serde_json::from_str(&text).unwrap();
        history["links"].as_array().unwrap().clone()
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        platform::remove(self.folder.path());
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    pub use tempfile::tempdir as folder;

    pub fn install(folder: &Path) -> PathBuf {
        let fake = folder.join(FAKE);
        fs::copy(std::env::current_exe().unwrap(), &fake).unwrap();
        let entries = folder.join("share/applications");
        fs::create_dir_all(&entries).unwrap();
        fs::write(
            entries.join(format!("{ID}.desktop")),
            format!(
                "[Desktop Entry]\nType=Application\nName={NAME}\nExec=\"{}\" %u\n\
                 MimeType=x-scheme-handler/https;\nCategories=WebBrowser;\n",
                fake.display()
            ),
        )
        .unwrap();
        fake
    }

    pub fn remove(_: &Path) {}
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    const REGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

    fn register(option: &str, bundle: &Path) {
        let result = Command::new(REGISTER).arg(option).arg(bundle).output();
        assert!(
            result.is_ok_and(|result| result.status.success()),
            "{option}"
        );
    }

    /// macOS starts an app from a temporary folder but does not list it.
    pub fn folder() -> std::io::Result<tempfile::TempDir> {
        tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))
    }

    pub fn install(folder: &Path) -> PathBuf {
        let bundle = folder.join("Fake.app");
        let contents = bundle.join("Contents");
        fs::create_dir_all(contents.join("MacOS")).unwrap();
        fs::write(
            contents.join("Info.plist"),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>\
                 <key>CFBundleIdentifier</key><string>{ID}</string>\
                 <key>CFBundleName</key><string>{NAME}</string>\
                 <key>CFBundlePackageType</key><string>APPL</string>\
                 <key>CFBundleExecutable</key><string>{FAKE}</string>\
                 <key>CFBundleURLTypes</key><array><dict>\
                 <key>CFBundleURLName</key><string>Web page</string>\
                 <key>CFBundleURLSchemes</key><array>\
                 <string>http</string><string>https</string></array></dict></array>\
                 <key>CFBundleDocumentTypes</key><array><dict>\
                 <key>CFBundleTypeRole</key><string>Viewer</string>\
                 <key>LSItemContentTypes</key><array><string>public.html</string></array>\
                 </dict></array>\
                 <key>NSUserActivityTypes</key><array>\
                 <string>NSUserActivityTypeBrowsingWeb</string></array>\
                 <key>LSUIElement</key><true/></dict></plist>"
            ),
        )
        .unwrap();
        let fake = contents.join("MacOS").join(FAKE);
        fs::copy(std::env::current_exe().unwrap(), &fake).unwrap();
        register("-f", &bundle);
        fake
    }

    pub fn remove(folder: &Path) {
        register("-u", &folder.join("Fake.app"));
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    pub use tempfile::tempdir as folder;
    use windows_registry::CURRENT_USER;

    fn key() -> String {
        format!(r"Software\Clients\StartMenuInternet\{ID}")
    }

    pub fn install(folder: &Path) -> PathBuf {
        let fake = folder.join(format!("{FAKE}.exe"));
        fs::copy(std::env::current_exe().unwrap(), &fake).unwrap();
        let set = |path: &str, text: &str| {
            CURRENT_USER
                .create(format!("{}{path}", key()))
                .and_then(|key| key.set_string("", text))
                .expect("the registry takes a value");
        };
        set("", NAME);
        let command = format!("\"{}\"", fake.display());
        set(r"\shell\open\command", &command);
        fake
    }

    pub fn remove(_: &Path) {
        let _ = CURRENT_USER.remove_tree(key());
    }
}

/// A plain link reaches a browser on macOS as an event, which the fake does
/// not see. So the rules here choose a private window.
fn links_open_where_the_rules_say() {
    let desk = Desk::new(&json!({
        "links": { "expand": false },
        "rules": [
            { "id": "a", "name": "Terminal", "channel": "command-line",
              "matchers": [{ "type": "domain", "values": ["a.example"] }],
              "target": { "type": "private", "app": ID } },
            { "id": "b", "name": "Click", "channel": "click",
              "target": { "type": "app", "app": "com.example.gone" } },
        ],
    }));
    let links = ["https://a.example/?utm_source=x&b=ü", "https://a.example/2"];
    let document = desk.json(&["open", links[0], links[1]]);
    assert_eq!(document["opened"][0]["link"], links[0]);
    assert_eq!(document["opened"][0]["opened"], "https://a.example/?b=ü");
    assert_eq!(document["opened"][0]["target"]["type"], "private");
    assert_eq!(document["opened"].as_array().unwrap().len(), 2);
    for empty in ["asked", "not_opened", "messages"] {
        assert_eq!(document[empty], json!([]), "{empty}");
    }
    assert_eq!(
        desk.got(4),
        [
            "--private-window",
            "https://a.example/?b=ü",
            "--private-window",
            links[1]
        ]
    );
    // A private window leaves nothing in the history, another link does.
    assert_eq!(desk.history(), [] as [Value; 0]);
    let output = desk.run(&["open", "https://b.example/"]);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        text.trim_end(),
        format!("https://b.example/ opened in {NAME}")
    );
    assert_eq!(desk.history()[0]["link"], "https://b.example/");
}

/// The clipboard belongs to the user of the computer, so no test copies.
fn a_link_that_a_rule_keeps_closed_is_no_failure() {
    let desk = Desk::new(&json!({
        "links": { "expand": false },
        "rules": [
            { "id": "a", "name": "No ads",
              "matchers": [{ "type": "domain", "values": ["a.example"] }],
              "target": { "type": "nothing" } },
            { "id": "b", "name": "Quiet",
              "matchers": [{ "type": "domain", "values": ["b.example"] }],
              "target": { "type": "private", "app": ID },
              "launch": { "arguments": ["--name=a \"b\" $(id)"], "confirmed": true } },
        ],
    }));
    let link = "https://a.example/?utm_source=x";
    let document = desk.json(&["open", link]);
    assert_eq!(
        document["closed"],
        json!([{ "link": link, "deed": "dropped" }])
    );
    for empty in ["opened", "asked", "not_opened", "messages"] {
        assert_eq!(document[empty], json!([]), "{empty}");
    }
    let output = desk.run(&["open", link]);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    let expected = format!("{link} was not opened, because the rule \"No ads\" matches");
    assert_eq!(text.trim_end(), expected);
    assert_eq!(desk.history(), [] as [Value; 0]);

    // The first thing that the browser gets is from the next rule.
    let link = "https://b.example/";
    desk.json(&["open", link]);
    assert_eq!(
        desk.got(3),
        ["--name=a \"b\" $(id)", "--private-window", link]
    );
}

/// The program of the automation is the fake browser again. A test cannot make
/// a shortcut on macOS, so there it only sees that one is missing.
fn an_automation_gets_the_link_or_the_browser_does() {
    let desk = Desk::new(&json!({ "links": { "expand": false } }));
    let run = if cfg!(target_os = "macos") {
        "No shortcut has this name"
    } else {
        desk.fake.to_str().unwrap()
    };
    let file = desk.folder.path().join("settings.json");
    let mut settings: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    settings["rules"] = json!([
        { "id": "a", "name": "Save", "matchers": [{ "type": "domain", "values": ["a.example"] }],
          "target": { "type": "automation", "run": run, "confirmed": true,
                      "arguments": [AS_AUTOMATION, "{context}"] } },
    ]);
    fs::write(&file, settings.to_string()).unwrap();

    if !cfg!(target_os = "macos") {
        let link = "https://a.example/$(id)?a=`id`&b=%22%26calc&c=%PATH%";
        let output = desk.run(&["open", link]);
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.contains("went to the automation"), "{text}");
        let got = desk.got(2);
        assert_eq!(got[1], json!(link).to_string());
        assert!(!Path::new(&got[0]).exists(), "{} is left", got[0]);
    }

    let document = desk.json(&["open", "https://a.example/fail"]);
    assert_eq!(document["opened"][0]["target"]["type"], "browser");
    assert_eq!(document["opened"][0]["name"], NAME);
    let message = document["messages"][0].as_str().unwrap();
    let why = if cfg!(target_os = "macos") {
        run
    } else {
        "it ended with exit code 3: it is full"
    };
    assert!(message.contains(why), "{message}");
}

fn nothing_is_written_while_the_history_is_off() {
    let desk = Desk::new(&json!({}));
    let file = desk.folder.path().join("settings.json");
    let mut settings: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    settings["history"] = json!({ "keep": false });
    fs::write(&file, settings.to_string()).unwrap();
    let output = desk.run(&["open", "https://a.example/"]);
    assert!(output.status.success(), "{output:?}");
    assert!(!desk.folder.path().join("history.json").exists());
}

/// The default browser of a user is not a test's to change. This one only
/// reads it, and tries the ways that end with a reason.
#[cfg(not(target_os = "linux"))]
fn the_default_browser_is_named() {
    let desk = Desk::new(&json!({}));
    let status = desk.json(&["default-browser"]);
    for field in ["is_viareto", "http", "https"] {
        assert_eq!(status[field], false, "{field}: {status}");
    }
    assert!(status["current"].is_string(), "{status}");
    assert!(status["name"].is_string(), "{status}");
    assert!(status["before"].is_null(), "{status}");
    assert!(status["holders"]["https"].is_string(), "{status}");

    if cfg!(target_os = "macos") {
        let said = desk.fails(1, &["default-browser", "set"]);
        assert!(said.contains("use its menu"), "{said}");
        let said = desk.fails(1, &["default-browser", "remove"]);
        assert!(said.contains("under Advanced"), "{said}");
        return;
    }
    // Nothing was registered, and there is no program that could be.
    let removed = desk.json(&["default-browser", "remove"]);
    assert_eq!(removed["registered"], false);
    let alone = desk.folder.path().join("viareto-cli.exe");
    fs::copy(env!("CARGO_BIN_EXE_viareto-cli"), &alone).unwrap();
    let output = Command::new(alone)
        .args(["default-browser", "set"])
        .env("VIARETO_DATA_DIR", desk.folder.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("viareto.exe does not exist"), "{said}");
}

fn a_file_of_the_user_describes_a_browser() {
    let desk = Desk::new(&json!({}));
    let link = "https://example.com/private";
    let entry = || {
        let document = desk.json(&["browsers"]);
        let mut browsers = document["browsers"].as_array().unwrap().iter();
        browsers.find(|browser| browser["id"] == ID).unwrap()["entry"].clone()
    };
    let check = || {
        let output = desk.run(&["doctor", "--json"]);
        let document: Value = serde_json::from_slice(&output.stdout).unwrap();
        let mut checks = document["checks"].as_array().unwrap().iter();
        let check = checks.find(|check| check["id"] == "browser-file");
        check.map(|check| check["result"].as_str().unwrap().to_owned())
    };
    let known = |from: &str| json!({ "key": "waterfox", "from": from, "verified": true });
    let private = ["open", link, "--app", ID, "--private"];
    assert_eq!(entry(), known("viareto"));
    assert_eq!(check(), None);
    desk.json(&private);
    assert_eq!(desk.got(2), ["--private-window", link]);

    let file = desk.folder.path().join("browsers.json");
    let own = json!({
        "schema_version": 1,
        "browsers": [{
            "key": "waterfox",
            "family": "chromium",
            "private": "--hidden",
            "profiles": false,
            "macos": [ID],
            "windows": [ID],
            "linux": [ID],
        }],
    });
    fs::write(&file, own.to_string()).unwrap();
    assert_eq!(entry(), known("user"));
    assert_eq!(check().as_deref(), Some("passed"));
    desk.json(&private);
    assert_eq!(desk.got(2), ["--hidden", link]);

    // With a mistake in the file, everything is as before.
    fs::write(&file, "{").unwrap();
    assert_eq!(entry(), known("viareto"));
    assert_eq!(check().as_deref(), Some("failed"));
    desk.json(&private);
    assert_eq!(desk.got(2), ["--private-window", link]);
}

/// Only on Linux can a test have a default browser of its own.
#[cfg(target_os = "linux")]
fn the_default_browser_is_set_and_given_back() {
    let desk = Desk::new(&json!({}));
    let at = |path: &str| desk.folder.path().join(path);
    // Without a primary browser, so that the default one becomes it.
    fs::write(at("settings.json"), r#"{ "schema_version": 1 }"#).unwrap();
    fs::create_dir_all(at("config")).unwrap();
    fs::write(
        at("config/mimeapps.list"),
        format!("[Default Applications]\nx-scheme-handler/https={ID}.desktop\n"),
    )
    .unwrap();
    // The desktop program is installed beside this one.
    fs::create_dir_all(at("bin")).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_viareto-cli"), at("bin/viareto-cli")).unwrap();
    fs::write(at("bin/viareto"), "").unwrap();
    let run = |arguments: &[&str]| -> Value {
        let output = Command::new(at("bin/viareto-cli"))
            .args(arguments)
            .arg("--json")
            .env("VIARETO_DATA_DIR", desk.folder.path())
            .env("XDG_DATA_DIRS", at("share"))
            .env("XDG_DATA_HOME", at("home"))
            .env("XDG_CONFIG_HOME", at("config"))
            // No tool of the desktop that runs the test.
            .env("PATH", at("bin"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        serde_json::from_slice(&output.stdout).expect("valid JSON")
    };

    let before = run(&["default-browser"]);
    assert_eq!(before["is_viareto"], false);
    assert_eq!(before["current"], ID);
    assert_eq!(before["name"], NAME);
    assert_eq!(run(&["default-browser", "set"])["next"], "done");
    let after = run(&["default-browser"]);
    for field in ["is_viareto", "http", "https"] {
        assert_eq!(after[field], true, "{field}");
    }
    let settings: Value = serde_json::from_slice(&fs::read(at("settings.json")).unwrap()).unwrap();
    assert_eq!(settings["primary"]["browser"], ID);
    assert_eq!(after["before"], ID);

    // The primary browser does not have to be the one from before.
    fs::write(
        at("settings.json"),
        r#"{ "schema_version": 1, "primary": { "type": "prompt" } }"#,
    )
    .unwrap();
    let removed = run(&["default-browser", "remove"]);
    assert_eq!(removed["registered"], false);
    assert_eq!(removed["before"], json!({ "http": ID, "https": ID }));
    // The application does not take it for a loss.
    let memory: Value = serde_json::from_slice(&fs::read(at("memory.json")).unwrap()).unwrap();
    assert_eq!(memory["roles"]["https"]["hold"], "none");
    let end = run(&["default-browser"]);
    assert_eq!(end["is_viareto"], false);
    assert_eq!(end["current"], ID);
}

fn a_named_browser_wins_over_the_rules() {
    let desk = Desk::new(&json!({
        "rules": [{ "id": "a", "name": "Ask", "channel": "command-line",
                    "target": { "type": "prompt" } }],
    }));
    for name in [ID, "viareto test browser"] {
        let link = "https://a.example/";
        let document = desk.json(&["open", "--app", name, "--private", "--background", link]);
        assert_eq!(document["opened"][0]["target"]["app"], ID);
        assert_eq!(desk.got(2), ["--private-window", link]);
    }
}

fn a_place_that_is_not_there_opens_nothing() {
    let desk = Desk::new(&json!({}));
    let link = "https://a.example/";
    for (arguments, why) in [
        (&["open", link, "--app", "Nobody"][..], "\"Nobody\""),
        (
            &["open", link, "--app", ID, "--profile", "Nobody"],
            "profile",
        ),
        (&["start", "--app", "Nobody"], "\"Nobody\""),
        (&["primary", "set", "--app", "Nobody"], "\"Nobody\""),
    ] {
        let message = desk.fails(2, arguments);
        assert!(message.contains(why), "{arguments:?}: {message}");
    }
    for arguments in [
        &["open", link, "--private"][..],
        &["open", link, "--profile", "Work"],
        &["open", link, "--prompt", "--app", ID],
        &["open", link, "--app", ID, "--private", "--profile", "Work"],
        &["start", "--alternative", "--app", ID],
        &["primary", "set"],
        &["alternative", "set", "--app", ID, "--prompt"],
    ] {
        desk.fails(64, arguments);
    }
    // One bad link among good ones stops the command before it opens any.
    desk.fails(1, &["open", link, "javascript:alert(1)"]);
    desk.fails(1, &["open", link, "viareto:start"]);
    assert!(desk.got_nothing());
}

fn without_the_application_nobody_is_asked() {
    let desk = Desk::new(&json!({
        "rules": [{ "id": "a", "name": "Ask", "channel": "command-line",
                    "target": { "type": "prompt" } }],
    }));
    // Whoever asks for the picker does not want another place.
    let link = "https://a.example/";
    let message = desk.fails(1, &["open", "--prompt", link]);
    assert!(message.contains("Viareto does not run"), "{message}");
    assert!(
        message.contains("https://a.example/ did not open"),
        "{message}"
    );
    assert_eq!(desk.history(), [] as [Value; 0]);
    // A rule that wants it does not lose the link.
    let document = desk.json(&["open", link]);
    assert_eq!(document["opened"][0]["target"]["browser"], ID);
    assert!(!document["messages"].as_array().unwrap().is_empty());
}

/// Starts what the application has to receive messages.
fn application(desk: &Desk) -> mpsc::Receiver<Click> {
    let (sender, receiver) = mpsc::channel();
    let resident = Resident::start(&desk.folder.path().join("run"));
    let resident = resident.unwrap().expect("no other one runs");
    thread::spawn(move || {
        resident.run(move |click| {
            let _ = sender.send(click);
        })
    });
    receiver
}

fn the_running_application_asks() {
    let desk = Desk::new(&json!({
        "links": { "expand": false },
        "rules": [
            { "id": "a", "name": "Ask",
              "matchers": [{ "type": "domain", "values": ["ask.example"] }],
              "target": { "type": "prompt" } },
            { "id": "b", "name": "Private", "channel": "command-line",
              "target": { "type": "private", "app": ID } },
        ],
    }));
    let messages = application(&desk);
    let next = || messages.recv_timeout(Duration::from_secs(20)).unwrap();
    let (asked, other) = ("https://ask.example/?utm_source=x", "https://b.example/");
    let document = desk.json(&["open", asked, other]);
    assert_eq!(document["asked"], json!([asked]));
    assert_eq!(document["opened"][0]["link"], other);
    assert_eq!(desk.got(2), ["--private-window", other]);
    let click = next();
    assert_eq!(click.links, [asked]);
    assert!(click.force.prompt && !click.force.background);

    let output = desk.run(&["open", "--prompt", "--background", other]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.trim_end(), format!("{other} waits in the picker"));
    let click = next();
    assert_eq!(click.links, [other]);
    assert!(click.force.prompt && click.force.background);

    // A message without links says that the settings have changed.
    desk.json(&["alternative", "set", "--app", ID]);
    assert!(next().links.is_empty());
    assert!(messages.try_recv().is_err());
}

fn browsers_start_without_a_link() {
    let desk = Desk::new(&json!({ "alternative": { "type": "private", "app": ID } }));
    let document = desk.json(&["start"]);
    assert_eq!(document["name"], NAME);
    assert_eq!(desk.got(1), ["no arguments"]);
    desk.json(&["start", "--alternative"]);
    assert_eq!(desk.got(1), ["--private-window"]);
    desk.json(&["start", "--app", NAME, "--private"]);
    assert_eq!(desk.got(1), ["--private-window"]);
    let desk = Desk::new(&json!({ "alternative": { "type": "prompt" } }));
    let message = desk.fails(2, &["start", "--alternative"]);
    assert!(message.contains("picker"), "{message}");
}

/// The app of a service gets links by name, and is no browser. Only on Linux
/// can the test add one without a change of the user's system.
fn an_app_is_no_primary_browser() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let desk = Desk::new(&json!({}));
    fs::write(
        desk.folder.path().join("share/applications/slack.desktop"),
        "[Desktop Entry]\nType=Application\nName=Slack\nExec=/bin/true %u\n\
         MimeType=x-scheme-handler/slack;\n",
    )
    .unwrap();
    let link = "https://a.example/";
    let document = desk.json(&["open", "--app", "Slack", link]);
    assert_eq!(document["opened"][0]["name"], "Slack");
    let message = desk.fails(2, &["primary", "set", "--app", "Slack"]);
    assert!(message.contains("Slack is not a browser"), "{message}");
}

fn the_two_browsers_can_be_changed() {
    let desk = Desk::new(&json!({ "from_the_future": 1 }));
    assert_eq!(desk.json(&["primary"])["name"], NAME);
    let document = desk.json(&["alternative"]);
    assert_eq!(document["target"]["type"], "prompt");
    assert!(document["key"].is_string());
    let document = desk.json(&["alternative", "set", "--app", NAME, "--private"]);
    assert_eq!(document["target"]["type"], "private");
    assert_eq!(document["target"]["app"], ID);
    assert_eq!(
        desk.json(&["primary", "set", "--prompt"])["target"]["type"],
        "prompt"
    );
    let settings = fs::read_to_string(desk.folder.path().join("settings.json")).unwrap();
    let settings: Value = serde_json::from_str(&settings).unwrap();
    assert_eq!(settings["primary"]["type"], "prompt");
    assert_eq!(settings["alternative"]["app"], ID);
    assert_eq!(settings["from_the_future"], 1);
}

/// The program of the fake browser ends at once, so it never has a window.
fn several_browsers_can_share_a_place() {
    let desk = Desk::new(&json!({}));
    let document = desk.json(&["primary", "set", "--running"]);
    let wanted = json!({ "type": "running", "otherwise": { "type": "browser", "browser": ID } });
    assert_eq!(document["target"], wanted);
    let document = desk.json(&["primary", "set", "--last-used"]);
    assert_eq!(document["target"]["type"], "last-used");
    assert_eq!(document["target"]["otherwise"]["browser"], ID);
    let output = desk.run(&["primary"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains(&format!("When none of them applies: {NAME}.")),
        "{text}"
    );

    let link = "https://a.example/";
    let output = desk.run(&["route", link]);
    let text = String::from_utf8(output.stdout).unwrap();
    let why = "only the Viareto that stays open sees which browser was in front";
    assert!(text.contains(why), "{text}");
    let document = desk.json(&["open", link]);
    assert_eq!(document["opened"][0]["name"], NAME, "{document}");

    desk.fails(64, &["primary", "set", "--running", "--prompt"]);
    desk.fails(64, &["alternative", "set", "--running", "--app", ID]);
}

fn a_focus_changes_the_primary_browser_for_a_while() {
    let desk = Desk::new(&json!({}));
    let document = desk.json(&["focus", "begin", "--app", ID, "--private"]);
    assert_eq!(document["target"]["type"], "private");
    assert_eq!(document["focus"]["before"]["browser"], ID);
    assert_eq!(desk.json(&["primary"]), document);
    let document = desk.json(&["focus", "end"]);
    assert_eq!(document["target"]["type"], "browser");
    assert!(document.get("focus").is_none());
    desk.fails(64, &["focus", "begin"]);
}

fn a_mode_changes_the_two_browsers() {
    let private = json!({ "type": "private", "app": ID });
    let desk = Desk::new(&json!({
        "modes": [{ "id": "w", "name": "Work", "primary": private }],
        "rules": [{
            "id": "r", "name": "Only at work", "modes": ["w"],
            "matchers": [{ "type": "domain", "values": ["work.example"] }],
            "target": { "type": "browser", "browser": ID },
        }],
    }));
    let place = |document: Value| document["target"]["type"].as_str().unwrap().to_owned();
    assert_eq!(place(desk.json(&["primary"])), "browser");
    let document = desk.json(&["mode", "set", "work"]);
    assert_eq!(document["mode"]["id"], "w");
    assert_eq!(document["mode"]["because"], "chosen");
    let document = desk.json(&["primary"]);
    assert_eq!(document["mode"]["name"], "Work");
    assert_eq!(place(document), "private");

    // A browser for a while counts in every mode.
    let document = desk.json(&["primary", "set", "--prompt", "--for", "30"]);
    assert!(document["until"].is_u64(), "{document}");
    assert_eq!(place(document), "prompt");
    desk.json(&["mode", "next"]);
    assert_eq!(place(desk.json(&["primary"])), "prompt");
    assert_eq!(place(desk.json(&["primary", "reset"])), "browser");
    for minutes in ["0", "soon"] {
        desk.fails(64, &["primary", "set", "--prompt", "--for", minutes]);
    }

    // The choice of a focus ends with it.
    let document = desk.json(&["focus", "begin", "--mode", "Work"]);
    assert_eq!(document["mode"]["because"], "focus");
    assert_eq!(place(document), "private");
    let document = desk.json(&["focus", "end"]);
    assert_eq!(document["mode"]["id"], "default");
    assert_eq!(place(document), "browser");
    let why = desk.fails(2, &["focus", "begin", "--mode", "Holiday"]);
    assert!(why.contains("there is no mode Holiday"), "{why}");
}

fn the_list_has_the_places_to_choose() {
    let desk = Desk::new(&json!({}));
    let document = desk.json(&["browsers"]);
    let choices = document["choices"].as_array().unwrap();
    let find = |kind: &str| {
        let mut choices = choices.iter();
        let is_it = |choice: &&Value| {
            let target = &choice["target"];
            target["type"] == kind && (target["browser"] == ID || target["app"] == ID)
        };
        choices.find(is_it).unwrap()
    };
    assert_eq!(find("browser")["name"], NAME);
    assert_eq!(find("browser")["shown"], true);
    assert_eq!(find("private")["shown"], false);
}
