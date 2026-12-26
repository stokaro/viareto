//! The modes: their page and the sheet for one, the menu, the shortcut, the
//! schedule and the browser for a while. The bench begins on a Wednesday at
//! 10:00.

use viareto_core::modes::{self, DEFAULT, Mode, Period, TimeOfDay, Weekday};
use viareto_core::ports::{Calendar, Zone};
use viareto_core::rules::file;
use viareto_core::shortcuts::{Place, Shortcut as Keyed};
use viareto_ui_model::{Alert, Sheet, Submenu, Time};

use super::super::modes::{Moment, written};
use super::*;

const LINK: &str = "https://a.example/";

fn hour(hour: u16) -> TimeOfDay {
    TimeOfDay::new(hour, 0).unwrap()
}

fn mode(id: &str, name: &str, primary: Option<&str>) -> Mode {
    Mode {
        id: id.to_owned(),
        name: name.to_owned(),
        primary: primary.map(Target::browser),
        ..Mode::default()
    }
}

/// Work has Chrome, and Home the browser of the default mode.
fn two_modes(settings: &mut Settings) {
    settings.primary = Some(Target::browser("firefox"));
    settings.modes = vec![mode("w", "Work", Some("chrome")), mode("h", "Home", None)];
}

fn at_work(from: u16, to: u16) -> impl Fn(&mut Settings) {
    move |settings| {
        two_modes(settings);
        settings.modes[0].schedule = vec![Period::new(&Weekday::ALL, hour(from), hour(to))];
    }
}

fn pressed() -> Change {
    Change::Pressed(Vec::new())
}

fn chosen(key: &str) -> Change {
    Change::Chosen(key.into())
}

fn typed(text: &str) -> Change {
    Change::Typed(text.to_owned())
}

fn next_mode() -> Signal {
    Signal::Shortcut {
        key: "key-next-mode".into(),
        closed_menu: false,
    }
}

impl Bench {
    fn modes_page(&mut self) {
        self.press(Surface::TrayMenu, "settings", &[]);
        self.set("modes", pressed());
    }

    fn submenu(&self, label: &str) -> Option<&Submenu> {
        let mut entries = self.tray().entries.iter();
        entries.find_map(|entry| match entry {
            Entry::Submenu(submenu) if submenu.label.starts_with(label) => Some(submenu),
            _ => None,
        })
    }

    /// What the menu says about the browser for a while.
    fn while_heading(&self) -> &str {
        let headings = headings(&self.tray().entries).into_iter();
        let mut left = headings.filter(|text| text.ends_with(" left"));
        left.next().unwrap_or_default()
    }

    /// The label of the submenu for the modes, and what it says about them.
    fn now(&self) -> (&str, Vec<&str>) {
        let submenu = self.submenu("Mode: ").expect("there are modes");
        (&submenu.label, headings(&submenu.entries))
    }

    fn used_browser(&mut self) -> String {
        self.click(&[LINK]);
        self.opened().last().unwrap().0.clone()
    }

    fn pass(&mut self, minutes: u64) {
        self.calendar.pass(Duration::from_secs(minutes * 60));
    }

    /// The time of the last tick that the application asked for is over.
    fn tick(&mut self) {
        let (number, _) = *self.ticks.last().expect("it wants to be woken");
        self.send(Message::Ticked(number));
    }

    fn mode_sheet(&self) -> &Sheet {
        match self.dialog() {
            Some(Dialog::Sheet(sheet)) => sheet,
            other => panic!("{other:?}"),
        }
    }

    fn sheet_row(&self, key: &str) -> Option<&Row> {
        let rows = self.mode_sheet().sections.iter();
        let mut rows = rows.flat_map(|section| &section.rows);
        rows.find(|row| row.key.as_str() == key)
    }

    fn mode_question(&self) -> &Alert {
        match self.dialog() {
            Some(Dialog::Alert(alert)) => alert,
            other => panic!("{other:?}"),
        }
    }

    fn own_modes(&self) -> &[Mode] {
        &self.app.settings().modes
    }

    fn change_rule(&mut self, key: &str, change: Change) {
        self.act(Surface::RuleEditor, Action::Used(key.into(), change));
    }
}

fn headings(entries: &[Entry]) -> Vec<&str> {
    let headings = entries.iter().filter_map(|entry| match entry {
        Entry::Heading(text) => Some(text.as_str()),
        _ => None,
    });
    headings.collect()
}

fn keys(entries: &[Entry]) -> Vec<&str> {
    let keys = entries.iter().filter_map(|entry| match entry {
        Entry::Command(command) => Some(command.key.as_str()),
        _ => None,
    });
    keys.collect()
}

#[test]
fn without_a_mode_there_is_only_the_page() {
    let rule = Rule::new("a", "A", Target::Prompt);
    let mut bench = Bench::new(|settings| settings.rules = vec![rule]);
    assert!(bench.submenu("Mode").is_none());
    assert!(bench.submenu("For a While").is_none());
    assert_eq!(bench.tray().label, "Viareto");
    assert!(bench.ticks.is_empty());
    bench.press(Surface::TrayMenu, "settings", &[]);
    assert!(find_row(bench.form(), "key-next-mode").is_none());
    assert!(!format!("{:?}", bench.row("primary").help).contains("mode"));

    bench.set("modes", pressed());
    assert_eq!(bench.form().page.as_str(), "modes");
    assert!(find_row(bench.form(), "mode").is_none());
    assert!(bench.items("mode-list").is_empty());
    bench.set("rules", pressed());
    bench.set("rule-add", pressed());
    let editor = form(bench.editor.as_ref().unwrap());
    let titles = editor.pages[0].sections.iter();
    let mut titles = titles.filter_map(|section| section.title.as_deref());
    assert!(titles.all(|title| title != "Modes"));
}

#[test]
fn a_mode_is_added_with_browsers_and_times() {
    let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("firefox")));
    bench.modes_page();
    bench.set("mode-add", pressed());
    assert_eq!(bench.mode_sheet().title, "New Mode");
    assert_eq!(bench.sheet_row("mode-name").unwrap().problem, None);
    bench.set("mode-save", pressed());
    let problem = |bench: &Bench, key: &str| bench.sheet_row(key).unwrap().problem.clone();
    assert!(problem(&bench, "mode-name").unwrap().contains("name"));
    bench.set("mode-name", typed("default"));
    let taken = "Another mode has this name.";
    assert_eq!(problem(&bench, "mode-name").as_deref(), Some(taken));
    bench.set("mode-name", typed(" Work "));
    assert_eq!(problem(&bench, "mode-name"), None);

    // The page behind the sheet has a control with the name `primary`.
    bench.set("mode-primary", chosen("browser:chrome"));
    bench.set("mode-alternative", chosen("prompt"));
    bench.set("mode-alternative", chosen("same"));

    // Nine to five on work days, until the user changes it.
    bench.set("mode-add-period", pressed());
    let from = bench.sheet_row("mode-period/0/from").unwrap();
    assert_eq!(from.control, Control::Time(Time { hour: 9, minute: 0 }));
    assert!(bench.sheet_row("mode-period/0/day/Monday").is_none());
    bench.set("mode-period/0/days", chosen("some-days"));
    for day in Weekday::ALL {
        let key = format!("mode-period/0/day/{}", day.name());
        bench.set(&key, Change::Switched(false));
    }
    bench.set("mode-save", pressed());
    assert!(problem(&bench, "mode-period/0/days").is_some());
    for day in ["Wednesday", "Tuesday"] {
        bench.set(&format!("mode-period/0/day/{day}"), Change::Switched(true));
    }
    let night = Time {
        hour: 6,
        minute: 30,
    };
    bench.set("mode-period/0/to", Change::Timed(night));
    let to = bench.sheet_row("mode-period/0/to").unwrap();
    assert_eq!(to.help.as_deref(), Some("On the next day."));
    bench.set("mode-add-period", pressed());
    bench.set("mode-period/1/remove", pressed());
    assert!(bench.sheet_row("mode-period/1/days").is_none());
    bench.set("mode-save", pressed());

    assert_eq!(bench.dialog(), None);
    let [mode] = bench.own_modes() else {
        panic!("{:?}", bench.own_modes());
    };
    assert_eq!((&*mode.name, mode.alternative.as_ref()), ("Work", None));
    assert_eq!(mode.primary, Some(Target::browser("chrome")));
    let half_past = TimeOfDay::new(6, 30).unwrap();
    let days = [Weekday::Tuesday, Weekday::Wednesday];
    assert_eq!(mode.schedule, [Period::new(&days, hour(9), half_past)]);
    let line = bench.items("mode-list")[0].clone();
    let detail = "Chrome · Tuesday and Wednesday, 09:00 to 06:30";
    assert_eq!(
        (&*line.label, line.detail.as_deref()),
        ("Work", Some(detail))
    );

    // It is ten o'clock on a Wednesday.
    assert_eq!(bench.now().0, "Mode: Work");
    assert_eq!(bench.used_browser(), "Chrome");

    // The same sheet changes it.
    let item = line.key;
    bench.set("mode-list", Change::Opened(item.clone()));
    assert_eq!(bench.mode_sheet().title, "Edit Mode");
    bench.set("mode-name", typed("Job"));
    bench.set("cancel", pressed());
    assert_eq!(bench.own_modes()[0].name, "Work");
    bench.press(Surface::Settings, item.part("edit").as_str(), &[]);
    bench.set("mode-name", typed("Job"));
    bench.set("mode-save", pressed());
    assert_eq!(bench.own_modes()[0].name, "Job");
    assert_eq!(bench.own_modes().len(), 1);
}

#[test]
fn the_menu_the_page_and_the_shortcut_switch_the_mode() {
    let mut bench = Bench::new(two_modes);
    assert_eq!(bench.now(), ("Mode: Default", vec![]));
    assert_eq!(bench.tray().label, "Viareto, mode Default");
    let modes = &bench.submenu("Mode: ").unwrap().entries;
    assert_eq!(keys(modes), ["mode/default", "mode/w", "mode/h"]);
    assert_eq!(bench.used_browser(), "Firefox");

    bench.press(Surface::TrayMenu, "mode/w", &[]);
    assert_eq!(bench.now(), ("Mode: Work", vec![]));
    assert_eq!(bench.used_browser(), "Chrome");
    assert_eq!(bench.commands().1, ["primary/browser:chrome"]);
    assert!(bench.ticks.is_empty(), "nothing changes by itself");

    // It is the same after a restart.
    let files = bench.app.file.store().files.borrow().clone();
    let store = FakeStore {
        files: files.into(),
        ..FakeStore::default()
    };
    let mut bench = Bench::with(store, Platform::Macos, |_| {});
    assert_eq!(bench.used_browser(), "Chrome");

    // What the user chooses in the menu belongs to this mode.
    bench.press(Surface::TrayMenu, "primary/browser:safari", &[]);
    assert_eq!(
        bench.own_modes()[0].primary,
        Some(Target::browser("safari"))
    );
    let firefox = Some(Target::browser("firefox"));
    assert_eq!(bench.app.settings().primary, firefox);

    bench.modes_page();
    bench.set("mode", chosen("mode/h"));
    assert_eq!(bench.now().0, "Mode: Home");
    assert_eq!(bench.used_browser(), "Firefox");

    // Nobody sees the menu after the keys, so a notice says it.
    bench.signal(next_mode());
    assert_eq!(bench.now().0, "Mode: Default");
    bench.signal(next_mode());
    let [notice] = &bench.notices[..] else {
        panic!("{:?}", bench.notices);
    };
    assert_eq!(notice.title, "Mode: Work");
    assert_eq!(notice.text, "Links without a rule open in Safari.");
}

#[test]
fn a_schedule_switches_at_its_times() {
    let mut bench = Bench::new(at_work(9, 11));
    let until = "By schedule until 11:00, then Default";
    assert_eq!(bench.now(), ("Mode: Work", vec![until]));
    // The computer may sleep, so it looks again within a minute.
    assert_eq!(bench.ticks, [(1, Duration::from_secs(60))]);
    bench.pass(30);
    bench.tick();
    assert_eq!(bench.ticks.len(), 2);

    // A link does not wait for the next look.
    bench.pass(30);
    assert_eq!(bench.used_browser(), "Firefox");
    bench.tick();
    let next = "By schedule until Thursday 09:00, then Work";
    assert_eq!(bench.now(), ("Mode: Default", vec![next]));

    // A switch by the user holds until then.
    bench.press(Surface::TrayMenu, "mode/h", &[]);
    let chosen = "Chosen by you until Thursday 09:00, then Work";
    assert_eq!(bench.now(), ("Mode: Home", vec![chosen]));
    bench.pass(21 * 60);
    bench.tick();
    assert_eq!(
        bench.now(),
        ("Mode: Home", vec!["Chosen by you until 09:00, then Work"])
    );
    bench.pass(60);
    bench.tick();
    assert_eq!(bench.now(), ("Mode: Work", vec![until]));

    // Or until the user leaves it to the schedule.
    bench.press(Surface::TrayMenu, "mode/default", &[]);
    assert_eq!(bench.used_browser(), "Firefox");
    bench.press(Surface::TrayMenu, "mode-follow", &[]);
    assert_eq!(bench.used_browser(), "Chrome");
    let modes = &bench.submenu("Mode: ").unwrap().entries;
    assert!(!keys(modes).contains(&"mode-follow"));
}

#[test]
fn an_old_tick_does_nothing() {
    let mut bench = Bench::new(at_work(9, 11));
    let (old, _) = bench.ticks[0];
    bench.pass(1);
    bench.tick();
    let count = bench.ticks.len();
    bench.send(Message::Ticked(old));
    assert_eq!(bench.ticks.len(), count);
}

#[test]
fn a_browser_opens_the_links_for_a_while() {
    let mut bench = Bench::new(two_modes);
    let whiles = bench.submenu("For a While").unwrap();
    let labels = whiles.entries.iter().map(|entry| match entry {
        Entry::Submenu(submenu) => (submenu.label.as_str(), keys(&submenu.entries).len()),
        other => panic!("{other:?}"),
    });
    let labels: Vec<_> = labels.collect();
    assert_eq!(labels, [("30 Minutes", 6), ("2 Hours", 6)]);
    bench.press(Surface::TrayMenu, "while/30/browser:safari", &[]);
    assert_eq!(bench.while_heading(), "Safari until 10:30, 30 minutes left");
    assert!(bench.submenu("For a While").is_none());
    assert_eq!(
        bench.tray().label,
        "Viareto, mode Default, Safari until 10:30"
    );
    assert_eq!(bench.used_browser(), "Safari");

    // Another mode does not end it.
    bench.press(Surface::TrayMenu, "mode/w", &[]);
    bench.pass(10);
    bench.tick();
    assert_eq!(bench.while_heading(), "Safari until 10:30, 20 minutes left");
    bench.press(Surface::TrayMenu, "while/more", &[]);
    assert_eq!(bench.while_heading(), "Safari until 11:00, 50 minutes left");
    assert_eq!(bench.used_browser(), "Safari");
    bench.press(Surface::TrayMenu, "settings", &[]);
    let help = bench.row("primary").help.clone().unwrap();
    assert!(help.ends_with("Until 11:00 that is Safari."), "{help}");
    bench.pass(49);
    bench.tick();
    assert_eq!(bench.while_heading(), "Safari until 11:00, 1 minute left");
    bench.pass(1);
    assert_eq!(bench.used_browser(), "Chrome");
    bench.tick();
    assert!(bench.submenu("For a While").is_some());

    // The picker for two hours, and the user ends it.
    bench.press(Surface::TrayMenu, "while/120/prompt", &[]);
    let heading = "Ask every time until 13:00, 120 minutes left";
    assert_eq!(bench.while_heading(), heading);
    bench.click(&[LINK]);
    assert!(bench.picker.is_some());
    bench.choose("browser:firefox");
    bench.press(Surface::TrayMenu, "while/end", &[]);
    assert_eq!(bench.used_browser(), "Chrome");
    assert!(bench.app.settings().for_now.is_none());
}

/// The command line can do this without a mode.
#[test]
fn a_while_without_modes_can_be_ended() {
    let mut bench = Bench::new(|_| {});
    let end = bench.calendar.now() + Duration::from_secs(600);
    bench.edit_file(|settings| settings.lend(Target::browser("safari"), end));
    bench.signal(Signal::Opening(Surface::TrayMenu));
    assert_eq!(bench.while_heading(), "Safari until 10:10, 10 minutes left");
    assert!(bench.submenu("Mode").is_none());
    bench.press(Surface::TrayMenu, "while/end", &[]);
    assert_eq!(bench.while_heading(), "");
}

#[test]
fn a_focus_session_has_its_mode() {
    let mut bench = Bench::on(Platform::Windows, |settings| {
        two_modes(settings);
        settings.modes[0].focus_session = true;
    });
    bench.send(Message::FocusSession(false));
    bench.press(Surface::TrayMenu, "mode/h", &[]);
    bench.send(Message::FocusSession(true));
    let why = "As long as the Focus is on";
    assert_eq!(bench.now(), ("Mode: Work", vec![why]));
    assert_eq!(bench.used_browser(), "Chrome");
    // The mode from before comes back.
    bench.send(Message::FocusSession(false));
    assert_eq!(bench.now().0, "Mode: Home");

    // What the user switches counts more.
    bench.send(Message::FocusSession(true));
    bench.press(Surface::TrayMenu, "mode/default", &[]);
    assert_eq!(bench.now(), ("Mode: Default", vec![]));
    bench.send(Message::FocusSession(false));
    assert_eq!(bench.now(), ("Mode: Default", vec![]));

    // The switch for it is there where the system has such sessions, and it
    // counts for the session that is on.
    bench.modes_page();
    let open = |bench: &mut Bench, at: usize| {
        let item = bench.items("mode-list")[at].key.clone();
        bench.set("mode-list", Change::Opened(item));
    };
    open(&mut bench, 0);
    assert!(bench.sheet_row("mode-focus-session").is_none());
    bench.set("cancel", pressed());
    bench.press(Surface::TrayMenu, "quit", &[]);

    let session = Availability::Available(true);
    let prepare = |system: &FakeSystem| *system.focus_session.borrow_mut() = session;
    let mut bench = Bench::started(Platform::Windows, true, prepare, two_modes);
    bench.send(Message::FocusSession(true));
    assert_eq!(bench.now().0, "Mode: Default");
    bench.modes_page();
    open(&mut bench, 1);
    bench.set("mode-focus-session", Change::Switched(true));
    bench.set("mode-save", pressed());
    assert_eq!(bench.now(), ("Mode: Home", vec![why]));
    open(&mut bench, 1);
    bench.set("mode-focus-session", Change::Switched(false));
    bench.set("mode-save", pressed());
    assert_eq!(bench.now(), ("Mode: Default", vec![]));
}

#[test]
fn a_rule_can_be_limited_to_modes() {
    let rule = |id: &str, target: &str| {
        let mut rule = Rule::new(id, id, Target::browser(target));
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["a.example"])];
        rule
    };
    let mut bench = Bench::new(|settings| {
        two_modes(settings);
        settings.rules = vec![rule("one", "safari")];
    });
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("rules", pressed());
    let line = |bench: &Bench| bench.items("rule-list")[0].clone();
    let first = line(&bench);
    bench.set("rule-list", Change::Opened(first.key.clone()));
    let row = |bench: &Bench, key: &str| {
        let row = find_row(form(bench.editor.as_ref().unwrap()), key).unwrap();
        (row.control.clone(), row.enabled)
    };
    for mode in ["in-mode/default", "in-mode/w", "in-mode/h"] {
        assert_eq!(row(&bench, mode), (Control::Switch(true), true));
    }
    bench.change_rule("in-mode/default", Change::Switched(false));
    bench.change_rule("in-mode/h", Change::Switched(false));
    // One of them has to stay.
    assert_eq!(row(&bench, "in-mode/w"), (Control::Switch(true), false));
    bench.change_rule("save", pressed());
    assert_eq!(bench.app.settings().rules[0].modes, ["w"]);
    let detail = line(&bench).detail.unwrap();
    assert!(detail.ends_with("only in Work"), "{detail}");

    assert_eq!(bench.used_browser(), "Firefox");
    bench.press(Surface::TrayMenu, "mode/w", &[]);
    assert_eq!(bench.used_browser(), "Safari");

    // All of them is no limit.
    bench.set("rule-list", Change::Opened(first.key));
    for mode in ["in-mode/default", "in-mode/h"] {
        bench.change_rule(mode, Change::Switched(true));
    }
    bench.change_rule("save", pressed());
    assert!(bench.app.settings().rules[0].modes.is_empty());
}

#[test]
fn a_deleted_mode_asks_about_its_rules() {
    let limited = |id: &str, modes: &[&str]| {
        let mut rule = Rule::new(id, id, Target::Prompt);
        rule.modes = modes.iter().map(|mode| (*mode).to_owned()).collect();
        rule
    };
    let bench = || {
        let mut bench = Bench::new(|settings| {
            two_modes(settings);
            settings.rules = vec![limited("a", &["w"]), limited("b", &["w", "h"])];
        });
        bench.modes_page();
        bench
    };
    let remove = |bench: &mut Bench, at: usize| {
        let item = bench.items("mode-list")[at].key.clone();
        bench.set("mode-list", Change::Removed(vec![item]));
    };
    let rules = |bench: &Bench| -> Vec<(String, Vec<String>)> {
        let rules = bench.app.settings().rules.iter();
        rules
            .map(|rule| (rule.id.clone(), rule.modes.clone()))
            .collect()
    };
    let only = |id: &str, modes: &[&str]| {
        let modes = modes.iter().map(|mode| (*mode).to_owned());
        (id.to_owned(), modes.collect::<Vec<_>>())
    };

    let mut asked = bench();
    remove(&mut asked, 0);
    let alert = asked.mode_question();
    assert_eq!(alert.title, "Delete the mode “Work”?");
    assert!(alert.text.starts_with("1 rule applies only in this mode."));
    asked.set("cancel", pressed());
    assert_eq!(asked.own_modes().len(), 2);
    remove(&mut asked, 0);
    asked.set("mode-keep-rules", pressed());
    assert_eq!(rules(&asked), [only("a", &[]), only("b", &["h"])]);
    assert_eq!(asked.own_modes().len(), 1);

    let mut asked = bench();
    remove(&mut asked, 0);
    asked.set("mode-delete-rules", pressed());
    assert_eq!(rules(&asked), [only("b", &["h"])]);

    // No rule is only in this one.
    let mut asked = bench();
    remove(&mut asked, 1);
    assert_eq!(asked.dialog(), None);
    assert_eq!(rules(&asked), [only("a", &["w"]), only("b", &["w"])]);
}

#[test]
fn the_upper_mode_counts_when_times_overlap() {
    let mut bench = Bench::new(|settings| {
        at_work(9, 17)(settings);
        settings.modes[1].schedule = settings.modes[0].schedule.clone();
    });
    assert_eq!(bench.now().0, "Mode: Work");
    bench.modes_page();
    let [work, home] = [0, 1].map(|at| bench.items("mode-list")[at].key.clone());
    let moved = Change::Moved {
        item: home,
        before: Some(work),
    };
    bench.set("mode-list", moved);
    assert_eq!(bench.now().0, "Mode: Home");
}

#[test]
fn a_file_with_rules_brings_its_modes() {
    let mut rule = Rule::new("a", "A", Target::browser("safari"));
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["a.example"])];
    rule.modes = vec!["x".to_owned(), "w".to_owned()];
    let modes = [
        mode("x", "Travel", None),
        mode("w", "Other computer", Some("chrome")),
    ];
    let mut bench = Bench::new(two_modes);
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("rules", pressed());
    let path = PathBuf::from("/rules.viareto-rules");
    let content = file::write(std::slice::from_ref(&rule), &modes, None);
    let mut files = bench.system.files.borrow_mut();
    files.insert(path.clone(), content);
    drop(files);
    bench.set("rule-import", pressed());
    bench.set("import-file", Change::Files(vec![path]));
    let text = format!("{:?}", bench.mode_sheet());
    assert!(text.contains("Travel"), "{text}");
    bench.set("import-add", pressed());
    let names: Vec<&str> = bench.own_modes().iter().map(|mode| &*mode.name).collect();
    assert_eq!(names, ["Work", "Home", "Travel", "Other computer"]);
    let of_rule = &bench.app.settings().rules[0].modes;
    let id = |at: usize| bench.own_modes()[at].id.clone();
    assert_eq!(*of_rule, [id(2), id(3)]);
}

#[test]
fn the_log_names_the_mode() {
    let mut bench = Bench::new(at_work(9, 11));
    bench.press(Surface::TrayMenu, "log", &[]);
    bench.click(&[LINK]);
    let lines = bench.cells(Surface::Log);
    let line = lines.iter().find(|line| line[1] == "Mode").unwrap();
    assert_eq!(line[3], "Work, by its schedule");
    // It says nothing to somebody without a mode.
    let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("firefox")));
    bench.press(Surface::TrayMenu, "log", &[]);
    bench.click(&[LINK]);
    let lines = bench.cells(Surface::Log);
    assert!(lines.iter().all(|line| line[1] != "Mode"), "{lines:?}");
}

#[test]
fn the_desktop_asks_for_the_keys_of_modes_only_with_modes() {
    let names = |wishes: &[KeysWish]| -> Vec<String> {
        let [KeysWish::Assign(commands) | KeysWish::Recall(commands)] = wishes else {
            panic!("{wishes:?}");
        };
        commands.iter().map(|(name, _)| name.clone()).collect()
    };
    let has_mode = |wishes: &[KeysWish]| names(wishes).contains(&"key-next-mode".to_owned());
    let mut bench = Bench::on(Platform::Linux, |_| {});
    bench.app.leave_keys_to_desktop();
    bench.signal(Signal::Started);
    bench.wishes.clear();
    bench.send(Message::Keys(Said::Ready { can_change: true }));
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.press(Surface::Settings, "choose-keys", &[]);
    assert!(!has_mode(&bench.wishes));
    bench.wishes.clear();
    bench.send(Message::Keys(Said::Assigned(Ok(Some(Vec::new())))));
    assert!(!bench.app.memory.answered_for_modes);

    // With the first mode there is something new to ask for.
    bench.set("modes", pressed());
    bench.set("mode-add", pressed());
    bench.set("mode-name", typed("Work"));
    bench.set("mode-save", pressed());
    assert!(bench.wishes.is_empty(), "no dialog comes by itself");
    bench.press(Surface::Settings, "choose-keys", &[]);
    assert!(has_mode(&bench.wishes));
    bench.wishes.clear();
    bench.send(Message::Keys(Said::Assigned(Ok(Some(Vec::new())))));
    assert!(bench.app.memory.answered_for_modes);
    bench.press(Surface::Settings, "choose-keys", &[]);
    assert_eq!(bench.wishes, [KeysWish::Change]);
}

#[test]
fn a_shortcut_for_the_modes_is_kept_only_while_there_are_some() {
    let held = Keys::NONE.with(HeldKey::Control).with(HeldKey::Alt);
    let keys = Keyed::new(held, Place::find("KeyN").unwrap());
    let mut bench = Bench::new(|settings| {
        two_modes(settings);
        settings.modes.truncate(1);
        settings.shortcuts.next_mode = Some(keys);
    });
    assert_eq!(bench.listens.len(), 1);
    bench.modes_page();
    let item = bench.items("mode-list")[0].key.clone();
    bench.set("mode-list", Change::Removed(vec![item]));
    assert!(bench.listens.is_empty());
    assert_eq!(bench.app.settings().shortcuts.next_mode, None);
    assert_eq!(bench.app.settings().mode_name(DEFAULT), Some("Default"));
}

/// The clocks of Berlin around the last Sunday of March 2026, when they go
/// from 2:00 to 3:00.
struct Berlin;

const SPRING: i64 = 20_541 * 24 * 3600 + 3600;

impl Zone for Berlin {
    fn offset(&self, second: i64) -> i64 {
        if second < SPRING { 3600 } else { 7200 }
    }
}

impl Calendar for Berlin {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }

    fn day(&self, _: SystemTime) -> String {
        String::new()
    }

    fn time(&self, at: SystemTime, _: bool) -> String {
        format!("{} o'clock", modes::shown(at, self).1)
    }
}

#[test]
fn a_time_is_written_right_when_the_clocks_change() {
    let hours = |seconds: i64| {
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds.try_into().unwrap());
        let moment = Moment {
            at,
            calendar: &Berlin,
            zone: &Berlin,
        };
        [0, 1, 2, 3, 9, 23].map(|hour| written(TimeOfDay::new(hour, 30).unwrap(), moment))
    };
    let expected = [0, 1, 2, 3, 9, 23].map(|hour| format!("{hour:02}:30 o'clock"));
    for at in [-26, -1, 0, 1, 12, 40] {
        assert_eq!(hours(SPRING + at * 3600), expected, "{at}");
    }
}
