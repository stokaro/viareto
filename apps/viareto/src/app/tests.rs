use super::*;
use viareto_core::ports::DefaultBrowser;
use viareto_core::ports::fake::{FakeStore, FakeSystem};
use viareto_core::request::Key as HeldKey;
use viareto_core::rules::{Matcher, MatcherKind, Rule};
use viareto_core::settings::write;
use viareto_ui_model::{Arrived, Entry, Picker, Sender, Tray, audit};

use crate::work::{self, Desk};

/// The application with a system in memory. Jobs run one after the other.
struct Bench {
    system: FakeSystem,
    app: App<FakeStore>,
    /// What the shell shows now.
    tray: Option<Frame>,
    picker: Option<Frame>,
    told: Vec<String>,
    claims: usize,
    quits: usize,
    /// Keeps jobs instead of doing them.
    hold: bool,
    held: Vec<Job>,
}

impl Bench {
    fn new(change: impl FnOnce(&mut Settings)) -> Bench {
        Bench::on(Platform::Macos, change)
    }

    fn on(platform: Platform, change: impl FnOnce(&mut Settings)) -> Bench {
        let mut settings = Settings::default();
        settings.links.expand = false;
        change(&mut settings);
        let content = String::from_utf8(write(&settings)).unwrap();
        let mut bench = Bench {
            system: FakeSystem::with_browsers(),
            app: App::new(FakeStore::with_settings(&content), platform),
            tray: None,
            picker: None,
            told: Vec::new(),
            claims: 0,
            quits: 0,
            hold: false,
            held: Vec::new(),
        };
        bench.signal(Signal::Started);
        bench
    }

    fn asking() -> Bench {
        Bench::new(|settings| settings.primary = Some(Target::Prompt))
    }

    fn signal(&mut self, signal: Signal) {
        self.send(Message::Signal(signal, Availability::Available(Keys::NONE)));
    }

    fn send(&mut self, message: Message) {
        let effects = self.app.handle(message);
        for effect in effects {
            match effect {
                Effect::Show(frame) => {
                    assert_eq!(audit(&frame), [], "{frame:?}");
                    match frame.surface {
                        Surface::TrayMenu => self.tray = Some(frame),
                        Surface::Picker => self.picker = Some(frame),
                        other => panic!("{other:?} is not built"),
                    }
                }
                Effect::Hide(Surface::Picker) => self.picker = None,
                Effect::Hide(other) => panic!("{other:?} is not built"),
                Effect::Do(job) if self.hold => self.held.push(job),
                Effect::Do(job) => self.run(job),
                Effect::Claim => self.claims += 1,
                Effect::Tell(message) => self.told.push(message),
                Effect::Quit => self.quits += 1,
            }
        }
    }

    fn run(&mut self, job: Job) {
        let desk = Desk {
            ports: self.system.ports(),
            clipboard: &self.system,
            registration: &self.system,
            platform: self.app.platform,
        };
        let outcome = work::run(job, desk);
        self.send(Message::Done(outcome));
    }

    fn click(&mut self, links: &[&str]) {
        self.signal(Signal::Arrived(Arrived {
            links: links.iter().map(|link| (*link).to_owned()).collect(),
            ..Arrived::default()
        }));
    }

    fn press(&mut self, surface: Surface, key: &str, held: &[Modifier]) {
        let frame = match surface {
            Surface::TrayMenu => &self.tray,
            _ => &self.picker,
        };
        let serial = frame.as_ref().expect("the surface is open").serial;
        self.signal(Signal::Used(Event {
            surface,
            serial,
            action: Action::Used(key.into(), Change::Pressed(held.to_vec())),
        }));
    }

    fn choose(&mut self, key: &str) {
        self.press(Surface::Picker, key, &[]);
    }

    fn picker(&self) -> &Picker {
        match &self.picker.as_ref().expect("the picker is open").content {
            Content::Picker(picker) => picker,
            other => panic!("{other:?}"),
        }
    }

    fn tray(&self) -> &Tray {
        match &self.tray.as_ref().expect("the menu is there").content {
            Content::Tray(tray) => tray,
            other => panic!("{other:?}"),
        }
    }

    /// The keys of the menu's commands, and the checked ones.
    fn commands(&self) -> (Vec<String>, Vec<String>) {
        let commands: Vec<_> = self
            .tray()
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Command(command) => Some(command),
                _ => None,
            })
            .collect();
        let keys = |checked: bool| {
            commands
                .iter()
                .filter(|command| !checked || command.checked == Some(true))
                .map(|command| command.key.to_string())
                .collect()
        };
        (keys(false), keys(true))
    }

    fn opened(&self) -> Vec<(String, Vec<String>)> {
        self.system.opened()
    }
}

fn to(place: &str, links: &[&str]) -> (String, Vec<String>) {
    (
        place.to_owned(),
        links.iter().map(|link| (*link).to_owned()).collect(),
    )
}

#[test]
fn a_link_with_a_browser_opens_without_a_window() {
    let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("safari")));
    bench.click(&["https://a.example/"]);
    assert_eq!(bench.opened(), [to("Safari", &["https://a.example/"])]);
    assert!(bench.picker.is_none() && bench.told.is_empty());
}

#[test]
fn the_picker_asks_and_the_choice_opens_the_link_once() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/"]);
    assert_eq!(bench.opened(), []);
    let entries: Vec<(&str, Option<char>)> = bench
        .picker()
        .entries
        .iter()
        .map(|entry| (entry.key.as_str(), entry.digit))
        .collect();
    assert_eq!(
        entries,
        [
            ("browser:firefox", Some('1')),
            ("browser:chrome", Some('2')),
            ("profile:chrome:Default", Some('3')),
            ("profile:chrome:Profile 1", Some('4')),
            ("browser:safari", Some('5')),
        ]
    );
    assert_eq!(bench.picker().link.as_deref(), Some("https://a.example/"));

    let late = bench.picker.clone().unwrap();
    bench.choose("profile:chrome:Profile 1");
    let expected = [to("Chrome (Work)", &["https://a.example/"])];
    assert_eq!(bench.opened(), expected);
    assert!(bench.picker.is_none());
    // The second press of a double click comes after the picker closed.
    bench.signal(Signal::Used(Event {
        surface: Surface::Picker,
        serial: late.serial,
        action: Action::Used(
            "profile:chrome:Profile 1".into(),
            Change::Pressed(Vec::new()),
        ),
    }));
    assert_eq!(bench.opened(), expected);
}

#[test]
fn escape_closes_the_picker_and_opens_nothing() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/"]);
    let serial = bench.picker.as_ref().unwrap().serial;
    bench.signal(Signal::Used(Event {
        surface: Surface::Picker,
        serial,
        action: Action::Dismissed,
    }));
    assert!(bench.picker.is_none());
    assert_eq!(bench.opened(), []);
}

#[test]
fn links_that_come_together_are_one_question_and_later_ones_wait() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/", "https://b.example/"]);
    let note = |bench: &Bench| bench.picker().note.clone().unwrap().1;
    assert_eq!(note(&bench), "Opens 2 links");
    bench.click(&["https://c.example/"]);
    assert_eq!(bench.picker().link.as_deref(), Some("https://a.example/"));
    assert!(note(&bench).contains("more are waiting"));

    bench.choose("browser:firefox");
    assert_eq!(bench.picker().link.as_deref(), Some("https://c.example/"));
    assert_eq!(bench.picker().note, None);
    bench.choose("browser:safari");
    assert!(bench.picker.is_none());
    assert_eq!(
        bench.opened(),
        [
            to("Firefox", &["https://a.example/", "https://b.example/"]),
            to("Safari", &["https://c.example/"]),
        ]
    );
}

#[test]
fn a_held_key_opens_in_the_background() {
    for (platform, modifier) in [
        (Platform::Macos, Modifier::Command),
        (Platform::Linux, Modifier::Control),
        (Platform::Windows, Modifier::Control),
    ] {
        let mut bench = Bench::on(platform, |settings| settings.primary = Some(Target::Prompt));
        bench.click(&["https://a.example/"]);
        bench.press(Surface::Picker, "browser:firefox", &[modifier]);
        let launched = bench.system.launched.borrow();
        assert!(launched[0].options.background, "{platform:?}");
        assert!(!launched[0].options.new_window);
    }
}

#[test]
fn the_context_menu_opens_another_window_or_a_private_one() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/"]);
    bench.choose("browser:firefox/new-window");
    bench.click(&["https://b.example/"]);
    bench.choose("browser:firefox/private");
    assert!(bench.system.launched.borrow()[0].options.new_window);
    assert_eq!(
        bench.opened()[1],
        to("Firefox (private window)", &["https://b.example/"])
    );
    // Safari has neither, so its menu has only the rule.
    bench.click(&["https://c.example/"]);
    let safari = bench.picker().entries.last().unwrap();
    assert_eq!(safari.menu.len(), 1);
}

#[test]
fn a_choice_with_shift_makes_a_rule_and_says_so() {
    let mut bench = Bench::asking();
    bench.click(&["https://www.docs.example/one"]);
    bench.press(Surface::Picker, "browser:firefox", &[Modifier::Shift]);
    assert_eq!(bench.app.settings().rules.len(), 1);
    assert_eq!(
        bench.told,
        ["A new rule opens links to docs.example in Firefox."]
    );
    // The next link needs no question.
    bench.click(&["https://docs.example/two"]);
    assert!(bench.picker.is_none());
    assert_eq!(bench.opened().len(), 2);
    assert_eq!(bench.opened()[1].0, "Firefox");
}

#[test]
fn a_rule_that_exists_is_named_instead_of_added() {
    let mut rule = Rule::new("r", "Docs", Target::browser("firefox"));
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["docs.example"])];
    let mut bench = Bench::new(move |settings| {
        settings.primary = Some(Target::Prompt);
        // A rule of the user that asks comes first.
        let mut ask = Rule::new("ask", "Ask", Target::Prompt);
        ask.matchers = vec![Matcher::new(MatcherKind::Contains, &["docs"])];
        settings.rules = vec![ask, rule];
    });
    bench.click(&["https://docs.example/"]);
    let rule_entry = |bench: &Bench, key: &str| {
        let picker = bench.picker();
        let entry = picker
            .entries
            .iter()
            .find(|entry| entry.key.as_str() == key);
        match entry.unwrap().menu.last() {
            Some(Entry::Command(command)) => command.clone(),
            other => panic!("{other:?}"),
        }
    };
    assert!(!rule_entry(&bench, "browser:firefox").enabled);
    assert!(rule_entry(&bench, "browser:safari").enabled);

    bench.press(Surface::Picker, "browser:firefox", &[Modifier::Shift]);
    assert_eq!(bench.app.settings().rules.len(), 2);
    assert!(bench.told[0].contains("already"), "{:?}", bench.told);

    // For another browser there is a new rule, before the one that asked.
    bench.click(&["https://docs.example/"]);
    bench.choose("browser:safari/rule");
    let ids: Vec<&str> = bench
        .app
        .settings()
        .rules
        .iter()
        .map(|rule| rule.id.as_str())
        .collect();
    assert_eq!(ids, ["rule-1", "ask", "r"]);
    bench.click(&["https://docs.example/"]);
    assert_eq!(bench.opened().last().unwrap().0, "Safari");
}

#[test]
fn copying_takes_the_link_and_closes_the_picker() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/", "https://b.example/"]);
    bench.choose("share");
    assert!(bench.picker.is_some());
    bench.choose("copy");
    assert!(bench.picker.is_none());
    assert_eq!(
        bench.system.clipboard.borrow().as_deref(),
        Some("https://a.example/\nhttps://b.example/")
    );
    assert_eq!(bench.opened(), []);
}

#[test]
fn the_look_of_the_picker_follows_the_settings_at_once() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/"]);
    let work = |bench: &Bench| bench.picker().entries[3].clone();
    assert_eq!(
        work(&bench).badge,
        Some(viareto_ui_model::Badge::Initials("W".into()))
    );
    assert!(bench.picker().show_names);
    bench.choose("browser:firefox");

    let mut settings = bench.app.settings().clone();
    settings.picker.link = false;
    settings.picker.names = false;
    settings.picker.badges = false;
    settings.picker.icon_size = viareto_core::settings::IconSize::Large;
    settings.browsers = vec![viareto_core::settings::Shown {
        target: Target::browser("safari"),
        shown: true,
        letter: Some('s'),
        extra: Default::default(),
    }];
    // The command-line program writes the same file.
    bench.app.file.store().files.borrow_mut().insert(
        viareto_core::ports::Record::Settings.file_name().to_owned(),
        write(&settings),
    );
    bench.click(&["https://a.example/"]);
    let picker = bench.picker();
    assert_eq!(picker.link, None);
    assert!(!picker.show_names);
    assert_eq!(picker.icon_size, viareto_ui_model::Size::Large);
    assert_eq!(picker.entries[0].key.as_str(), "browser:safari");
    assert_eq!(picker.entries[0].letter, Some('s'));
    assert!(picker.entries.iter().all(|entry| entry.badge.is_none()));
}

#[test]
fn a_browser_that_fails_is_replaced_and_the_user_can_read_why() {
    let mut bench = Bench::asking();
    bench.system.broken.borrow_mut().push("safari".into());
    bench.click(&["https://a.example/"]);
    bench.choose("browser:safari");
    assert_eq!(bench.opened(), [to("Firefox", &["https://a.example/"])]);
    assert!(!bench.told.is_empty());

    bench.press(Surface::TrayMenu, "messages", &[]);
    let dialog = bench.tray.as_ref().unwrap().dialog.clone();
    let Some(Dialog::Alert(alert)) = dialog else {
        panic!("{dialog:?}");
    };
    assert!(alert.text.contains("Safari"), "{}", alert.text);
    bench.press(Surface::TrayMenu, "close", &[]);
    assert_eq!(bench.tray.as_ref().unwrap().dialog, None);
    assert!(!bench.commands().0.contains(&"messages".to_owned()));
}

#[test]
fn the_menu_sets_the_primary_browser_and_starts_browsers() {
    let mut bench = Bench::new(|_| {});
    let (keys, checked) = bench.commands();
    assert_eq!(
        keys,
        [
            "become-default",
            "primary/browser:firefox",
            "primary/browser:chrome",
            "primary/profile:chrome:Default",
            "primary/profile:chrome:Profile 1",
            "primary/browser:safari",
            "primary/prompt",
            "open-copied",
            "feedback",
            "quit",
        ]
    );
    assert_eq!(checked, ["primary/browser:firefox"]);

    bench.press(Surface::TrayMenu, "primary/browser:safari", &[]);
    assert_eq!(bench.commands().1, ["primary/browser:safari"]);
    let stored = bench
        .app
        .file
        .store()
        .content(viareto_core::ports::Record::Settings);
    assert!(stored.unwrap().contains("safari"));

    bench.press(
        Surface::TrayMenu,
        "primary/browser:firefox",
        &[Modifier::Alt],
    );
    assert_eq!(bench.commands().1, ["primary/browser:safari"]);
    assert_eq!(bench.opened(), [to("Firefox", &[])]);

    bench.press(Surface::TrayMenu, "primary/prompt", &[]);
    assert_eq!(bench.app.settings().primary, Some(Target::Prompt));
    assert_eq!(bench.commands().1, ["primary/prompt"]);
}

#[test]
fn the_menu_shows_what_is_installed_when_it_opens() {
    let mut bench = Bench::new(|_| {});
    bench.system.browsers.borrow_mut().remove(0);
    *bench.system.default_browser.borrow_mut() = Availability::Available(DefaultBrowser {
        http: true,
        https: true,
        current: None,
    });
    bench.signal(Signal::Opening(Surface::TrayMenu));
    let (keys, checked) = bench.commands();
    assert!(!keys.iter().any(|key| key.contains("firefox")));
    assert!(!keys.contains(&"become-default".to_owned()));
    assert_eq!(checked, ["primary/browser:chrome"]);
}

#[test]
fn the_icon_can_be_the_one_of_the_primary_browser() {
    let mut bench = Bench::new(|settings| {
        settings.tray.icon = viareto_core::settings::TrayIcon::PrimaryBrowser;
        settings.primary = Some(Target::browser("safari"));
    });
    let id = |bench: &Bench| match &bench.tray().icon {
        viareto_ui_model::Icon::App { id, .. } => id.clone(),
        other => format!("{other:?}"),
    };
    assert_eq!(id(&bench), "safari");
    bench.press(Surface::TrayMenu, "primary/browser:firefox", &[]);
    assert_eq!(id(&bench), "firefox");
    bench.press(Surface::TrayMenu, "primary/prompt", &[]);
    assert_eq!(id(&bench), "Symbol(Ask)");
}

#[test]
fn the_copied_link_opens_and_other_text_does_not() {
    let mut bench = Bench::new(|_| {});
    *bench.system.clipboard.borrow_mut() = Some("  https://a.example/ \n".to_owned());
    bench.press(Surface::TrayMenu, "open-copied", &[]);
    assert_eq!(bench.opened(), [to("Firefox", &["https://a.example/"])]);
    *bench.system.clipboard.borrow_mut() = Some("a shopping list".to_owned());
    bench.press(Surface::TrayMenu, "open-copied", &[]);
    assert_eq!(bench.opened().len(), 1);
    assert_eq!(bench.told, ["There is no link on the clipboard."]);
}

#[test]
fn the_sender_of_a_link_reaches_the_rules() {
    let mut bench = Bench::new(|settings| {
        let mut rule = Rule::new("r", "Mail", Target::browser("safari"));
        rule.sources = vec![viareto_core::rules::SourceMatch {
            app: "com.example.mail".into(),
            label: None,
            extra: Default::default(),
        }];
        settings.rules = vec![rule];
    });
    let mut arrived = Arrived {
        links: vec!["https://a.example/".to_owned()],
        ..Arrived::default()
    };
    bench.signal(Signal::Arrived(arrived.clone()));
    arrived.sender = Some(Sender {
        id: "com.example.mail".to_owned(),
        name: "Mail".to_owned(),
    });
    bench.signal(Signal::Arrived(arrived));
    let places: Vec<String> = bench.opened().into_iter().map(|(place, _)| place).collect();
    assert_eq!(places, ["Firefox", "Safari"]);
}

#[test]
fn the_keys_held_at_the_click_count() {
    let mut bench = Bench::new(|settings| {
        settings.alternative = Target::browser("safari");
        settings.alternative_key = Some(HeldKey::Alt);
    });
    let arrived = Arrived {
        links: vec!["https://a.example/".to_owned()],
        ..Arrived::default()
    };
    bench.send(Message::Signal(
        Signal::Arrived(arrived),
        Availability::Available(Keys::NONE.with(HeldKey::Alt)),
    ));
    assert_eq!(bench.opened()[0].0, "Safari");
}

#[test]
fn quitting_waits_for_links_on_their_way() {
    let mut bench = Bench::asking();
    bench.click(&["https://a.example/"]);
    bench.click(&["https://b.example/"]);
    bench.hold = true;
    bench.click(&["https://c.example/"]);
    bench.press(Surface::TrayMenu, "quit", &[]);
    assert!(bench.picker.is_none());
    assert_eq!(bench.quits, 0);
    bench.hold = false;
    while let Some(job) = bench.held.pop() {
        bench.run(job);
    }
    assert_eq!(bench.quits, 1);
    // The one in front of the user is closed. The others open somewhere.
    let mut links: Vec<String> = bench
        .opened()
        .into_iter()
        .flat_map(|(_, links)| links)
        .collect();
    links.sort();
    assert_eq!(links, ["https://b.example/", "https://c.example/"]);
}

#[test]
fn becoming_the_default_browser_is_up_to_the_shell() {
    let mut bench = Bench::new(|_| {});
    bench.press(Surface::TrayMenu, "become-default", &[]);
    assert_eq!(bench.claims, 1);
}

#[test]
fn a_machine_without_a_browser_still_says_what_is_wrong() {
    let mut bench = Bench::asking();
    bench.system.browsers.borrow_mut().clear();
    bench.click(&["https://a.example/"]);
    assert!(bench.picker.is_none());
    assert!(!bench.told.is_empty());
}
