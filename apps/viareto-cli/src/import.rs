//! `import`: the rules of another link router.

use std::fs;
use std::io::Read as _;
use std::path::PathBuf;

use serde_json::{Value, json};
use viareto_core::import::{self, Here, Tool, take_list};
use viareto_core::ports::{Catalog as _, Files as _};
use viareto_core::rules::Rule;
use viareto_core::rules::file::{self, Import, MOST_BYTES};
use viareto_core::target::Target;
use viareto_system::{Disk, System};

use crate::args::{Failure, Outcome, Parsed};
use crate::opening::platform;
use crate::{SCHEMA_VERSION, configuration, pretty};

pub fn import(arguments: &Parsed) -> Outcome {
    let keys = Tool::ALL.map(Tool::key).join(", ");
    let from = arguments.value("--from").map(|key| {
        Tool::from_key(key).ok_or_else(|| Failure::Usage(format!("ROUTER is one of {keys}")))
    });
    let from = from.transpose()?;
    let files: Vec<PathBuf> = if arguments.operands.is_empty() {
        let tool = from.ok_or_else(|| {
            Failure::Usage(format!("name a file, or the router with --from: {keys}"))
        })?;
        let mut setups = Disk.setups().into_iter();
        let setup = setups.find(|setup| setup.tool == tool).ok_or_else(|| {
            Failure::Failed(format!(
                "{} has no settings in its usual place; name the file",
                tool.name()
            ))
        })?;
        setup.files
    } else {
        arguments.operands.iter().map(PathBuf::from).collect()
    };
    let names: Vec<String> = files
        .iter()
        .map(|file| file.display().to_string())
        .collect();
    let mut contents = Vec::with_capacity(files.len());
    for (file, name) in files.iter().zip(&names) {
        let mut content = Vec::new();
        // One byte more shows that the file is too large.
        fs::File::open(file)
            .and_then(|file| file.take(MOST_BYTES as u64 + 1).read_to_end(&mut content))
            .map_err(|error| Failure::Failed(format!("{name}: {error}")))?;
        contents.push(content);
    }
    let tool = from
        .or_else(|| import::guess(&contents[0]))
        .ok_or_else(|| {
            Failure::Failed(format!(
                "{}: this is no file of {keys}; `rules import` reads the rules of Viareto",
                names[0]
            ))
        })?;

    let system = System::default();
    let browsers = system.browsers();
    let browsers = browsers.map_err(|error| Failure::Failed(error.to_string()))?;
    let here = Here {
        browsers: &browsers,
        catalog: &system,
        platform: platform()?,
    };
    let import = import::read(tool, &contents, here)
        .map_err(|why| Failure::Failed(format!("{}: {why}", names.join(", "))))?;
    let (takes_primary, takes_list) = (arguments.has("--primary"), arguments.has("--list"));
    let mut added = 0;
    let mut add = |settings: &mut viareto_core::settings::Settings| {
        added = file::add(&mut settings.rules, import.rules.clone());
        if let Some(primary) = import.primary.clone().filter(|_| takes_primary) {
            settings.primary = Some(primary.target);
        }
        if takes_list {
            take_list(settings, &import.list);
        }
    };
    let is_trial = arguments.has("--dry-run");
    if is_trial {
        add(&mut configuration::read()?);
    } else {
        configuration::change(add)?;
    }
    Ok(if arguments.has("--json") {
        document(&import, added, is_trial, takes_primary)
    } else {
        report(&import, added, is_trial, takes_primary, takes_list)
    })
}

fn document(import: &Import, added: usize, is_trial: bool, takes_primary: bool) -> String {
    let rules = import.rules.iter().enumerate();
    let rules: Vec<Value> = rules
        .map(|(at, rule)| {
            let mut rule = json!(rule);
            // It gets an identity when it is added.
            if let Value::Object(fields) = &mut rule {
                fields.remove("id");
            }
            json!({ "rule": rule, "notes": import.notes.get(&at).cloned().unwrap_or_default() })
        })
        .collect();
    let refused = import.refused.iter();
    let refused: Vec<Value> = refused
        .map(|refused| json!({ "name": refused.name, "why": refused.why }))
        .collect();
    let primary = import.primary.as_ref();
    pretty(&json!({
        "schema_version": SCHEMA_VERSION,
        "from": import.tool,
        "platform": import.platform.map(|platform| platform.key()),
        "dry_run": is_trial,
        "added": added,
        "there_already": import.rules.len() - added,
        "rules": rules,
        "refused": refused,
        "remarks": import.remarks,
        "primary": primary.map(|primary| json!({
            "target": primary.target,
            "name": primary.name,
            "taken": takes_primary,
        })),
        "list": import.list,
    }))
}

fn report(
    import: &Import,
    added: usize,
    is_trial: bool,
    takes_primary: bool,
    takes_list: bool,
) -> String {
    let verb = if is_trial {
        "Rules that would be added"
    } else {
        "Rules added"
    };
    let there = import.rules.len() - added;
    let mut lines = vec![format!("{verb}: {added}. There already: {there}.")];
    let line = |(at, rule): (usize, &Rule)| {
        let state = if rule.enabled { "" } else { " (switched off)" };
        let mut line = format!("  {}{state} -> {}", rule.name, rule.target.label());
        for note in import.notes.get(&at).into_iter().flatten() {
            line.push_str(&format!("\n    {note}"));
        }
        line
    };
    lines.extend(import.rules.iter().enumerate().map(line));
    if !import.refused.is_empty() {
        lines.push("Left out:".to_owned());
        let refused = import.refused.iter();
        lines.extend(refused.map(|refused| format!("  {}: {}.", refused.name, refused.why)));
    }
    lines.extend(import.remarks.iter().cloned());
    if let Some(primary) = &import.primary {
        let asks = primary.target == Target::Prompt;
        lines.push(match (asks, takes_primary) {
            (true, true) => "Viareto asks for every other link.".to_owned(),
            (true, false) => "It asks for every other link. --primary takes that over.".to_owned(),
            (false, true) => format!("The primary browser: {}.", primary.name),
            (false, false) => format!(
                "Its default browser is {}. --primary takes it over.",
                primary.name
            ),
        });
    }
    if !import.list.is_empty() && !takes_list {
        lines.push("--list takes over the order of its browsers.".to_owned());
    }
    lines.join("\n")
}
