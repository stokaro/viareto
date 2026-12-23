use super::*;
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
