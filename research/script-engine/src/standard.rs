//! Compares the URL classes with the test data of the URL standard: the
//! files `urltestdata.json` and `setters_tests.json` from
//! <https://github.com/web-platform-tests/wpt/tree/master/url/resources>.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::{Engine, Input, Output};

const PARSE: &str = "const { input, base, parts } = CASE; let url; \
    try { url = base === null ? new URL(input) : new URL(input, base) } catch { url = null } \
    if (url === null) console.log(parts === null ? 'same' : 'refused'); \
    else if (parts === null) console.log('accepted ' + url.href); \
    else { const other = Object.keys(parts).filter(k => k in url && url[k] !== parts[k]); \
    console.log(other.length ? 'different ' + other.map(k => `${k} ${url[k]}, not ${parts[k]}`).join('; ') : 'same') }";

const SET: &str = "const { part, href, value, parts } = CASE; const url = new URL(href); url[part] = value; \
    const other = Object.keys(parts).filter(k => url[k] !== parts[k]); \
    console.log(other.length ? 'different ' + other.map(k => `${k} ${url[k]}, not ${parts[k]}`).join('; ') : 'same')";

pub fn compare(folder: &Path, engine: Engine) {
    let read = |name: &str| -> Value {
        let text = fs::read_to_string(folder.join(name)).expect("the file of the standard");
        serde_json::from_str(&text).expect("valid JSON")
    };
    let mut parsing = Vec::new();
    for case in read("urltestdata.json").as_array().into_iter().flatten() {
        if !case.is_object() {
            continue;
        }
        let parts = if case.get("failure").is_some() {
            Value::Null
        } else {
            let names = [
                "href", "origin", "protocol", "username", "password", "host", "hostname", "port",
                "pathname", "search", "hash",
            ];
            let parts = names
                .iter()
                .filter_map(|name| Some((name.to_string(), case.get(*name)?.clone())));
            Value::Object(parts.collect())
        };
        parsing.push((
            format!("{} on {}", case["input"], case["base"]),
            json!({ "input": case["input"], "base": case["base"], "parts": parts }),
        ));
    }
    report("parsing", PARSE, &parsing, engine);

    let mut setting = Vec::new();
    for (part, cases) in read("setters_tests.json").as_object().into_iter().flatten() {
        for case in cases.as_array().into_iter().flatten() {
            if case.is_object() {
                setting.push((
                    format!("{part} = {} on {}", case["new_value"], case["href"]),
                    json!({ "part": part, "href": case["href"], "value": case["new_value"],
                        "parts": case["expected"] }),
                ));
            }
        }
    }
    report("setting", SET, &setting, engine);
}

fn report(what: &str, script: &str, cases: &[(String, Value)], engine: Engine) {
    let mut kinds = BTreeMap::new();
    for (name, case) in cases {
        let script = script.replacen("CASE", &case.to_string(), 1);
        let output = engine(Input {
            script: &script,
            link: "https://example.com/",
            app: None,
            until: Instant::now() + Duration::from_secs(5),
        });
        let line = match output {
            Output::Done(json) => serde_json::from_str::<(String, Vec<String>)>(&json)
                .ok()
                .and_then(|(_, lines)| lines.into_iter().next())
                .unwrap_or_default(),
            other => format!("{other:?}"),
        };
        let kind = line.split(' ').next().unwrap_or_default().to_owned();
        if kind != "same" {
            println!("  {name}: {line}");
        }
        *kinds.entry(kind).or_insert(0) += 1;
    }
    println!("{what}: {} cases, {kinds:?}", cases.len());
}
