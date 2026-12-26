//! The settings of Browsers, `config.json`.

use super::find::Wanted;
use super::literal::{Item, Value};
use super::{Draft, Here, Primary, Tool, pattern, take_primary};
use crate::feature::Platform;
use crate::rules::SourceMatch;
use crate::rules::file::{Import, Refused};
use crate::settings::Shown;
use crate::target::{AppId, Extra, Target};

pub fn read(config: &Item, here: Here<'_>) -> Result<Import, String> {
    let names = ["rules", "default_profile", "profile_order", "hidden_apps"];
    if !names.iter().any(|name| config.get(name).is_some()) {
        return Err("these are no settings of Browsers".to_owned());
    }
    let mut import = Import {
        platform: platform(config),
        ..Import::default()
    };
    match config.get("default_profile").map(opener) {
        // It asks for every link without a rule.
        None | Some(Ok(None)) => {
            import.primary = Some(Primary {
                target: Target::Prompt,
                name: "the picker".to_owned(),
            });
        }
        Some(Ok(Some(wanted))) => {
            take_primary(&mut import, Ok(wanted.find(here)), Tool::Browsers);
        }
        Some(Err(why)) => take_primary(&mut import, Err(why), Tool::Browsers),
    }
    for (index, rule) in config.list_of("rules").iter().enumerate() {
        let place = format!("Rule {}", index + 1);
        let wanted = match rule.get("opener").map_or(Ok(None), opener) {
            Ok(wanted) => wanted,
            Err(why) => {
                import.refused.push(Refused { name: place, why });
                continue;
            }
        };
        let mut draft = Draft::new(place);
        if let Some(text) = rule.text_of("url_pattern") {
            draft.add(pattern::glob(text));
            if !draft.lost.is_empty() {
                // With the app alone it would take more links than before.
                draft.finish(&mut import);
                continue;
            }
        }
        if let Some(app) = rule.text_of("source_app") {
            let id = AppId::new(app);
            let name = here.catalog.app(&id).map(|app| app.name);
            draft.rule.sources = vec![SourceMatch {
                app: id,
                label: Some(name.unwrap_or_else(|| app.to_owned())),
                extra: Extra::new(),
            }];
        }
        // Without a browser, the rule asks.
        if let Some(wanted) = wanted {
            draft.open_in(wanted.find(here));
        }
        draft.finish(&mut import);
    }
    import.list = list(config, here);
    Ok(import)
}

/// The order of the list, and what is hidden in it.
fn list(config: &Item, here: Here<'_>) -> Vec<Shown> {
    let texts = |name: &str| {
        let items = config.list_of(name).iter();
        items.filter_map(Item::text).collect::<Vec<_>>()
    };
    let (order, profiles) = (texts("profile_order"), texts("hidden_profiles"));
    let apps = texts("hidden_apps");
    let is_hidden = |id: &str| {
        let app = id.split('#').next().unwrap_or_default();
        profiles.contains(&id) || apps.contains(&app)
    };
    let hidden = profiles.iter().filter(|id| !order.contains(id));
    let mut list: Vec<Shown> = Vec::new();
    for id in order.iter().chain(hidden).chain(&apps) {
        let Ok(wanted) = place(id) else { continue };
        let found = wanted.find(here);
        let is_there = list.iter().any(|entry| entry.target.is_same(&found.target));
        if found.is_here && !is_there {
            list.push(Shown {
                target: without_label(found.target),
                shown: !is_hidden(id),
                letter: None,
                extra: Extra::new(),
            });
        }
    }
    list
}

/// The list of the settings keeps no names.
pub fn without_label(mut target: Target) -> Target {
    match &mut target {
        Target::Browser(browser) => browser.label = None,
        Target::Private(app) | Target::App(app) => app.label = None,
        _ => {}
    }
    target
}

/// A destination: nothing for one that is not chosen.
fn opener(item: &Item) -> Result<Option<Wanted>, String> {
    if item.value == Value::Null {
        return Ok(None);
    }
    let Some(id) = item.text_of("profile") else {
        return Ok(None);
    };
    let mut wanted = place(id)?;
    if item.get("incognito").is_some_and(|it| it.is(true)) {
        wanted.private = true;
    }
    Ok(Some(wanted))
}

/// `program#profile`, or `program#profile#container`.
fn place(id: &str) -> Result<Wanted, String> {
    let mut parts = id.split('#');
    let mut wanted = Wanted::new(parts.next().unwrap_or_default());
    if wanted.browser.is_empty() {
        return Err("it names no browser".to_owned());
    }
    wanted.profile = parts
        .next()
        .filter(|profile| !profile.is_empty())
        .map(str::to_owned);
    match parts.next().filter(|container| !container.is_empty()) {
        Some(container) => Err(format!(
            "it opens the container “{container}” of Firefox, and Viareto has no containers yet"
        )),
        None => Ok(wanted),
    }
}

/// The system of the file. It does not say it, but the paths in it do.
fn platform(config: &Item) -> Option<Platform> {
    let mut ids: Vec<&str> = Vec::new();
    for name in ["profile_order", "hidden_profiles", "hidden_apps"] {
        ids.extend(config.list_of(name).iter().filter_map(Item::text));
    }
    let rules = config.list_of("rules").iter();
    let openers = rules.filter_map(|rule| rule.get("opener"));
    let openers = openers.chain(config.get("default_profile"));
    ids.extend(openers.filter_map(|opener| opener.text_of("profile")));
    ids.iter().find_map(|id| {
        let path = id.split('#').next()?;
        if path.contains(".app/") {
            Some(Platform::Macos)
        } else if path.contains(":\\") {
            Some(Platform::Windows)
        } else {
            path.starts_with('/').then_some(Platform::Linux)
        }
    })
}
