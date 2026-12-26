use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

use super::*;
use crate::event::{EventKind, Reason, Recorder};
use crate::feature::Platform;
use crate::link::Link;
use crate::ports::Utc;
use crate::ports::fake::FakeSystem;
use crate::request::{Channel, Confidence, Key, Keys, Request, SourceApp};
use crate::route::{Question, Report};
use crate::rules::{Matcher, MatcherKind, Rule, Rules};
use crate::target::OpenOptions;
use crate::waiting::List;

const LINK: &str = "https://a.example/";
const LINKS: [&str; 3] = [LINK, "https://b.example/", "https://c.example/"];

/// Firefox, Chrome with the profiles Home and Work, and Safari.
struct Bench {
    system: FakeSystem,
    settings: Settings,
    log: Recorder,
}

fn ids(names: &[&str]) -> Vec<AppId> {
    names.iter().map(|name| AppId::new(*name)).collect()
}

fn several(among: Vec<Target>, otherwise: Option<Target>) -> Several {
    Several {
        among,
        otherwise: otherwise.map(Box::new),
        ..Several::default()
    }
}

fn browsers(names: &[&str]) -> Vec<Target> {
    names.iter().map(|name| Target::browser(*name)).collect()
}

fn click(links: &[&str]) -> Request {
    let links = links.iter().map(|link| Link::parse(link).unwrap());
    Request::new(Channel::Click, links.collect())
}

impl Bench {
    fn new(primary: Target) -> Bench {
        Bench {
            system: FakeSystem::with_browsers(),
            settings: Settings {
                primary: Some(primary),
                ..Settings::default()
            },
            log: Recorder::default(),
        }
    }

    fn run(&self, names: &[&str]) {
        *self.system.running.borrow_mut() = Availability::Available(ids(names));
    }

    fn used(&self, names: &[&str]) {
        *self.system.last_used.borrow_mut() = Availability::Available(ids(names));
    }

    fn with<R>(&self, work: impl FnOnce(Router<'_>) -> R) -> R {
        let rules = Rules::compile(&self.settings.rules);
        let now = self.settings.in_force(UNIX_EPOCH, &Utc);
        work(Router {
            settings: &self.settings,
            now: &now,
            rules: &rules,
            ports: self.system.ports(),
            platform: Platform::Macos,
            listener: Some(&self.log),
        })
    }

    fn route(&self, request: &Request) -> Report {
        self.with(|router| router.route(request))
    }

    /// Where a click goes, and why it is this one.
    fn click(&self) -> (String, String) {
        let decision = self.with(|router| router.decide(&click(&[LINK])).remove(0));
        assert_eq!(decision.notices, [""; 0]);
        let picked = decision.picked.map(|picked| picked.to_string());
        (decision.destination.name(), picked.unwrap_or_default())
    }
}

fn told(place: &str, why: &str) -> (String, String) {
    (place.to_owned(), why.to_owned())
}

/// Every order of every part of these names.
fn orders<'a>(names: &[&'a str]) -> Vec<Vec<&'a str>> {
    let mut all = vec![Vec::new()];
    for (at, name) in names.iter().enumerate() {
        let mut others = names.to_vec();
        others.remove(at);
        all.extend(orders(&others).into_iter().map(|mut order| {
            order.insert(0, *name);
            order
        }));
    }
    all
}

#[test]
fn the_first_of_the_list_that_runs_gets_the_link() {
    let list = ["chrome", "safari", "firefox"];
    let names = [
        ("chrome", "Chrome"),
        ("safari", "Safari"),
        ("firefox", "Firefox"),
    ];
    let bench = Bench::new(Target::Running(several(
        browsers(&list),
        Some(Target::Prompt),
    )));
    // The order in which the system names them does not matter.
    let combinations = orders(&["firefox", "chrome", "safari"]);
    assert_eq!(combinations.len(), 16);
    for running in combinations {
        bench.run(&running);
        let expected = match names.iter().find(|(id, _)| running.contains(id)) {
            Some((_, name)) => told(name, "it was running"),
            None => told("the picker", Way::Running.none()),
        };
        assert_eq!(bench.click(), expected, "{running:?}");
    }
}

#[test]
fn the_browser_that_was_in_front_last_gets_the_link() {
    let names = |id: &str| match id {
        "chrome" => "Chrome",
        "safari" => "Safari",
        _ => "Firefox",
    };
    for list in [
        vec![],
        vec!["safari", "chrome"],
        vec!["chrome", "firefox", "safari"],
    ] {
        let otherwise = Some(Target::private("firefox"));
        let bench = Bench::new(Target::LastUsed(several(browsers(&list), otherwise)));
        for used in orders(&["firefox", "chrome", "safari"]) {
            bench.used(&used);
            // It does not have to run any more.
            let mut counted = used
                .iter()
                .filter(|id| list.is_empty() || list.contains(id));
            let expected = match counted.next() {
                Some(id) => told(names(id), "it was used last"),
                None => told("Firefox (private window)", Way::LastUsed.none()),
            };
            assert_eq!(bench.click(), expected, "{used:?} of {list:?}");
        }
    }
}

#[test]
fn a_fixed_profile_belongs_to_its_browser() {
    let work = Target::profile("chrome", "Profile 1");
    let list = vec![Target::browser("safari"), work];
    let mut bench = Bench::new(Target::Running(several(list.clone(), None)));
    bench.run(&["chrome"]);
    assert_eq!(bench.click(), told("Chrome (Work)", "it was running"));
    bench.settings.primary = Some(Target::LastUsed(several(list, None)));
    bench.used(&["chrome", "safari"]);
    assert_eq!(bench.click(), told("Chrome (Work)", "it was used last"));

    // Without a list nobody guesses the profile, and what is hidden does not
    // count. Chrome counts because of its profiles.
    let hidden = |id: &str| Target::browser(id);
    let all = bench.system.browsers.borrow().clone();
    choice::set_shown(&mut bench.settings, &all, &hidden("firefox"), false);
    choice::set_shown(&mut bench.settings, &all, &hidden("chrome"), false);
    bench.settings.primary = Some(Target::LastUsed(Several::default()));
    bench.used(&["firefox", "chrome", "safari"]);
    assert_eq!(bench.click(), told("Chrome", "it was used last"));
}

#[test]
fn a_short_list_asks_only_when_there_is_a_choice() {
    let work = Target::profile("chrome", "Profile 1");
    let list = vec![
        Target::browser("opera"),
        work.clone(),
        Target::private("firefox"),
        Target::profile("chrome", "Profile 9"),
    ];
    let otherwise = Some(Target::browser("firefox"));
    let mut bench = Bench::new(Target::Shortlist(several(list, otherwise)));
    let two = "2 of its list are on this computer";
    assert_eq!(bench.click(), told("the picker", two));
    let question = bench.route(&click(&[LINK])).question.unwrap();
    let offered: Vec<&str> = question.decisions[0]
        .among
        .iter()
        .map(|choice| choice.name.as_str())
        .collect();
    // In the order of the list, also what the picker hides otherwise.
    assert_eq!(offered, ["Chrome (Work)", "Firefox (private window)"]);

    let list = vec![Target::browser("opera"), work];
    let otherwise = Some(Target::browser("firefox"));
    bench.settings.primary = Some(Target::Shortlist(several(list, otherwise)));
    let only = "no other of its list is on this computer";
    assert_eq!(bench.click(), told("Chrome (Work)", only));

    let list = vec![Target::browser("opera")];
    let otherwise = Some(Target::browser("firefox"));
    bench.settings.primary = Some(Target::Shortlist(several(list, otherwise)));
    assert_eq!(bench.click(), told("Firefox", Way::Shortlist.none()));
}

#[test]
fn the_picker_has_the_short_list_of_its_links() {
    let mut bench = Bench::new(Target::Prompt);
    let list = vec![Target::browser("safari"), Target::private("firefox")];
    let list = Target::Shortlist(several(list, None));
    let mut rule = Rule::new("rule", "Rule", list);
    rule.matchers = vec![Matcher::new(
        MatcherKind::Domain,
        &["a.example", "b.example"],
    )];
    bench.settings.rules.push(rule);
    let mut waiting = List::default();
    let question: Question = bench.route(&click(&LINKS)).question.unwrap();
    waiting.add(question, SystemTime::UNIX_EPOCH);
    let names = |list: &List, count: u64| -> Vec<String> {
        let question = list.select(|link| link.id <= count);
        let names = question.choices.into_iter().map(|choice| choice.name);
        names.collect()
    };
    let short = ["Safari", "Firefox (private window)"];
    let all = [
        "Firefox",
        "Chrome",
        "Chrome (Home)",
        "Chrome (Work)",
        "Safari",
    ];
    assert_eq!(names(&waiting, 1), short);
    assert_eq!(names(&waiting, 2), short);
    // Links with different lists share one question, so nothing is missing.
    let together: Vec<&str> = all
        .into_iter()
        .chain(["Firefox (private window)"])
        .collect();
    assert_eq!(names(&waiting, 3), together);
    let everything: Vec<String> = waiting.choices().into_iter().map(|c| c.name).collect();
    assert_eq!(everything, together);
    waiting.take(|link| link.id < 3);
    assert_eq!(names(&waiting, 3), all);
}

#[test]
fn a_link_does_not_go_back_to_the_browser_that_sent_it() {
    let bench = Bench::new(Target::LastUsed(several(
        browsers(&["chrome", "safari"]),
        Some(Target::browser("firefox")),
    )));
    bench.used(&["chrome", "safari"]);
    let mut request = click(&[LINK]);
    request.source = Source::Known(SourceApp {
        id: "chrome".into(),
        name: "Chrome".to_owned(),
        confidence: Confidence::Certain,
    });
    let decision = bench.with(|router| router.decide(&request).remove(0));
    assert_eq!(decision.destination.name(), "Safari");
    bench.used(&["chrome"]);
    let decision = bench.with(|router| router.decide(&request).remove(0));
    assert_eq!(decision.destination.name(), "Firefox");
}

#[test]
fn the_case_that_none_applies_needs_no_answer_of_the_user() {
    let mut bench = Bench::new(Target::browser("safari"));
    let running = |otherwise| Target::Running(several(browsers(&["chrome"]), otherwise));
    let why = Way::Running.none();
    // A rule falls back to the primary browser.
    let mut rule = Rule::new("rule", "Rule", running(None));
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["a.example"])];
    bench.settings.rules.push(rule);
    assert_eq!(bench.click(), told("Safari", why));
    bench.settings.rules[0].target = running(Some(Target::Prompt));
    assert_eq!(bench.click(), told("the picker", why));
    assert_eq!(
        bench.route(&click(&[LINK])).question.unwrap().decisions[0].among,
        []
    );
    bench.settings.rules.clear();
    // The primary browser has nothing behind it but the first one.
    bench.settings.primary = Some(running(None));
    assert_eq!(bench.click(), told("Firefox", why));

    // Something that cannot stand in is a fault of the settings.
    let automation = json!({ "type": "automation", "run": "Save", "confirmed": true });
    let automation: Target = serde_json::from_value(automation).unwrap();
    for (otherwise, error) in [
        (
            Target::browser("opera"),
            "opera cannot be used: it is not installed",
        ),
        (automation, "Save cannot stand in for it"),
        (running(None), "the running browser cannot stand in for it"),
    ] {
        bench.settings.primary = Some(running(Some(otherwise)));
        let decision = bench.with(|router| router.decide(&click(&[LINK])).remove(0));
        assert_eq!(decision.destination.name(), "Firefox");
        let because = format!("{why}, and {error}");
        let notice = format!(
            "the running browser cannot be used: {because}. The link opens in Firefox instead."
        );
        assert_eq!(decision.notices, [notice]);
    }
    assert!(bench.system.automations.borrow().is_empty());
}

#[test]
fn a_system_that_does_not_tell_is_no_guess() {
    let otherwise = Some(Target::browser("safari"));
    let list = browsers(&["chrome"]);
    let mut bench = Bench::new(Target::LastUsed(several(list.clone(), otherwise.clone())));
    let why = "this desktop does not tell which window is in front";
    *bench.system.last_used.borrow_mut() = Availability::unavailable(why);
    assert_eq!(bench.click(), told("Safari", why));
    bench.settings.primary = Some(Target::Running(several(list, otherwise)));
    *bench.system.running.borrow_mut() = Availability::unavailable(why);
    assert_eq!(bench.click(), told("Safari", why));
}

#[test]
fn it_works_for_the_alternative_browser_and_says_why() {
    let mut bench = Bench::new(Target::browser("firefox"));
    bench.settings.alternative = Target::Running(several(browsers(&["chrome"]), None));
    bench.run(&["chrome"]);
    let mut request = click(&[LINK]);
    request.keys = Availability::Available([Key::Fn].into_iter().collect::<Keys>());
    let report = bench.route(&request);
    assert_eq!(report.opened[0].name, "Chrome");
    assert_eq!(report.opened[0].picked, Some(Picked::Running));
    let events = bench.log.take();
    let picked = events
        .iter()
        .find(|event| matches!(event.kind, EventKind::Picked { .. }));
    let picked = serde_json::to_value(&picked.unwrap().kind).unwrap();
    let expected = json!({
        "event": "picked",
        "from": "the running browser",
        "name": "Chrome",
        "why": "running",
    });
    assert_eq!(picked, expected);
    let decision = bench.with(|router| router.decide(&request).remove(0));
    assert_eq!(decision.because(), "fn is held, and it was running");

    // The choice in the picker has its own reason.
    bench.settings.alternative = Target::Shortlist(several(browsers(&["chrome", "safari"]), None));
    let question = bench.route(&request).question.unwrap();
    let chosen = Target::browser("safari");
    let options = OpenOptions::default();
    let report = bench.with(|router| router.answer(question, &chosen, options));
    assert_eq!(report.opened[0].name, "Safari");
    assert_eq!(report.opened[0].by, Reason::Chosen);
    assert_eq!(report.opened[0].picked, None);
}

#[test]
fn a_browser_that_does_not_start_is_replaced_once() {
    let bench = Bench::new(Target::Running(several(browsers(&["chrome"]), None)));
    bench.run(&["chrome"]);
    bench.system.broken.borrow_mut().push(AppId::new("chrome"));
    let report = bench.route(&click(&[LINK]));
    assert_eq!(report.opened.len(), 1);
    assert_eq!(report.opened[0].name, "Firefox");
    assert_eq!(report.opened[0].picked, None);
}

#[test]
fn a_locked_screen_skips_the_short_list() {
    let mut bench = Bench::new(Target::Shortlist(several(
        browsers(&["chrome", "safari"]),
        None,
    )));
    bench.settings.picker.skip_when_locked = true;
    *bench.system.locked.borrow_mut() = Availability::Available(true);
    assert_eq!(bench.click(), told("Firefox", ""));
}

#[test]
fn the_settings_say_what_cannot_work() {
    let all = FakeSystem::with_browsers().browsers.borrow().clone();
    let look = |target: &Target| usable(target, &all, |_| None);
    let running = |among: &[&str], otherwise: Option<Target>| {
        Target::Running(several(browsers(among), otherwise))
    };
    assert_eq!(look(&running(&[], None)), Ok(None));
    assert_eq!(look(&running(&["opera", "chrome"], None)), Ok(None));
    assert_eq!(look(&Target::browser("chrome")), Ok(None));
    assert_eq!(
        look(&running(&["opera"], None)),
        Err("none of its browsers is on this computer".to_owned())
    );
    assert_eq!(
        look(&Target::Shortlist(Several::default())),
        Err("it has no browser".to_owned())
    );
    let notice = look(&running(&["chrome"], Some(Target::browser("opera"))));
    let expected = "For the case that none of its browsers was running: opera cannot be used: it \
                    is not installed.";
    assert_eq!(notice, Ok(Some(expected.to_owned())));
}

#[test]
fn the_file_keeps_what_it_does_not_know() {
    let stored = json!({
        "type": "last-used",
        "among": [
            { "type": "browser", "browser": "chrome", "profile": "Default", "new": 1 },
            { "type": "something-new" },
        ],
        "otherwise": { "type": "prompt" },
        "later": true,
    });
    let target: Target = serde_json::from_value(stored.clone()).unwrap();
    let (way, list) = target.several().unwrap();
    assert_eq!((way, list.among.len()), (Way::LastUsed, 2));
    assert_eq!(serde_json::to_value(&target).unwrap(), stored);
    assert!(target.is_same(&target.clone()));
    let short = Target::LastUsed(several(vec![Target::profile("chrome", "Default")], None));
    assert!(!target.is_same(&short) && !short.is_same(&target));
    assert_eq!(
        serde_json::to_value(Target::Running(Several::default())).unwrap(),
        json!({ "type": "running" })
    );
}
