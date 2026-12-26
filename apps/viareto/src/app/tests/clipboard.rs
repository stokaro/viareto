use super::*;
use viareto_core::copied;
use viareto_core::ports::Copies as _;
use viareto_core::rules::{Matcher, MatcherKind};
use viareto_ui_model::{Piece, Selected};

const TRACKED: &str = "https://a.example/?id=1&utm_source=x";
const SONG: &str = "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=1f";

impl Bench {
    /// The user copies a text in another app. Returns what is on the clipboard
    /// a moment later.
    fn copy(&mut self, text: &str) -> String {
        self.system.copy(text);
        let mut copies = &self.system;
        // It looks more than once.
        for _ in 0..3 {
            copies.tidy(&|text| copied::tidy(text, &self.tidy)).unwrap();
        }
        self.system.clipboard.borrow().clone().unwrap()
    }

    fn open_copied(&mut self, text: &str) {
        self.system.copy(text);
        self.press(Surface::TrayMenu, "open-copied", &[]);
    }
}

#[test]
fn the_first_link_in_the_copied_text_opens() {
    let mut bench = Bench::new(|_| {});
    bench.open_copied("Look at https://a.example/b, and then at https://c.example/.");
    bench.open_copied("  b.example.com/page \n");
    assert_eq!(
        bench.opened(),
        [
            to("Firefox", &["https://a.example/b"]),
            to("Firefox", &["https://b.example.com/page"])
        ]
    );
    assert!(bench.told.is_empty());
}

fn selected(pieces: &[Piece], ask: bool) -> Signal {
    Signal::Selected(Selected {
        pieces: pieces.to_vec(),
        ask,
        sender: Sender::App {
            id: "com.example.mail".to_owned(),
            name: "Mail".to_owned(),
            is_certain: false,
        },
    })
}

#[test]
fn every_link_of_a_selection_opens_once() {
    let mut bench = Bench::new(|settings| {
        let mut rule = Rule::new("r", "Services", Target::browser("safari"));
        rule.matchers = vec![Matcher::new(MatcherKind::Channel, &["services"])];
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["c.example"])];
        settings.rules = vec![rule];
    });
    let pieces = [
        Piece::Text("Read https://a.example/b, https://c.example/ or ".to_owned()),
        Piece::Link("https://d.example/".to_owned()),
        Piece::Text(" and https://a.example/b.".to_owned()),
        // Nobody clicked these, so they do nothing.
        Piece::Link("mailto:me@example.com".to_owned()),
        Piece::Link("viareto:start".to_owned()),
        Piece::Link("file:///etc/hosts".to_owned()),
    ];
    bench.signal(selected(&pieces, false));
    let mut opened = bench.opened();
    opened.sort();
    assert_eq!(
        opened,
        [
            to("Firefox", &["https://a.example/b", "https://d.example/"]),
            to("Safari", &["https://c.example/"]),
        ]
    );
    assert!(bench.told.is_empty());
}

#[test]
fn a_selection_can_ask_where_its_links_open() {
    let mut bench = Bench::new(|_| {});
    let links = Piece::Text("https://a.example/ https://b.example/".to_owned());
    bench.signal(selected(&[links], true));
    assert!(bench.picker.is_some());
    assert!(bench.opened().is_empty());
}

#[test]
fn a_selection_without_a_link_opens_nothing_and_says_so() {
    let mut bench = Bench::new(|_| {});
    for ask in [false, true] {
        bench.told.clear();
        bench.signal(selected(&[Piece::Text("a shopping list".to_owned())], ask));
        assert_eq!(bench.told, ["There is no link in the selected text."]);
        assert!(bench.picker.is_none());
    }
    assert!(bench.opened().is_empty());
}

#[test]
fn text_without_a_link_opens_nothing_and_says_so() {
    let mut bench = Bench::new(|_| {});
    for text in ["", "a shopping list", "notes.txt", "me@example.com"] {
        bench.told.clear();
        bench.open_copied(text);
        assert_eq!(bench.told, ["There is no link on the clipboard."], "{text}");
    }
    assert!(bench.opened().is_empty());
}

#[test]
fn the_copied_link_opens_in_the_alternative_browser_with_its_key() {
    let mut bench = Bench::new(|settings| {
        settings.alternative = Target::browser("safari");
        settings.alternative_key = Some(HeldKey::Shift);
    });
    bench.system.copy("https://a.example/");
    let menu = bench.tray.as_ref().unwrap();
    let event = Event {
        surface: Surface::TrayMenu,
        serial: menu.serial,
        action: Action::Used("open-copied".into(), Change::Pressed(vec![Modifier::Shift])),
    };
    bench.send(Message::Signal(
        Signal::Used(event),
        Availability::Available(Keys::NONE.with(HeldKey::Shift)),
    ));
    assert_eq!(bench.opened(), [to("Safari", &["https://a.example/"])]);
}

#[test]
fn nothing_happens_to_copied_links_until_the_user_wants_it() {
    let mut bench = Bench::new(|_| {});
    assert!(!bench.tidy.is_used());
    for text in [TRACKED, SONG, "mailto:me@example.com"] {
        assert_eq!(bench.copy(text), text);
    }
}

#[test]
fn each_switch_changes_what_is_copied_from_then_on() {
    let mut bench = Bench::new(|_| {});
    bench.signal(Signal::Reopened);
    for (key, copied, expected) in [
        ("clean-copied", TRACKED, "https://a.example/?id=1"),
        (
            "strip-mailto",
            "mailto:me@example.com?subject=Hi",
            "me@example.com",
        ),
        (
            "convert-music",
            SONG,
            "https://song.link/s/4uLU6hMCjMI75M1A2tKUQC",
        ),
    ] {
        assert_eq!(bench.copy(copied), copied);
        bench.set(key, Change::Switched(true));
        assert_eq!(bench.copy(copied), expected);
        assert_eq!(bench.copy("a shopping list"), "a shopping list");
        bench.set(key, Change::Switched(false));
        assert_eq!(bench.copy(copied), copied);
        assert!(!bench.tidy.is_used());
    }
}

#[test]
fn an_option_from_the_last_time_works_from_the_start() {
    let mut bench = Bench::new(|settings| settings.clipboard.clean = true);
    assert_eq!(bench.copy(TRACKED), "https://a.example/?id=1");
}

#[test]
fn a_secret_stays_as_it_is() {
    let mut bench = Bench::new(|settings| settings.clipboard.clean = true);
    bench.system.copy_is_secret.set(true);
    assert_eq!(bench.copy(TRACKED), TRACKED);
}

#[test]
fn a_desktop_that_hides_what_is_copied_has_no_switches() {
    let mut bench = Bench::new(|settings| settings.clipboard.clean = true);
    bench.system.copies_unseen.set(Some("the desktop hides it"));
    bench.signal(Signal::Reopened);
    for key in ["clean-copied", "strip-mailto", "convert-music"] {
        assert!(find_row(bench.form(), key).is_none(), "{key}");
    }
    let Control::Note { text, .. } = &bench.row("no-copies").control else {
        panic!("{:?}", bench.row("no-copies"));
    };
    assert!(text.contains("because the desktop hides it"), "{text}");
    // The command in the menu asks for the text once.
    bench.open_copied("https://a.example/b");
    assert_eq!(bench.opened(), [to("Firefox", &["https://a.example/b"])]);
}
