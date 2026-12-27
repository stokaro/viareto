//! The configuration of Finicky: `~/.finicky.js`, and `rules.json` of its
//! window.

use super::find::Wanted;
use super::literal::{Item, Value};
use super::pattern::{self, Fit};
use super::{Draft, Here, Tool, take_primary};
use crate::rules::MatcherKind;
use crate::rules::file::{Import, Refused};
use crate::target::Target;

pub fn read(config: &Item, here: Here<'_>) -> Result<Import, String> {
    if !matches!(config.value, Value::Object(_)) {
        return Err("the configuration is code that Viareto cannot read without running it".into());
    }
    let is_known = ["defaultBrowser", "handlers", "rules", "rewrite"]
        .iter()
        .any(|name| config.get(name).is_some());
    if !is_known {
        return Err("it is no configuration of Finicky".to_owned());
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
            name: format!("Rewrite {} ({})", index + 1, item.place()),
            why: "it changes links. A rule of Viareto does that with a script, and the later \
                  rules here see the link as it came"
                .to_owned(),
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
                name: format!("{name} ({})", item.place()),
                why: "the list is code, and Viareto does not run it".to_owned(),
            });
        }
    }
    Ok(import)
}

fn handler(item: &Item, index: usize, here: Here<'_>, import: &mut Import) {
    let place = format!("Rule {} ({})", index + 1, item.place());
    let mut refuse = |why: String| {
        let name = place.clone();
        import.refused.push(Refused { name, why });
    };
    let (Some(matches), Some(browser)) = (item.get("match"), item.get("browser")) else {
        return refuse(if matches!(item.value, Value::Object(_)) {
            "it has no match or no browser".to_owned()
        } else {
            "the rule is code, and Viareto does not run it".to_owned()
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
                .push(format!("the match in {} is a function", matcher.place())),
            _ => draft
                .lost
                .push(format!("the match in {} is code", matcher.place())),
        }
    }
    if item.get("url").is_some() {
        draft
            .notes
            .push("Finicky also changes the link. The rule here does not.".to_owned());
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
        Value::Regex { source, .. } => Err(format!(
            "/{source}/ looks at the host alone, and an expression of Viareto at the whole link"
        )),
        _ => Err(format!("the host in {} is code", item.place())),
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
            let mut wanted = Wanted::new(name.ok_or("its browser has no name")?);
            wanted.profile = item.text_of("profile").map(str::to_owned);
            let arguments = item.list_of("args").iter();
            let texts = arguments.clone().filter_map(Item::text);
            wanted.take(texts.map(str::to_owned));
            let mut code = arguments.filter(|argument| argument.text().is_none());
            wanted.code = code.next().map(Item::place);
            wanted
        }
        // As the browser for every link without a rule.
        Value::Null => return Err("Finicky opens nothing here, and Viareto does".into()),
        Value::Function => return Err(format!("the browser in {} is a function", item.place())),
        Value::List(_) => return Err("it names several browsers".to_owned()),
        _ => return Err(format!("the browser in {} is code", item.place())),
    };
    if wanted.browser.is_empty() {
        return Err("its browser has no name".to_owned());
    }
    if wanted.profile.is_none() {
        wanted.profile = profile.map(str::to_owned);
    }
    let in_background = item.get("openInBackground").is_some_and(|it| it.is(true));
    Ok((wanted, in_background))
}
