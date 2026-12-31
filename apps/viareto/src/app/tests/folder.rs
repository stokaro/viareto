//! Settings in a folder for several computers.

use viareto_core::sync::{Exchanged, FILE_NAME};
use viareto_ui_model::{Alert, FileUse, Tone};

use super::*;

const ROW: &str = "several-computers";

fn pressed() -> Change {
    Change::Pressed(Vec::new())
}

fn work() -> Rule {
    let mut rule = Rule::new("rule-1", "Work", Target::browser("firefox"));
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["work.example"])];
    rule
}

impl Bench {
    /// The settings window at the page Advanced, on a computer with one rule.
    fn alone(name: &str) -> Bench {
        let mut bench = Bench::new(|settings| {
            settings.primary = Some(Target::browser("safari"));
            settings.rules = vec![work()];
        });
        name.clone_into(&mut bench.folder.computer.borrow_mut());
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("advanced", pressed());
        bench
    }

    /// Chooses a folder in the panel.
    fn choose_folder(&mut self) {
        self.set("choose-folder", pressed());
        let Some(Dialog::File(panel)) = self.dialog() else {
            panic!("{:?}", self.dialog());
        };
        assert_eq!(panel.purpose, FileUse::Folder { start: None });
        self.set("folder", Change::Files(vec!["/sync".into()]));
    }

    fn sharing(name: &str) -> Bench {
        let mut bench = Bench::alone(name);
        bench.choose_folder();
        bench
    }

    /// Changes the settings as a window does.
    fn alter(&mut self, change: impl FnOnce(&mut Settings)) {
        self.app.change(change);
        self.send(Message::SettingsChanged);
    }

    fn folder_alert(&self) -> &Alert {
        match self.dialog() {
            Some(Dialog::Alert(alert)) => alert,
            other => panic!("{other:?}"),
        }
    }

    /// The text about the folder.
    fn state(&self) -> (Tone, &str) {
        match &self.row(ROW).control {
            Control::Note { tone, text, .. } => (*tone, text),
            other => panic!("{other:?}"),
        }
    }

    fn in_folder(&self) -> String {
        let content = self.folder.content.borrow().clone();
        String::from_utf8(content.expect("the folder has settings")).unwrap()
    }

    /// The sync tool brings the file of the other computer, and it is time to
    /// look.
    fn receive(&mut self, other: &Bench) {
        *self.folder.content.borrow_mut() = Some(other.in_folder().into_bytes());
        self.send(Message::Look);
    }

    fn rule_names(&self) -> Vec<&str> {
        let rules = &self.app.settings().rules;
        rules.iter().map(|rule| rule.name.as_str()).collect()
    }
}

#[test]
fn an_empty_folder_gets_the_settings_at_once() {
    let mut bench = Bench::alone("aaaa");
    assert_eq!(bench.looks, 0, "nobody looks without a folder");
    bench.choose_folder();
    assert_eq!(bench.dialog(), None);
    assert!(bench.in_folder().contains("work.example"));
    let (tone, text) = bench.state();
    assert_eq!((tone, text.contains("/sync")), (Tone::Plain, true));
    assert_eq!(bench.looks, 1);

    // A change goes there without a wait.
    let writes = bench.folder.writes.get();
    bench.alter(|settings| settings.rules[0].name = "Office".to_owned());
    assert!(bench.in_folder().contains("Office"));
    assert_eq!(bench.folder.writes.get(), writes + 1);
    // A look that finds nothing writes nothing, and there is always one timer.
    for looks in 2..5 {
        bench.send(Message::Look);
        assert_eq!(bench.looks, looks);
    }
    assert_eq!(bench.folder.writes.get(), writes + 1);
}

#[test]
fn a_folder_with_settings_asks_first() {
    let first = Bench::sharing("aaaa");
    for (answer, names) in [
        ("cancel", vec!["Mine"]),
        ("take-folder", vec!["Work"]),
        ("take-folder-and-add", vec!["Work", "Mine"]),
    ] {
        let mut bench = Bench::alone("bbbb");
        bench.alter(|settings| {
            settings.rules[0].name = "Mine".to_owned();
            settings.rules[0].matchers[0].values = vec!["mine.example".to_owned()];
        });
        *bench.folder.content.borrow_mut() = Some(first.in_folder().into_bytes());
        let writes = bench.folder.writes.get();
        bench.choose_folder();
        let question = bench.folder_alert();
        assert!(question.text.contains("one rule"), "{question:?}");
        assert_eq!(question.buttons.len(), 3);
        assert_eq!(bench.folder.writes.get(), writes, "nothing has changed yet");
        bench.set(answer, pressed());
        assert_eq!(bench.dialog(), None);
        assert_eq!(bench.rule_names(), names);
        let is_told = bench.told.iter().any(|text| text.contains("are kept as"));
        assert_eq!(is_told, answer != "cancel");
        assert_eq!(bench.app.file.folder().is_some(), answer != "cancel");
    }
}

#[test]
fn a_change_of_another_computer_shows_in_the_open_window() {
    let mut a = Bench::sharing("aaaa");
    let mut b = Bench::alone("bbbb");
    *b.folder.content.borrow_mut() = Some(a.in_folder().into_bytes());
    b.choose_folder();
    b.set("take-folder", pressed());
    b.set("rules", pressed());
    a.alter(|settings| settings.rules[0].name = "Office".to_owned());
    b.receive(&a);
    assert_eq!(b.rule_names(), ["Office"]);
    let shown = format!("{:?}", b.row("rule-list"));
    assert!(shown.contains("Office"), "{shown}");
    assert_eq!(
        b.told.len(),
        1,
        "only where the old settings are: {:?}",
        b.told
    );

    // Both change the rule, and the user hears of it once on each computer.
    a.alter(|settings| settings.rules[0].name = "From A".to_owned());
    b.alter(|settings| settings.rules[0].name = "From B".to_owned());
    b.receive(&a);
    assert_eq!(b.rule_names().len(), 2);
    let told = |bench: &Bench| {
        let told = bench.told.iter();
        told.filter(|text| text.contains("two computers")).count()
    };
    assert_eq!(told(&b), 1);
    a.receive(&b);
    assert_eq!(
        (a.rule_names(), told(&a)),
        (b.rule_names(), 0),
        "it was settled before"
    );
}

#[test]
fn a_folder_that_is_away_is_told_after_a_minute() {
    let mut bench = Bench::sharing("aaaa");
    let told = |bench: &Bench| {
        let told = bench.told.iter();
        told.filter(|text| text.contains("cannot be used")).count()
    };
    *bench.folder.gone.borrow_mut() = Some("the disk is not there".to_owned());
    bench.send(Message::Look);
    // The page says it at once.
    let (tone, text) = bench.state();
    assert_eq!(tone, Tone::Warning);
    assert!(text.contains("the disk is not there"), "{text}");
    assert_eq!(told(&bench), 0);
    for _ in 0..6 {
        bench.send(Message::Look);
    }
    assert_eq!(told(&bench), 1);
    // Links go on opening, and a change waits.
    bench.click(&["https://work.example/"]);
    assert_eq!(bench.system.opened().len(), 1);
    bench.alter(|settings| settings.links.https = true);
    *bench.folder.gone.borrow_mut() = None;
    bench.send(Message::Look);
    assert_eq!(bench.state().0, Tone::Plain);
    assert!(bench.in_folder().contains("\"https\": true"));
}

#[test]
fn one_look_at_a_time() {
    let mut bench = Bench::sharing("aaaa");
    bench.hold = true;
    let looks = |bench: &Bench| {
        let jobs = bench.held.iter();
        jobs.filter(|job| matches!(job, Job::Exchange)).count()
    };
    bench.send(Message::Look);
    bench.send(Message::Look);
    bench.alter(|settings| settings.links.https = true);
    assert_eq!(looks(&bench), 1, "the folder is slow");
    let told = |bench: &Bench| {
        let told = bench.told.iter();
        told.filter(|text| text.contains("does not answer")).count()
    };
    assert_eq!(told(&bench), 0);
    for _ in 0..5 {
        bench.send(Message::Look);
    }
    assert_eq!((looks(&bench), told(&bench)), (1, 1));
    // What came meanwhile gets a look of its own.
    let done = || Message::Done(Outcome::Exchanged(Ok(Exchanged::default())));
    bench.send(done());
    assert_eq!(looks(&bench), 2);
    // Viareto ends without the slow folder.
    bench.press(Surface::TrayMenu, "quit", &[]);
    assert_eq!(bench.quits, 1);
}

#[test]
fn the_folder_can_be_left() {
    let mut bench = Bench::sharing("aaaa");
    let before = bench.in_folder();
    bench.set("leave-folder", pressed());
    assert_eq!(bench.rule_names(), ["Work"]);
    assert_eq!(bench.in_folder(), before);
    assert!(matches!(bench.row(ROW).control, Control::Buttons(_)));
    let looks = bench.looks;
    bench.send(Message::Look);
    assert_eq!(bench.looks, looks, "nobody looks any more");
    // “Delete Everything” leaves the others their settings too.
    bench.choose_folder();
    bench.set("take-folder", pressed());
    bench.set("delete-data", pressed());
    assert!(bench.folder_alert().text.contains("/sync"));
    let before = bench.in_folder();
    bench.set("delete", pressed());
    assert!(bench.rule_names().is_empty() && bench.app.file.folder().is_none());
    assert_eq!(bench.in_folder(), before);
}

#[test]
fn a_file_that_nobody_can_read_is_not_taken() {
    let mut bench = Bench::alone("aaaa");
    *bench.folder.content.borrow_mut() = Some(b"{ half".to_vec());
    bench.choose_folder();
    let text = &bench.folder_alert().text;
    assert!(text.contains(FILE_NAME), "{text}");
    assert!(bench.app.file.folder().is_none());
    assert_eq!(bench.in_folder(), "{ half");
}

#[test]
fn a_new_rule_stays_selected_when_it_gets_its_identity() {
    let mut bench = Bench::sharing("aaaa");
    bench.set("rules", pressed());
    let list = |bench: &Bench| match &bench.row("rule-list").control {
        Control::Items(items) => items.selected.clone(),
        other => panic!("{other:?}"),
    };
    let first = bench.items("rule-list")[0].key.clone();
    bench.set("rule-list", Change::Selected(vec![first]));
    bench.set("rule-duplicate", pressed());
    let copy = &bench.app.settings().rules[1];
    assert_eq!(copy.id, "rule-2-aaaa");
    assert_eq!(list(&bench), ["rule:rule-2-aaaa".into()]);
}

#[test]
fn a_rule_from_another_system_waits_for_a_destination() {
    let mut mac = Bench::sharing("aaaa");
    mac.alter(|settings| settings.rules[0].target = Target::profile("firefox", "work"));
    let mut bench = Bench::on(Platform::Linux, |settings| {
        settings.primary = Some(Target::browser("safari"));
    });
    "bbbb".clone_into(&mut bench.folder.computer.borrow_mut());
    *bench.folder.content.borrow_mut() = Some(mac.in_folder().into_bytes());
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.choose_folder();
    bench.set("take-folder", pressed());
    bench.set("rules", pressed());
    let line = &bench.items("rule-list")[0];
    assert!(
        line.detail
            .as_deref()
            .unwrap_or_default()
            .contains("No destination yet"),
        "{line:?}"
    );
    assert!(
        line.problem
            .as_deref()
            .unwrap_or_default()
            .contains("no destination on this system"),
        "{line:?}"
    );
    // The link takes the way of one without a rule. Nobody has chosen a
    // primary browser for this system, so it is the first one of the list.
    bench.click(&["https://work.example/"]);
    assert_eq!(bench.system.opened()[0].0, "Firefox");

    // Its name can change without a destination.
    let key = bench.items("rule-list")[0].key.clone();
    bench.set("rule-list", Change::Opened(key.clone()));
    bench.act(
        Surface::RuleEditor,
        Action::Used("name".into(), Change::Typed("Office".to_owned())),
    );
    bench.act(Surface::RuleEditor, Action::Used("save".into(), pressed()));
    assert_eq!(bench.rule_names(), ["Office"]);
    assert_eq!(bench.app.settings().rules[0].target, Target::Absent);
    mac.receive(&bench);
    assert_eq!(mac.rule_names(), ["Office"]);
    assert_eq!(
        mac.app.settings().rules[0].target,
        Target::profile("firefox", "work")
    );

    // With one it works, and the other system keeps its own.
    bench.set("rule-list", Change::Opened(key));
    bench.act(
        Surface::RuleEditor,
        Action::Used("target".into(), Change::Chosen("browser:chrome".into())),
    );
    bench.act(Surface::RuleEditor, Action::Used("save".into(), pressed()));
    assert_eq!(
        bench.app.settings().rules[0].target,
        Target::browser("chrome")
    );
    mac.receive(&bench);
    assert_eq!(
        mac.app.settings().rules[0].target,
        Target::profile("firefox", "work")
    );
}

#[test]
fn the_folder_grant_outlives_the_question_but_not_a_cancellation_or_a_completed_job() {
    let first = Bench::sharing("aaaa");
    for answer in ["cancel", "take-folder", "take-folder-and-add"] {
        let mut bench = Bench::alone("bbbb");
        *bench.folder.content.borrow_mut() = Some(first.in_folder().into_bytes());
        bench.set("choose-folder", pressed());
        let (choice, access) = panel_result("/sync");
        bench.hold = true;
        bench.set("folder", choice);
        let job = bench.held.pop().unwrap();
        assert!(matches!(job, Job::LookIntoFolder(_)));
        assert!(access.upgrade().is_some());
        let outcome = bench.outcome(job);
        assert!(access.upgrade().is_some());
        bench.send(Message::Done(outcome));
        assert!(bench.folder_alert().text.contains("one rule"));
        assert!(access.upgrade().is_some());
        bench.set(answer, pressed());
        if answer != "cancel" {
            let job = bench.held.pop().unwrap();
            assert!(matches!(job, Job::UseFolder { .. }));
            assert!(access.upgrade().is_some());
            let outcome = bench.outcome(job);
            assert!(matches!(outcome, Outcome::FolderUsed(Ok(_))));
            assert!(access.upgrade().is_none());
            bench.hold = false;
            bench.send(Message::Done(outcome));
        }
        assert!(access.upgrade().is_none());
        assert_eq!(bench.app.file.folder().is_some(), answer != "cancel");
    }
}

#[test]
fn an_obsolete_folder_response_releases_access_without_opening_the_folder() {
    let mut bench = Bench::alone("aaaa");
    bench.set("choose-folder", pressed());
    let serial = bench.options.as_ref().unwrap().serial;
    bench.act(Surface::Settings, Action::Dismissed);
    let (choice, access) = panel_result("/sync");
    bench.signal(Signal::Used(Event {
        surface: Surface::Settings,
        serial,
        action: Action::Used("folder".into(), choice),
    }));
    assert!(access.upgrade().is_none());
    assert!(bench.app.file.folder().is_none());
    assert!(bench.folder.content.borrow().is_none());
}

#[test]
fn closing_settings_does_not_hand_an_old_folder_to_a_new_window() {
    let mut bench = Bench::alone("aaaa");
    bench.set("choose-folder", pressed());
    let (choice, access) = panel_result("/sync");
    bench.hold = true;
    bench.set("folder", choice);
    let job = bench.held.pop().unwrap();
    let result = bench.outcome(job);
    bench.hold = false;
    bench.act(Surface::Settings, Action::Dismissed);
    assert!(bench.options.is_none());
    bench.press(Surface::TrayMenu, "settings", &[]);
    assert!(bench.options.is_some());
    bench.send(Message::Done(result));
    assert!(access.upgrade().is_none());
    assert!(bench.app.file.folder().is_none());
    assert!(bench.folder.content.borrow().is_none());
}

#[test]
fn a_new_folder_choice_retires_the_first_even_for_the_same_path() {
    let mut bench = Bench::alone("aaaa");
    let mut waiting = Vec::new();
    for _ in 0..2 {
        bench.set("choose-folder", pressed());
        let (choice, access) = panel_result("/sync");
        bench.hold = true;
        bench.set("folder", choice);
        let job = bench.held.pop().unwrap();
        waiting.push((bench.outcome(job), access));
        bench.hold = false;
    }
    let (second, current) = waiting.pop().unwrap();
    let (first, old) = waiting.pop().unwrap();
    bench.send(Message::Done(first));
    assert!(old.upgrade().is_none());
    assert!(current.upgrade().is_some());
    assert!(bench.app.file.folder().is_none());
    assert!(bench.folder.content.borrow().is_none());
    bench.send(Message::Done(second));
    assert!(current.upgrade().is_none());
    assert!(bench.app.file.folder().is_some());
}

#[test]
fn settings_that_arrive_after_a_folder_look_require_a_new_choice() {
    let mut bench = Bench::alone("aaaa");
    let other = Bench::sharing("bbbb");
    bench.set("choose-folder", pressed());
    let (choice, access) = panel_result("/sync");
    bench.hold = true;
    bench.set("folder", choice);
    let job = bench.held.pop().unwrap();
    bench.run(job);
    let job = bench.held.pop().unwrap();
    assert!(matches!(job, Job::UseFolder { .. }));
    let incoming = other.in_folder();
    *bench.folder.content.borrow_mut() = Some(incoming.clone().into_bytes());
    bench.hold = false;
    bench.run(job);
    assert!(access.upgrade().is_none());
    assert!(bench.app.file.folder().is_none());
    assert_eq!(bench.in_folder(), incoming);
    assert_eq!(bench.folder_alert().title, "The folder cannot be used");
    bench.act(Surface::Settings, Action::Dismissed);
    bench.choose_folder();
    assert!(bench.folder_alert().text.contains("one rule"));
}

#[test]
fn an_old_confirmation_cannot_cover_a_new_folder_panel() {
    let mut bench = Bench::alone("aaaa");
    *bench.folder.content.borrow_mut() = Some(Bench::sharing("bbbb").in_folder().into_bytes());
    bench.set("choose-folder", pressed());
    let (choice, access) = panel_result("/sync");
    bench.hold = true;
    bench.set("folder", choice);
    let job = bench.held.pop().unwrap();
    let result = bench.outcome(job);
    bench.hold = false;
    bench.set("choose-folder", pressed());
    bench.send(Message::Done(result));
    assert!(matches!(bench.dialog(), Some(Dialog::File(_))));
    assert!(access.upgrade().is_none());
    bench.act(Surface::Settings, Action::Dismissed);
    assert!(bench.app.file.folder().is_none());
}
