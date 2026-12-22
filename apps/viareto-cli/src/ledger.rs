//! `features` and `doctor`: what this build can do.

use serde_json::{Value, json};
use viareto_core::feature::{self, Feature, Platform};
use viareto_core::{PRODUCT_NAME, VERSION, catalog};

use crate::args::{Failure, Outcome, Parsed};
use crate::{SCHEMA_VERSION, pretty};

pub fn features(arguments: &Parsed) -> Outcome {
    match (arguments.has("--json"), arguments.has("--markdown")) {
        (true, true) => Err(Failure::Usage(
            "--json and --markdown exclude each other".to_owned(),
        )),
        (true, false) => Ok(pretty(&features_json(catalog::FEATURES))),
        (false, true) => Ok(feature::markdown(catalog::FEATURES).trim_end().to_owned()),
        (false, false) => Ok(features_text(catalog::FEATURES)),
    }
}

pub fn doctor(arguments: &Parsed) -> Outcome {
    Ok(if arguments.has("--json") {
        pretty(&doctor_json())
    } else {
        doctor_text()
    })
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
