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
        &["route"][..],
        &["features", "--yaml"],
        &["doctor", "extra"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(64), "{args:?}");
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}
