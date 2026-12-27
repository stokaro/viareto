//! The settings of Browser Picker, `settings.json`.

use std::cmp::Reverse;

use super::browsers::without_label;
use super::find::Wanted;
use super::literal::{Item, Value};
use super::{Draft, Here, Primary, Tool, has_expression, pattern, take_primary};
use crate::feature::Platform;
use crate::rules::SourceMatch;
use crate::rules::file::{Import, Refused};
use crate::settings::Shown;
use crate::target::{AppId, Extra, LINK, Launch, Target};

pub fn read(config: &Item, here: Here<'_>) -> Result<Import, String> {
    if config.get("Defaults").is_none() && config.get("BrowserList").is_none() {
        return Err("these are no settings of Browser Picker".to_owned());
    }
    let mut import = Import {
        platform: Some(Platform::Windows),
        ..Import::default()
    };
    let is_default = |rule: &&Item| is_type(rule, "Default");
    let mut rules: Vec<&Item> = config.list_of("Defaults").iter().collect();
    let default = rules.iter().copied().find(is_default);
    rules.retain(|rule| !is_default(rule));
    let asks = config.get("AlwaysPrompt").is_some_and(|it| it.is(true));
    match default.map(|rule| destination(rule, config)) {
        Some(wanted) if !asks => {
            let found = wanted.map(|wanted| wanted.find(here));
            take_primary(&mut import, found, Tool::BrowserPicker);
        }
        // Without a fallback it asks.
        _ => {
            import.primary = Some(Primary {
                target: Target::Prompt,
                name: "the picker".to_owned(),
            });
        }
    }
    // The longest match wins there, and one with an app wins over all others.
    // Here the first rule that matches wins.
    let length = |rule: &Item| {
        rule.text_of("Pattern")
            .map_or(0, |text| text.chars().count())
    };
    rules.sort_by_key(|rule| (rule.text_of("SourceApp").is_none(), Reverse(length(rule))));
    for (index, item) in rules.iter().enumerate() {
        rule(item, index, config, here, &mut import);
    }
    if import.rules.iter().any(has_expression) {
        import.remarks.push(
            "Browser Picker takes the rule with the longest match. A regular expression has no \
             fixed length, so check the order of these rules."
                .to_owned(),
        );
    }
    import.list = list(config, here);
    Ok(import)
}

fn is_type(rule: &Item, name: &str) -> bool {
    let kind = rule.text_of("Type").unwrap_or("Hostname");
    kind.eq_ignore_ascii_case(name)
}

fn rule(item: &Item, index: usize, config: &Item, here: Here<'_>, import: &mut Import) {
    let text = item.text_of("Pattern");
    let mut refuse = |why: String| {
        let name = text.map_or_else(|| format!("Rule {}", index + 1), str::to_owned);
        import.refused.push(Refused { name, why });
    };
    let action = item.text_of("Action").unwrap_or("Open");
    let mut draft = Draft::new(text.map_or_else(|| format!("Rule {}", index + 1), str::to_owned));
    if let Some(text) = text {
        draft.add(if is_type(item, "Prefix") {
            pattern::prefix(text)
        } else if is_type(item, "Regex") {
            pattern::expression(text, "")
        } else if is_type(item, "Contains") {
            pattern::contains(text)
        } else if is_type(item, "Folder") {
            folder(text)
        } else {
            pattern::host(text)
        });
        if !draft.lost.is_empty() {
            return draft.finish(import);
        }
    }
    if let Some(name) = item.text_of("SourceApp") {
        let name = name.strip_suffix(".exe").unwrap_or(name);
        draft.rule.sources = vec![SourceMatch {
            app: AppId::new(format!("{}.exe", name.to_lowercase())),
            label: Some(name.to_owned()),
            extra: Extra::new(),
        }];
        // Browser Picker takes the app in front, which is a guess.
        draft.rule.accept_likely_source = true;
        draft.notes.push(format!(
            "It is for links from {name}. If nothing matches, choose the app again in the editor."
        ));
    }
    if action.eq_ignore_ascii_case("DoNothing") {
        draft.rule.target = Target::Nothing;
    } else if !action.eq_ignore_ascii_case("ShowPicker") {
        let wanted = match destination(item, config) {
            Ok(wanted) => wanted,
            Err(why) => return refuse(why),
        };
        draft.rule.new_window = wanted.new_window;
        draft.rule.app_window = wanted.app_window;
        draft.open_in(wanted.find(here));
    }
    draft.finish(import);
}

/// Every local page in a folder.
fn folder(text: &str) -> Result<pattern::Fit, String> {
    let is_windows = text.contains('\\') || text.as_bytes().get(1) == Some(&b':');
    let sign = if is_windows { '\\' } else { '/' };
    let text = format!("{}{sign}", text.trim_end_matches(['\\', '/']));
    Ok(pattern::Fit::new(crate::rules::MatcherKind::Prefix, text))
}

/// The browser of a rule. The file has it in a list, with its program.
fn destination(rule: &Item, config: &Item) -> Result<Wanted, String> {
    let id = rule.text_of("Browser").ok_or("it names no browser")?;
    let mut wanted = Wanted::new(program(config, id).unwrap_or(id));
    // `profile:Work`, `container:Bank`, or both with a slash between them.
    let text = rule.text_of("Profile").unwrap_or_default();
    let (profile, container) = match text.split_once("container:") {
        Some((profile, container)) => (profile.trim_end_matches('/'), Some(container)),
        None => (text, None),
    };
    let profile = profile.strip_prefix("profile:").unwrap_or(profile);
    wanted.profile = Some(profile.to_owned()).filter(|name| !name.is_empty());
    wanted.container = container.map(str::to_owned);
    if rule.get("PrivateMode").is_some_and(|it| it.is(true)) {
        wanted.private = true;
    }
    if let Some(text) = rule.text_of("Arguments") {
        let mut all = split(text);
        // The address follows such an argument without a space.
        if let Some(last) = all.pop_if(|last| last.ends_with('=')) {
            match last.as_str() {
                "--app=" => wanted.app_window = true,
                _ => all.push(format!("{last}{LINK}")),
            }
        }
        wanted.take(all);
    }
    Ok(wanted)
}

/// The arguments of a command line. Quotation marks keep the spaces between
/// them.
fn split(text: &str) -> Vec<String> {
    let mut is_quoted = false;
    let parts = text.split(|sign: char| {
        is_quoted ^= sign == '"';
        !is_quoted && sign.is_whitespace()
    });
    let parts = parts.map(|part| part.replace('"', ""));
    parts.filter(|part| !part.is_empty()).collect()
}

/// The program of a browser when it is a path. A name says more otherwise.
fn program<'a>(config: &'a Item, id: &str) -> Option<&'a str> {
    let mut all = config.list_of("BrowserList").iter();
    let browser = all.find(|browser| {
        let names = ["Id", "Name"];
        names.iter().any(|name| browser.text_of(name) == Some(id))
    })?;
    let command = browser.text_of("Command")?.trim_matches('"');
    let is_path = command.contains('\\') && command.to_lowercase().ends_with(".exe");
    is_path.then_some(command)
}

/// The list in the user's own order. Any other order is made anew each time.
fn list(config: &Item, here: Here<'_>) -> Vec<Shown> {
    let number = |item: &Item| match item.get("ManualOrder").map(|it| &it.value) {
        Some(Value::Number(number)) => *number,
        _ => f64::MAX,
    };
    let mut all: Vec<&Item> = config.list_of("BrowserList").iter().collect();
    if config
        .text_of("SortBy")
        .is_some_and(|by| by.eq_ignore_ascii_case("Manual"))
    {
        all.sort_by(|one, two| number(one).total_cmp(&number(two)));
    } else {
        // Then only what is hidden says something.
        all.retain(|item| item.get("Disabled").is_some_and(|it| it.is(true)));
    }
    let mut list: Vec<Shown> = Vec::new();
    for item in all {
        let Some(id) = item.text_of("Id").or_else(|| item.text_of("Name")) else {
            continue;
        };
        let found = Wanted::new(program(config, id).unwrap_or(id)).find(here);
        let is_there = list.iter().any(|entry| entry.target.is_same(&found.target));
        if found.is_here && !is_there {
            list.push(Shown {
                target: without_label(found.target),
                shown: !item.get("Disabled").is_some_and(|it| it.is(true)),
                letter: None,
                launch: Launch::default(),
                extra: Extra::new(),
            });
        }
    }
    list
}
