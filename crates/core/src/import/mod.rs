//! Rules from the files of other link routers.
//!
//! Each importer turns the content of a file into rules of Viareto and a
//! report of what stays behind. No file is run, and nothing is changed before
//! the user has seen the result. `docs/import.md` says what each tool's
//! importer carries over.

mod browser_picker;
mod browsers;
mod find;
mod finicky;
pub mod literal;
pub mod pattern;

use std::path::PathBuf;

use serde::Serialize;

use crate::feature::Platform;
use crate::ports::Catalog;
use crate::rules::file::{Import, MOST_BYTES, MOST_RULES, Refused};
use crate::rules::{Matcher, MatcherKind, Rule};
use crate::settings::{Settings, Shown};
use crate::target::{Browser, Target};

use find::Found;
use pattern::Fit;

/// A link router whose rules Viareto can read.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tool {
    Finicky,
    Browsers,
    BrowserPicker,
}

impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Finicky, Tool::Browsers, Tool::BrowserPicker];

    pub const fn key(self) -> &'static str {
        match self {
            Tool::Finicky => "finicky",
            Tool::Browsers => "browsers",
            Tool::BrowserPicker => "browser-picker",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Tool::Finicky => "Finicky",
            Tool::Browsers => "Browsers",
            Tool::BrowserPicker => "Browser Picker",
        }
    }

    pub fn from_key(key: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|tool| tool.key() == key)
    }
}

/// The files of a router on this machine, the most important one first. Nobody
/// has read them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Setup {
    pub tool: Tool,
    pub files: Vec<PathBuf>,
}

/// The router that a file belongs to, by the names in it.
pub fn guess(content: &[u8]) -> Option<Tool> {
    let item = literal::read(&String::from_utf8_lossy(content)).ok()?;
    let has = |names: &[&str]| names.iter().any(|name| item.get(name).is_some());
    if has(&["BrowserList", "Defaults"]) {
        Some(Tool::BrowserPicker)
    } else if has(&["profile_order", "default_profile", "hidden_apps"]) {
        Some(Tool::Browsers)
    } else {
        has(&["defaultBrowser", "handlers"]).then_some(Tool::Finicky)
    }
}

/// What the machine has, to find the browsers that a file names.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    pub browsers: &'a [Browser],
    pub catalog: &'a dyn Catalog,
    pub platform: Platform,
}

/// The browser for links without a rule, as the other tool has it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Primary {
    pub target: Target,
    pub name: String,
}

/// Reads the files of a tool, the most important one first. An error is a
/// sentence about the whole file.
pub fn read(tool: Tool, files: &[Vec<u8>], here: Here<'_>) -> Result<Import, String> {
    let mut all = Import {
        tool: Some(tool),
        ..Import::default()
    };
    for content in files {
        if content.len() > MOST_BYTES {
            return Err(format!("the file is larger than {} MB", MOST_BYTES >> 20));
        }
        let text = String::from_utf8_lossy(content);
        let item = literal::read(&text)?;
        let import = match tool {
            Tool::Finicky => finicky::read(&item, here),
            Tool::Browsers => browsers::read(&item, here),
            Tool::BrowserPicker => browser_picker::read(&item, here),
        }?;
        let before = all.rules.len();
        all.rules.extend(import.rules);
        let notes = import.notes.into_iter();
        all.notes
            .extend(notes.map(|(at, notes)| (before + at, notes)));
        all.refused.extend(import.refused);
        all.remarks.extend(import.remarks);
        all.primary = all.primary.or(import.primary);
        all.platform = all.platform.or(import.platform);
        if all.list.is_empty() {
            all.list = import.list;
        }
    }
    if all.rules.len() > MOST_RULES {
        return Err(format!(
            "it has {} rules, and Viareto takes {MOST_RULES} from one file",
            all.rules.len()
        ));
    }
    Ok(all)
}

/// Puts the browsers of the other tool first, in its order. Letters and what
/// the other tool did not know stay as they are.
pub fn take_list(settings: &mut Settings, list: &[Shown]) {
    let mut old = std::mem::take(&mut settings.browsers);
    for entry in list {
        let place = old
            .iter()
            .position(|other| other.target.is_same(&entry.target));
        let mut entry = entry.clone();
        if let Some(place) = place {
            let shown = entry.shown;
            entry = old.remove(place);
            entry.shown = shown;
        }
        settings.browsers.push(entry);
    }
    settings.browsers.append(&mut old);
}

/// A rule in the making.
struct Draft {
    /// How the report calls it when it has no better name.
    place: String,
    fits: Vec<Fit>,
    /// Why some of its conditions stay behind.
    lost: Vec<String>,
    notes: Vec<String>,
    rule: Rule,
}

impl Draft {
    fn new(place: String) -> Draft {
        Draft {
            place,
            fits: Vec::new(),
            lost: Vec::new(),
            notes: Vec::new(),
            rule: Rule::new("", "", Target::Prompt),
        }
    }

    fn add(&mut self, fit: Result<Fit, String>) {
        match fit {
            Ok(fit) => self.fits.push(fit),
            Err(why) => self.lost.push(why),
        }
    }

    fn open_in(&mut self, found: Found) {
        self.rule.enabled &= found.is_here;
        self.rule.target = found.target;
        self.rule.launch = found.launch;
        self.notes.extend(found.note);
        if !found.is_here {
            self.notes.push("The rule is switched off.".to_owned());
        }
    }

    /// Adds the rule to the import, or the reason why there is none.
    fn finish(mut self, import: &mut Import) {
        let names = self.fits.iter();
        let mut texts = names.map(|fit| fit.was.as_deref().unwrap_or(&fit.value));
        let sources = self.rule.sources.iter();
        let mut names = sources.map(|source| source.label.as_deref().unwrap_or("an app"));
        let name = match (texts.next(), names.next()) {
            (Some(first), _) => match texts.count() {
                0 => first.to_owned(),
                more => format!("{first} and {more} more"),
            },
            (None, Some(app)) => format!("Links from {app}"),
            (None, None) => String::new(),
        };
        if name.is_empty() {
            let why = if self.lost.is_empty() {
                "it has no condition".to_owned()
            } else {
                self.lost.join("; ")
            };
            let name = self.place;
            import.refused.push(Refused { name, why });
            return;
        }
        self.rule.name = name;
        for fit in &self.fits {
            let mut matchers = self.rule.matchers.iter_mut();
            match matchers.find(|matcher| matcher.kind == fit.kind) {
                Some(matcher) => matcher.values.push(fit.value.clone()),
                None => {
                    let matcher = Matcher::new(fit.kind.clone(), &[&fit.value]);
                    self.rule.matchers.push(matcher);
                }
            }
        }
        let problems = self.rule.problems();
        if !problems.is_empty() {
            let problems: Vec<String> = problems.iter().map(ToString::to_string).collect();
            import.refused.push(Refused {
                name: self.place,
                why: problems.join("; "),
            });
            return;
        }
        let mut notes: Vec<String> = self.fits.into_iter().filter_map(|fit| fit.note).collect();
        notes.dedup();
        notes.extend(
            self.lost
                .iter()
                .map(|why| format!("One of its conditions stays behind: {why}.")),
        );
        notes.append(&mut self.notes);
        if !notes.is_empty() {
            import.notes.insert(import.rules.len(), notes);
        }
        import.rules.push(self.rule);
    }
}

/// Notes the browser for links without a rule, or why it stays behind.
fn take_primary(import: &mut Import, found: Result<Found, String>, tool: Tool) {
    let why = match found {
        Ok(found) if found.is_here => {
            import.primary = Some(Primary {
                target: found.target,
                name: found.name,
            });
            return;
        }
        Ok(found) => found.note.unwrap_or_default(),
        Err(why) => format!("{why}."),
    };
    let name = tool.name();
    import.remarks.push(format!(
        "The default browser of {name} is not taken over: {why}"
    ));
}

/// Whether the rule asks for more than a link, so that the order of the rules
/// decides less.
fn has_expression(rule: &Rule) -> bool {
    let mut kinds = rule.matchers.iter().map(|matcher| &matcher.kind);
    kinds.any(|kind| *kind == MatcherKind::Regex)
}

#[cfg(test)]
mod tests;
