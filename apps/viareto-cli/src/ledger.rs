//! `features`: what Viareto does on each platform.

use serde_json::{Value, json};
use viareto_core::catalog;
use viareto_core::feature::{self, Feature, Platform};

use crate::args::{Failure, Outcome, Parsed};
use crate::{SCHEMA_VERSION, pretty};

pub fn features(arguments: &Parsed) -> Outcome {
    match (arguments.has("--json"), arguments.has("--markdown")) {
        (true, true) => Err(Failure::Usage(
            "--json and --markdown exclude each other".to_owned(),
        )),
        (true, false) => Ok(pretty(&features_json())),
        (false, true) => {
            let page = feature::markdown(catalog::FEATURES, catalog::BEYOND);
            Ok(page.trim_end().to_owned())
        }
        (false, false) => Ok(features_text()),
    }
}

fn features_json() -> Value {
    let records = |features: &[Feature], behavior: &str| -> Vec<Value> {
        let record = |feature: &Feature| {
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
                behavior: feature.reference,
                "platforms": platforms,
            })
        };
        features.iter().map(record).collect()
    };
    json!({
        "schema_version": SCHEMA_VERSION,
        "features": records(catalog::FEATURES, "reference"),
        "beyond": records(catalog::BEYOND, "behavior"),
    })
}

fn features_text() -> String {
    let mut lines = Vec::new();
    for platform in Platform::ALL {
        let totals = feature::totals(catalog::FEATURES, platform);
        lines.push(format!(
            "{}: {} built, {} planned, {} not available",
            platform.name(),
            totals.implemented,
            totals.planned,
            totals.unavailable
        ));
    }
    lines.push(String::new());
    let line = |record: &Feature| {
        let states: Vec<String> = Platform::ALL
            .iter()
            .map(|&platform| format!("{}={}", platform.key(), record.support(platform).key()))
            .collect();
        format!("{}  {}  [{}]", record.key, record.title, states.join(" "))
    };
    lines.extend(catalog::FEATURES.iter().map(line));
    lines.push("\nBeyond the reference:".to_owned());
    lines.extend(catalog::BEYOND.iter().map(line));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_json_ledger_has_every_feature_with_three_platforms() {
        let document = features_json();
        assert_eq!(document["schema_version"], SCHEMA_VERSION);
        let records = document["features"].as_array().unwrap();
        assert_eq!(records.len(), catalog::FEATURES.len());
        let beyond = document["beyond"].as_array().unwrap();
        assert_eq!(beyond.len(), catalog::BEYOND.len());
        assert!(records.iter().all(|record| record["reference"].is_string()));
        assert!(beyond.iter().all(|record| record["behavior"].is_string()));
        for record in records.iter().chain(beyond) {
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
        let text = features_text();
        for record in catalog::FEATURES.iter().chain(catalog::BEYOND) {
            assert!(text.contains(record.key));
        }
    }
}
