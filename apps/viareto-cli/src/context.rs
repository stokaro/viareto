//! `context`: what an automation got to know about a link.

use std::fs;
use std::io::{self, Read as _};

use serde_json::json;
use viareto_core::automation::ContextFile;

use crate::args::{Failure, Outcome, Parsed};
use crate::{SCHEMA_VERSION, pretty};

pub fn print(arguments: &Parsed) -> Outcome {
    let path = &arguments.operands[0];
    let name = if path == "-" { "the input" } else { path };
    let failed = |why: String| Failure::Failed(format!("{name}: {why}"));
    let content = if path == "-" {
        let mut content = Vec::new();
        io::stdin().read_to_end(&mut content).map(|_| content)
    } else {
        fs::read(path)
    };
    let content = content.map_err(|error| failed(error.to_string()))?;
    let file = ContextFile::read(&content).map_err(failed)?;
    if arguments.has("--link") {
        if arguments.has("--json") {
            return Err(Failure::Usage(
                "--link and --json exclude each other".to_owned(),
            ));
        }
        return Ok(file.context.link.to_string());
    }
    if arguments.has("--json") {
        let mut document = json!(file);
        document["schema_version"] = json!(SCHEMA_VERSION);
        return Ok(pretty(&document));
    }
    let context = &file.context;
    let or_unknown = |text: Option<String>| text.unwrap_or_else(|| "not known".to_owned());
    let source = context.source.as_ref();
    let keys = context.keys.as_ref().map(|keys| {
        let names: Vec<&str> = keys.iter().map(|key| key.key()).collect();
        if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        }
    });
    let lines = [
        ("Link", context.link.to_string()),
        ("Arrived as", context.arrived.to_string()),
        ("Way", context.channel.key().to_owned()),
        (
            "Source app",
            or_unknown(source.map(|app| format!("{} ({})", app.name, app.id))),
        ),
        ("Held keys", or_unknown(keys)),
        (
            "Rule",
            or_unknown(context.rule.as_ref().map(|rule| rule.name.clone())),
        ),
        (
            "Background",
            if context.background { "yes" } else { "no" }.to_owned(),
        ),
    ];
    let lines = lines.map(|(name, value)| format!("{name}: {value}"));
    Ok(lines.join("\n"))
}
