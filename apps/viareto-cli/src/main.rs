//! Viareto's command-line program.
//!
//! It runs the same core as the desktop application and needs no display
//! server. Every `--json` document carries `schema_version`. A command that
//! is not built reports that with a failure status.

use std::io::Write as _;
use std::process::ExitCode;

use serde_json::{Value, json};
use viareto_core::feature::{self, Feature, Platform};
use viareto_core::{PRODUCT_NAME, VERSION, catalog};

/// The version of the `--json` documents. Raise it when a field changes
/// meaning or goes away; adding a field does not change it.
const SCHEMA_VERSION: u32 = 1;

/// The exit status for a command line the program does not understand.
const USAGE: u8 = 64;

const HELP: &str = "Viareto command-line program

Usage: viareto-cli <command> [options]

  features [--json | --markdown]   What Viareto does on each platform, and how far it is
  doctor [--json]                  What this build can do on this system
  --version                        Print the version
  --help                           Print this help";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = match args.as_slice() {
        [] | ["--help" | "-h" | "help"] => HELP.to_owned(),
        ["--version" | "-V"] => format!("{PRODUCT_NAME} {VERSION}"),
        ["features"] => features_text(catalog::FEATURES),
        ["features", "--json"] => pretty(&features_json(catalog::FEATURES)),
        ["features", "--markdown"] => feature::markdown(catalog::FEATURES).trim_end().to_owned(),
        ["doctor"] => doctor_text(),
        ["doctor", "--json"] => pretty(&doctor_json()),
        _ => {
            eprintln!("viareto-cli: unknown command line. Try viareto-cli --help.");
            return ExitCode::from(USAGE);
        }
    };
    // A closed pipe, as with `| head`, is not a failure of the command.
    let _ = writeln!(std::io::stdout().lock(), "{output}");
    ExitCode::SUCCESS
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("a JSON value of strings and numbers serializes")
}

fn features_json(features: &[Feature]) -> Value {
    let records: Vec<Value> = features
        .iter()
        .map(|feature| {
            let mut platforms = serde_json::Map::new();
            for platform in Platform::ALL {
                let support = feature.support(platform);
                platforms.insert(
                    platform.key().to_owned(),
                    json!({
                        "state": support.key(),
                        "note": support.note(),
                        "issue": support.issue(),
                    }),
                );
            }
            json!({
                "key": feature.key,
                "area": feature.area.key(),
                "title": feature.title,
                "reference": feature.reference,
                "platforms": platforms,
            })
        })
        .collect();
    json!({ "schema_version": SCHEMA_VERSION, "features": records })
}

fn features_text(features: &[Feature]) -> String {
    let mut lines = Vec::new();
    for platform in Platform::ALL {
        let totals = feature::totals(features, platform);
        lines.push(format!(
            "{}: {} built, {} planned, {} not available",
            platform.name(),
            totals.implemented,
            totals.planned,
            totals.unavailable
        ));
    }
    lines.push(String::new());
    for record in features {
        let states: Vec<String> = Platform::ALL
            .iter()
            .map(|&platform| format!("{}={}", platform.key(), record.support(platform).key()))
            .collect();
        lines.push(format!(
            "{}  {}  [{}]",
            record.key,
            record.title,
            states.join(" ")
        ));
    }
    lines.join("\n")
}

fn doctor_json() -> Value {
    let host = viareto_system::host();
    let totals = host.map(|host| feature::totals(catalog::FEATURES, host));
    json!({
        "schema_version": SCHEMA_VERSION,
        "product": PRODUCT_NAME,
        "version": VERSION,
        "platform": host.map(Platform::key),
        "features": totals.map(|totals| json!({
            "implemented": totals.implemented,
            "planned": totals.planned,
            "unavailable": totals.unavailable,
        })),
    })
}

fn doctor_text() -> String {
    match viareto_system::host() {
        Some(host) => {
            let totals = feature::totals(catalog::FEATURES, host);
            format!(
                "{PRODUCT_NAME} {VERSION} on {}\n{} features built, {} planned, {} not available on this platform",
                host.name(),
                totals.implemented,
                totals.planned,
                totals.unavailable
            )
        }
        None => format!("{PRODUCT_NAME} {VERSION} on a system without desktop support"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_json_ledger_has_every_feature_with_three_platforms() {
        let document = features_json(catalog::FEATURES);
        assert_eq!(document["schema_version"], SCHEMA_VERSION);
        let records = document["features"].as_array().unwrap();
        assert_eq!(records.len(), catalog::FEATURES.len());
        for record in records {
            for platform in Platform::ALL {
                let state = record["platforms"][platform.key()]["state"]
                    .as_str()
                    .unwrap();
                assert!(matches!(state, "planned" | "implemented" | "unavailable"));
            }
        }
    }

    #[test]
    fn the_text_ledger_names_every_feature() {
        let text = features_text(catalog::FEATURES);
        for record in catalog::FEATURES {
            assert!(text.contains(record.key));
        }
    }
}
