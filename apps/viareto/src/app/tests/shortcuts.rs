use super::*;
use viareto_core::ports::Assigned;
use viareto_core::shortcuts::{Place, Shortcut as Keyed};
use viareto_ui_model::KeyName;

const MENU: &str = "key-menu";
const OPEN: &str = "key-open-copied";
const ALTERNATIVE: &str = "key-open-copied-alternative";

fn pressed(held: &[Modifier], place: &'static str) -> Shortcut {
    Shortcut::new(held, KeyName::Place(place))
}

/// Control, Alt and this key.
fn keys(place: &'static str) -> Shortcut {
    pressed(&[Modifier::Control, Modifier::Alt], place)
}

fn press(key: &str) -> Signal {
    Signal::Shortcut {
        key: key.into(),
        closed_menu: false,
    }
}

fn stored(place: &str) -> Option<Keyed> {
    let held = Keys::NONE.with(HeldKey::Control).with(HeldKey::Alt);
    Some(Keyed::new(held, Place::find(place)?))
}

impl Bench {
    /// The system takes the shortcuts that are free.
    pub fn listen(&mut self, shortcuts: Vec<(Key, Shortcut)>) {
        let listened: Vec<Listened> = shortcuts
            .into_iter()
            .map(|(key, shortcut)| {
                let taken = self.taken.iter().find(|(other, _)| *other == shortcut);
                Listened {
                    key,
                    result: taken.map_or(Ok(()), |(_, why)| Err(why.clone())),
                    shortcut,
                }
            })
            .collect();
        let works = listened.iter().filter(|one| one.result.is_ok());
        self.listens = works
            .map(|one| (one.key.clone(), one.shortcut.clone()))
            .collect();
        self.signal(Signal::Listening(listened));
    }

    fn record(&mut self, key: &str, shortcut: Shortcut) {
        self.set(key, Change::Recorded(Some(shortcut)));
    }

    /// What the field of a shortcut shows, and what is wrong with it.
    fn shown_keys(&self, key: &str) -> (Option<Shortcut>, Option<String>) {
        let row = self.row(key);
        match &row.control {
            Control::Shortcut(recorder) => (recorder.shortcut.clone(), row.problem.clone()),
            other => panic!("{other:?}"),
        }
    }

    fn kept_keys(&self) -> &settings::Shortcuts {
        &self.app.settings().shortcuts
    }
}

#[test]
fn a_recorded_shortcut_works_at_once_and_after_a_restart() {
    let mut bench = Bench::new(|_| {});
    assert!(bench.listens.is_empty());
    bench.signal(Signal::Reopened);
    bench.record(MENU, keys("KeyM"));
    assert_eq!(bench.kept_keys().menu, stored("KeyM"));
    assert_eq!(bench.shown_keys(MENU), (Some(keys("KeyM")), None));
    assert_eq!(bench.listens, [(MENU.into(), keys("KeyM"))]);
    bench.signal(press(MENU));
    assert_eq!(bench.menus, 1);
    // The same keys close it.
    bench.signal(Signal::Shortcut {
        key: MENU.into(),
        closed_menu: true,
    });
    assert_eq!(bench.menus, 1);

    bench.set(MENU, Change::Recorded(None));
    assert_eq!(bench.kept_keys().menu, None);
    assert!(bench.listens.is_empty(), "the keys are free at once");

    let bench = Bench::new(|settings| settings.shortcuts.open_copied = stored("KeyO"));
    assert_eq!(bench.listens, [(OPEN.into(), keys("KeyO"))]);
}

#[test]
fn a_shortcut_opens_the_copied_link() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::browser("firefox"));
        settings.alternative = Target::browser("safari");
        settings.shortcuts.open_copied = stored("KeyO");
        settings.shortcuts.open_copied_alternative = stored("KeyP");
    });
    bench.system.copy("https://a.example/");
    // The keys of the shortcut are held at that moment. They are not a choice
    // of a browser.
    let held = Keys::NONE.with(HeldKey::Fn).with(HeldKey::Alt);
    bench.send(Message::Signal(press(OPEN), Availability::Available(held)));
    bench.signal(press(ALTERNATIVE));
    assert_eq!(
        bench.opened(),
        [
            to("Firefox", &["https://a.example/"]),
            to("Safari", &["https://a.example/"])
        ]
    );
}

#[test]
fn keys_that_are_not_free_are_refused_with_the_reason() {
    let mut bench = Bench::new(|settings| settings.shortcuts.menu = stored("KeyM"));
    bench.taken = vec![
        (keys("Space"), Taken::BySystem),
        (keys("KeyA"), Taken::ByApp),
        (keys("KeyB"), Taken::Otherwise("error -50".to_owned())),
    ];
    bench.signal(Signal::Reopened);
    for (shortcut, reason) in [
        (pressed(&[], "KeyM"), "Hold Control, Option or Command"),
        (
            pressed(&[Modifier::Alt, Modifier::Shift], "KeyM"),
            "Option and Shift are for typing",
        ),
        (
            pressed(&[Modifier::Command], "KeyC"),
            "for their own commands",
        ),
        (keys("KeyM"), "“Open the menu” has these keys already."),
        (keys("Space"), "macOS has a command with these keys"),
        (keys("KeyA"), "Another app has these keys."),
        (keys("KeyB"), "error -50."),
    ] {
        bench.record(OPEN, shortcut.clone());
        let (shown, problem) = bench.shown_keys(OPEN);
        assert_eq!(shown, Some(shortcut));
        let problem = problem.expect("there is a reason");
        assert!(problem.contains(reason), "{problem}");
        assert_eq!(bench.kept_keys().open_copied, None);
        assert_eq!(bench.listens, [(MENU.into(), keys("KeyM"))]);
    }
    assert!(bench.told.is_empty(), "the page says it: {:?}", bench.told);

    // The old shortcut stays when the new one does not work.
    bench.record(MENU, keys("KeyA"));
    let problem = bench.shown_keys(MENU).1.unwrap();
    assert!(
        problem.ends_with("The shortcut from before still works."),
        "{problem}"
    );
    assert_eq!(bench.kept_keys().menu, stored("KeyM"));
    assert_eq!(bench.listens, [(MENU.into(), keys("KeyM"))]);

    // The page forgets it when it closes.
    bench.act(Surface::Settings, Action::Dismissed);
    bench.signal(Signal::Reopened);
    assert_eq!(bench.shown_keys(MENU), (Some(keys("KeyM")), None));
    assert_eq!(bench.shown_keys(OPEN), (None, None));
}

#[test]
fn a_shortcut_that_stops_working_is_reported_once() {
    let mut bench = Bench::new(|settings| {
        settings.shortcuts.menu = stored("KeyM");
        settings.shortcuts.open_copied = stored("KeyO");
    });
    bench.taken = vec![(keys("KeyM"), Taken::ByApp)];
    let both = vec![(MENU.into(), keys("KeyM")), (OPEN.into(), keys("KeyO"))];
    // The shell asks the system again after each recording.
    bench.listen(both.clone());
    bench.listen(both);
    let told = "The shortcut for “Open the menu” does not work. \
                Another app has these keys. The system does not say which one.";
    assert_eq!(bench.told, [told]);
    bench.signal(Signal::Reopened);
    assert_eq!(
        bench.shown_keys(MENU),
        (
            Some(keys("KeyM")),
            Some("Another app has these keys. The system does not say which one.".to_owned())
        )
    );

    // The other app is gone. The same keys work when they are recorded again.
    bench.taken.clear();
    bench.record(MENU, keys("KeyM"));
    assert_eq!(bench.shown_keys(MENU), (Some(keys("KeyM")), None));
    assert_eq!(bench.listens.len(), 2);
}

fn assigned(command: &str, keys: &str) -> Assigned {
    Assigned {
        command: command.to_owned(),
        keys: keys.to_owned(),
    }
}

impl Bench {
    /// A desktop that assigns the keys. The user has recorded some elsewhere.
    fn on_wayland(was_answered: bool) -> Bench {
        let mut bench = Bench::on(Platform::Linux, |settings| {
            settings.shortcuts.menu = stored("KeyM");
        });
        bench.app.memory.answered_for_keys = was_answered;
        bench.app.leave_keys_to_desktop();
        bench.listens.clear();
        bench.signal(Signal::Started);
        assert_eq!(bench.wishes(), [KeysWish::Look]);
        bench
    }

    fn desktop_says(&mut self, said: Said) {
        self.send(Message::Keys(said));
    }

    fn wishes(&mut self) -> Vec<KeysWish> {
        std::mem::take(&mut self.wishes)
    }

    fn has_row(&self, key: &str) -> bool {
        find_row(self.form(), key).is_some()
    }

    fn choose_keys(&mut self) {
        self.press(Surface::Settings, "choose-keys", &[]);
    }

    /// What the page says about the keys of a command.
    fn value(&self, key: &str) -> String {
        match &self.row(key).control {
            Control::Value { text, .. } => text.clone(),
            other => panic!("{other:?}"),
        }
    }

    /// The label of the button for the dialog, and whether it can be pressed.
    fn button(&self) -> (String, bool) {
        match &self.row("desktop-keys").control {
            Control::Buttons(buttons) => (buttons[0].label.clone(), buttons[0].enabled),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_desktop_that_assigns_keys_asks_the_user_itself() {
    let mut bench = Bench::on_wayland(false);
    bench.signal(Signal::Reopened);
    let Control::Note { text, .. } = &bench.row("no-shortcuts").control else {
        panic!("there is nothing to record");
    };
    assert!(text.ends_with("because the desktop has not answered yet."));
    bench.desktop_says(Said::Ready { can_change: true });
    assert_eq!(bench.wishes(), [], "no dialog comes by itself");
    assert_eq!(bench.value(MENU), "No keys");
    assert_eq!(bench.button(), ("Choose Keys…".to_owned(), true));

    bench.choose_keys();
    let wishes = bench.wishes();
    let [KeysWish::Assign(commands)] = &wishes[..] else {
        panic!("{wishes:?}");
    };
    let names: Vec<&str> = commands.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, [MENU, OPEN, ALTERNATIVE]);
    let texts: Vec<&str> = commands.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(texts[0], "Open the menu");
    assert_eq!(texts[2], "Open the copied link in the alternative browser");
    assert!(!bench.button().1, "the dialog is open");
    bench.desktop_says(Said::Assigned(Err("no answer".to_owned())));
    let problem = bench.row("desktop-keys").problem.clone();
    let failed = "The desktop did not assign the keys: no answer.";
    assert_eq!(problem.as_deref(), Some(failed));
    bench.choose_keys();
    assert_eq!(bench.row("desktop-keys").problem, None);
    bench.desktop_says(Said::Assigned(Ok(None)));
    assert!(!bench.app.memory.answered_for_keys);
    assert_eq!(bench.button(), ("Choose Keys…".to_owned(), true));

    bench.choose_keys();
    bench.desktop_says(Said::Assigned(Ok(Some(vec![assigned(OPEN, "Ctrl+Alt+O")]))));
    assert!(bench.app.memory.answered_for_keys);
    assert_eq!(bench.button(), ("Change Keys…".to_owned(), true));
    assert_eq!(bench.value(OPEN), "Ctrl+Alt+O");
    assert_eq!(bench.value(MENU), "No keys");
    bench.wishes();
    // From now on the same dialog changes them.
    let event = Signal::Used(Event {
        surface: Surface::Settings,
        serial: bench.options.as_ref().expect("it is open").serial,
        action: Action::Used("choose-keys".into(), Change::Pressed(Vec::new())),
    });
    bench.signal(Signal::WithToken("t".into(), Box::new(event)));
    assert_eq!(bench.wishes(), [KeysWish::Change]);
    assert_eq!(bench.passed.last(), Some(&("t".to_owned(), "a dialog")));
    bench.desktop_says(Said::Changed(vec![assigned(MENU, "Super+M")]));
    assert_eq!(bench.value(MENU), "Super+M");
    assert_eq!(bench.value(OPEN), "No keys");

    assert!(bench.listens.is_empty(), "the shell cannot listen");
    assert_eq!(bench.kept_keys().menu, stored("KeyM"));
    assert!(bench.told.is_empty(), "{:?}", bench.told);
}

#[test]
fn a_desktop_gives_the_keys_again_after_a_restart() {
    let mut bench = Bench::on_wayland(true);
    bench.desktop_says(Said::Ready { can_change: false });
    assert!(matches!(&bench.wishes()[..], [KeysWish::Recall(_)]));
    bench.desktop_says(Said::Assigned(Ok(Some(vec![assigned(MENU, "Meta+M")]))));
    let pressed = Message::Signal(press(MENU), Availability::Available(Keys::NONE));
    bench.send(Message::WithToken("t".into(), Box::new(pressed)));
    assert_eq!(bench.menus, 1);
    assert_eq!(bench.passed, [("t".to_owned(), "the menu")]);
    bench.signal(Signal::Reopened);
    // This desktop has no way back to its dialog.
    assert!(!bench.has_row("desktop-keys"));
    bench.desktop_says(Said::Changed(Vec::new()));
    assert_eq!(bench.button(), ("Choose Keys…".to_owned(), true));
}

/// GNOME remembers an answer without keys, and does not show the dialog again
/// when a program asks for keys.
#[test]
fn an_answer_without_keys_can_be_changed() {
    let mut bench = Bench::on_wayland(false);
    bench.signal(Signal::Reopened);
    bench.desktop_says(Said::Ready { can_change: true });
    bench.choose_keys();
    bench.desktop_says(Said::Assigned(Ok(Some(Vec::new()))));
    assert!(bench.app.memory.answered_for_keys);
    assert_eq!(bench.button(), ("Change Keys…".to_owned(), true));
    bench.wishes();
    bench.choose_keys();
    assert_eq!(bench.wishes(), [KeysWish::Change]);
}

#[test]
fn a_desktop_without_keys_says_why() {
    let mut bench = Bench::on_wayland(true);
    let why = "the desktop has no way to assign them";
    bench.desktop_says(Said::Absent(why.to_owned()));
    // The windows of settings look again, since the desktop may be new.
    bench.signal(Signal::Reopened);
    assert_eq!(bench.wishes(), [KeysWish::Look]);
    let Control::Note { text, .. } = &bench.row("no-shortcuts").control else {
        panic!("there is nothing to choose");
    };
    assert!(text.contains(why), "{text}");
    assert!(!bench.has_row(MENU));
    bench.act(Surface::Settings, Action::Dismissed);
    bench.desktop_says(Said::Ready { can_change: true });
    assert!(bench.told.is_empty());
    bench.desktop_says(Said::Assigned(Err("no answer".to_owned())));
    assert_eq!(bench.told, ["The shortcuts do not work: no answer"]);
    assert!(
        bench.app.memory.answered_for_keys,
        "the next start tries again"
    );
}
