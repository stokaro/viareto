use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, UNIX_EPOCH};

use serde_json::json;

use super::*;
use crate::event::{Event, Recorder};
use crate::held::{Held, Verdict};
use crate::modes::Mode;
use crate::ports::fake::{FakeSystem, Launched, app, container, profile, slack};
use crate::ports::{ScriptError, ScriptInput, ScriptOutput, Utc};
use crate::request::{Channel, Confidence, Key, Keys, SourceApp};
use crate::rules::{Matcher, MatcherKind};
use crate::settings::Shown;
use crate::target::{Launch, ProfilesUnknown};

/// A machine with settings, for one test.
struct Bench {
    system: FakeSystem,
    settings: Settings,
    log: Recorder,
}

impl Bench {
    fn new() -> Bench {
        Bench {
            system: FakeSystem::with_browsers(),
            settings: Settings {
                primary: Some(Target::browser("firefox")),
                ..Settings::default()
            },
            log: Recorder::default(),
        }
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

    fn decide(&self, link: &str) -> Decision {
        self.with(|router| router.decide(&click(&[link])).remove(0))
    }

    fn rule(&mut self, name: &str, domain: &str, target: Target) -> &mut Rule {
        let mut rule = Rule::new(name, name, target);
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, &[domain])];
        self.settings.rules.push(rule);
        self.settings.rules.last_mut().unwrap()
    }

    /// The names of the events since the last call.
    fn events(&self) -> Vec<String> {
        self.log
            .take()
            .iter()
            .map(|event| {
                let value = serde_json::to_value(event).unwrap();
                match value["stage"].as_str() {
                    Some(stage) => format!("{} {stage}", value["event"].as_str().unwrap()),
                    None => value["event"].as_str().unwrap().to_owned(),
                }
            })
            .collect()
    }
}

fn click(links: &[&str]) -> Request {
    let links = links
        .iter()
        .map(|link| Link::parse(link).unwrap())
        .collect();
    Request::new(Channel::Click, links)
}

fn from(mut request: Request, app: &str, confidence: Confidence) -> Request {
    request.source = Source::Known(SourceApp {
        id: app.into(),
        name: app.to_owned(),
        confidence,
    });
    request
}

fn opened(place: &str, links: &[&str]) -> (String, Vec<String>) {
    (
        place.to_owned(),
        links.iter().map(|&link| link.to_owned()).collect(),
    )
}

/// An engine that appends the script's text to the path.
fn appending(input: ScriptInput<'_>) -> ScriptOutput {
    ScriptOutput {
        link: Ok(format!("{}{}", input.link, input.script)),
        console: vec![format!("ran {}", input.script)],
    }
}

#[test]
fn every_stage_runs_in_the_documented_order() {
    let mut bench = Bench::new();
    bench.system.script_engine(appending);
    bench
        .system
        .redirect("https://bit.ly/a", "http://example.com/?utm_source=x");
    bench.settings.links.run_script = true;
    bench.settings.links.script = "global".to_owned();
    bench.settings.links.https = true;
    let wrapped = "https://www.google.com/url?q=https%3A%2F%2Fbit.ly%2Fa";

    // No rule: the link is upgraded at the end.
    let report = bench.route(&click(&[wrapped]));
    assert_eq!(report.opened[0].link.as_str(), "https://example.com/global");
    assert_eq!(
        bench.events(),
        [
            "received",
            "changed unwrap",
            "changed expand",
            "changed clean",
            "console script",
            "changed script",
            "changed https",
            "decided",
            "opened",
        ]
    );

    // The rule sees what the global script wrote. Its own script runs after
    // it, and the link stays http because a rule handled it.
    let rule = bench.rule("work", "example.com", Target::browser("chrome"));
    rule.matchers = vec![Matcher::new(MatcherKind::Prefix, &["example.com/global"])];
    rule.script = Some("-rule".to_owned());
    let report = bench.route(&click(&[wrapped]));
    assert_eq!(
        report.opened[0].link.as_str(),
        "http://example.com/global-rule"
    );
    assert_eq!(
        bench.events(),
        [
            "received",
            "changed unwrap",
            "changed expand",
            "changed clean",
            "console script",
            "changed script",
            "rule-matched",
            "console rule-script",
            "changed rule-script",
            "decided",
            "opened",
        ]
    );
}

#[test]
fn a_change_reports_the_link_before_and_after() {
    let bench = Bench::new();
    bench.decide("https://example.com/?utm_source=x");
    let events = bench.log.take();
    assert_eq!(
        events[1].kind,
        EventKind::Changed {
            stage: Stage::Clean,
            before: Link::parse("https://example.com/?utm_source=x").unwrap(),
            after: Link::parse("https://example.com/").unwrap(),
            how: "utm_source".to_owned(),
        }
    );
}

#[test]
fn a_link_nothing_applies_to_arrives_as_it_was_written() {
    let bench = Bench::new();
    let link = "HTTPS://Example.com/a b?q=\"$(x)\"&-flag#%7e";
    bench.route(&click(&[link]));
    assert_eq!(bench.system.opened(), [opened("Firefox", &[link])]);
    assert_eq!(bench.events(), ["received", "decided", "opened"]);
}

#[test]
fn several_links_have_a_decision_each_in_their_order() {
    let mut bench = Bench::new();
    bench.rule("chrome", "b.example", Target::browser("chrome"));
    let links = [
        "https://a.example/",
        "https://b.example/",
        "https://c.example/",
    ];
    let decisions = bench.with(|router| router.decide(&click(&links)));
    let decided: Vec<(usize, &str)> = decisions
        .iter()
        .map(|decision| (decision.index, decision.link.as_str()))
        .collect();
    assert_eq!(decided, [(0, links[0]), (1, links[1]), (2, links[2])]);

    bench.route(&click(&links));
    assert_eq!(
        bench.system.opened(),
        [
            opened("Firefox", &[links[0], links[2]]),
            opened("Chrome", &[links[1]]),
        ]
    );
}

#[test]
fn a_failing_stage_is_skipped_and_the_link_goes_on() {
    let mut bench = Bench::new();
    bench.settings.links.run_script = true;
    bench.settings.links.script = "x".to_owned();
    type Engine = fn(ScriptInput<'_>) -> ScriptOutput;
    let engines: [Engine; 4] = [
        |_| ScriptOutput::failed(ScriptError::Threw("boom".to_owned())),
        |_| ScriptOutput::failed(ScriptError::TimedOut),
        |_| ScriptOutput::failed(ScriptError::Unavailable),
        |_| ScriptOutput {
            link: Ok("not a link".to_owned()),
            console: Vec::new(),
        },
    ];
    for engine in engines {
        bench.system.script_engine(engine);
        let decision = bench.decide("https://bit.ly/a?utm_source=x");
        assert_eq!(decision.link.as_str(), "https://bit.ly/a");
        assert_eq!(
            bench.events(),
            [
                "received",
                "stage-failed expand",
                "changed clean",
                "stage-failed script",
                "decided"
            ]
        );
    }
}

#[test]
fn a_script_that_returns_late_does_not_count() {
    let mut bench = Bench::new();
    bench.settings.links.run_script = true;
    bench.settings.links.script = "x".to_owned();
    bench.system.script_engine(appending);
    bench.system.tick.set(Duration::from_millis(501));
    let decision = bench.decide("https://example.com/");
    assert_eq!(decision.link.as_str(), "https://example.com/");
    assert!(bench.events().contains(&"stage-failed script".to_owned()));
}

#[test]
fn switched_off_stages_do_not_run() {
    let mut bench = Bench::new();
    bench.settings.links.unwrap = false;
    bench.settings.links.expand = false;
    bench.settings.links.clean = false;
    for link in [
        "https://bit.ly/a",
        "https://www.google.com/url?q=https%3A%2F%2Fexample.com",
        "http://example.com/?utm_source=x",
    ] {
        assert_eq!(bench.decide(link).link.as_str(), link);
    }
    assert!(bench.system.asked.borrow().is_empty());
}

#[test]
fn unwrapping_needs_no_network() {
    let bench = Bench::new();
    let decision = bench.decide("https://www.google.com/url?q=https%3A%2F%2Fexample.com%2F");
    assert_eq!(decision.link.as_str(), "https://example.com/");
    assert!(bench.system.asked.borrow().is_empty());
}

#[test]
fn a_protected_link_can_open_as_it_arrived() {
    let mut bench = Bench::new();
    bench.settings.links.open_protected = true;
    bench.rule("work", "example.com", Target::browser("chrome"));
    let wrapped =
        "https://eur01.safelinks.protection.outlook.com/?url=https%3A%2F%2Fexample.com%2F";
    let decision = bench.decide(wrapped);
    assert_eq!(decision.link.as_str(), wrapped);
    assert_eq!(decision.destination.name(), "Chrome");
    assert!(bench.events().contains(&"kept-protected".to_owned()));

    // Links that were not wrapped are cleaned as usual.
    let decision = bench.decide("https://example.com/?utm_source=x");
    assert_eq!(decision.link.as_str(), "https://example.com/");
}

#[test]
fn file_links_are_routed_and_never_changed() {
    let mut bench = Bench::new();
    bench.settings.links.https = true;
    let rule = bench.rule("files", "x", Target::browser("safari"));
    rule.matchers = vec![Matcher::new(MatcherKind::Prefix, &["/Users/me/Reports/"])];
    let link = "file:///Users/me/Reports/a%20b.html?utm_source=x";
    let decision = bench.decide(link);
    assert_eq!(decision.link.as_str(), link);
    assert_eq!(decision.destination.name(), "Safari");
}

#[test]
fn the_first_matching_rule_wins_and_carries_its_options() {
    let mut bench = Bench::new();
    let late = bench.rule("late", "example.com", Target::browser("safari"));
    late.position = Position::AfterApps;
    let first = bench.rule(
        "first",
        "example.com",
        Target::profile("chrome", "Profile 1"),
    );
    first.new_window = true;
    first.background = true;
    bench.rule("second", "example.com", Target::Prompt);
    let decision = bench.decide("https://example.com/");
    assert_eq!(decision.destination.name(), "Chrome (Work)");
    assert_eq!(
        decision.reason,
        Reason::Rule {
            id: "first".to_owned(),
            name: "first".to_owned()
        }
    );
    // The fake Chrome opens no link in the background.
    assert!(decision.options.new_window && !decision.options.background);
    assert!(bench.events().contains(&"option-dropped".to_owned()));
}

#[test]
fn the_held_key_chooses_the_alternative_over_every_rule() {
    let mut bench = Bench::new();
    bench.rule("work", "example.com", Target::browser("chrome"));
    let mut request = click(&["https://example.com/"]);
    request.keys = Availability::Available(Keys::NONE.with(Key::Fn));
    let decide = |bench: &Bench, request: &Request| {
        bench.with(|router| router.decide(request).remove(0).destination)
    };
    assert_eq!(decide(&bench, &request), Destination::Prompt);

    bench.settings.alternative = Target::browser("safari");
    assert_eq!(decide(&bench, &request).name(), "Safari");

    bench.settings.alternative_key = Some(Key::Alt);
    assert_eq!(decide(&bench, &request).name(), "Chrome");
}

#[test]
fn a_rule_can_depend_on_the_other_held_keys() {
    let mut bench = Bench::new();
    bench.rule("work", "example.com", Target::browser("chrome"));
    bench.settings.rules[0]
        .matchers
        .push(Matcher::new(MatcherKind::Keys, &["shift", "fn"]));
    let name = |bench: &Bench, keys: Keys| {
        let mut request = click(&["https://example.com/"]);
        request.keys = Availability::Available(keys);
        bench.with(|router| router.decide(&request).remove(0).destination.name())
    };
    let shift = Keys::NONE.with(Key::Shift);
    assert_eq!(name(&bench, shift), "Chrome");
    assert_eq!(name(&bench, shift.with(Key::Alt)), "Firefox");
    assert_eq!(name(&bench, Keys::NONE), "Firefox");
    // The key for the alternative browser comes before every rule.
    bench.settings.alternative = Target::browser("safari");
    assert_eq!(name(&bench, Keys::NONE.with(Key::Fn)), "Safari");
}

#[test]
fn the_title_of_the_window_is_read_once_and_only_for_a_rule() {
    let mut bench = Bench::new();
    bench.rule("work", "example.com", Target::browser("chrome"));
    let links = ["https://example.com/", "https://other.example/"];
    let names = |bench: &Bench| -> Vec<String> {
        let decisions = bench.with(|router| router.decide(&click(&links)));
        decisions.iter().map(|one| one.destination.name()).collect()
    };
    assert_eq!(names(&bench), ["Chrome", "Firefox"]);
    assert_eq!(bench.system.titles_read.get(), 0);

    let title = Matcher::new(MatcherKind::WindowTitle, &["acme"]);
    bench.settings.rules[0].matchers = vec![title];
    *bench.system.title.borrow_mut() = Availability::Available("Team Acme".to_owned());
    assert_eq!(names(&bench), ["Chrome", "Chrome"]);
    assert_eq!(bench.system.titles_read.get(), 1);
    // The log has the reason, and never the title.
    *bench.system.title.borrow_mut() = Availability::unavailable("nobody allowed it");
    bench.log.take();
    assert_eq!(names(&bench), ["Firefox", "Firefox"]);
    let events = bench.log.take();
    let why = |event: &Event| match &event.kind {
        EventKind::OptionDropped { why, .. } => Some(why.clone()),
        _ => None,
    };
    let why: Vec<String> = events.iter().filter_map(why).collect();
    assert_eq!(why, ["nobody allowed it"]);
}

#[test]
fn the_held_key_means_the_opposite_for_the_extension() {
    let mut bench = Bench::new();
    bench.rule("work", "example.com", Target::browser("chrome"));
    bench.settings.alternative = Target::browser("safari");
    let held = Availability::Available(Keys::NONE.with(Key::Fn));
    let free = Availability::Available(Keys::NONE);
    let unknown = Availability::unavailable("the compositor does not tell");
    for (always, keys, asks) in [
        (false, &free, false),
        (false, &held, true),
        (false, &unknown, false),
        (true, &free, true),
        (true, &held, false),
        (true, &unknown, true),
    ] {
        bench.settings.picker.for_extension = always;
        let mut request = click(&["https://example.com/"]);
        request.channel = Channel::Extension;
        request.keys = keys.clone();
        let decision = bench.with(|router| router.decide(&request).remove(0));
        let context = format!("{always} {keys:?}");
        if asks {
            assert_eq!(decision.destination, Destination::Prompt, "{context}");
            assert_eq!(decision.reason, Reason::Extension, "{context}");
        } else {
            assert_eq!(decision.destination.name(), "Chrome", "{context}");
        }
        // Another link is not concerned.
        request.channel = Channel::Click;
        let decision = bench.with(|router| router.decide(&request).remove(0));
        assert_ne!(decision.destination, Destination::Prompt, "{context}");
    }
}

#[test]
fn a_system_that_cannot_read_keys_says_so() {
    let bench = Bench::new();
    let mut request = click(&["https://example.com/"]);
    request.keys = Availability::unavailable("the compositor does not tell");
    bench.route(&request);
    let events = bench.log.take();
    assert!(events.iter().any(|event| matches!(
        &event.kind,
        EventKind::OptionDropped { option: "alternative browser", why } if why.contains("compositor")
    )));
    assert_eq!(bench.system.opened().len(), 1);
}

#[test]
fn a_target_that_does_not_start_falls_back_once() {
    let mut bench = Bench::new();
    bench.rule("work", "example.com", Target::browser("chrome"));
    bench.system.broken.borrow_mut().push("chrome".into());
    let report = bench.route(&click(&["https://example.com/a", "https://example.com/b"]));
    assert_eq!(
        bench.system.opened(),
        [opened(
            "Firefox",
            &["https://example.com/a", "https://example.com/b"]
        )]
    );
    assert_eq!(report.notices.len(), 1);
    assert!(report.notices[0].contains("Chrome cannot be used: it does not start"));

    // The primary browser fails too: one message, and nothing is repeated.
    bench.system.broken.borrow_mut().push("firefox".into());
    bench.system.launched.borrow_mut().clear();
    bench.log.take();
    let report = bench.route(&click(&["https://example.com/a"]));
    assert!(bench.system.opened().is_empty() && report.opened.is_empty());
    assert_eq!(report.notices.len(), 2);
    assert!(report.notices[1].contains("https://example.com/a did not open"));
    assert_eq!(
        bench.events(),
        [
            "received",
            "rule-matched",
            "decided",
            "target-failed",
            "decided",
            "target-failed",
            "not-opened"
        ]
    );
}

#[test]
fn links_that_opened_before_a_failure_do_not_open_again() {
    let mut bench = Bench::new();
    bench.rule("work", "example.com", Target::browser("chrome"));
    bench
        .system
        .breaks_after
        .borrow_mut()
        .push(("chrome".into(), 1));
    let report = bench.route(&click(&["https://example.com/a", "https://example.com/b"]));
    assert_eq!(
        bench.system.opened(),
        [
            opened("Chrome", &["https://example.com/a"]),
            opened("Firefox", &["https://example.com/b"]),
        ]
    );
    assert_eq!(report.opened.len(), 2);
    assert_eq!(report.notices.len(), 1);
}

#[test]
fn a_primary_browser_that_fails_gives_way_to_the_first_other_one() {
    let mut bench = Bench::new();
    bench.system.broken.borrow_mut().push("firefox".into());
    bench.route(&click(&["https://example.com/"]));
    assert_eq!(bench.system.opened()[0].0, "Chrome");

    bench.settings.primary = Some(Target::browser("gone"));
    bench.system.broken.borrow_mut().clear();
    let decision = bench.decide("https://example.com/");
    assert_eq!(decision.destination.name(), "Firefox");
    assert!(matches!(decision.reason, Reason::Fallback { ref from, .. } if from == "gone"));
}

#[test]
fn a_rule_with_a_missing_destination_falls_back_and_names_itself() {
    let mut bench = Bench::new();
    bench.rule("work", "example.com", Target::browser("gone"));
    bench
        .system
        .apps
        .borrow_mut()
        .push(app("viareto", "Viareto"));
    for (target, why) in [
        (Target::browser("gone"), "not installed"),
        // It would send the link back for ever.
        (Target::app("viareto"), "link router"),
        (Target::private("safari"), "private window"),
        (Target::app("gone"), "not installed"),
        (Target::Unknown(json!({ "type": "x" })), "does not know"),
        (
            serde_json::from_value(json!({ "type": "automation", "run": "Save" })).unwrap(),
            "not confirmed",
        ),
        (automation(" "), "no name"),
    ] {
        bench.settings.rules[0].target = target;
        let decision = bench.decide("https://example.com/");
        assert_eq!(decision.destination.name(), "Firefox");
        assert!(decision.notices[0].contains(why), "{:?}", decision.notices);
        assert_eq!(
            bench.events(),
            ["received", "rule-matched", "target-failed", "decided"]
        );
    }
}

fn automation(name: &str) -> Target {
    let stored = json!({ "type": "automation", "run": name, "confirmed": true });
    serde_json::from_value(stored).unwrap()
}

#[test]
fn an_automation_gets_what_is_known_about_the_click() {
    let mut bench = Bench::new();
    bench.settings.links.clean = true;
    bench.rule("later", "example.com", automation("Save"));
    bench.settings.rules[0].background = true;
    let mut request = from(
        click(&[
            "https://example.com/a?utm_source=x",
            "https://example.com/b",
        ]),
        "chat",
        Confidence::Likely,
    );
    request.keys = Availability::Available(Keys::NONE.with(Key::Meta));
    let report = bench.route(&request);
    assert!(report.notices.is_empty() && bench.system.opened().is_empty());
    assert_eq!(report.opened.len(), 2);

    let ran = bench.system.automations.take();
    // Each link has a run of its own.
    assert_eq!(ran.len(), 2);
    let (name, context) = &ran[0];
    assert_eq!(name, "Save");
    assert_eq!(context.link.as_str(), "https://example.com/a");
    assert_eq!(
        context.arrived.as_str(),
        "https://example.com/a?utm_source=x"
    );
    assert_eq!(context.channel, Channel::Click);
    assert_eq!(context.source, request.source.app().cloned());
    assert_eq!(context.keys, Some(vec![Key::Meta]));
    assert_eq!(context.rule.as_ref().unwrap().name, "later");
    assert!(context.background);
    assert_eq!(ran[1].1.link.as_str(), "https://example.com/b");
    assert!(bench.events().contains(&"ran".to_owned()));

    // Nobody knows the app and the keys.
    let mut request = click(&["https://example.com/"]);
    request.keys = Availability::unavailable("Wayland");
    bench.route(&request);
    let ran = bench.system.automations.take();
    assert_eq!((&ran[0].1.source, &ran[0].1.keys), (&None, &None));
}

#[test]
fn a_rule_can_keep_a_link_closed() {
    let mut bench = Bench::new();
    bench.settings.links.clean = true;
    let rule = bench.rule("no ads", "ads.example", Target::Nothing);
    (rule.background, rule.app_window) = (true, true);
    let report = bench.route(&click(&[
        "https://ads.example/?utm_source=x",
        "https://example.com/",
        "https://ads.example/2",
    ]));
    // Nothing opens in another place either.
    assert_eq!(
        bench.system.opened(),
        [opened("Firefox", &["https://example.com/"])]
    );
    assert!(report.lost.is_empty() && report.question.is_none());
    assert!(report.notices.is_empty());
    let closed: Vec<_> = report.closed.iter().map(|it| it.link.as_str()).collect();
    assert_eq!(closed, ["https://ads.example/", "https://ads.example/2"]);
    assert_eq!(
        report.closed[0].arrived.as_str(),
        "https://ads.example/?utm_source=x"
    );
    assert_eq!(report.closed[0].deed, Deed::Dropped);
    assert!(matches!(&report.closed[0].by, Reason::Rule { name, .. } if name == "no ads"));
    let events = bench.events();
    assert_eq!(events.iter().filter(|it| *it == "dropped").count(), 2);
    assert!(!events.contains(&"option-dropped".to_owned()));

    // A key that asks for something else counts more than the rule.
    let mut request = click(&["https://ads.example/"]);
    request.force.target = Some(Target::browser("chrome"));
    assert!(bench.route(&request).closed.is_empty());
}

#[test]
fn a_rule_can_copy_links_in_place_of_opening_them() {
    let mut bench = Bench::new();
    bench.settings.links.clean = true;
    bench.rule("calls", "call.example", Target::Copy);
    let links = [
        "https://call.example/1?utm_source=x",
        "https://call.example/2",
    ];
    let report = bench.route(&click(&links));
    assert!(bench.system.opened().is_empty());
    assert_eq!(
        bench.system.clipboard.borrow().as_deref(),
        Some("https://call.example/1\nhttps://call.example/2")
    );
    assert_eq!(report.closed.len(), 2);
    assert_eq!(report.closed[1].deed, Deed::Copied);
    assert!(bench.events().contains(&"copied".to_owned()));

    // A link that nobody could copy is not gone.
    bench.system.clipboard_shut.set(Some("it is locked"));
    let report = bench.route(&click(&links[1..]));
    assert_eq!(bench.system.opened(), [opened("Firefox", &links[1..])]);
    assert!(report.closed.is_empty());
    assert_eq!(
        report.notices,
        ["the clipboard cannot be used: it is locked. The link opens in Firefox instead."]
    );
}

#[test]
fn only_a_rule_keeps_a_link_from_opening() {
    for target in [Target::Nothing, Target::Copy] {
        let mut bench = Bench::new();
        bench.settings.primary = Some(target.clone());
        let report = bench.route(&click(&["https://example.com/"]));
        assert_eq!(bench.system.opened().len(), 1, "{target:?}");
        assert!(report.closed.is_empty());
        assert!(report.notices[0].contains("only a rule can do that"));

        let bench = Bench::new();
        let mut request = click(&["https://example.com/"]);
        request.force.target = Some(target);
        assert!(bench.route(&request).closed.is_empty());
        assert_eq!(bench.system.opened().len(), 1);
    }
}

#[test]
fn a_page_keeps_its_tab_when_a_rule_keeps_the_link_closed() {
    let mut bench = Bench::new();
    bench.rule("no ads", "ads.example", Target::Nothing);
    let (say, answer) = std::sync::mpsc::channel();
    let mut request = click(&["https://ads.example/"]);
    request.held = Some(Held::new("firefox".into(), None, None, move |verdict| {
        say.send(verdict).unwrap();
    }));
    bench.route(&request);
    drop(request);
    assert_eq!(answer.recv(), Ok(Verdict::Leave));
}

#[test]
fn a_rule_gives_the_browser_arguments_and_an_app_window() {
    let mut bench = Bench::new();
    let list = |arguments: &[&str]| Launch {
        arguments: arguments.iter().map(|&it| it.to_owned()).collect(),
        confirmed: true,
        extra: Default::default(),
    };
    let rule = bench.rule("app", "app.example", Target::browser("chrome"));
    rule.app_window = true;
    rule.launch = list(&["--mute-audio"]);
    bench.settings.browsers = vec![Shown {
        target: Target::browser("chrome"),
        shown: true,
        letter: None,
        launch: list(&["--start-maximized"]),
        extra: Default::default(),
    }];
    let options = |bench: &Bench| {
        let launched = bench.system.launched.take();
        let options = launched.into_iter().map(|launched| launched.options);
        options
            .map(|options| (options.app_window, options.arguments))
            .collect::<Vec<_>>()
    };
    bench.route(&click(&["https://app.example/"]));
    // Those of the browser come first, so the rule has the last word.
    let both = ["--start-maximized", "--mute-audio"].map(str::to_owned);
    assert_eq!(options(&bench), [(true, both.to_vec())]);

    // A click with another place in mind has only those of that place.
    let mut request = click(&["https://app.example/"]);
    request.force.target = Some(Target::browser("chrome"));
    bench.route(&request);
    assert_eq!(options(&bench), [(false, vec![both[0].clone()])]);

    // A start without a link has them too.
    let chrome = bench.system.browsers.borrow()[1].clone();
    let place = Place::Browser {
        browser: chrome,
        profile: None,
    };
    bench.with(|router| router.start_in(place)).unwrap();
    assert_eq!(options(&bench), [(false, vec![both[0].clone()])]);

    // Nothing from a file counts before the user has seen it.
    bench.settings.distrust();
    bench.events();
    bench.route(&click(&["https://app.example/"]));
    assert_eq!(options(&bench), [(true, Vec::new())]);
    assert!(bench.events().contains(&"option-dropped".to_owned()));
}

#[test]
fn a_place_without_arguments_does_not_get_any() {
    let mut bench = Bench::new();
    let rule = bench.rule("app", "app.example", Target::browser("safari"));
    rule.app_window = true;
    rule.launch = Launch {
        arguments: vec!["--mute-audio".to_owned()],
        confirmed: true,
        extra: Default::default(),
    };
    bench.route(&click(&["https://app.example/"]));
    let launched = bench.system.launched.take();
    assert_eq!(launched[0].place, "Safari");
    assert_eq!(launched[0].options, OpenOptions::default());
    let events = bench.events();
    assert_eq!(
        events.iter().filter(|it| *it == "option-dropped").count(),
        2,
        "{events:?}"
    );
}

#[test]
fn a_saved_shortcut_in_an_edition_without_automations_falls_back_once() {
    let mut bench = Bench::new();
    let why = "this edition cannot run shortcuts";
    bench.system.no_automations.set(Some(why));
    bench.rule("later", "example.com", automation("Save"));
    let links = ["https://example.com/"];
    let report = bench.route(&click(&links));
    assert!(bench.system.automations.borrow().is_empty());
    assert_eq!(bench.system.opened(), [opened("Firefox", &links)]);
    assert!(report.lost.is_empty());
    assert_eq!(report.opened.len(), 1);
    assert_eq!(report.notices.len(), 1);
    assert!(report.notices[0].contains(why));
    let events = bench.events();
    assert!(events.contains(&"target-failed".to_owned()), "{events:?}");
    assert!(!events.contains(&"ran".to_owned()));
}

#[test]
fn a_link_opens_in_the_browser_when_the_automation_fails() {
    let mut bench = Bench::new();
    bench.rule("later", "example.com", automation("Save"));
    bench.system.broken.borrow_mut().push("Save".into());
    let report = bench.route(&click(&["https://example.com/"]));
    assert_eq!(bench.system.opened()[0].0, "Firefox");
    assert_eq!(report.opened.len(), 1);
    assert_eq!(
        report.notices,
        [
            "the automation Save cannot be used: it ended with exit code 3. \
             The link opens in Firefox instead."
        ]
    );
    let events = bench.events();
    assert!(!events.contains(&"ran".to_owned()), "{events:?}");
}

#[test]
fn the_other_links_do_not_wait_for_an_automation() {
    let mut bench = Bench::new();
    bench.rule("later", "example.com", automation("Save"));
    let report = bench.route(&click(&["https://example.com/", "https://other.example/"]));
    let names: Vec<&str> = report.opened.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Firefox", "the automation Save"]);
}

#[test]
fn a_missing_profile_opens_the_browser_without_it() {
    let mut bench = Bench::new();
    bench.settings.primary = Some(Target::profile("chrome", "Profile 9"));
    let report = bench.route(&click(&["https://example.com/"]));
    assert_eq!(bench.system.opened()[0].0, "Chrome");
    assert!(report.notices[0].contains("The profile Profile 9 of Chrome does not exist"));
}

/// Firefox with one profile and two containers.
fn with_containers(bench: &Bench) {
    let mut browsers = bench.system.browsers.borrow_mut();
    browsers[0].profiles = vec![
        profile("a", "default"),
        container("a", 2, "Work", "orange"),
        container("a", 3, "Banking", "green"),
    ];
}

#[test]
fn a_link_opens_in_a_container_or_in_the_profile_around_it() {
    let mut bench = Bench::new();
    with_containers(&bench);
    bench.rule(
        "work",
        "work.example",
        Target::profile("firefox", "a#container=2"),
    );
    bench.rule(
        "gone",
        "gone.example",
        Target::profile("firefox", "a#container=9"),
    );
    // The page can come from Firefox itself.
    let from_firefox = |link: &str| from(click(&[link]), "firefox", Confidence::Certain);
    let report = bench.route(&from_firefox("https://work.example/"));
    assert_eq!(report.notices, [""; 0]);
    let report = bench.route(&click(&["https://gone.example/"]));
    assert_eq!(
        report.notices,
        [
            "The container a#container=9 of Firefox does not exist. The link opens in Firefox \
          without it."
        ]
    );
    // The extension does not answer.
    bench.system.no_containers.set(true);
    let report = bench.route(&click(&["https://work.example/1"]));
    assert_eq!(
        report.notices,
        ["Firefox (Work) cannot be used: nobody answered. The link opens in Firefox instead."]
    );
    assert_eq!(
        bench.system.opened(),
        [
            opened("Firefox (Work)", &["https://work.example/"]),
            opened("Firefox", &["https://gone.example/"]),
            opened("Firefox", &["https://work.example/1"]),
        ]
    );
    // And neither does Firefox.
    bench.system.broken.borrow_mut().push("firefox".into());
    let report = bench.route(&click(&["https://work.example/2"]));
    assert_eq!(report.opened[0].name, "Chrome");
    assert_eq!(report.lost, []);
}

#[test]
fn a_profile_of_safari_that_does_not_open_leaves_safari() {
    use crate::ports::Catalog as _;

    let mut bench = Bench::new();
    let names = vec![
        profile("DefaultProfile", "Personal"),
        profile("Work", "Work"),
    ];
    *bench.system.menu.borrow_mut() = (names, true);
    bench.system.use_menus().unwrap();
    bench.rule("work", "work.example", Target::profile("safari", "Work"));
    bench.rule("quiet", "quiet.example", Target::private("safari"));
    let report = bench.route(&click(&[
        "https://work.example/1",
        "https://quiet.example/1",
    ]));
    assert_eq!(report.notices, [""; 0]);
    bench.system.no_menu.set(true);
    let report = bench.route(&click(&["https://work.example/2"]));
    assert_eq!(
        report.notices,
        [
            "Safari (Work) cannot be used: its menu does not answer. The link opens in Safari instead."
        ]
    );
    // Nobody wants a private link in an ordinary window of the same browser.
    let report = bench.route(&click(&["https://quiet.example/2"]));
    assert_ne!(report.opened[0].name, "Safari");
    assert_eq!(report.opened.len(), 1);
    let opened = bench.system.opened();
    let names: Vec<&str> = opened.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names[..3],
        ["Safari (Work)", "Safari (private window)", "Safari"]
    );
    assert_eq!(names.len(), 4);
}

#[test]
fn a_link_does_not_go_back_to_the_app_that_sent_it() {
    let mut bench = Bench::new();
    bench.system.apps.borrow_mut().push(app("chat", "Chat"));
    bench.rule("chat", "example.com", Target::app("chat"));
    bench.rule("work", "example.com", Target::browser("chrome"));
    let place = |request: &Request| {
        bench.with(|router| router.decide(request).remove(0).destination.name())
    };
    let link = || click(&["https://example.com/"]);
    assert_eq!(place(&link()), "Chat");
    // The rule is passed over, and the next one gets its turn.
    assert_eq!(place(&from(link(), "chat", Confidence::Certain)), "Chrome");
    assert_eq!(place(&from(link(), "chat", Confidence::Likely)), "Chrome");
    assert!(bench.events().contains(&"rule-skipped".to_owned()));

    // The primary browser sent the link: Viareto asks.
    let other = || click(&["https://other.example/"]);
    assert_eq!(
        place(&from(other(), "firefox", Confidence::Certain)),
        "the picker"
    );
    // A guess does not keep links out of a browser.
    assert_eq!(
        place(&from(other(), "firefox", Confidence::Likely)),
        "Firefox"
    );
}

#[test]
fn a_link_from_the_only_browser_is_not_lost() {
    let mut bench = Bench::new();
    bench.system.browsers.borrow_mut().truncate(1);
    *bench.system.locked.borrow_mut() = Availability::Available(true);
    bench.settings.picker.skip_when_locked = true;
    let request = from(
        click(&["https://example.com/"]),
        "firefox",
        Confidence::Certain,
    );
    bench.route(&request);
    assert_eq!(bench.system.opened().len(), 1);
}

#[test]
fn viareto_never_opens_its_own_commands() {
    let mut bench = Bench::new();
    let report = bench.route(&click(&["viareto:open?url=https://example.com"]));
    assert!(bench.system.opened().is_empty() && bench.system.handed_over.borrow().is_empty());
    assert!(report.notices[0].contains("its own commands"));

    // A script cannot make one either.
    bench.settings.links.run_script = true;
    bench.settings.links.script = "x".to_owned();
    bench.system.script_engine(|_| ScriptOutput {
        link: Ok("viareto:open?url=https://example.com".to_owned()),
        console: Vec::new(),
    });
    bench.route(&click(&["https://example.com/"]));
    assert!(bench.system.handed_over.borrow().is_empty());
}

#[test]
fn a_link_with_its_own_scheme_goes_to_the_app_for_it() {
    let mut bench = Bench::new();
    bench.settings.links.run_script = true;
    bench.settings.links.script = "x".to_owned();
    bench.system.script_engine(|_| ScriptOutput {
        link: Ok("tel:112".to_owned()),
        console: Vec::new(),
    });
    let report = bench.route(&click(&["https://example.com/"]));
    assert_eq!(*bench.system.handed_over.borrow(), ["tel:112"]);
    assert_eq!(report.opened.len(), 1);
}

#[test]
fn the_sender_can_name_the_destination_or_the_picker() {
    let mut bench = Bench::new();
    bench.rule("work", "example.com", Target::browser("chrome"));
    let mut request = click(&["https://example.com/?utm_source=x"]);
    request.force.target = Some(Target::private("firefox"));
    request.force.background = true;
    bench.route(&request);
    assert_eq!(
        *bench.system.launched.borrow(),
        [Launched {
            place: "Firefox (private window)".to_owned(),
            links: vec!["https://example.com/".to_owned()],
            options: OpenOptions {
                background: true,
                ..OpenOptions::default()
            },
        }]
    );

    request.force = crate::request::Force {
        prompt: true,
        ..Default::default()
    };
    assert!(bench.route(&request).question.is_some());
}

#[test]
fn the_picker_asks_once_for_several_links() {
    let mut bench = Bench::new();
    bench.settings.primary = Some(Target::Prompt);
    let links = ["https://a.example/", "https://b.example/"];
    let report = bench.route(&click(&links));
    assert!(bench.system.opened().is_empty());
    let question = report.question.unwrap();
    assert_eq!(question.decisions.len(), 2);
    assert_eq!(question.choices.len(), 5);
    assert_eq!(bench.system.browser_reads.get(), 1);

    let options = OpenOptions {
        new_window: true,
        ..OpenOptions::default()
    };
    let report = bench
        .with(|router| router.answer(question, &Target::profile("chrome", "Default"), options));
    // The chosen browser might have changed while the picker was open.
    assert_eq!(bench.system.browser_reads.get(), 2);
    assert_eq!(bench.system.opened(), [opened("Chrome (Home)", &links)]);
    assert!(bench.system.launched.borrow()[0].options.new_window);
    assert_eq!(report.opened.len(), 2);
}

#[test]
fn a_delayed_question_uses_the_browsers_present_when_it_opens() {
    let mut bench = Bench::new();
    bench.settings.primary = Some(Target::Prompt);
    let decision = bench.decide("https://a.example/");
    bench.system.browsers.borrow_mut().remove(1);
    let report = bench.with(|router| router.open(vec![decision]));
    let choices = report.question.unwrap().choices;
    assert!(!choices.is_empty());
    assert!(
        choices
            .iter()
            .all(|choice| choice.place.app_id().as_str() != "chrome")
    );
    assert_eq!(bench.system.browser_reads.get(), 2);
}

#[test]
fn a_launch_before_a_question_refreshes_the_browser_list() {
    let mut bench = Bench::new();
    bench.rule("Ask", "ask.example", Target::Prompt);
    let report = bench.route(&click(&["https://a.example/", "https://ask.example/"]));
    assert_eq!(
        bench.system.opened(),
        [opened("Firefox", &["https://a.example/"])]
    );
    assert_eq!(report.question.unwrap().decisions.len(), 1);
    assert_eq!(bench.system.browser_reads.get(), 2);
}

#[test]
fn a_browser_removed_while_the_picker_is_open_does_not_lose_the_link() {
    let mut bench = Bench::new();
    bench.settings.primary = Some(Target::Prompt);
    let question = bench
        .route(&click(&["https://a.example/"]))
        .question
        .unwrap();
    bench.system.browsers.borrow_mut().remove(1);
    let report = bench
        .with(|router| router.answer(question, &Target::browser("chrome"), OpenOptions::default()));
    assert_eq!(bench.system.opened()[0].0, "Firefox");
    assert!(report.notices[0].contains("not installed"));
}

#[test]
fn a_locked_screen_skips_the_picker_when_the_user_wants_that() {
    let mut bench = Bench::new();
    bench.settings.primary = Some(Target::Prompt);
    *bench.system.locked.borrow_mut() = Availability::Available(true);
    let report = bench.route(&click(&["https://a.example/"]));
    assert!(report.question.is_none());
    assert_eq!(bench.system.opened()[0].0, "Firefox");

    bench.settings.picker.skip_when_locked = false;
    assert!(
        bench
            .route(&click(&["https://a.example/"]))
            .question
            .is_some()
    );

    bench.settings.picker.skip_when_locked = true;
    *bench.system.locked.borrow_mut() = Availability::unavailable("no session service");
    bench.log.take();
    assert!(
        bench
            .route(&click(&["https://a.example/"]))
            .question
            .is_some()
    );
    assert!(bench.events().contains(&"option-dropped".to_owned()));
}

#[test]
fn the_picker_can_list_running_browsers_only() {
    let mut bench = Bench::new();
    bench.settings.primary = Some(Target::Prompt);
    bench.settings.picker.running_only = true;
    let choices = |bench: &Bench| {
        let question = bench.route(&click(&["https://a.example/"])).question;
        question.unwrap().choices.len()
    };
    // None runs: an empty picker would be a dead end.
    assert_eq!(choices(&bench), 5);
    *bench.system.running.borrow_mut() = Availability::Available(vec!["chrome".into()]);
    assert_eq!(choices(&bench), 3);
}

#[test]
fn without_a_browser_the_user_gets_one_message_with_the_link() {
    let bench = Bench::new();
    bench.system.browsers.borrow_mut().clear();
    let report = bench.route(&click(&["https://a.example/"]));
    assert_eq!(report.opened, []);
    let lost: Vec<_> = report
        .notices
        .iter()
        .filter(|notice| notice.contains("did not open"))
        .collect();
    assert_eq!(lost.len(), 1);
    assert!(lost[0].contains("https://a.example/"));
}

#[test]
fn nothing_listens_and_nothing_is_reported() {
    let bench = Bench::new();
    let rules = Rules::default();
    let built = Rc::new(Cell::new(0));
    let counter = Rc::clone(&built);
    bench.system.script_engine(move |input| {
        counter.set(counter.get() + 1);
        appending(input)
    });
    let now = bench.settings.in_force(UNIX_EPOCH, &Utc);
    let router = Router {
        settings: &bench.settings,
        now: &now,
        rules: &rules,
        ports: bench.system.ports(),
        platform: Platform::Linux,
        listener: None,
    };
    let report = router.route(&click(&["https://example.com/?utm_source=x"]));
    assert_eq!(report.opened[0].link.as_str(), "https://example.com/");
    assert_eq!(built.get(), 0);
    assert!(bench.log.take().is_empty());
}

#[test]
fn a_thousand_rules_are_matched_in_the_users_order() {
    let mut bench = Bench::new();
    for index in 0..1000 {
        bench.rule(
            &format!("r{index}"),
            &format!("host{index}.example"),
            Target::Prompt,
        );
    }
    bench.rule("last", "example.com", Target::browser("safari"));
    let decision = bench.decide("https://example.com/");
    assert_eq!(decision.destination.name(), "Safari");
}

#[test]
fn an_unknown_list_of_profiles_does_not_overrule_the_user() {
    let mut bench = Bench::new();
    for browser in bench.system.browsers.borrow_mut().iter_mut() {
        browser.profiles.clear();
        browser.profiles_unknown = Some(ProfilesUnknown::NotPermitted);
    }
    bench.settings.primary = Some(Target::profile("chrome", "Profile 9"));
    let decision = bench.decide("https://example.com/");
    assert!(matches!(
        &decision.destination,
        Destination::Place { place: Place::Browser { profile: Some(id), .. } }
            if id.as_str() == "Profile 9"
    ));
    assert!(decision.notices.is_empty());

    bench.settings.primary = Some(Target::profile("chrome", "../elsewhere"));
    let decision = bench.decide("https://example.com/");
    assert!(decision.notices[0].contains("does not exist"));
}

#[test]
fn without_a_picker_the_links_still_open() {
    let mut bench = Bench::new();
    bench.settings.primary = Some(Target::Prompt);
    let request = click(&["https://a.example/", "https://b.example/"]);
    let question = bench.route(&request).question.unwrap();
    assert!(bench.system.opened().is_empty());
    let report = bench.with(|router| router.open_without_picker(question));
    assert_eq!(report.opened.len(), 2);
    assert_eq!(bench.system.opened().len(), 1, "one launch for both links");
    assert!(report.question.is_none());
    assert!(
        report.notices[0].contains("the picker"),
        "{:?}",
        report.notices
    );
}

const MEETING: &str = "https://zoom.us/j/81234567890?pwd=x";
const MEETING_IN_ZOOM: &str = "zoommtg://zoom.us/join?action=join&confno=81234567890&pwd=x";

/// A machine with the app of a service.
fn with_zoom() -> Bench {
    let bench = Bench::new();
    bench.system.apps.borrow_mut().push(app("zoom.app", "Zoom"));
    let taken = ("zoommtg".to_owned(), AppId::new("zoom.app"));
    bench.system.schemes.borrow_mut().push(taken);
    bench
}

#[test]
fn a_link_of_a_service_opens_in_its_app() {
    let bench = with_zoom();
    let report = bench.route(&click(&[MEETING, "https://zoom.us/pricing"]));
    assert_eq!(
        bench.system.opened(),
        [
            opened("Zoom", &[MEETING_IN_ZOOM]),
            opened("Firefox", &["https://zoom.us/pricing"]),
        ]
    );
    assert!(report.notices.is_empty(), "{:?}", report.notices);

    let bench = with_zoom();
    let decision = bench.decide(MEETING);
    assert_eq!(decision.link.as_str(), MEETING_IN_ZOOM);
    assert!(matches!(&decision.reason, Reason::Service { key, .. } if key == "zoom"));
    assert_eq!(
        bench.events(),
        ["received", "service-matched", "changed rules", "decided"]
    );
}

#[test]
fn without_its_app_a_service_has_links_like_any_other() {
    let bench = Bench::new();
    let decision = bench.decide(MEETING);
    assert_eq!(decision.destination.name(), "Firefox");
    assert_eq!(decision.link.as_str(), MEETING);
    assert_eq!(bench.events(), ["received", "service-skipped", "decided"]);

    // No app exists for this one, so there is nothing to report.
    bench.decide("https://meet.google.com/abc-defg-hij");
    assert_eq!(bench.events(), ["received", "decided"]);
}

#[test]
fn a_rule_comes_before_the_apps_or_after_them() {
    let mut bench = with_zoom();
    bench.rule("meetings", "zoom.us", Target::browser("chrome"));
    let decision = bench.decide(MEETING);
    assert_eq!(decision.destination.name(), "Chrome");
    assert_eq!(decision.link.as_str(), MEETING);

    bench.settings.rules[0].position = Position::AfterApps;
    assert_eq!(bench.decide(MEETING).destination.name(), "Zoom");
    let other = bench.decide("https://zoom.us/pricing");
    assert_eq!(other.destination.name(), "Chrome");
}

#[test]
fn the_user_can_send_a_service_somewhere_else() {
    let mut bench = with_zoom();
    let mut place = |chosen: Use| {
        bench.settings.apps.insert("zoom".to_owned(), chosen);
        let decision = bench.decide(MEETING);
        (decision.destination.name(), decision.link.to_string())
    };
    let web = MEETING.to_owned();
    assert_eq!(place(Use::Off), ("Firefox".to_owned(), web.clone()));
    let work = Use::Target(Target::profile("chrome", "Profile 1"));
    assert_eq!(place(work), ("Chrome (Work)".to_owned(), web.clone()));
    assert_eq!(
        place(Use::Target(Target::Prompt)),
        ("the picker".to_owned(), web)
    );
    // The app itself, chosen by hand, still gets a link that it understands.
    assert_eq!(
        place(Use::Target(Target::app("zoom.app"))),
        ("Zoom".to_owned(), MEETING_IN_ZOOM.to_owned())
    );

    // A service without an app of its own.
    bench.system.apps.borrow_mut().push(app("meet", "In Meet"));
    let meeting = "https://meet.google.com/abc-defg-hij";
    let chosen = Use::Target(Target::app("meet"));
    bench.settings.apps.insert("google-meet".to_owned(), chosen);
    let decision = bench.decide(meeting);
    assert_eq!(decision.destination.name(), "In Meet");
    assert_eq!(decision.link.as_str(), meeting);
}

#[test]
fn a_link_that_the_app_cannot_open_stays_in_the_browser() {
    let mut bench = Bench::new();
    bench
        .system
        .apps
        .borrow_mut()
        .push(app("slack.app", "Slack"));
    let taken = ("slack".to_owned(), AppId::new("slack.app"));
    bench.system.schemes.borrow_mut().push(taken);
    let message = "https://example.slack.com/archives/C07345NC8/p1";
    assert_eq!(bench.decide(message).destination.name(), "Firefox");
    assert!(bench.events().contains(&"service-skipped".to_owned()));

    // Another program gets the web link.
    bench.system.apps.borrow_mut().push(app("other", "Other"));
    let chosen = Use::Target(Target::app("other"));
    bench.settings.apps.insert("slack".to_owned(), chosen);
    let decision = bench.decide(message);
    assert_eq!(decision.destination.name(), "Other");
    assert_eq!(decision.link.as_str(), message);
}

#[test]
fn a_service_does_not_get_its_own_link_back() {
    let bench = with_zoom();
    let request = from(click(&[MEETING]), "zoom.app", Confidence::Certain);
    bench.route(&request);
    assert_eq!(bench.system.opened(), [opened("Firefox", &[MEETING])]);
}

const CHANNEL: &str = "https://acme.slack.com/archives/C07345NC8";
const IN_THE_APP: &str = "slack://channel?team=T06AGC46Q&id=C07345NC8";

fn with_slack() -> Bench {
    let bench = Bench::new();
    let app = slack(&[
        ("T06AGC46Q", "acme", "Acme"),
        ("T01OTHER", "other", "Other"),
    ]);
    bench.system.apps.borrow_mut().push(app.clone());
    let schemes = &bench.system.schemes;
    schemes.borrow_mut().push(("slack".to_owned(), app.id));
    bench
}

#[test]
fn a_link_of_a_workspace_opens_in_the_app_that_is_signed_in_there() {
    let bench = with_slack();
    let stranger = "https://stranger.slack.com/archives/C07345NC8";
    bench.route(&click(&[CHANNEL]));
    bench.route(&click(&[stranger]));
    assert_eq!(
        bench.system.opened(),
        [
            opened("Slack", &[IN_THE_APP]),
            opened("Firefox", &[stranger])
        ]
    );
}

#[test]
fn the_client_link_needs_a_workspace_in_the_known_list() {
    let bench = with_slack();
    let stranger = "https://app.slack.com/client/T404/C07345NC8?view=1#last";
    let home = "https://app.slack.com/client/T404";
    let acme = "https://app.slack.com/client/T06AGC46Q/C07345NC8";
    for address in [stranger, home, acme] {
        bench.route(&click(&[address]));
    }
    bench.system.apps.borrow_mut()[0].workspaces = Workspaces::Known(Vec::new());
    bench.route(&click(&[acme]));
    assert_eq!(
        bench.system.opened(),
        [
            opened("Firefox", &[stranger]),
            opened("Firefox", &[home]),
            opened("Slack", &[IN_THE_APP]),
            opened("Firefox", &[acme]),
        ]
    );
}

#[test]
fn the_canvas_address_cannot_switch_workspaces() {
    let mut bench = with_slack();
    let web = "https://acme.slack.com/docs/T01OTHER/F08CANVAS1";
    let other = Target::workspace("slack", "T01OTHER");
    bench.route(&click(&[web]));
    bench
        .settings
        .apps
        .insert("slack".to_owned(), Use::Target(other));
    bench.route(&click(&[web]));
    assert_eq!(
        bench.system.opened(),
        [opened("Firefox", &[web]), opened("Firefox", &[web])]
    );

    bench.settings.apps.clear();
    bench.rule(
        "One workspace",
        "slack.com",
        Target::workspace("slack", "T01OTHER"),
    );
    let report = bench.route(&click(&[web]));
    assert_eq!(bench.system.opened().len(), 3);
    assert_eq!(bench.system.opened()[2], opened("Firefox", &[web]));
    assert!(report.notices[0].contains("the link is not of this workspace"));
}

#[test]
fn a_workspace_is_a_destination_for_its_own_links() {
    let mut bench = with_slack();
    let elsewhere = "https://other.slack.com/archives/C07345NC8";
    // The links of the others are links like any other.
    let acme = Target::workspace("slack", "T06AGC46Q");
    let chosen = Use::Target(acme.clone());
    bench.settings.apps.insert("slack".to_owned(), chosen);
    bench.route(&click(&[CHANNEL]));
    bench.route(&click(&[elsewhere]));
    let expected = [
        opened("Slack (Acme)", &[IN_THE_APP]),
        opened("Firefox", &[elsewhere]),
    ];
    assert_eq!(bench.system.opened(), expected);

    // A rule can send something there that the app cannot open.
    let mut rule = Rule::new("r", "All", acme.clone());
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["example"])];
    bench.settings.rules = vec![rule];
    let report = bench.route(&click(&["https://docs.example/"]));
    let last = bench.system.opened().pop().unwrap();
    assert_eq!(last, opened("Firefox", &["https://docs.example/"]));
    assert!(report.notices[0].contains("the link is not of this workspace"));

    // The user signs out.
    bench.system.apps.borrow_mut()[0].workspaces = Workspaces::Known(Vec::new());
    bench.settings.rules.clear();
    bench.settings.apps.clear();
    bench.settings.primary = Some(acme);
    let report = bench.route(&click(&["https://docs.example/"]));
    assert!(report.notices[0].contains("it is not signed in to this workspace"));
}

#[test]
fn a_rule_with_the_app_of_a_service_gives_it_the_link_of_the_app() {
    let mut bench = with_slack();
    let off = Use::Off;
    bench.settings.apps.insert("slack".to_owned(), off);
    let mut rule = Rule::new("r", "Slack", Target::app("slack"));
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["slack.com"])];
    bench.settings.rules = vec![rule];
    bench.route(&click(&[CHANNEL]));
    // The app has no link for this page, and the user wants it there.
    let page = "https://acme.slack.com/huddle/T06AGC46Q/C07345NC8";
    bench.route(&click(&[page]));
    let expected = [opened("Slack", &[IN_THE_APP]), opened("Slack", &[page])];
    assert_eq!(bench.system.opened(), expected);
}

#[test]
fn a_protected_link_does_not_go_to_an_app() {
    let mut bench = with_zoom();
    bench.settings.links.open_protected = true;
    let wrapped = "https://eur01.safelinks.protection.outlook.com/?url=https%3A%2F%2Fzoom.us%2Fj%2F81234567890";
    let decision = bench.decide(wrapped);
    assert_eq!(decision.destination.name(), "Firefox");
    assert_eq!(decision.link.as_str(), wrapped);
}

#[test]
fn the_browser_gets_the_web_link_when_the_app_does_not_start() {
    let bench = with_zoom();
    bench.system.broken.borrow_mut().push("zoom.app".into());
    let report = bench.route(&click(&[MEETING]));
    assert_eq!(bench.system.opened(), [opened("Firefox", &[MEETING])]);
    assert!(report.notices[0].contains("Zoom cannot be used: it does not start"));
}

#[test]
fn a_browser_can_name_itself_on_purpose() {
    let bench = Bench::new();
    let mut request = from(
        click(&["https://example.com/"]),
        "chrome",
        Confidence::Certain,
    );
    request.force.target = Some(Target::profile("chrome", "Profile 1"));
    bench.route(&request);
    assert_eq!(bench.system.opened()[0].0, "Chrome (Work)");
}

#[test]
fn the_browser_starts_without_a_link() {
    let mut bench = Bench::new();
    let start = |bench: &Bench| {
        let rules = Rules::compile(&bench.settings.rules);
        let now = bench.settings.in_force(UNIX_EPOCH, &Utc);
        let router = Router {
            settings: &bench.settings,
            now: &now,
            rules: &rules,
            ports: bench.system.ports(),
            platform: Platform::Macos,
            listener: None,
        };
        router.start().map(|place| place.name())
    };
    bench.settings.primary = Some(Target::profile("chrome", "Profile 1"));
    assert_eq!(start(&bench).unwrap(), "Chrome (Work)");
    assert_eq!(
        bench.system.opened(),
        [("Chrome (Work)".to_owned(), Vec::new())]
    );
    // The picker is nothing to start.
    bench.settings.primary = Some(Target::Prompt);
    assert_eq!(start(&bench).unwrap(), "Firefox");
    bench.system.broken.borrow_mut().push("firefox".into());
    assert!(start(&bench).unwrap_err().contains("Firefox did not start"));
    bench.system.browsers.borrow_mut().clear();
    assert!(start(&bench).is_err());
}

#[test]
fn the_mode_decides_about_the_browsers_and_the_rules() {
    let mut bench = Bench::new();
    bench.settings.modes = vec![Mode {
        id: "work".to_owned(),
        name: "Work".to_owned(),
        primary: Some(Target::browser("chrome")),
        ..Mode::default()
    }];
    let host = "wiki.example";
    bench.rule("At work", host, Target::Prompt).modes = vec!["work".to_owned()];
    bench.rule("Always", host, Target::private("firefox"));
    let place = |bench: &Bench, link: &str| {
        let decision = bench.decide(link);
        decision.destination.name()
    };
    let wiki = "https://wiki.example/";
    assert_eq!(place(&bench, "https://a.example/"), "Firefox");
    assert_eq!(place(&bench, wiki), "Firefox (private window)");
    let in_mode = |bench: &Bench| {
        let mut events = bench.log.take().into_iter();
        let event = events.find(|event| matches!(event.kind, EventKind::InMode { .. }));
        serde_json::to_value(event).unwrap()
    };
    assert_eq!(in_mode(&bench)["name"], "Default");

    bench.settings.switch_mode("work", UNIX_EPOCH, &Utc);
    assert_eq!(place(&bench, "https://a.example/"), "Chrome");
    assert_eq!(place(&bench, wiki), Destination::Prompt.name());
    let event = in_mode(&bench);
    assert_eq!(
        (&event["name"], &event["why"]),
        (&json!("Work"), &json!("chosen"))
    );

    // Nothing speaks of modes while there are none.
    bench.settings.modes.clear();
    bench.decide(wiki);
    assert_eq!(in_mode(&bench), json!(null));
}

/// A click on a page of Chrome, with the answers that the page gets.
fn on_page(link: &str) -> (Request, std::sync::mpsc::Receiver<Verdict>) {
    let (say, answer) = std::sync::mpsc::channel();
    let mut request = click(&[link]);
    request.channel = Channel::Page;
    request.source = Source::Known(SourceApp {
        id: "chrome".into(),
        name: "Chrome".to_owned(),
        confidence: Confidence::Certain,
    });
    request.held = Some(Held::new("chrome".into(), None, None, move |verdict| {
        let _ = say.send(verdict);
    }));
    (request, answer)
}

#[test]
fn a_page_gets_its_link_when_it_belongs_there() {
    let mut bench = Bench::new();
    bench.rule("here", "here.example", Target::browser("chrome"));
    bench.rule("there", "there.example", Target::browser("firefox"));
    bench.rule(
        "work",
        "work.example",
        Target::profile("chrome", "Profile 1"),
    );
    bench.settings.links.clean = true;

    let (request, answer) = on_page("https://here.example/x?utm_source=a");
    let report = bench.route(&request);
    drop(request);
    assert_eq!(report, Report::default());
    let cleaned = Link::parse("https://here.example/x").unwrap();
    assert_eq!(answer.recv(), Ok(Verdict::Stay(cleaned)));
    assert_eq!(bench.system.opened(), []);
    assert_eq!(bench.events().last().map(String::as_str), Some("stayed"));

    // Nobody knows the profile of the page, and Chrome has two.
    for link in ["https://there.example/", "https://work.example/"] {
        let (request, answer) = on_page(link);
        let report = bench.route(&request);
        assert_eq!(report.opened.len(), 1);
        drop(request);
        assert_eq!(answer.recv(), Ok(Verdict::Leave), "{link}");
    }
    let opened: Vec<String> = bench
        .system
        .opened()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(opened, ["Firefox", "Chrome (Work)"]);
}

#[test]
fn a_page_opens_what_nobody_else_can() {
    let mut bench = Bench::new();
    bench.rule("there", "there.example", Target::browser("firefox"));
    bench.settings.primary = Some(Target::browser("chrome"));
    bench.system.broken.borrow_mut().push("firefox".into());
    // The place that stands in is the browser of the page.
    let (request, answer) = on_page("https://there.example/");
    let report = bench.route(&request);
    let link = Link::parse("https://there.example/").unwrap();
    assert_eq!(answer.recv(), Ok(Verdict::Stay(link.clone())));
    assert_eq!((report.opened.len(), report.lost.len()), (0, 0));

    // Without the page, a link never goes back to its sender.
    let (mut request, _) = on_page("https://there.example/");
    request.held = None;
    bench.system.broken.borrow_mut().clear();
    bench.settings.rules[0].target = Target::browser("chrome");
    assert!(bench.route(&request).question.is_some());

    bench.settings.primary = Some(Target::Prompt);
    bench.settings.rules.clear();
    let (request, answer) = on_page("https://there.example/");
    let question = bench.route(&request).question.unwrap();
    drop(request);
    assert!(answer.try_recv().is_err(), "the page waits");
    question.stay();
    assert_eq!(answer.recv(), Ok(Verdict::Stay(link)));
}
