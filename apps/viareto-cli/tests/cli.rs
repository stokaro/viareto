//! The command-line contract, through the built program.

use std::io::{Read as _, Write as _};
use std::process::{Command, Output, Stdio};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_viareto-cli"))
        .args(args)
        .output()
        .expect("the program starts")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("output is UTF-8")
}

#[test]
fn the_version_names_the_product() {
    let output = run(&["--version"]);
    assert!(output.status.success());
    assert!(stdout(&output).starts_with("Viareto "));
}

#[test]
fn the_json_ledger_is_a_versioned_document() {
    let output = run(&["features", "--json"]);
    assert!(output.status.success());
    let document: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    assert_eq!(document["schema_version"], 1);
    let features = document["features"].as_array().expect("a list of features");
    assert!(!features.is_empty());
    for feature in features {
        assert!(feature["key"].as_str().is_some_and(|key| key.contains('.')));
        for platform in ["macos", "windows", "linux"] {
            assert!(feature["platforms"][platform]["state"].is_string());
        }
    }
}

#[test]
fn the_markdown_ledger_is_the_parity_page() {
    let output = run(&["features", "--markdown"]);
    assert!(output.status.success());
    assert!(stdout(&output).starts_with("# Feature parity\n"));
}

#[test]
fn doctor_reports_this_platform() {
    let folder = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_viareto-cli"))
        .args(["doctor", "--json"])
        .env("VIARETO_DATA_DIR", folder.path())
        .output()
        .expect("the program starts");
    let document: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    assert_eq!(document["product"], "Viareto");
    let expected = match std::env::consts::OS {
        "macos" | "windows" | "linux" => serde_json::Value::from(std::env::consts::OS),
        _ => serde_json::Value::Null,
    };
    assert_eq!(document["platform"], expected);
    // Nobody knows how the computer of a test is set up, but the status and
    // the document agree.
    let checks = document["checks"].as_array().expect("a list of checks");
    let results =
        |wanted: &'static str| checks.iter().filter(move |check| check["result"] == wanted);
    let failed = results("failed").count();
    assert_eq!(output.status.code(), Some(i32::from(failed > 0)));
    let known = ["passed", "failed", "not-applicable", "unknown"];
    let known: usize = known.map(|result| results(result).count()).iter().sum();
    assert_eq!(known, checks.len());
    let find = |id: &str| checks.iter().find(|check| check["id"] == id);
    assert_eq!(find("settings").unwrap()["result"], "passed");
    let application = find("application").unwrap();
    assert_eq!(application["result"], "passed", "{application}");
    assert!(find("test-link").is_none(), "it opens a link");
    // It has looked and left nothing.
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn the_context_of_an_automation_can_be_read_in_a_script() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("context.json");
    let path = path.to_str().unwrap();
    std::fs::write(
        path,
        r#"{
            "schema_version": 1,
            "opened": 1766000000000,
            "link": "https://example.com/?a=1&b=2",
            "arrived": "https://example.com/?a=1&b=2&utm_source=x",
            "channel": "click",
            "source": null,
            "keys": [],
            "rule": { "id": "1", "name": "Save" },
            "background": false
        }"#,
    )
    .unwrap();
    let output = run(&["context", path, "--link"]);
    assert_eq!(stdout(&output), "https://example.com/?a=1&b=2\n");
    let text = stdout(&run(&["context", path]));
    assert!(text.contains("Rule: Save\n"), "{text}");
    assert!(text.contains("Source app: not known\n"), "{text}");
    assert!(text.contains("Held keys: none\n"), "{text}");
    let document: serde_json::Value =
        serde_json::from_str(&stdout(&run(&["context", path, "--json"]))).unwrap();
    assert_eq!(document["schema_version"], 1);
    assert_eq!(document["link"], "https://example.com/?a=1&b=2");
    assert_eq!(document["rule"]["name"], "Save");

    assert_eq!(
        run(&["context", path, "--link", "--json"]).status.code(),
        Some(64)
    );
    std::fs::write(path, "{}").unwrap();
    assert_eq!(run(&["context", path]).status.code(), Some(1));
    // Nothing comes in here.
    assert_eq!(run(&["context", "-"]).status.code(), Some(1));
}

#[test]
fn an_unknown_command_is_a_usage_error() {
    for args in [
        &["rout"][..],
        &["route"],
        &["rules"],
        &["rules", "test"],
        &["route", "https://a.example/", "--keys", "space"],
        &["route", "https://a.example/", "--dry-run"],
        &["open"],
        &["expand"],
        &["primary", "get"],
        &["completions"],
        &["completions", "tcsh"],
        &["features", "--yaml"],
        &["features", "--json", "--markdown"],
        &["doctor", "extra"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(64), "{args:?}");
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}

/// The picker is asked for even when the screen of the test machine is locked.
const SETTINGS: &str = r#"{
  "schema_version": 1,
  "picker": { "skip_when_locked": false },
  "rules": [
    { "id": "r1", "name": "Off", "enabled": false,
      "matchers": [{ "type": "domain", "values": ["example.com"] }],
      "target": { "type": "prompt" } },
    { "id": "r2", "name": "From chat",
      "sources": [{ "app": "com.example.chat", "label": "Chat" }],
      "target": { "type": "app", "app": "com.example.gone" } },
    { "id": "r3", "name": "Docs",
      "matchers": [{ "type": "hostname", "values": ["a.test", "docs.example.com"] }],
      "target": { "type": "prompt" } }
  ]
}"#;

/// Runs the program with these settings and returns its document.
fn json(settings: &str, args: &[&str]) -> serde_json::Value {
    let output = with_settings(settings, args);
    assert!(output.status.success(), "{output:?}");
    let document: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    assert_eq!(document["schema_version"], 1);
    document
}

fn with_settings(settings: &str, args: &[&str]) -> Output {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let file = folder.path().join("settings.json");
    std::fs::write(&file, settings).expect("the settings are written");
    // macOS and Windows bring a browser. A Linux machine may have none, and
    // without one every link goes nowhere.
    let apps = folder.path().join("share/applications");
    std::fs::create_dir_all(&apps).expect("a folder for the entry");
    std::fs::write(
        apps.join("test-browser.desktop"),
        "[Desktop Entry]\nType=Application\nName=Test Browser\nExec=/bin/true %u\n\
         MimeType=x-scheme-handler/https;\nCategories=WebBrowser;\n",
    )
    .expect("the entry is written");
    let output = Command::new(env!("CARGO_BIN_EXE_viareto-cli"))
        .args(args)
        .env("VIARETO_DATA_DIR", folder.path())
        .env("XDG_DATA_DIRS", folder.path().join("share"))
        .output()
        .expect("the program starts");
    // None of these commands changes a file it can read.
    assert_eq!(std::fs::read_to_string(&file).unwrap(), settings);
    output
}

#[test]
fn route_prints_the_decision_and_the_events() {
    let wrapped =
        "https://www.google.com/url?q=https%3A%2F%2Fdocs.example.com%2Fa%3Futm_source%3Dx";
    let document = json(
        SETTINGS,
        &[
            "route",
            "--offline",
            "--json",
            wrapped,
            "https://docs.example.com/b",
        ],
    );
    let decisions = document["decisions"].as_array().unwrap();
    assert_eq!(decisions.len(), 2);
    assert_eq!(decisions[0]["arrived"], wrapped);
    assert_eq!(decisions[0]["link"], "https://docs.example.com/a");
    assert_eq!(decisions[0]["to"], "prompt");
    assert_eq!(decisions[1]["index"], 1);
    let events: Vec<&str> = document["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|event| event["index"] == 0)
        .map(|event| event["event"].as_str().unwrap())
        .collect();
    assert_eq!(
        events,
        ["received", "changed", "changed", "rule-matched", "decided"]
    );
}

/// A client link supplies the team, a channel its domain and a canvas
/// both. Read synthetic workspace lists from the three Linux locations.
#[cfg(target_os = "linux")]
#[test]
fn slack_routes_only_to_the_workspace_of_the_link() {
    use std::fs;

    let client = "https://app.slack.com/client/T404/C321?view=1#last";
    let mixed = "https://acme.slack.com/docs/T456/F314";
    let canvas = "https://acme.slack.com/docs/T123/F314";
    let channel = "https://app.slack.com/client/T123/C321";
    let domain = "https://acme.slack.com/archives/C321?view=1#last";
    let other = "https://other.slack.com/archives/C678";
    let links = [client, mixed, canvas, channel, domain, other];
    for (app, command, folder) in [
        ("slack", "/bin/true", ".config/Slack"),
        (
            "slack_slack",
            "env /snap/bin/slack",
            "snap/slack/current/.config/Slack",
        ),
        (
            "com.slack.Slack",
            "flatpak run com.slack.Slack",
            ".var/app/com.slack.Slack/config/Slack",
        ),
    ] {
        let home = tempfile::tempdir().unwrap();
        let base = home.path();
        let apps = base.join("share/applications");
        let storage = base.join(folder).join("storage");
        fs::create_dir_all(&apps).unwrap();
        fs::create_dir_all(&storage).unwrap();
        fs::write(
            apps.join(format!("{app}.desktop")),
            format!("[Desktop Entry]\nType=Application\nName=Slack\nExec={command} %U\nMimeType=x-scheme-handler/slack;\n"),
        ).unwrap();
        fs::write(
            apps.join("browser.desktop"),
            "[Desktop Entry]\nType=Application\nName=Test Browser\nExec=/bin/true %u\n\
             MimeType=x-scheme-handler/https;\nCategories=WebBrowser;\n",
        )
        .unwrap();
        fs::write(
            base.join("settings.json"),
            r#"{"schema_version":1,"primary":{"type":"browser","browser":"browser"}}"#,
        )
        .unwrap();
        let route = |state: &str| {
            fs::write(storage.join("root-state.json"), state).unwrap();
            let output = Command::new(env!("CARGO_BIN_EXE_viareto-cli"))
                .env_clear()
                .env("HOME", base)
                .env("VIARETO_DATA_DIR", base)
                .env("XDG_DATA_HOME", base.join("share"))
                .env("XDG_DATA_DIRS", base.join("empty"))
                .env("XDG_CONFIG_DIRS", base.join("empty"))
                .args(["route", "--offline", "--json"])
                .args(links)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(!stdout(&output).contains("SECRET"));
            let document: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            document["decisions"].as_array().unwrap().clone()
        };
        let signed_in = route(
            r#"{"workspaces":{
            "T123":{"domain":"acme","id":"T123","name":"Acme","ignored":"SECRET"},
            "T456":{"domain":"other","id":"T456","name":"Other"}
        }}"#,
        );
        assert_eq!(signed_in.len(), links.len());
        for (decision, web) in signed_in[..2].iter().zip(links) {
            assert_eq!(decision["place"]["type"], "browser");
            assert_eq!(decision["link"], web);
        }
        assert_eq!(signed_in[2]["link"], "slack://doc?team=T123&id=F314");
        assert_eq!(signed_in[3]["link"], "slack://channel?team=T123&id=C321");
        assert_eq!(signed_in[4]["link"], "slack://channel?team=T123&id=C321");
        assert_eq!(signed_in[5]["link"], "slack://channel?team=T456&id=C678");
        for decision in &signed_in[2..] {
            assert_eq!(decision["place"]["app"]["id"], app);
        }
        // Acme's entry claims the identity of Other. Use only the consistent one.
        let partial = route(
            r#"{"workspaces":{
            "T123":{"domain":"acme","id":"T456","name":"SECRET"},
            "T456":{"domain":"other","id":"T456","name":"Other"}
        }}"#,
        );
        assert_eq!(partial.len(), links.len());
        for (decision, web) in partial[..5].iter().zip(links) {
            assert_eq!(decision["place"]["type"], "browser");
            assert_eq!(decision["link"], web);
        }
        assert_eq!(partial[5]["link"], "slack://channel?team=T456&id=C678");
        assert_eq!(partial[5]["place"]["app"]["id"], app);
        let signed_out = route(r#"{"workspaces":{}}"#);
        assert_eq!(signed_out.len(), links.len());
        for (decision, web) in signed_out.iter().zip(links) {
            assert_eq!(decision["place"]["type"], "browser");
            assert_eq!(decision["link"], web);
        }
    }
}

/// The path of a page, as the system writes it, and its link.
const PAGE: (&str, &str) = if cfg!(windows) {
    (
        r"C:\My Pages\a #1.html",
        "file:///C:/My%20Pages/a%20%231.html",
    )
} else {
    ("/My Pages/a #1.html", "file:///My%20Pages/a%20%231.html")
};

#[test]
fn the_path_of_a_local_page_is_its_link() {
    let (path, link) = PAGE;
    let folder = path.strip_suffix("a #1.html").unwrap();
    let settings = serde_json::json!({ "schema_version": 1,
        "picker": { "skip_when_locked": false }, "rules": [{
        "id": "p", "name": "Pages", "target": { "type": "prompt" },
        "matchers": [{ "type": "prefix", "values": [folder] }] }] });
    let settings = settings.to_string();
    let decision = &json(&settings, &["route", "--json", path])["decisions"][0];
    assert_eq!(decision["link"], link);
    assert_eq!(decision["to"], "prompt");
    let test = json(&settings, &["rules", "test", "--json", path]);
    assert_eq!(test["matched"], "p", "{test}");
    let cleaned = json(&settings, &["clean", "--json", path]);
    assert_eq!(cleaned["links"][0]["cleaned"], link);
}

#[test]
fn route_names_the_source_and_reports_a_destination_that_is_gone() {
    let document = json(
        SETTINGS,
        &[
            "route",
            "https://other.example/",
            "--source=com.example.chat",
            "--json",
        ],
    );
    let decision = &document["decisions"][0];
    let notices = decision["notices"].as_array().unwrap();
    // Without any browser there is nothing to fall back to, and the message
    // about the rule is still there.
    assert!(!notices.is_empty(), "{decision}");
}

#[test]
fn route_shows_what_a_script_did() {
    let settings = r#"{"schema_version": 1, "links": {"expand": false, "run_script": true,
        "script": "console.log($.url.host); $.url.searchParams.delete('id')"},
        "rules": [{"id": "r", "name": "Loop", "script": "while (true) {}",
        "matchers": [{"type": "domain", "values": ["loop.example"]}],
        "target": {"type": "app", "app": "com.example.missing"}}]}"#;
    let text = |link: &str| {
        let output = with_settings(settings, &["route", link]);
        stdout(&output)
    };
    let changed = text("https://example.com/?id=1&x=2");
    assert!(changed.contains("console: example.com"), "{changed}");
    assert!(
        changed.contains("changed by the script: https://example.com/?x=2"),
        "{changed}"
    );
    let stopped = text("https://loop.example/");
    assert!(stopped.contains("the script ran too long"), "{stopped}");
}

#[test]
fn a_rule_test_explains_the_rules_before_the_match() {
    let document = json(
        SETTINGS,
        &["rules", "test", "--json", "https://docs.example.com/page"],
    );
    assert_eq!(document["matched"], "r3");
    let tested = document["tested"].as_array().unwrap();
    assert_eq!(tested.len(), 3);
    assert_eq!(tested[0]["why"], "the rule is switched off");
    assert_eq!(tested[1]["why"], "the source app is not known");
    assert_eq!(tested[2]["matcher"]["value"], "docs.example.com");

    let chat = [
        "rules",
        "test",
        "https://a.example/",
        "--source",
        "com.example.chat",
    ];
    let output = with_settings(SETTINGS, &chat);
    assert!(stdout(&output).contains("\"From chat\" matches"));
    let output = with_settings(SETTINGS, &["rules", "test", "https://a.example/"]);
    assert!(stdout(&output).ends_with("No rule matches.\n"));
    let output = with_settings(
        "{\"schema_version\": 1}",
        &["rules", "test", "https://a.example/"],
    );
    assert_eq!(stdout(&output), "There are no rules.\n");
}

#[test]
fn a_rule_can_look_at_the_keys_the_way_and_the_window() {
    let settings = r#"{
        "schema_version": 1,
        "rules": [{
            "id": "a",
            "name": "Work",
            "match": "all",
            "matchers": [
                { "type": "domain", "values": ["example.com"] },
                { "type": "keys", "values": ["alt+shift"] },
                { "type": "channel", "values": ["share"] },
                { "type": "window-title", "values": ["acme"] }
            ],
            "except": { "matchers": [{ "type": "contains", "values": ["/private/"] }] },
            "target": { "type": "prompt" }
        }]
    }"#;
    let test = |link: &str, keys: &str, way: &str, title: &str| {
        let options = ["--keys", keys, "--channel", way, "--window-title", title];
        let mut args = vec!["rules", "test", link, "--json"];
        args.extend(options);
        json(settings, &args)
    };
    let link = "https://example.com/a";
    let all = test(link, "shift,alt", "share", "Team Acme");
    assert_eq!(all["matched"], "a", "{all}");
    for (link, keys, way, title) in [
        ("https://other.example/", "shift,alt", "share", "Team Acme"),
        (link, "shift", "share", "Team Acme"),
        (link, "shift,alt", "click", "Team Acme"),
        (link, "shift,alt", "share", "Home"),
        (
            "https://example.com/private/a",
            "shift,alt",
            "share",
            "Team Acme",
        ),
    ] {
        let none = test(link, keys, way, title);
        assert_eq!(none["matched"], serde_json::Value::Null, "{none}");
    }

    let output = with_settings(settings, &["rules", "test", link, "--channel", "pigeon"]);
    assert_eq!(output.status.code(), Some(64));
    let output = with_settings(settings, &["rules", "test", link, "--keys", "hyper"]);
    assert_eq!(output.status.code(), Some(64));
}

#[test]
fn a_mistake_in_the_settings_is_reported_and_stays() {
    let settings = SETTINGS.replace("\"r3\"", "3");
    let output = with_settings(&settings, &["rules", "test", "https://a.example/"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("settings.json: "));
}

#[test]
fn clean_prints_a_link_per_line() {
    let links = [
        "https://a.example/?utm_source=x&b=1",
        "https://a.example/?b=%7e&",
    ];
    let output = run(&["clean", links[0], links[1]]);
    assert_eq!(
        stdout(&output),
        "https://a.example/?b=1\nhttps://a.example/?b=%7e&\n"
    );
    let output = run(&["clean", "--json", links[0]]);
    let document: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(document["links"][0]["removed"][0], "utm_source");

    let output = run(&["clean", "javascript:alert(1)"]);
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn browsers_have_an_identity_a_family_and_a_path() {
    let output = run(&["browsers", "--json"]);
    assert!(output.status.success(), "{output:?}");
    let document: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let browsers = document["browsers"].as_array().unwrap();
    for browser in browsers {
        for field in ["id", "name", "family", "path"] {
            assert!(browser[field].is_string(), "{field} of {browser}");
        }
        assert!(browser["capabilities"]["profiles"].is_boolean());
    }
}

/// The machines that build Viareto have some of these browsers. A browser that
/// is not there is not missed.
#[test]
fn a_browser_in_its_usual_place_is_listed() {
    let usual: &[(&str, &str)] = if cfg!(target_os = "macos") {
        &[
            ("/Applications/Safari.app", "com.apple.Safari"),
            ("/Applications/Google Chrome.app", "com.google.Chrome"),
            ("/Applications/Microsoft Edge.app", "com.microsoft.edgemac"),
            ("/Applications/Firefox.app", "org.mozilla.firefox"),
        ]
    } else if cfg!(windows) {
        &[
            (
                r"C:\Program Files\Google\Chrome\Application\chrome.exe",
                "Google Chrome",
            ),
            (
                r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
                "Microsoft Edge",
            ),
            (r"C:\Program Files\Mozilla Firefox\firefox.exe", "Firefox-"),
        ]
    } else {
        &[
            (
                "/usr/share/applications/google-chrome.desktop",
                "google-chrome",
            ),
            (
                "/usr/share/applications/microsoft-edge.desktop",
                "microsoft-edge",
            ),
            ("/usr/share/applications/firefox.desktop", "firefox"),
            ("/usr/share/applications/firefox-esr.desktop", "firefox-esr"),
            ("/usr/share/applications/chromium.desktop", "chromium"),
        ]
    };
    let output = run(&["browsers", "--json"]);
    let document: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let browsers = document["browsers"].as_array().unwrap();
    for (_, id) in usual
        .iter()
        .filter(|(path, _)| std::path::Path::new(path).exists())
    {
        println!("{id} is installed");
        let listed = browsers
            .iter()
            .find(|browser| browser["id"].as_str().unwrap().starts_with(id))
            .unwrap_or_else(|| panic!("{id} is not in {browsers:#?}"));
        assert_ne!(listed["family"], "other", "{listed}");
    }
}

#[test]
fn the_rules_of_another_router_are_added() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("finicky.js");
    let config = "export default { defaultBrowser: 'Nobody', handlers: [\n\
        { match: 'a.example/*', browser: 'Nobody' },\n\
        { match: (url) => true, browser: 'Nobody' } ] }";
    std::fs::write(&file, config).unwrap();
    let run = |arguments: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_viareto-cli"))
            .arg("import")
            .args(arguments)
            .env("VIARETO_DATA_DIR", folder.path().join("data"))
            .output()
            .expect("the program starts");
        let document = serde_json::from_slice(&output.stdout).unwrap_or(serde_json::Value::Null);
        (output.status.code(), document)
    };
    let name = file.to_str().unwrap();
    for (options, added) in [
        (&["--dry-run", "--json"][..], 1),
        (&["--from", "finicky", "--json"], 1),
        (&["--json"], 0),
    ] {
        let (status, document) = run(&[&[name][..], options].concat());
        assert_eq!(status, Some(0));
        assert_eq!(document["from"], "finicky");
        assert_eq!(document["added"], added, "{options:?}");
        let rule = &document["rules"][0];
        assert_eq!(rule["rule"]["matchers"][0]["values"][0], "a.example");
        assert_eq!(rule["rule"]["enabled"], false);
        assert!(rule["notes"][0].as_str().unwrap().contains("Nobody"));
        assert_eq!(document["refused"].as_array().unwrap().len(), 1);
        assert_eq!(document["primary"], serde_json::Value::Null);
    }
    assert_eq!(run(&[name, "--from", "browsers"]).0, Some(1));
    assert_eq!(run(&[name, "--from", "nobody"]).0, Some(64));
    assert_eq!(run(&[]).0, Some(64));
}

#[test]
fn a_command_explains_itself() {
    let output = run(&["rules", "test", "--help"]);
    assert!(output.status.success());
    assert!(stdout(&output).contains("Usage: viareto-cli rules test LINK [options]"));
}

fn in_folder(folder: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_viareto-cli"))
        .args(args)
        .env("VIARETO_DATA_DIR", folder)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("the program starts")
}

#[test]
fn settings_travel_through_a_file_and_can_be_deleted() {
    let folder = tempfile::tempdir().unwrap();
    let (here, there) = (folder.path().join("here"), folder.path().join("there"));
    let export = folder.path().join("export.json");
    let export = export.to_str().unwrap();
    std::fs::create_dir(&here).unwrap();
    let with_more = SETTINGS.replace("\"rules\"", "\"from_the_future\": [1], \"rules\"");
    std::fs::write(here.join("settings.json"), with_more).unwrap();

    assert!(
        in_folder(&here, &["settings", "export", "--to", export])
            .status
            .success()
    );
    let again = in_folder(&here, &["settings", "export", "--to", export]);
    assert_eq!(again.status.code(), Some(1));
    assert!(
        in_folder(&here, &["settings", "export", "--to", export, "--force"])
            .status
            .success()
    );

    let output = in_folder(&there, &["settings", "import", export]);
    assert!(output.status.success(), "{output:?}");
    assert!(stdout(&output).contains("3 rules"));
    let print = ["settings", "export"];
    let (one, two) = (in_folder(&here, &print), in_folder(&there, &print));
    assert_eq!(stdout(&one), stdout(&two));
    assert!(stdout(&two).contains("from_the_future"));

    // A script has to say that it means it.
    let output = in_folder(&there, &["settings", "reset"]);
    assert_eq!(output.status.code(), Some(64));
    assert!(there.join("settings.json").exists());
    assert!(
        in_folder(&there, &["settings", "reset", "--yes"])
            .status
            .success()
    );
    assert!(!there.exists());
}

#[test]
fn two_computers_share_a_folder() {
    let place = tempfile::tempdir().unwrap();
    let (one, two) = (place.path().join("one"), place.path().join("two"));
    let shared = place.path().join("shared");
    let folder = shared.to_str().unwrap();
    std::fs::create_dir(&one).unwrap();
    std::fs::write(one.join("settings.json"), SETTINGS).unwrap();
    let ok = |data: &std::path::Path, args: &[&str]| {
        let output = in_folder(data, args);
        assert!(output.status.success(), "{output:?}");
        stdout(&output)
    };
    // Viareto makes no folder: it can be a disk that is not there.
    let choose = ["settings", "folder", folder];
    assert_eq!(in_folder(&one, &choose).status.code(), Some(1));
    assert!(one.join("settings.json").exists());
    std::fs::create_dir(&shared).unwrap();
    assert!(ok(&one, &choose).contains(folder));
    assert!(shared.join("viareto.json").exists() && !one.join("settings.json").exists());

    // The second one has to say what happens to its own settings.
    let refused = in_folder(&two, &choose);
    assert_eq!(refused.status.code(), Some(1));
    let why = String::from_utf8(refused.stderr).unwrap();
    assert!(why.contains("3 rules") && why.contains("--take"), "{why}");
    for wrong in [
        &["settings", "folder", folder, "--off"][..],
        &["settings", "folder", folder, "--take", "--add"],
        &["settings", "folder", "--take"],
    ] {
        assert_eq!(in_folder(&two, wrong).status.code(), Some(64), "{wrong:?}");
    }
    ok(&two, &["settings", "folder", folder, "--take"]);
    let rules = ["rules", "list"];
    assert_eq!(ok(&two, &rules), ok(&one, &rules));

    // A change is there at once, and a command that only looks sees it too.
    ok(&two, &["alternative", "set", "--prompt"]);
    ok(&one, &["mode", "list"]);
    std::fs::rename(&shared, place.path().join("away")).unwrap();
    assert_eq!(
        in_folder(&two, &rules).status.code(),
        Some(0),
        "without the folder"
    );
    let state: serde_json::Value =
        serde_json::from_str(&ok(&two, &["settings", "folder", "--json"])).unwrap();
    assert_eq!(state["folder"], folder);
    std::fs::rename(place.path().join("away"), &shared).unwrap();

    let before = std::fs::read(shared.join("viareto.json")).unwrap();
    ok(&one, &["settings", "folder", "--off"]);
    ok(&two, &["settings", "reset", "--yes"]);
    assert_eq!(std::fs::read(shared.join("viareto.json")).unwrap(), before);
    assert!(one.join("settings.json").exists());
    assert_eq!(ok(&one, &rules).lines().count(), 3);
}

#[test]
fn a_report_has_nothing_of_the_user() {
    let place = tempfile::tempdir().unwrap();
    let home = place.path();
    let marked = SETTINGS.replace("example.com", "marker.example");
    std::fs::write(home.join("settings.json"), marked.replace("Docs", "MARKER")).unwrap();
    let output = in_folder(home, &["report"]);
    assert!(output.status.success(), "{output:?}");
    let text = stdout(&output);
    assert!(
        text.starts_with("Viareto ") && text.contains("- rules: 3"),
        "{text}"
    );
    let document: serde_json::Value =
        serde_json::from_str(&stdout(&in_folder(home, &["report", "--json"]))).unwrap();
    assert_eq!(
        (&document["schema_version"], &document["counts"]["rules"]),
        (&1.into(), &3.into())
    );
    let home = home.to_string_lossy();
    for text in [text, document.to_string()] {
        let lower = text.to_lowercase();
        assert!(
            !lower.contains("marker") && !text.contains(&*home),
            "{text}"
        );
        for own in [std::env::home_dir()].into_iter().flatten() {
            assert!(!text.contains(&*own.to_string_lossy()), "{text}");
        }
    }
}

#[test]
fn an_organization_sets_rules_and_settings() {
    let place = tempfile::tempdir().unwrap();
    let home = place.path();
    let ok = |args: &[&str]| {
        let output = in_folder(home, args);
        assert!(output.status.success(), "{output:?}");
        stdout(&output)
    };
    let fails = |args: &[&str]| {
        let output = in_folder(home, args);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        String::from_utf8(output.stderr).unwrap()
    };
    assert!(ok(&["policies"]).contains("No organization"));
    // The example for Linux is a file as it is.
    let example = ok(&["policies", "--template", "json"]);
    std::fs::write(home.join("settings.json"), SETTINGS).unwrap();
    std::fs::write(home.join("managed.json"), &example).unwrap();
    assert!(ok(&["policies"]).contains("Managed by Example Corp."));
    let state: serde_json::Value = serde_json::from_str(&ok(&["policies", "--json"])).unwrap();
    assert_eq!(state["settings"]["links.open_protected"], true);
    assert_eq!(state["forbidden"], serde_json::json!(["AllowScripts"]));

    let rules = ok(&["rules", "list"]);
    assert!(rules.starts_with("1. \"Intranet\"") && rules.contains("(managed by Example Corp)"));
    assert_eq!(rules.lines().count(), 4);
    let tested = ok(&["rules", "test", "https://wiki.corp.example/"]);
    assert!(tested.contains("managed by Example Corp"), "{tested}");
    // An export has the own ones only, and an import replaces no others.
    for what in ["rules", "settings"] {
        assert!(!ok(&[what, "export"]).contains("Intranet"));
    }
    let export = home.join("export.json");
    let export = export.to_str().unwrap();
    ok(&["settings", "export", "--to", export]);
    ok(&["settings", "import", export]);
    assert_eq!(ok(&["rules", "list"]), rules);
    let own = std::fs::read_to_string(home.join("settings.json")).unwrap();
    assert!(
        !own.contains("Intranet") && !own.contains("Example Corp"),
        "{own}"
    );

    let locked = r#"{"Settings": {"primary": {"type": "prompt"}}, "AllowSettingsFolder": 0}"#;
    std::fs::write(home.join("managed.json"), locked).unwrap();
    let why = fails(&["primary", "set", "--running"]);
    assert!(why.contains("managed by your organization"), "{why}");
    let why = fails(&["settings", "folder", home.to_str().unwrap()]);
    assert!(why.contains("does not allow"), "{why}");
    std::fs::write(home.join("managed.json"), "{").unwrap();
    assert!(fails(&["policies"]).contains("does not count"));
    assert_eq!(ok(&["rules", "list"]).lines().count(), 3);

    for (kind, begin) in [
        ("admx", "<?xml"),
        ("adml", "<?xml"),
        ("mobileconfig", "<?xml"),
    ] {
        assert!(ok(&["policies", "--template", kind]).starts_with(begin));
    }
    let wrong = in_folder(home, &["policies", "--template", "msi"]);
    assert_eq!(wrong.status.code(), Some(64));
}

#[test]
fn an_import_that_cannot_be_read_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("settings.json");
    std::fs::write(&file, SETTINGS).unwrap();
    let other = folder.path().join("other.json");
    for content in [
        "{",
        "{\"schema_version\": 99}",
        "{\"schema_version\": 1, \"rules\": 3}",
    ] {
        std::fs::write(&other, content).unwrap();
        let output = in_folder(
            folder.path(),
            &["settings", "import", other.to_str().unwrap()],
        );
        assert_eq!(output.status.code(), Some(1), "{content}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), SETTINGS);
    }
}

#[test]
fn an_import_from_another_platform_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let other = if cfg!(windows) { "linux" } else { "windows" };
    let file = folder.path().join("export.json");
    let content = SETTINGS.replacen('{', &format!("{{ \"platform\": \"{other}\","), 1);
    std::fs::write(&file, content).unwrap();
    let home = folder.path().join("home");
    let output = in_folder(&home, &["settings", "import", file.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    assert!(stdout(&output).contains("The file comes from"));
    assert!(stdout(&in_folder(&home, &["settings", "export"])).contains("com.example.gone"));
}

#[test]
fn rules_are_checked() {
    let settings = |rules: &str| format!(r#"{{"schema_version": 1, "rules": [{rules}]}}"#);
    let rule = |id: &str, kind: &str, value: &str| {
        let matcher = serde_json::json!({ "type": kind, "values": [value] });
        serde_json::json!({
            "id": id, "name": id, "target": { "type": "prompt" }, "matchers": [matcher],
        })
        .to_string()
    };
    let check = ["rules", "check", "--json"];
    let fine = settings(&rule("a", "domain", "example.com"));
    let document = json(&fine, &check);
    assert_eq!(document["checked"], 1);
    assert_eq!(document["findings"], serde_json::json!([]));
    let text = stdout(&with_settings(&fine, &["rules", "check"]));
    assert_eq!(text, "Rules checked: 1. Nothing was found.\n");

    let hidden = [
        rule("a", "domain", "example.com"),
        rule("b", "hostname", "wiki.example.com"),
    ];
    let hidden =
        settings(&hidden.join(",")).replace(r#""id":"b""#, r#""id":"b","background":true"#);
    let document = json(&hidden, &check);
    let finding = &document["findings"][0];
    assert_eq!(finding["check"], "hidden");
    assert_eq!(
        (&finding["rule"], &finding["other"]),
        (&"b".into(), &"a".into())
    );
    assert_eq!(
        finding["fix"],
        serde_json::json!({ "id": "move-above", "rule": "a" })
    );

    let dead = settings(&rule("a", "regex", "^https://example"));
    let output = with_settings(&dead, &check);
    assert_eq!(output.status.code(), Some(1));
    let document: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let finding = &document["findings"][0];
    assert_eq!(finding["check"], "cannot-match");
    assert_eq!(finding["number"], 1);
    assert_eq!(finding["matcher"]["value"], "^https://example");
    assert_eq!(finding["fix"]["text"], "^example");
    let text = stdout(&with_settings(&dead, &["rules", "check"]));
    assert_eq!(
        text,
        "1. \"a\" (^https://example): No link matches: links are compared without https:// and \
         www. at the start. Use ^example instead.\n"
    );
}

#[test]
fn rules_travel_through_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let (here, there) = (folder.path().join("here"), folder.path().join("there"));
    let file = folder.path().join("some.viareto-rules");
    let file = file.to_str().unwrap();
    std::fs::create_dir(&here).unwrap();
    std::fs::write(here.join("settings.json"), SETTINGS).unwrap();
    let document = |folder: &std::path::Path, args: &[&str]| -> serde_json::Value {
        let output = in_folder(folder, args);
        assert!(output.status.success(), "{args:?}: {output:?}");
        serde_json::from_str(&stdout(&output)).expect("valid JSON")
    };

    let list = stdout(&in_folder(&here, &["rules", "list"]));
    assert_eq!(list.lines().count(), 3, "{list}");
    assert!(
        list.starts_with("1. \"Off\" opens the picker (off)\n"),
        "{list}"
    );
    assert_eq!(
        stdout(&in_folder(&there, &["rules", "list"])),
        "There are no rules.\n"
    );

    let export = ["rules", "export", "--json", "--to", file];
    assert_eq!(document(&here, &export)["file"], file);
    assert_eq!(in_folder(&here, &export).status.code(), Some(1));
    let printed = document(&here, &["rules", "export"]);
    assert_eq!(printed["format"], "viareto-rules");
    let import = ["rules", "import", "--json", file];
    let first = document(&there, &import);
    assert_eq!(
        (&first["added"], &first["there_already"]),
        (&3.into(), &0.into())
    );
    let second = document(&there, &import);
    assert_eq!(
        (&second["added"], &second["there_already"]),
        (&0.into(), &3.into())
    );
    let rules = document(&there, &["rules", "list", "--json"]);
    assert_eq!(rules["rules"].as_array().unwrap().len(), 3);
    assert_eq!(rules["rules"][2]["name"], "Docs");

    // A rule with a mistake stays out, and the others come in.
    std::fs::write(
        file,
        r#"{"format": "viareto-rules", "version": 1, "rules": [
            {"name": "Good", "channel": "file", "target": {"type": "prompt"}},
            {"name": "Bad", "target": {"type": "prompt"}}]}"#,
    )
    .unwrap();
    let output = in_folder(&there, &import);
    assert_eq!(output.status.code(), Some(1));
    let partly: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(partly["added"], 1);
    assert_eq!(partly["refused"][0]["name"], "Bad");
    assert!(String::from_utf8_lossy(&output.stderr).contains("\"Bad\" was left out"));
    std::fs::write(file, "{}").unwrap();
    assert_eq!(in_folder(&there, &import).status.code(), Some(1));
}

#[test]
fn a_mode_decides_which_rules_apply() {
    let settings = r#"{
      "schema_version": 2, "picker": { "skip_when_locked": false },
      "modes": [{ "id": "w", "name": "Work" }, { "id": "h", "name": "Home" }],
      "rules": [{
        "id": "r", "name": "Only at work", "modes": ["w"],
        "matchers": [{ "type": "hostname", "values": ["a.example"] }],
        "target": { "type": "prompt" } }]
    }"#;
    let test = ["rules", "test", "--json", "https://a.example/"];
    let matches = |more: &[&str]| {
        let document = json(settings, &[&test, more].concat());
        document["tested"][0]["matches"].as_bool().unwrap()
    };
    assert!(!matches(&[]));
    assert!(matches(&["--mode", "work"]));
    assert!(!matches(&["--mode", "Home"]));
    let output = with_settings(settings, &[&test[..], &["--mode", "Holiday"]].concat());
    assert!(!output.status.success());
    let why = String::from_utf8_lossy(&output.stderr);
    assert!(why.contains("the modes are: Default, Work, Home"), "{why}");

    let link = ["route", "--offline", "--json", "https://a.example/"];
    let document = json(settings, &[&link[..], &["--mode", "w"]].concat());
    assert_eq!(document["decisions"][0]["to"], "prompt");
    let events = document["events"].as_array().unwrap();
    let mode = events.iter().find(|event| event["event"] == "in-mode");
    assert_eq!(mode.expect("the mode is told")["name"], "Work");
}

#[test]
fn a_mode_is_switched_and_kept() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    let list = stdout(&in_folder(folder, &["mode", "list"]));
    assert_eq!(list, "Default (in force)\n");
    std::fs::write(
        folder.join("settings.json"),
        r#"{ "schema_version": 2, "modes": [{ "id": "w", "name": "Work" }] }"#,
    )
    .unwrap();
    let says = |args: &[&str], text: &str| {
        let output = in_folder(folder, args);
        assert_eq!(stdout(&output), format!("{text}\n"), "{args:?}: {output:?}");
    };
    says(&["mode"], "The mode is Default.");
    let chosen = "The mode is Work, because you switched to it.";
    says(&["mode", "set", "work"], chosen);
    says(&["mode"], chosen);
    says(&["mode", "list"], "Default\nWork (in force)");
    says(&["mode", "next"], "The mode is Default.");
    says(&["mode", "next"], chosen);
    says(&["mode", "reset"], "The mode is Default.");
    let output = in_folder(folder, &["mode", "set", "Holiday"]);
    assert!(!output.status.success());
}

#[test]
fn rules_bring_the_modes_that_they_need() {
    let folder = tempfile::tempdir().unwrap();
    let (here, there) = (folder.path().join("here"), folder.path().join("there"));
    let file = folder.path().join("some.viareto-rules");
    let file = file.to_str().unwrap();
    for (folder, settings) in [
        (
            &here,
            r#"{ "schema_version": 2,
                "modes": [{ "id": "w", "name": "Work" }, { "id": "h", "name": "Home" }],
                "rules": [{ "id": "r", "name": "Limited", "modes": ["w", "h"],
                    "channel": "file", "target": { "type": "prompt" } }] }"#,
        ),
        (
            &there,
            r#"{ "schema_version": 2, "modes": [{ "id": "own", "name": "Work" }] }"#,
        ),
    ] {
        std::fs::create_dir(folder).unwrap();
        std::fs::write(folder.join("settings.json"), settings).unwrap();
    }
    assert!(
        in_folder(&here, &["rules", "export", "--to", file])
            .status
            .success()
    );
    let output = in_folder(&there, &["rules", "import", "--json", file]);
    let document: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(document["added_modes"], serde_json::json!(["Home"]));
    let settings = std::fs::read_to_string(there.join("settings.json")).unwrap();
    let settings: serde_json::Value = serde_json::from_str(&settings).unwrap();
    let modes = settings["rules"][0]["modes"].as_array().unwrap();
    // The mode with the same name is the one of this computer.
    assert!(modes.contains(&"own".into()), "{settings}");
    assert_eq!(modes.len(), 2);
}

/// A server that sends every request to another place.
fn redirecting_server(target: &'static str) -> u16 {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            let _ = stream.read(&mut [0; 4096]);
            let _ = write!(
                stream,
                "HTTP/1.1 301 Moved\r\nLocation: {target}\r\nContent-Length: 0\r\n\
                 Connection: close\r\n\r\n"
            );
        }
    });
    port
}

#[test]
fn expand_follows_only_shortened_links() {
    let port = redirecting_server("https://a.example/page?utm_source=x");
    let short = format!("http://127.0.0.1:{port}/abc");
    let other = "https://b.example/abc";
    let settings = r#"{"schema_version": 1, "links": {"expand_hosts": ["127.0.0.1"]}}"#;
    let output = with_settings(settings, &["expand", &short, other]);
    assert_eq!(
        stdout(&output),
        format!("https://a.example/page?utm_source=x\n{other}\n"),
        "{output:?}"
    );
    let document = json(settings, &["expand", "--json", &short, other]);
    assert_eq!(document["links"][0]["steps"].as_array().unwrap().len(), 1);
    assert_eq!(document["links"][1]["expanded"], other);
    // Without the setting nobody asks this server.
    let output = with_settings("{\"schema_version\": 1}", &["expand", &short]);
    assert_eq!(stdout(&output), format!("{short}\n"));
    // A server that does not answer is a failure, and the link stays.
    let gone = "http://127.0.0.1:1/abc";
    let output = with_settings(settings, &["expand", gone]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), format!("{gone}\n"));
    assert!(!output.stderr.is_empty());
}

/// Text in every script goes through a pipe, so the encoding of a console
/// does not matter.
#[test]
fn output_is_unicode_in_a_pipe() {
    let output = run(&[
        "clean",
        "https://пример.example/страница?utm_source=x&имя=ü",
    ]);
    assert_eq!(
        stdout(&output),
        "https://пример.example/страница?имя=ü\n",
        "{output:?}"
    );
}

/// Runs a program of the system. `None` when it is not installed.
fn shell(name: &str, args: &[&str], script: &str) -> Option<String> {
    let mut child = Command::new(name)
        .args(args)
        // PowerShell on Unix writes the codes of a terminal between the lines
        // otherwise, also into a pipe.
        .env("TERM", "dumb")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let mut input = child.stdin.take().unwrap();
    input.write_all(script.as_bytes()).unwrap();
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{name}: {output:?}");
    assert!(output.stderr.is_empty(), "{name}: {output:?}");
    Some(stdout(&output))
}

/// The answers of a shell for the words of a command line, the last of which
/// is not complete. The driver gets the script and a file for the answers.
fn completed(shell_name: &str, word: &str, driver: &str) -> Option<Vec<String>> {
    let script = stdout(&run(&["completions", word]));
    let (name, args): (&str, &[&str]) = match shell_name {
        "bash" => ("bash", &["--norc", "-s"]),
        "zsh" => ("zsh", &["-f", "-s"]),
        "fish" => ("fish", &["--no-config"]),
        other => (other, &["-NoProfile", "-NonInteractive", "-Command", "-"]),
    };
    let text = shell(name, args, &format!("{script}\n{driver}\n"))?;
    Some(text.lines().map(|line| line.trim().to_owned()).collect())
}

/// What the commands of two words begin with, and what follows them.
const RULES: [&str; 5] = ["list", "test", "check", "export", "import"];

#[cfg(unix)]
#[test]
fn bash_completes_commands_and_options() {
    let driver = "COMP_WORDS=(viareto-cli rules ''); COMP_CWORD=2; _viareto_cli\n\
                  printf '%s\\n' \"${COMPREPLY[@]}\"\n\
                  COMP_WORDS=(viareto-cli open https://a.example/ --p); COMP_CWORD=3; _viareto_cli\n\
                  printf '%s\\n' \"${COMPREPLY[@]}\"";
    let found = completed("bash", "bash", driver).expect("every Unix here has bash");
    assert_eq!(found[..5], RULES);
    assert_eq!(found[5..], ["--profile", "--private", "--prompt"]);
}

#[cfg(unix)]
#[test]
fn zsh_completes_commands_and_options() {
    // `compdef` and the others come with the interactive part of zsh.
    let script = stdout(&run(&["completions", "zsh"]));
    let before = "compdef() { }\n\
                  _describe() { local name=$@[-1]; print -rl -- \"${(@P)name}\" }\n\
                  _files() { print files }\n";
    let driver = "words=(viareto-cli rules ''); CURRENT=3; _viareto_cli\n\
                  words=(viareto-cli rules import ''); CURRENT=4; _viareto_cli\n";
    let Some(text) = shell("zsh", &["-f", "-s"], &format!("{before}{script}\n{driver}")) else {
        eprintln!("skipped: zsh is not installed");
        return;
    };
    let names: Vec<&str> = text
        .lines()
        .filter_map(|line| line.split(':').next())
        .collect();
    assert_eq!(names[..5], RULES);
    assert_eq!(names[5..], ["--json", "files"]);
}

#[test]
fn fish_completes_commands_and_options() {
    let driver = "complete -C 'viareto-cli rules ' | string split -f1 \\t\n\
                  complete -C 'viareto-cli rules export --' | string split -f1 \\t";
    let Some(mut found) = completed("fish", "fish", driver) else {
        eprintln!("skipped: fish is not installed");
        return;
    };
    found.sort();
    let mut wanted = [&RULES[..], &["--force", "--json", "--to"]].concat();
    wanted.sort();
    assert_eq!(found, wanted);
}

#[test]
fn powershell_completes_commands_and_options() {
    let driver = "foreach ($line in 'viareto-cli rules ', 'viareto-cli open https://a.example/ --p') {\n\
                  (TabExpansion2 -inputScript $line -cursorColumn $line.Length).CompletionMatches.CompletionText }\n";
    let mut was_there = false;
    for name in ["powershell", "pwsh"] {
        if let Some(found) = completed(name, "powershell", driver) {
            was_there = true;
            assert_eq!(found[..5], RULES, "{name}");
            assert_eq!(found[5..], ["--profile", "--private", "--prompt"], "{name}");
        }
    }
    if !was_there {
        eprintln!("skipped: PowerShell is not installed");
    }
}
