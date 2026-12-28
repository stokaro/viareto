//! The configuration of Finicky: `~/.finicky.js`, and `rules.json` of its
//! window.

use super::find::Wanted;
use super::literal::{Item, Value};
use super::pattern::{self, Fit};
use super::{Draft, Here, Tool, take_primary};
use crate::rules::MatcherKind;
use crate::rules::file::{Import, Refused};
use crate::target::Target;
use crate::{say, word};

pub fn read(config: &Item, here: Here<'_>) -> Result<Import, String> {
    if !matches!(config.value, Value::Object(_)) {
        return Err(say!("finicky-not-readable"));
    }
    let is_known = ["defaultBrowser", "handlers", "rules", "rewrite"]
        .iter()
        .any(|name| config.get(name).is_some());
    if !is_known {
        return Err(say!("finicky-not-finicky"));
    }
    let mut import = Import::default();
    if let Some(browser) = config.get("defaultBrowser") {
        // `rules.json` has the profile beside it.
        let profile = config.text_of("defaultProfile");
        let found = destination(browser, profile).map(|(wanted, _)| wanted.find(here));
        take_primary(&mut import, found, Tool::Finicky);
    }
    for (index, item) in config.list_of("rewrite").iter().enumerate() {
        import.refused.push(Refused {
            name: say!("finicky-rewrite", number = index + 1, place = item.place()),
            why: say!("finicky-changes"),
        });
    }
    // The window of Finicky writes "rules" with the same fields.
    let handlers = config.list_of("handlers").iter();
    let all = handlers.chain(config.list_of("rules"));
    for (index, item) in all.enumerate() {
        handler(item, index, here, &mut import);
    }
    for name in ["handlers", "rules", "rewrite"] {
        if let Some(item) = config.get(name)
            && !matches!(item.value, Value::List(_))
        {
            import.refused.push(Refused {
                name: say!("finicky-list", name = name, place = item.place()),
                why: say!("finicky-code-list"),
            });
        }
    }
    Ok(import)
}

fn handler(item: &Item, index: usize, here: Here<'_>, import: &mut Import) {
    let place = say!("finicky-rule", number = index + 1, place = item.place());
    let mut refuse = |why: String| {
        let name = place.clone();
        import.refused.push(Refused { name, why });
    };
    let (Some(matches), Some(browser)) = (item.get("match"), item.get("browser")) else {
        return refuse(if matches!(item.value, Value::Object(_)) {
            say!("finicky-incomplete")
        } else {
            say!("finicky-code-rule")
        });
    };
    let destination = match browser.value {
        Value::Null => None,
        _ => match destination(browser, item.text_of("profile")) {
            Ok(found) => Some(found),
            Err(why) => return refuse(why),
        },
    };
    let mut draft = Draft::new(place.clone());
    for matcher in matches.items() {
        match &matcher.value {
            Value::Text(text) => draft.add(pattern::wildcard(text)),
            Value::Regex { source, flags } => draft.add(pattern::expression(source, flags)),
            Value::Call { name, arguments } if is_host_call(name) => {
                for host in arguments.iter().flat_map(Item::items) {
                    draft.add(hostname(host));
                }
            }
            Value::Function | Value::Call { .. } => draft
                .lost
                .push(say!("finicky-match-function", place = matcher.place())),
            _ => draft
                .lost
                .push(say!("finicky-match-code", place = matcher.place())),
        }
    }
    if item.get("url").is_some() {
        draft.notes.push(say!("finicky-changed"));
    }
    match destination {
        Some((wanted, in_background)) => {
            draft.rule.background = in_background;
            draft.rule.new_window = wanted.new_window;
            draft.open_in(wanted.find(here));
        }
        None => draft.rule.target = Target::Nothing,
    }
    draft.finish(import);
}

/// The helpers of Finicky whose arguments say everything. They compare the
/// host alone, and the second one is the old name of the first.
fn is_host_call(name: &str) -> bool {
    matches!(name, "finicky.matchHostnames" | "finicky.matchDomains")
}

fn hostname(item: &Item) -> Result<Fit, String> {
    match &item.value {
        Value::Text(text) => Ok(Fit::new(MatcherKind::Hostname, text.trim())),
        Value::Regex { source, .. } => Err(say!("finicky-host-expression", source = source)),
        _ => Err(say!("finicky-host-code", place = item.place())),
    }
}

/// The browser of a rule, and whether it opens in the background.
fn destination(item: &Item, profile: Option<&str>) -> Result<(Wanted, bool), String> {
    let mut wanted = match &item.value {
        Value::Text(text) => {
            // `Google Chrome:Work` names a profile.
            let (name, profile) = text.split_once(':').unwrap_or((text, ""));
            let mut wanted = Wanted::new(name);
            wanted.profile = Some(profile.trim().to_owned()).filter(|name| !name.is_empty());
            wanted
        }
        Value::Object(_) => {
            let name = item.text_of("name");
            let mut wanted = Wanted::new(name.ok_or(word!("finicky-no-name"))?);
            wanted.profile = item.text_of("profile").map(str::to_owned);
            let arguments = item.list_of("args").iter();
            let texts = arguments.clone().filter_map(Item::text);
            wanted.take(texts.map(str::to_owned));
            let mut code = arguments.filter(|argument| argument.text().is_none());
            wanted.code = code.next().map(Item::place);
            wanted
        }
        // As the browser for every link without a rule.
        Value::Null => return Err(say!("finicky-nothing")),
        Value::Function => return Err(say!("finicky-browser-function", place = item.place())),
        Value::List(_) => return Err(say!("finicky-several")),
        _ => return Err(say!("finicky-browser-code", place = item.place())),
    };
    if wanted.browser.is_empty() {
        return Err(say!("finicky-no-name"));
    }
    if wanted.profile.is_none() {
        wanted.profile = profile.map(str::to_owned);
    }
    let in_background = item.get("openInBackground").is_some_and(|it| it.is(true));
    Ok((wanted, in_background))
}
