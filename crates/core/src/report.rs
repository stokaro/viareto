//! A report for somebody who helps with a problem.
//!
//! It says how this computer is set up, and nothing about what the user does
//! with it: no link, no rule, no name that the user has given and no path.
//! `docs/privacy.md` lists what is in it. Viareto never sends it.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

use crate::browsers::Origin;
use crate::checks::{self, Finding, Patient, Verdict};
use crate::ports::{AtLogin, Availability, DefaultBrowser, Machine, PortError, Record, Store};
use crate::rules::Rule;
use crate::settings::{self, Settings};
use crate::sync;
use crate::target::{Browser, Target};
use crate::{PRODUCT_NAME, VERSION};

/// The options whose value is one of a few words. Every other text can be one
/// of the user.
const WORDS: [&str; 5] = [
    "alternative_key",
    "picker.icon_size",
    "picker.layout",
    "tray.icon",
    "notices.links",
];

/// The sections with options that say how Viareto works.
const SECTIONS: [&str; 7] = [
    "picker",
    "tray",
    "default_browser",
    "notices",
    "links",
    "clipboard",
    "history",
];

/// Where Viareto has made a mistake. The message of the program is not here,
/// because it can have a link in it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Crash {
    pub version: String,
    /// In milliseconds since 1970.
    pub at: u64,
    /// The file of Viareto's source code, with the line.
    pub place: String,
    /// The functions of Viareto on the way there, the last one first. The
    /// packages have no names of functions in them, and none come from there.
    pub calls: Vec<String>,
    /// The user has heard of it.
    #[serde(default)]
    pub told: bool,
}

/// How many functions a note has.
const MOST_CALLS: usize = 24;

impl Crash {
    /// `file` can be a path on the computer that has built the program, and
    /// `trace` is what the standard library writes about the functions.
    pub fn new(file: &str, line: u32, trace: &str, at: u64) -> Crash {
        let file = file.replace('\\', "/");
        // A library lies in a folder of whoever has built the program.
        let file = match (file.rsplit_once("/registry/src/"), file.starts_with('/')) {
            (Some((_, library)), _) => library.split_once('/').map_or(library, |(_, rest)| rest),
            (None, true) => file.rsplit('/').next().unwrap_or_default(),
            (None, false) if file.contains(':') => file.rsplit('/').next().unwrap_or_default(),
            (None, false) => &file,
        };
        let calls = trace.lines().filter_map(|line| {
            let (number, call) = line.trim_start().split_once(": ")?;
            number.parse::<u32>().ok()?;
            // The lines with the paths begin with "at".
            call.contains("viareto").then(|| call.trim().to_owned())
        });
        Crash {
            version: VERSION.to_owned(),
            at,
            place: format!("{file}:{line}"),
            calls: calls.take(MOST_CALLS).collect(),
            told: false,
        }
    }

    /// The last one, if there was any.
    pub fn read(store: &(impl Store + ?Sized)) -> Option<Crash> {
        let content = store.read(Record::Crash).ok().flatten()?;
        serde_json::from_slice(&content).ok()
    }

    pub fn write(&self, store: &(impl Store + ?Sized)) -> Result<(), PortError> {
        let content =
            serde_json::to_vec_pretty(self).map_err(|why| PortError::new(why.to_string()));
        store.replace(Record::Crash, &content?)
    }
}

/// What the report is made from.
#[derive(Clone, Copy)]
pub struct Facts<'a> {
    pub machine: &'a Machine,
    pub settings: &'a Settings,
    /// Whether the settings are in a folder for several computers.
    pub is_shared: bool,
    pub browsers: &'a [Browser],
    pub default: Option<&'a DefaultBrowser>,
    pub at_login: Option<&'a Availability<AtLogin>>,
    pub findings: &'a [Finding],
    pub crash: Option<&'a Crash>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Report {
    pub product: &'static str,
    pub version: &'static str,
    pub system: Machine,
    pub default_browser: Holder,
    pub starts_at_login: Option<bool>,
    /// Those that Viareto knows.
    pub browsers: Vec<Known>,
    /// How many there are beside them, such as apps made from a web page.
    pub other_browsers: usize,
    /// The options, by their paths in the settings file.
    #[serde(serialize_with = "as_map")]
    pub options: Vec<(String, String)>,
    #[serde(serialize_with = "as_map")]
    pub counts: Vec<(&'static str, usize)>,
    /// The checks, with what each came to.
    #[serde(serialize_with = "as_map")]
    pub checks: Vec<(&'static str, Verdict)>,
    pub crash: Option<Crash>,
}

/// Who gets the links that the user clicks.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Holder {
    Viareto,
    AnotherApp,
    Unknown,
}

/// A browser of Viareto's own list.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Known {
    /// Its name in that list.
    pub key: String,
    pub id: String,
    pub profiles: usize,
}

/// What a destination is, without its name.
fn kind(target: &Target) -> &'static str {
    match target {
        Target::Prompt => "ask every time",
        Target::Browser(target) if target.profile.is_some() => "a profile",
        Target::Browser(_) => "a browser",
        Target::Private(_) => "a private window",
        Target::App(_) => "an app",
        Target::Automation(_) => "an automation",
        Target::Running(_) => "the running browser",
        Target::LastUsed(_) => "the browser used last",
        Target::Shortlist(_) => "a short list",
        Target::Nothing => "do not open",
        Target::Copy => "copy the link",
        Target::Absent => "none on this system",
        Target::Unknown(_) => "of another version",
    }
}

fn options(settings: &Settings) -> Vec<(String, String)> {
    let read = |settings: &Settings| -> Value {
        serde_json::from_slice(&settings::write(settings)).unwrap_or_default()
    };
    let (now, known) = (read(settings), read(&Settings::default()));
    let mut options = Vec::new();
    let word = |value: &Value| value.as_str().map(str::to_owned);
    if let Some(key) = now.get("alternative_key").and_then(word) {
        options.push(("alternative_key".to_owned(), key));
    }
    let primary = settings.primary.as_ref().map_or("not chosen", kind);
    options.push(("primary".to_owned(), primary.to_owned()));
    let alternative = kind(&settings.alternative).to_owned();
    options.push(("alternative".to_owned(), alternative));
    for section in SECTIONS {
        let fields = known.get(section).and_then(Value::as_object);
        for option in fields.into_iter().flat_map(|fields| fields.keys()) {
            let path = format!("{section}.{option}");
            let value = match now.get(section).and_then(|section| section.get(option)) {
                Some(Value::Bool(on)) => on.to_string(),
                Some(Value::String(text)) if WORDS.contains(&path.as_str()) => text.clone(),
                // Only whether there is something.
                Some(Value::String(text)) if text.trim().is_empty() => "empty".to_owned(),
                Some(Value::String(_)) => "set".to_owned(),
                Some(Value::Array(list)) => format!("{} in the list", list.len()),
                _ => continue,
            };
            options.push((path, value));
        }
    }
    options
}

/// The day of a time in milliseconds since 1970, by the clock of Greenwich.
fn day(at: u64) -> String {
    // Years that begin in March have the leap day at their end. 719468 days
    // lie between March of the year 0 and 1970.
    let days = at / 86_400_000 + 719_468;
    let (era, of_era) = (days / 146_097, days % 146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let (month, later) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    format!("{}-{month:02}-{day:02}", era * 400 + year + later)
}

/// Pairs of a name and a value as an object.
fn as_map<K: Serialize, V: Serialize, S: Serializer>(
    pairs: &[(K, V)],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_map(pairs.iter().map(|(name, value)| (name, value)))
}

impl Report {
    /// Collects the facts in English, even when called from a translated window.
    pub fn about(patient: Patient<'_>) -> Report {
        crate::text::english(|| Self::collect(patient))
    }

    fn collect(patient: Patient<'_>) -> Report {
        let status = patient.registration.status().ok();
        let default = status.and_then(Availability::available);
        let at_login = patient.startup.at_login().ok();
        Report::new(Facts {
            machine: &patient.surroundings.machine(),
            settings: patient.settings,
            is_shared: matches!(sync::local(patient.store), Ok(Some(_))),
            browsers: &patient.catalog.browsers().unwrap_or_default(),
            default: default.as_ref(),
            at_login: at_login.as_ref(),
            findings: &checks::examine(patient),
            crash: Crash::read(patient.store).as_ref(),
        })
    }

    pub fn new(facts: Facts<'_>) -> Report {
        let settings = facts.settings;
        let known = |browser: &Browser| {
            let entry = browser.entry.as_ref()?;
            // The names in the user's own file belong to the user.
            (entry.from == Origin::Viareto).then(|| Known {
                key: entry.key.clone(),
                id: browser.id.as_str().to_owned(),
                profiles: browser.profiles.len(),
            })
        };
        let browsers: Vec<Known> = facts.browsers.iter().filter_map(known).collect();
        let rules = |test: fn(&&Rule) -> bool| settings.rules.iter().filter(test).count();
        let counts = vec![
            ("rules", settings.rules.len()),
            ("rules switched off", rules(|rule| !rule.enabled)),
            ("rules with a script", rules(|rule| rule.script.is_some())),
            (
                "rules with an automation",
                rules(|rule| matches!(rule.target, Target::Automation(_))),
            ),
            ("rules of an organization", rules(|rule| rule.managed)),
            ("modes", settings.modes.len()),
            ("browsers in the list of the user", settings.browsers.len()),
            ("choices for desktop apps", settings.apps.len()),
            (
                "settings of an organization",
                settings
                    .managed
                    .as_ref()
                    .map_or(0, |managed| managed.locked()),
            ),
            ("settings in a shared folder", usize::from(facts.is_shared)),
        ];
        Report {
            product: PRODUCT_NAME,
            version: VERSION,
            system: facts.machine.clone(),
            default_browser: match facts.default {
                Some(now) if now.is_viareto() => Holder::Viareto,
                Some(_) => Holder::AnotherApp,
                None => Holder::Unknown,
            },
            starts_at_login: match facts.at_login {
                Some(Availability::Available(state)) => Some(*state == AtLogin::On),
                _ => None,
            },
            other_browsers: facts.browsers.len() - browsers.len(),
            browsers,
            options: options(settings),
            counts,
            checks: facts
                .findings
                .iter()
                .map(|finding| (finding.check.key(), finding.verdict))
                .collect(),
            crash: facts.crash.cloned(),
        }
    }

    /// The report as a text for an issue.
    pub fn text(&self) -> String {
        let mut text = format!("{} {}\n", self.product, self.version);
        let mut line = |name: &str, value: &str| {
            let _ = writeln!(text, "{name}: {value}");
        };
        let system = &self.system;
        line(
            "System",
            &format!("{}, {}", system.name, system.architecture),
        );
        if let Some(desktop) = &system.desktop {
            line("Desktop", desktop);
        }
        line(
            "Default browser",
            match self.default_browser {
                Holder::Viareto => "Viareto",
                Holder::AnotherApp => "another app",
                Holder::Unknown => "unknown",
            },
        );
        line(
            "Starts at login",
            match self.starts_at_login {
                Some(true) => "yes",
                Some(false) => "no",
                None => "unknown",
            },
        );
        text.push_str("\nBrowsers\n");
        for Known { key, id, profiles } in &self.browsers {
            let _ = writeln!(text, "- {key} ({id}), profiles: {profiles}");
        }
        let _ = writeln!(text, "- others: {}", self.other_browsers);
        text.push_str("\nSettings\n");
        for (name, wanted) in [("on", "true"), ("off", "false")] {
            let options = self.options.iter().filter(|(_, value)| value == wanted);
            let options: Vec<&str> = options.map(|(path, _)| path.as_str()).collect();
            let _ = writeln!(text, "- {name}: {}", options.join(", "));
        }
        let is_switch = |value: &str| ["true", "false"].contains(&value);
        for (path, value) in self.options.iter().filter(|(_, value)| !is_switch(value)) {
            let _ = writeln!(text, "- {path}: {value}");
        }
        for (name, count) in self.counts.iter().filter(|(_, count)| *count > 0) {
            let _ = writeln!(text, "- {name}: {count}");
        }
        text.push_str("\nChecks\n");
        for (name, wanted) in [
            ("failed", Verdict::Failed),
            ("unknown", Verdict::Unknown),
            ("passed", Verdict::Passed),
            ("not applicable", Verdict::NotApplicable),
        ] {
            let checks = self.checks.iter().filter(|(_, verdict)| *verdict == wanted);
            let checks: Vec<&str> = checks.map(|(check, _)| *check).collect();
            if !checks.is_empty() {
                let _ = writeln!(text, "- {name}: {}", checks.join(", "));
            }
        }
        if let Some(crash) = &self.crash {
            let _ = write!(
                text,
                "\nLast mistake of the program\n- version {}, on {}\n- {}\n",
                crash.version,
                day(crash.at),
                crash.place
            );
            for call in &crash.calls {
                let _ = writeln!(text, "- {call}");
            }
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Check;
    use crate::managed::Managed;
    use crate::modes::Mode;
    use crate::ports::Catalog as _;
    use crate::ports::fake::{FakeStore, FakeSystem, profile};
    use crate::rules::{Matcher, MatcherKind, SourceMatch};
    use crate::settings::{Shown, Use};
    use crate::target::{AutomationTarget, Extra, Launch};

    const MARKER: &str = "MARKER";

    fn machine() -> Machine {
        Machine {
            name: "macOS 27.3".to_owned(),
            architecture: "aarch64".to_owned(),
            desktop: None,
        }
    }

    /// Settings with the marker in every text that a user can write.
    fn marked() -> Settings {
        let marker = || MARKER.to_owned();
        let launch = Launch {
            arguments: vec![marker()],
            confirmed: true,
            extra: Extra::new(),
        };
        let mut rule = Rule::new(MARKER, MARKER, Target::app(MARKER));
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, &[MARKER])];
        rule.sources = vec![SourceMatch {
            app: MARKER.into(),
            label: Some(marker()),
            extra: Extra::new(),
        }];
        rule.script = Some(marker());
        rule.launch = launch.clone();
        rule.modes = vec![marker()];
        let mut runs = rule.clone();
        runs.id = "other".to_owned();
        runs.enabled = false;
        runs.target = Target::Automation(AutomationTarget {
            run: format!("/Users/{MARKER}/bin/{MARKER}"),
            arguments: vec![marker()],
            confirmed: true,
            extra: Extra::new(),
        });
        let mut settings = Settings {
            primary: Some(Target::profile(MARKER, MARKER)),
            alternative: Target::app(MARKER),
            rules: vec![rule, runs],
            modes: vec![Mode {
                id: marker(),
                name: marker(),
                primary: Some(Target::browser(MARKER)),
                ..Default::default()
            }],
            browsers: vec![Shown {
                target: Target::private(MARKER),
                shown: true,
                letter: None,
                launch,
                extra: Extra::new(),
            }],
            ..Settings::default()
        };
        settings
            .apps
            .insert(marker(), Use::Target(Target::app(MARKER)));
        settings.links.script = format!("url.host = '{MARKER}'");
        settings.links.expand_hosts = vec![marker()];
        settings.chosen.insert(marker());
        settings.extra.insert(marker(), marker().into());
        settings.picker.extra.insert(marker(), marker().into());
        settings
    }

    #[test]
    fn nothing_of_the_user_is_in_the_report() {
        let system = FakeSystem::with_browsers();
        let mut browsers = system.browsers().unwrap();
        browsers[0].name = MARKER.to_owned();
        browsers[0].path = format!("/Users/{MARKER}/Applications/x.app").into();
        browsers[0].profiles.push(profile(MARKER, MARKER));
        let mut own = browsers[0].clone();
        own.id = MARKER.into();
        own.entry = None;
        browsers.push(own);
        let layer = format!(
            r#"{{"Organization": "{MARKER}", "Rules": [{{"name": "{MARKER}",
                "matchers": [{{"type": "domain", "values": ["{MARKER}"]}}],
                "target": {{"type": "prompt"}}}}]}}"#
        );
        let managed = std::sync::Arc::new(Managed::parse(layer.as_bytes()).unwrap());
        let settings = managed.over(&marked());
        let finding = Finding::new(Check::Rules, Verdict::Failed, format!("“{MARKER}” is gone"));
        let trace = format!(
            "   0: std::panicking\n             at /rustc/x/lib.rs:1\n   1: viareto_core::route\n\
             \x20            at /Users/{MARKER}/viareto/crates/core/src/route.rs:7\n   2: other"
        );
        let crash = Crash::new(&format!("/Users/{MARKER}/x/lib.rs"), 7, &trace, 1);
        let report = Report::new(Facts {
            machine: &machine(),
            settings: &settings,
            is_shared: true,
            browsers: &browsers,
            default: None,
            at_login: None,
            findings: &[finding],
            crash: Some(&crash),
        });
        for text in [report.text(), serde_json::to_string(&report).unwrap()] {
            assert!(!text.contains(MARKER), "{text}");
            assert!(!text.contains("/Users/") && !text.contains("://"), "{text}");
        }
        let text = report.text();
        for line in [
            "Viareto ",
            "System: macOS 27.3, aarch64",
            "- primary: a profile",
            "- alternative: an app",
            "- links.script: set",
            "- links.expand_hosts: 1 in the list",
            "- rules: 3",
            "- rules switched off: 1",
            "- rules of an organization: 1",
            "- settings in a shared folder: 1",
            "- failed: rules",
            "- on: picker.badges",
            ", on 1970-01-01",
            "- lib.rs:7",
            "- viareto_core::route",
        ] {
            assert!(text.contains(line), "{line} is missing in\n{text}");
        }
    }

    #[test]
    fn a_day_is_written_as_people_write_it() {
        for (seconds, written) in [
            (0, "1970-01-01"),
            (951_782_399, "2000-02-28"),
            (951_782_400, "2000-02-29"),
            (951_868_800, "2000-03-01"),
            (1_798_329_600, "2026-12-27"),
            (1_798_761_599, "2026-12-31"),
            (1_798_761_600, "2027-01-01"),
            (4_107_542_400, "2100-03-01"),
        ] {
            assert_eq!(day(seconds * 1000), written);
        }
        // A damaged note must not bring the report down.
        assert!(!day(u64::MAX).is_empty());
    }

    #[test]
    fn a_crash_says_where_and_not_on_whose_computer() {
        for (file, place) in [
            ("crates/core/src/route.rs", "crates/core/src/route.rs:3"),
            (r"crates\core\src\route.rs", "crates/core/src/route.rs:3"),
            ("/Users/me/work/crates/core/src/route.rs", "route.rs:3"),
            (r"C:\Users\me\work\route.rs", "route.rs:3"),
            (
                "/home/me/.cargo/registry/src/index.crates.io-1949/objc2-0.6/src/lib.rs",
                "objc2-0.6/src/lib.rs:3",
            ),
        ] {
            assert_eq!(Crash::new(file, 3, "", 0).place, place);
        }
        let store = FakeStore::default();
        assert_eq!(Crash::read(&store), None);
        let crash = Crash::new("a.rs", 1, "   4: viareto::main\n", 5);
        assert_eq!(crash.calls, ["viareto::main"]);
        crash.write(&store).unwrap();
        assert_eq!(Crash::read(&store), Some(crash));
    }
}
