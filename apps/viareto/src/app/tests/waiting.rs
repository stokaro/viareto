use super::*;
use viareto_core::ports::Record;
use viareto_ui_model::Waiting;

const A: &str = "https://a.example/";
const B: &str = "https://b.example/";
const C: &str = "https://c.example/";

impl Bench {
    /// A program opens links while the user does something else.
    fn arrive(&mut self, links: &[&str]) {
        self.signal(Signal::Arrived(Arrived {
            links: links.iter().map(|link| (*link).to_owned()).collect(),
            sender: Sender::App {
                id: "org.example.agent".to_owned(),
                name: "Agent".to_owned(),
                is_certain: true,
            },
            ..Arrived::default()
        }));
    }

    fn list(&self) -> &Waiting {
        let waiting = self.picker().waiting.as_ref();
        waiting.expect("the picker has a list")
    }

    /// The links of the list, with a check mark or not.
    fn waiting(&self) -> Vec<(&str, bool)> {
        let links = self.list().links.iter();
        links
            .map(|link| (link.check.label.as_str(), link.check.on == Some(true)))
            .collect()
    }

    fn check(&mut self, link: &str, on: bool) {
        let mut links = self.list().links.iter();
        let link = links.find(|line| line.check.label == link);
        let key = link.expect("the link waits").check.key.clone();
        self.act(Surface::Picker, Action::Used(key, Change::Switched(on)));
    }

    fn escape(&mut self) {
        self.act(Surface::Picker, Action::Dismissed);
    }

    /// The entry of the menu that brings the links back.
    fn reminder(&self) -> Option<String> {
        self.tray().entries.iter().find_map(|entry| match entry {
            Entry::Command(command) if command.key.as_str() == "waiting" => {
                Some(command.label.clone())
            }
            _ => None,
        })
    }

    fn stored_links(&self) -> usize {
        List::read(self.app.file.store()).len()
    }

    /// Ends Viareto and starts it again.
    fn again(self) -> Bench {
        let old = self.app.file.store();
        let new = FakeStore::default();
        for record in Record::ALL {
            if let Some(content) = Store::read(old, record).unwrap() {
                new.replace(record, &content).unwrap();
            }
        }
        Bench::with(new, self.app.platform, |_| {})
    }

    fn give(&mut self, link: &str, place: &str) {
        let frame = self.each.as_ref().expect("the window is open");
        let rows = form(frame).pages[0].sections[1].rows.iter();
        let row = rows
            .clone()
            .find(|row| link.contains(row.label.as_str()))
            .expect("the link has a line");
        let key = row.key.clone();
        self.act(
            Surface::Waiting,
            Action::Used(key, Change::Chosen(place.into())),
        );
    }

    /// The label of the button that sends the links, and whether it works.
    fn send_button(&self) -> (&str, bool) {
        let frame = self.each.as_ref().expect("the window is open");
        let button = form(frame).buttons.last().expect("a button");
        (&button.label, button.enabled)
    }
}

#[test]
fn a_part_of_the_links_opens_and_the_rest_is_asked_about_again() {
    let mut bench = Bench::asking();
    bench.arrive(&[A]);
    bench.arrive(&[B]);
    bench.arrive(&[C]);
    assert_eq!(bench.waiting(), [(A, true), (B, true), (C, true)]);
    assert_eq!(bench.list().all.label, "3 links are waiting");
    assert_eq!(bench.list().all.on, Some(true));
    assert_eq!(bench.list().links[0].detail, "Agent, 10:00");

    bench.check(B, false);
    assert_eq!(bench.list().all.on, None);
    assert_eq!(
        bench.picker().note.as_ref().unwrap().1,
        "Opens 2 of 3 links"
    );
    let first = bench.picker.as_ref().unwrap().serial;
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[A, C])]);
    // One is left, so it is an ordinary question, in a new window.
    assert_eq!(bench.picker().link.as_deref(), Some(B));
    assert_eq!(bench.picker().waiting, None);
    assert!(bench.picker.as_ref().unwrap().serial > first);
    bench.choose("browser:safari");
    assert_eq!(bench.opened()[1], to("Safari", &[B]));
    assert!(bench.picker.is_none());
}

#[test]
fn a_screen_reader_says_that_a_further_link_waits() {
    let mut bench = Bench::asking();
    bench.arrive(&[A]);
    // The picker has no keyboard, so it does not speak for itself.
    let first = (Surface::Picker, "A link is waiting".to_owned());
    assert_eq!(bench.said, [first]);
    bench.arrive(&[B]);
    // The same link again is no further one.
    bench.arrive(&[B]);
    let words = |count| format!("{count} links are waiting");
    assert_eq!(bench.said[1..], [(Surface::Picker, words(2))]);
    bench.choose("each");
    bench.arrive(&[C]);
    assert_eq!(bench.said[2..], [(Surface::Waiting, words(3))]);
}

#[test]
fn the_picker_is_quiet_until_the_user_wants_it() {
    let mut bench = Bench::asking();
    let click = |link: &str| {
        Signal::Arrived(Arrived {
            links: vec![link.to_owned()],
            clicked: true,
            ..Arrived::default()
        })
    };
    let is_quiet = |bench: &Bench| bench.picker().quiet.is_some();
    bench.arrive(&[A]);
    bench.arrive(&[B]);
    assert!(is_quiet(&bench));
    // A check mark does not change who asked for the window.
    bench.check(A, false);
    assert!(is_quiet(&bench));
    bench.signal(click(C));
    assert!(!is_quiet(&bench));
    bench.arrive(&["https://fourth.example/"]);
    assert!(!is_quiet(&bench), "the user is in the window already");
    bench.escape();

    bench.arrive(&[A]);
    assert!(is_quiet(&bench));
    bench.press(Surface::TrayMenu, "waiting", &[]);
    assert!(!is_quiet(&bench));
    bench.escape();

    // The keys can reach a single one through the menu.
    let mut bench = Bench::asking();
    bench.arrive(&[A]);
    assert_eq!(bench.reminder().as_deref(), Some("Show 1 Waiting Link…"));
    bench.press(Surface::TrayMenu, "waiting", &[]);
    assert!(!is_quiet(&bench));
    assert_eq!(bench.reminder(), None);
    bench.arrive(&[B]);
    bench.check(A, false);
    bench.choose("browser:firefox");
    assert!(!is_quiet(&bench), "the rest of what the user answers");
    bench.choose("browser:firefox");

    let said = bench.said.len();
    bench.signal(click(A));
    assert!(!is_quiet(&bench));
    assert_eq!(bench.said.len(), said, "the window speaks for itself");
}

#[test]
fn a_link_that_comes_at_the_moment_of_the_answer_stays() {
    let mut bench = Bench::asking();
    bench.arrive(&[A, B]);
    let seen = bench.picker.as_ref().unwrap().serial;
    bench.arrive(&[C]);
    // The user has pressed before the third one was on the screen.
    bench.signal(Signal::Used(Event {
        surface: Surface::Picker,
        serial: seen,
        action: Action::Used("browser:firefox".into(), Change::Pressed(Vec::new())),
    }));
    assert_eq!(bench.opened(), [to("Firefox", &[A, B])]);
    assert_eq!(bench.picker().link.as_deref(), Some(C));
}

#[test]
fn the_same_link_opens_once() {
    let mut bench = Bench::asking();
    bench.arrive(&[A]);
    bench.calendar.pass(Duration::from_secs(120));
    bench.arrive(&[B]);
    bench.arrive(&[A]);
    assert_eq!(bench.waiting(), [(A, true), (B, true)]);
    assert_eq!(bench.list().links[0].detail, "Agent, 10:02, 2 times");
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[A, B])]);
}

#[test]
fn without_a_check_mark_nothing_opens() {
    let mut bench = Bench::asking();
    bench.arrive(&[A, B]);
    let all = bench.list().all.key.clone();
    let switch = |on| Action::Used(all.clone(), Change::Switched(on));
    bench.act(Surface::Picker, switch(false));
    assert_eq!(bench.waiting(), [(A, false), (B, false)]);
    assert_eq!(bench.list().all.on, Some(false));
    let discard = bench.list().buttons.last().unwrap();
    assert!(!discard.enabled);
    bench.choose("browser:firefox");
    bench.choose("copy");
    assert_eq!(bench.opened(), []);
    assert_eq!(*bench.system.clipboard.borrow(), None);
    assert!(bench.picker.is_some());
    bench.act(Surface::Picker, switch(true));
    assert_eq!(bench.waiting(), [(A, true), (B, true)]);
}

#[test]
fn leaving_the_picker_keeps_one_link_until_escape_or_an_answer() {
    let mut bench = Bench::asking();
    bench.click(&[A]);
    let previous = bench.picker.as_ref().unwrap().serial;
    bench.act(
        Surface::Picker,
        Action::Used("always".into(), Change::Switched(true)),
    );
    bench.act(Surface::Picker, Action::FocusLost);
    assert!(bench.picker.is_none());
    assert_eq!(bench.reminder().as_deref(), Some("Show 1 Waiting Link…"));
    assert!(bench.app.settings().rules.is_empty());
    assert!(bench.opened().is_empty());

    bench.press(Surface::TrayMenu, "waiting", &[]);
    bench.signal(Signal::Used(Event {
        surface: Surface::Picker,
        serial: previous,
        action: Action::FocusLost,
    }));
    assert_eq!(bench.picker().link.as_deref(), Some(A));
    bench.escape();
    assert!(bench.picker.is_none());
    assert!(bench.reminder().is_none());
    assert!(bench.opened().is_empty());

    bench.click(&[B]);
    bench.act(Surface::Picker, Action::FocusLost);
    bench.press(Surface::TrayMenu, "waiting", &[]);
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[B])]);
    assert!(bench.reminder().is_none());
}

#[test]
fn escape_puts_several_links_away_and_the_menu_brings_them_back() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::Prompt);
        settings.tray.hidden = true;
    });
    bench.arrive(&[A, B]);
    assert!(!bench.tray().visible);
    bench.escape();
    assert!(bench.picker.is_none());
    assert_eq!(bench.reminder().as_deref(), Some("Show 2 Waiting Links…"));
    assert_eq!(bench.tray().label, "Viareto, 2 links are waiting");
    // Without the icon nothing could bring them back.
    assert!(bench.tray().visible);

    // A single new link is as quick as ever, and Escape gives only it up.
    bench.click(&[C]);
    assert_eq!(bench.picker().link.as_deref(), Some(C));
    let note = bench.picker().note.clone().unwrap().1;
    assert_eq!(note, "2 links more in the menu");
    bench.escape();
    assert_eq!(bench.reminder().as_deref(), Some("Show 2 Waiting Links…"));

    bench.press(Surface::TrayMenu, "waiting", &[]);
    assert_eq!(bench.waiting(), [(A, true), (B, true)]);
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[A, B])]);
    assert_eq!(bench.reminder(), None);
    assert!(!bench.tray().visible);
}

#[test]
fn discarded_links_open_nowhere_and_are_not_in_the_history() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::Prompt);
        settings.history.keep = true;
    });
    bench.arrive(&[A, B, C]);
    bench.check(C, false);
    let discard = bench.list().buttons.last().unwrap().clone();
    assert_eq!(discard.label, "Discard 2 Links");
    bench.choose(discard.key.as_str());
    assert_eq!(bench.picker().link.as_deref(), Some(C));
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[C])]);
    let history = bench.app.file.store().content(Record::History).unwrap();
    assert!(history.contains(C) && !history.contains(A));
}

#[test]
fn reopening_the_mac_app_during_a_question_keeps_settings_away() {
    for clicked in [false, true] {
        let mut bench = Bench::asking();
        bench.signal(Signal::Arrived(Arrived {
            links: vec![A.to_owned()],
            clicked,
            ..Arrived::default()
        }));
        bench.signal(Signal::Reopened);
        assert!(bench.options.is_none());
        assert_eq!(bench.picker().quiet.is_none(), clicked);
        assert_eq!(bench.picker().link.as_deref(), Some(A));
        assert!(bench.opened().is_empty());

        // The Settings command itself must still work.
        bench.press(Surface::TrayMenu, "settings", &[]);
        assert!(bench.options.is_some());
        bench.act(Surface::Settings, Action::Dismissed);
        bench.escape();
        bench.signal(Signal::Reopened);
        assert!(bench.options.is_some());
    }
}

#[test]
fn a_program_does_not_take_the_keyboard_again() {
    let mut bench = Bench::asking();
    let shown = |bench: &mut Bench, clicked| {
        bench.hold = true;
        bench.signal(Signal::Arrived(Arrived {
            links: vec![format!("https://{clicked}.example/")],
            clicked,
            ..Arrived::default()
        }));
        bench.hold = false;
        let job = bench.held.pop().expect("the job of the link");
        let outcome = bench.outcome(job);
        let effects = bench.app.handle(Message::Done(outcome));
        let shown = effects.iter().filter(
            |effect| matches!(effect, Effect::Show(frame) if frame.surface == Surface::Picker),
        );
        shown.count()
    };
    bench.arrive(&[A]);
    assert_eq!(shown(&mut bench, false), 1, "only the change");
    assert_eq!(shown(&mut bench, true), 2, "and the same frame again");
}

#[test]
fn links_wait_over_a_restart() {
    let mut bench = Bench::asking();
    bench.arrive(&[A]);
    // One question on the screen leaves no trace.
    assert_eq!(bench.app.file.store().content(Record::Waiting), None);
    bench.arrive(&[B]);
    assert_eq!(bench.stored_links(), 2);
    // Viareto ends without a word, for example because the power is gone.
    let mut bench = bench.again();
    assert_eq!(bench.waiting(), [(A, true), (B, true)]);
    assert_eq!(bench.list().links[0].detail, "Agent, 10:00");
    bench.escape();

    // What was put away does not come back by itself.
    let mut bench = bench.again();
    assert!(bench.picker.is_none());
    assert_eq!(bench.reminder().as_deref(), Some("Show 2 Waiting Links…"));
    bench.press(Surface::TrayMenu, "waiting", &[]);
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &[A, B])]);
    assert_eq!(bench.stored_links(), 0);

    // Quit with one on the screen.
    bench.arrive(&[C]);
    bench.press(Surface::TrayMenu, "quit", &[]);
    assert_eq!(bench.quits, 1);
    let bench = bench.again();
    assert_eq!(bench.picker().link.as_deref(), Some(C));
}

#[test]
fn links_open_somewhere_when_they_cannot_be_kept() {
    let mut bench = Bench::asking();
    bench.arrive(&[A, B]);
    let refuse = "the disk is full".to_owned();
    *bench.app.file.store().refuse_writes.borrow_mut() = Some(refuse);
    bench.arrive(&[C]);
    assert!(
        bench.told[0].contains("the disk is full"),
        "{:?}",
        bench.told
    );
    bench.press(Surface::TrayMenu, "quit", &[]);
    assert_eq!(bench.opened(), [to("Firefox", &[A, B, C])]);
    assert_eq!(bench.quits, 1);
}

#[test]
fn changing_language_keeps_the_destination_of_each_waiting_link() {
    viareto_core::text::english(|| {
        let mut bench = Bench::asking();
        bench.arrive(&[A, B]);
        bench.choose("each");
        bench.give(A, "browser:firefox");
        bench.give(B, "browser:safari");
        assert_eq!(bench.send_button(), ("Open 2 Links", true));
        bench.edit_file(|settings| settings.language = Some("ru".into()));
        bench.send(Message::SettingsChanged);
        assert_eq!(bench.send_button(), ("Открыть 2 ссылки", true));
        assert!(bench.opened().is_empty());
        bench.press(Surface::Waiting, "open", &[]);
        assert_eq!(bench.opened(), [to("Firefox", &[A]), to("Safari", &[B])]);
    });
}

#[test]
fn each_link_can_have_a_destination_of_its_own() {
    let mut bench = Bench::asking();
    bench.arrive(&[A, B, C]);
    bench.choose("each");
    assert!(bench.picker.is_none());
    assert_eq!(bench.send_button(), ("Open", false));

    // One choice for all, and then the exceptions.
    bench.act(
        Surface::Waiting,
        Action::Used("all".into(), Change::Chosen("browser:firefox".into())),
    );
    assert_eq!(bench.send_button(), ("Open 3 Links", true));
    bench.give(B, "browser:safari");
    bench.give(C, "discard");
    assert_eq!(bench.send_button(), ("Open 2, Discard 1", true));
    // One that comes meanwhile has no destination.
    let late = "https://late.example/";
    bench.arrive(&[late]);
    assert!(bench.picker.is_none());
    assert_eq!(bench.send_button(), ("Open 2, Discard 1", true));

    bench.press(Surface::Waiting, "open", &[]);
    assert_eq!(bench.opened(), [to("Firefox", &[A]), to("Safari", &[B])]);
    assert!(bench.each.is_none() && bench.picker.is_none());
    // It goes on waiting.
    assert_eq!(bench.reminder().as_deref(), Some("Show 1 Waiting Link…"));
    bench.press(Surface::TrayMenu, "waiting", &[]);
    assert_eq!(bench.picker().link.as_deref(), Some(late));
}

#[test]
fn the_larger_window_loses_nothing_when_it_closes() {
    let mut bench = Bench::asking();
    bench.arrive(&[A, B]);
    bench.choose("each");
    bench.give(A, "browser:safari");
    bench.act(Surface::Waiting, Action::Dismissed);
    assert!(bench.each.is_none());
    assert_eq!(bench.opened(), []);
    assert_eq!(bench.reminder().as_deref(), Some("Show 2 Waiting Links…"));
    // It opens with the next question from the menu again.
    bench.press(Surface::TrayMenu, "waiting", &[]);
    bench.choose("each");
    assert_eq!(bench.send_button(), ("Open", false));
}
