//! The command-line contract, through the built program.

use std::process::{Command, Output};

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
    let output = run(&["doctor", "--json"]);
    assert!(output.status.success());
    let document: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    assert_eq!(document["product"], "Viareto");
    let expected = match std::env::consts::OS {
        "macos" | "windows" | "linux" => serde_json::Value::from(std::env::consts::OS),
        _ => serde_json::Value::Null,
    };
    assert_eq!(document["platform"], expected);
}

#[test]
fn an_unknown_command_is_a_usage_error() {
    for args in [
        &["rout"][..],
        &["route"],
        &["rules"],
        &["rules", "test"],
        &[
            "route",
            "https://a.example/",
            "--dry-run",
            "--keys",
            "space",
        ],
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
fn a_dry_run_prints_the_decision_and_the_events() {
    let wrapped =
        "https://www.google.com/url?q=https%3A%2F%2Fdocs.example.com%2Fa%3Futm_source%3Dx";
    let document = json(
        SETTINGS,
        &[
            "route",
            "--dry-run",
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

#[test]
fn a_dry_run_names_the_source_and_reports_a_destination_that_is_gone() {
    let document = json(
        SETTINGS,
        &[
            "route",
            "https://other.example/",
            "--dry-run",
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
fn a_dry_run_shows_what_a_script_did() {
    let settings = r#"{"schema_version": 1, "links": {"expand": false, "run_script": true,
        "script": "console.log($.url.host); $.url.searchParams.delete('id')"},
        "rules": [{"id": "r", "name": "Loop", "script": "while (true) {}",
        "matchers": [{"type": "domain", "values": ["loop.example"]}],
        "target": {"type": "app", "app": "com.example.missing"}}]}"#;
    let text = |link: &str| {
        let output = with_settings(settings, &["route", "--dry-run", link]);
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
fn opening_from_the_command_line_says_that_it_is_not_built() {
    let output = with_settings(SETTINGS, &["route", "https://a.example/"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty() && !output.stderr.is_empty());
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
    if cfg!(target_os = "macos") {
        assert!(
            browsers
                .iter()
                .any(|browser| browser["id"] == "com.apple.Safari")
        );
    }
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
