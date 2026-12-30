//! Draws the samples with GTK and uses them. The windows are on the screen
//! meanwhile, so the test runs only where nobody works: set
//! `VIARETO_TEST_SCREEN`, and give it a display such as Xvfb.
//!
//! `shell -- pictures FOLDER SYSTEM` writes a picture of every page and window.
//! SYSTEM goes into the names. With `VIARETO_TEST_CAMERA`, a program that takes
//! a picture of the whole desktop into a file, the desktop is on them too.
//! `shell -- try SURFACE [PAGE]` shows a window until it is closed and prints
//! what the user does.

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() {
    linux::main();
}

#[cfg(target_os = "linux")]
mod host;
#[cfg(target_os = "linux")]
mod service;

#[cfg(target_os = "linux")]
mod linux {
    use std::cell::RefCell;
    use std::ops::Range;
    use std::path::Path;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use viareto_platform_linux::LinuxShell;
    use viareto_platform_linux::probe::Probe;
    use viareto_ui_model::{
        Accepts, Action, Alert, Badge, Button, ButtonRole, Cell, Change, Command, Content, Control,
        Dialog, Entry, Event, Extent, Form, Group, Icon, Item, Items, Key, KeyName, Layout, MARK,
        Modifier, Notice, Page, Picker, PickerEntry, Record, Recorder, Reorder, Reveal, Row,
        Screen, Section, Shell as _, Shortcut, Signal, Surface, Table, Taken, TextField, TextKind,
        Time, Tone, Tray, samples,
    };

    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{
        BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ConnectionExt as _, GrabMode, KEY_PRESS_EVENT,
        KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT, ModMask,
    };
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;

    use super::host::Host;
    use super::service::Service;

    type Test = fn(&mut Bench);

    const SETTINGS: Surface = Surface::Settings;
    /// What the frame of a window takes on two sides together.
    const FRAME: i32 = 10;
    const EDITOR: Surface = Surface::RuleEditor;
    const TRAY: Surface = Surface::TrayMenu;
    const PICKER: Surface = Surface::Picker;
    const HISTORY: Surface = Surface::History;
    const LOG: Surface = Surface::Log;
    const OTHERS: [Surface; 3] = [PICKER, HISTORY, LOG];
    const FORMS: [Surface; 5] = [
        Surface::Waiting,
        Surface::Settings,
        Surface::RuleEditor,
        Surface::ScriptEditor,
        Surface::Welcome,
    ];

    /// The shell, with a screen that stands in for the application.
    struct Bench {
        probe: Probe,
        signals: Rc<RefCell<Vec<Signal>>>,
        /// The tokens that came with them.
        tokens: Rc<RefCell<Vec<String>>>,
        screen: Option<Screen>,
    }

    impl Bench {
        fn open(&mut self, surface: Surface, content: Content) {
            for surface in FORMS.into_iter().chain(OTHERS) {
                LinuxShell.hide(surface);
            }
            self.settle();
            self.signals.borrow_mut().clear();
            let screen = Screen::new(surface, content).expect("the content fits");
            LinuxShell.show(screen.frame());
            self.screen = Some(screen);
            self.settle();
        }

        /// Shows a surface beside the one that is open.
        fn add(&self, surface: Surface, content: Content) {
            let screen = Screen::new(surface, content).expect("the content fits");
            LinuxShell.show(screen.frame());
            self.settle();
        }

        /// Waits until something is so.
        fn until(&self, what: &str, is_so: impl Fn() -> bool) {
            let start = Instant::now();
            while !is_so() {
                assert!(start.elapsed() < Duration::from_secs(5), "{what}");
                self.settle();
            }
        }

        fn settle(&self) {
            self.probe.wait(Duration::from_millis(60));
        }

        fn screen(&mut self) -> &mut Screen {
            self.screen.as_mut().expect("a window is open")
        }

        fn form(&mut self) -> Form {
            match &self.screen().frame().content {
                Content::Form(form) => form.clone(),
                _ => unreachable!("only forms are tested here"),
            }
        }

        /// Shows a changed description.
        fn update(&mut self, form: Form, dialog: Option<Dialog>) {
            if let Some(frame) = self.screen().update(Content::Form(form), dialog) {
                LinuxShell.show(&frame.clone());
            }
            self.settle();
        }

        /// Shows other lines or another selection.
        fn relist(&mut self, change: impl FnOnce(&mut Table)) {
            let mut content = self.screen().frame().content.clone();
            if let Content::Table(table) = &mut content {
                change(table);
            }
            if let Some(frame) = self.screen().update(content, None) {
                LinuxShell.show(&frame.clone());
            }
            self.settle();
        }

        /// The middle of a control on the screen, or a place near the start
        /// of a wide one. The window manager can still move a new window, so
        /// the place counts once it stays.
        fn middle(&self, surface: Surface, key: &str) -> (i16, i16) {
            let last = std::cell::Cell::new(self.place(surface, key));
            self.until("a window that rests", || {
                self.settle();
                let place = self.place(surface, key);
                last.replace(place) == place
            });
            last.get()
        }

        fn place(&self, surface: Surface, key: &str) -> (i16, i16) {
            let [left, top, width, height] = self.probe.bounds(surface, key).expect("it is there");
            let [x, y, _, _] = self.probe.area(surface).expect("the window is open");
            let place = (x + left + (width / 2).min(60), y + top + height / 2);
            let small = |number| i16::try_from(number).expect("a place on the screen");
            (small(place.0), small(place.1))
        }

        /// The same when something has to come. A busy machine takes longer.
        fn answer(&mut self) -> Vec<(String, Change)> {
            self.until("an answer", || !self.signals.borrow().is_empty());
            self.changes()
        }

        /// What the user did since the last call. Each event passes the check
        /// of the contract.
        fn changes(&mut self) -> Vec<(String, Change)> {
            self.settle();
            let mut changes = Vec::new();
            for signal in self.events() {
                if let Action::Used(key, change) = signal.action {
                    changes.push((key.to_string(), change));
                }
            }
            changes
        }

        fn events(&mut self) -> Vec<Event> {
            let signals = std::mem::take(&mut *self.signals.borrow_mut());
            let mut events = Vec::new();
            for signal in signals {
                if let Signal::Used(event) = signal {
                    let result = self.screen().check(&event);
                    assert_eq!(result, Ok(()), "{event:?}");
                    events.push(event);
                }
            }
            events
        }

        fn lines(&mut self) -> Vec<String> {
            let surface = self.screen().frame().surface;
            self.probe.read(surface).1
        }
    }

    fn pressed(key: &str) -> (String, Change) {
        (key.to_owned(), Change::Pressed(Vec::new()))
    }

    fn form(rows: Vec<Row>) -> Form {
        Form {
            title: "Test".into(),
            pages: vec![Page::new("only", "Only", vec![Section::new(rows)])],
            page: "only".into(),
            search: None,
            buttons: Vec::new(),
            reveal: None,
        }
    }

    fn text(key: &str, value: &str) -> Row {
        Row::new(
            key,
            format!("Field {key}"),
            Control::Text(TextField {
                text: value.into(),
                ..TextField::default()
            }),
        )
    }

    fn list(keys: &[&str], selected: &[&str]) -> Row {
        let items = keys.iter().map(|key| {
            let mut item = Item::new(*key, format!("Line {key}"));
            let switch = key_of(key, "on");
            item.rows = vec![Row::new(switch, "On", Control::Switch(true))];
            item
        });
        Row::new(
            "list",
            "List",
            Control::Items(Items {
                items: items.collect(),
                selected: selected.iter().map(|key| Key::new(*key)).collect(),
                empty: "Nothing here".into(),
                remove: Some("Remove".into()),
                reorder: Some(Reorder {
                    row_buttons: false,
                    up: "Move Up".into(),
                    down: "Move Down".into(),
                }),
                buttons: vec![Button::new("add", "Add…")],
            }),
        )
    }

    fn key_of(key: &str, part: &str) -> Key {
        Key::new(key).part(part)
    }

    /// Every control of the samples that the user sees is there, with the
    /// name of its key.
    fn the_samples_are_drawn(bench: &mut Bench) {
        // Many symbols are missing in the themes of other desktops, and GTK
        // takes the name of one that is not there when it knows none.
        for theme in ["Adwaita", "not there"] {
            assert_eq!(bench.probe.missing_symbols(theme), [""; 0], "{theme}");
        }
        for surface in FORMS {
            bench.open(surface, samples::content(surface));
            for page in bench.form().pages {
                let mut form = bench.form();
                form.page = page.key.clone();
                form.pages.retain(|other| other.key == page.key);
                let shown = Screen::new(surface, Content::Form(form)).expect("a form");
                let mut form = bench.form();
                form.page = page.key.clone();
                bench.update(form, None);
                let in_menus: Vec<String> = shown
                    .frame()
                    .parts()
                    .iter()
                    .filter_map(|part| match part.accepts {
                        Accepts::Items(items) => Some(&items.items),
                        _ => None,
                    })
                    .flatten()
                    .flat_map(|item| bench.probe.line_menu(surface, item.key.as_str()))
                    .collect();
                for part in shown.frame().parts() {
                    if let Accepts::Records(_) | Accepts::Files = part.accepts {
                        continue;
                    }
                    let is_there = bench.probe.has(surface, part.key.as_str())
                        // Rows with buttons and signs, and the only page of a
                        // window, are no controls.
                        || matches!(part.accepts, Accepts::Nothing)
                        || in_menus.iter().any(|label| label == part.label)
                        || *part.key == page.key;
                    assert!(is_there, "{} of {}", part.key, surface.name());
                }
            }
            assert_eq!(bench.changes(), [], "drawing is not using");
        }
    }

    fn a_page_is_chosen(bench: &mut Bench) {
        bench.open(SETTINGS, samples::content(SETTINGS));
        assert!(bench.probe.press(SETTINGS, "links"));
        assert_eq!(bench.changes(), [pressed("links")]);
    }

    fn tab_leaves_the_list_of_pages(bench: &mut Bench) {
        let hand = Hand::new();
        bench.open(SETTINGS, samples::content(SETTINGS));
        let form = bench.form();
        let pages: Vec<String> = form.pages.iter().map(|page| page.key.to_string()).collect();
        let focus = |bench: &Bench| bench.probe.focused(SETTINGS).map(|(key, _)| key);
        assert!(bench.probe.focus(SETTINGS, form.page.as_str()));
        let at = pages.iter().position(|page| *page == form.page.as_str());
        let next = pages[at.expect("the page is in the list") + 1].clone();
        hand.keys(&[DOWN]);
        assert_eq!(bench.changes(), [pressed(&next)]);
        let mut form = bench.form();
        form.page = Key::new(next.as_str());
        bench.update(form, None);

        // Into the page, which stays.
        hand.keys(&[TAB]);
        bench.settle();
        let inside = focus(bench).expect("a control has the keyboard");
        assert!(!pages.contains(&inside), "{inside}");
        for (codes, place) in [
            (&[SHIFT, TAB][..], next.as_str()),
            (&[SHIFT, TAB], "search"),
            (&[TAB], next.as_str()),
            (&[CONTROL, TAB], inside.as_str()),
        ] {
            hand.keys(codes);
            bench.settle();
            assert_eq!(focus(bench).as_deref(), Some(place), "{codes:?}");
        }
        assert_eq!(bench.changes(), []);
    }

    fn a_setting_is_found(bench: &mut Bench) {
        bench.open(SETTINGS, samples::content(SETTINGS));
        assert!(bench.probe.press(SETTINGS, "search"));
        assert!(bench.probe.focus(SETTINGS, "search-text"));
        bench.probe.write(SETTINGS, "tracking remove");
        bench.until("a row is found", || {
            bench.probe.is_visible(SETTINGS, "found/clean")
        });
        // Nothing but the text of the search has changed.
        assert_eq!(bench.changes(), []);
        assert!(bench.probe.press(SETTINGS, "found/clean-copied"));
        assert_eq!(bench.changes(), [pressed("links")]);
        let mut form = bench.form();
        form.page = "links".into();
        bench.update(form, None);
        let focus = |bench: &Bench| bench.probe.focused(SETTINGS).map(|(key, _)| key);
        bench.until("the row has the keyboard", || {
            focus(bench).as_deref() == Some("clean-copied")
        });
        assert!(!bench.probe.is_visible(SETTINGS, "found/clean-copied"));

        // A row of the page that is there already needs no answer.
        assert!(bench.probe.press(SETTINGS, "search"));
        assert!(bench.probe.focus(SETTINGS, "search-text"));
        bench.probe.write(SETTINGS, "redirect");
        bench.until("the other row is found", || {
            bench.probe.is_visible(SETTINGS, "found/unwrap")
        });
        assert!(bench.probe.press(SETTINGS, "found/unwrap"));
        bench.until("the other row has the keyboard", || {
            focus(bench).as_deref() == Some("unwrap")
        });
        assert_eq!(bench.changes(), []);

        // Return comes before the rows for the text do.
        assert!(bench.probe.press(SETTINGS, "search"));
        assert!(bench.probe.focus(SETTINGS, "search-text"));
        bench.probe.write(SETTINGS, "tracking remove copied");
        assert!(bench.probe.press(SETTINGS, "search-text"));
        bench.until("the first row has the keyboard", || {
            focus(bench).as_deref() == Some("clean-copied")
        });

        assert!(bench.probe.press(SETTINGS, "search"));
        assert!(bench.probe.focus(SETTINGS, "search-text"));
        bench.probe.write(SETTINGS, "xyz");
        let empty = "No setting has these words";
        bench.until("nothing is found", || {
            let lines = bench.probe.read(SETTINGS).1;
            lines.iter().any(|line| line.contains(empty))
        });
    }

    /// Many rows, and the answer to what the user did in some of them.
    fn answered(turn: usize, rows: &[&str]) -> Form {
        let mut fields: Vec<_> = (0..30)
            .map(|at| text(&format!("field-{at}"), "text"))
            .collect();
        fields.push(Row::new(
            "notice",
            "Browser profile access",
            Control::Note {
                spoken: Some("Warning".into()),
                tone: Tone::Warning,
                text: "Profile access is off for Firefox.".into(),
                buttons: Vec::new(),
            },
        ));
        let mut form = form(fields);
        form.reveal = (turn > 0).then(|| Reveal {
            rows: rows.iter().map(|row| Key::new(*row)).collect(),
            turn,
        });
        form
    }

    fn an_answer_comes_into_view(bench: &mut Bench) {
        let sees = |bench: &Bench, key: &str| {
            let [_, top, _, height] = bench.probe.bounds(SETTINGS, key).expect("a row");
            let [_, _, _, room] = bench.probe.area(SETTINGS).expect("a window");
            top >= 0 && top + height <= room
        };
        bench.open(SETTINGS, Content::Form(answered(0, &[])));
        bench.probe.resize(SETTINGS, 700, 500);
        bench.until("a page that is too long", || {
            sees(bench, "field-1") && !sees(bench, "field-28")
        });
        assert!(bench.probe.focus(SETTINGS, "field-1"));

        bench.update(answered(1, &["field-27", "field-28"]), None);
        bench.until("the answer", || {
            sees(bench, "field-27") && sees(bench, "field-28")
        });
        assert!(!sees(bench, "field-1"));
        let focused = bench.probe.focused(SETTINGS);
        assert_eq!(focused.map(|(key, _)| key).as_deref(), Some("field-1"));

        // The page moves for a new answer only, and not when it is in view.
        let place = bench.probe.bounds(SETTINGS, "field-28");
        let mut other = answered(1, &["field-27", "field-28"]);
        other.pages[0].sections[0].rows[3] = text("field-3", "another text");
        bench.update(other, None);
        assert_eq!(bench.probe.bounds(SETTINGS, "field-28"), place);
        bench.update(answered(2, &["field-28"]), None);
        assert_eq!(bench.probe.bounds(SETTINGS, "field-28"), place);

        // The first rows count when there is no room for all.
        bench.update(answered(3, &["field-2", "field-29"]), None);
        bench.until("the first rows", || {
            sees(bench, "field-2") && !sees(bench, "field-29")
        });

        // A notice can be the only requested row, even without any buttons.
        assert!(!bench.probe.row_in_view(SETTINGS, "notice"));
        bench.update(answered(4, &["notice"]), None);
        bench.until("the entire notice", || {
            bench.probe.row_in_view(SETTINGS, "notice")
        });
        let focused = bench.probe.focused(SETTINGS);
        assert_eq!(focused.map(|(key, _)| key).as_deref(), Some("field-1"));
    }

    fn a_window_is_as_high_as_its_rows(bench: &mut Bench) {
        let welcome = Surface::Welcome;
        let hidden = |bench: &Bench| bench.probe.hidden_height(welcome).expect("a page");
        let sizes = |bench: &Bench| {
            let signals = bench.signals.borrow();
            let sizes = signals.iter().filter_map(|signal| match signal {
                Signal::Sized(surface, extent) => Some((*surface, *extent)),
                _ => None,
            });
            sizes.collect::<Vec<_>>()
        };
        LinuxShell.hide(welcome);
        LinuxShell.size(&[]);
        bench.open(welcome, samples::content(welcome));
        assert!(hidden(bench) < 1.0, "{} are hidden", hidden(bench));
        // It is no size of the user, who has not touched the window.
        LinuxShell.hide(welcome);
        bench.settle();
        assert_eq!(sizes(bench), []);

        bench.open(welcome, samples::content(welcome));
        bench.probe.resize(welcome, 700, 400);
        bench.until("the size of the user", || {
            let area = bench.probe.area(welcome);
            area.is_some_and(|[_, _, w, h]| (w, h) == (700 - FRAME, 400 - FRAME))
        });
        LinuxShell.hide(welcome);
        bench.until("the window tells its size", || !sizes(bench).is_empty());
        let (width, height) = (700, 400);
        assert_eq!(sizes(bench), [(welcome, Extent { width, height })]);
        LinuxShell.size(&[]);
    }

    fn a_window_keeps_its_size(bench: &mut Bench) {
        let extent = |width, height| Extent { width, height };
        let sizes = |bench: &Bench| -> Vec<(Surface, Extent)> {
            let signals = bench.signals.borrow();
            let sizes = signals.iter().filter_map(|signal| match signal {
                Signal::Sized(surface, extent) => Some((*surface, *extent)),
                _ => None,
            });
            sizes.collect()
        };
        // The window of the test before tells its own size.
        LinuxShell.hide(SETTINGS);
        LinuxShell.size(&[(SETTINGS, extent(700, 500))]);
        bench.open(SETTINGS, samples::content(SETTINGS));
        let is = |bench: &Bench, width: i32, height: i32| {
            let area = bench.probe.area(SETTINGS);
            area.is_some_and(|[_, _, w, h]| (w, h) == (width - FRAME, height - FRAME))
        };
        bench.until("the window has the size from before", || {
            is(bench, 700, 500)
        });
        bench.probe.resize(SETTINGS, 900, 600);
        bench.until("the window has another size", || is(bench, 900, 600));
        bench.signals.borrow_mut().clear();
        LinuxShell.hide(SETTINGS);
        bench.settle();
        assert_eq!(sizes(bench), [(SETTINGS, extent(900, 600))]);
        LinuxShell.size(&[]);
    }

    fn a_switch_goes_back_when_nothing_changed(bench: &mut Bench) {
        let switch = Row::new("switch", "Switch", Control::Switch(true)).help("What it does");
        bench.open(SETTINGS, Content::Form(form(vec![switch])));
        assert!(bench.probe.press(SETTINGS, "switch"));
        assert_eq!(
            bench.changes(),
            [("switch".to_owned(), Change::Switched(false))]
        );
        assert_eq!(bench.lines(), ["[ ] Switch", "What it does"]);
        // The application did not take it and shows the frame again.
        let frame = bench.screen().frame().clone();
        LinuxShell.show(&frame);
        bench.settle();
        assert_eq!(bench.lines(), ["[x] Switch", "What it does"]);
        assert_eq!(bench.changes(), []);
    }

    /// The user has to see the text that is wrong while they correct it.
    fn a_reason_leaves_the_field_its_room(bench: &mut Bench) {
        const WHY: &str = "No link matches: links are compared without https:// and www. at the \
                           start, and that is a long sentence.";
        let list = |problem: Option<&str>| {
            let mut item = Item::new("line", "Condition 1");
            let mut field = text("value", "^https://wiki");
            field.problem = problem.map(str::to_owned);
            let kinds = Control::Choice {
                options: vec![viareto_ui_model::Choice::new("regex", "Regular expression")],
                chosen: Some("regex".into()),
            };
            item.rows = vec![Row::new("kind", "Kind", kinds), field];
            let items = Items {
                items: vec![item],
                empty: "Nothing".into(),
                ..Items::default()
            };
            form(vec![Row::new("lines", "Lines", Control::Items(items))])
        };
        bench.open(EDITOR, Content::Form(list(None)));
        let sides = |bench: &Bench| bench.probe.bounds(EDITOR, "value").expect("the field");
        // A busy machine needs longer for the first layout.
        bench.until("the field has its room", || sides(bench)[2] > 100);
        let before = sides(bench);
        bench.update(list(Some(WHY)), None);
        let lines = bench.lines();
        assert!(lines.iter().any(|line| line.contains(WHY)), "{lines:?}");
        let after = sides(bench);
        assert_eq!((after[0], after[2]), (before[0], before[2]));
        bench.update(list(None), None);
        assert!(!bench.lines().iter().any(|line| line.contains(WHY)));
        assert_eq!(sides(bench), before);
    }

    fn a_field_keeps_what_the_user_types(bench: &mut Bench) {
        bench.open(
            EDITOR,
            Content::Form(form(vec![text("one", "ab"), text("two", "x")])),
        );
        assert!(bench.probe.focus(EDITOR, "one"));
        bench.probe.write(EDITOR, "c");
        assert_eq!(
            bench.changes().last(),
            Some(&("one".to_owned(), Change::Typed("abc".into())))
        );
        bench.probe.write(EDITOR, "d");
        bench.settle();
        bench.signals.borrow_mut().clear();
        // A slow answer for "abc" arrives after "d", with another field.
        bench.update(form(vec![text("one", "abc"), text("two", "y")]), None);
        assert_eq!(bench.probe.written(EDITOR, "one").as_deref(), Some("abcd"));
        assert_eq!(bench.probe.written(EDITOR, "two").as_deref(), Some("y"));
        assert_eq!(
            bench.changes(),
            [("one".to_owned(), Change::Typed("abcd".into()))]
        );
        // A row that comes does not take the focus or the cursor away.
        let rows = vec![
            Row::new(
                "note",
                "Wrong",
                Control::Note {
                    spoken: Some("Problem".into()),
                    tone: Tone::Error,
                    text: "This is wrong.".into(),
                    buttons: Vec::new(),
                },
            )
            .problem("It was refused."),
            text("one", "abcd"),
            text("two", "y"),
        ];
        bench.update(form(rows), None);
        assert_eq!(
            bench.probe.focused(EDITOR),
            Some(("one".to_owned(), Some(4)))
        );
        let note = "This is wrong.\nIt was refused.".to_owned();
        assert!(bench.lines().contains(&note), "{:?}", bench.lines());
        // Without the focus the field has the text of the description.
        assert!(bench.probe.focus(EDITOR, "two"));
        bench.update(form(vec![text("one", "new"), text("two", "y")]), None);
        assert_eq!(bench.probe.written(EDITOR, "one").as_deref(), Some("new"));
    }

    fn a_time_is_typed(bench: &mut Bench) {
        let hand = Hand::new();
        let time = |hour, minute| Time { hour, minute };
        let shown = |time| form(vec![Row::new("from", "From", Control::Time(time))]);
        let written = |bench: &Bench| bench.probe.written(SETTINGS, "from").unwrap();
        bench.open(SETTINGS, Content::Form(shown(time(0, 0))));
        assert_eq!(written(bench), "00:00");
        bench.update(shown(time(9, 5)), None);
        assert_eq!(written(bench), "09:05");
        assert_eq!(bench.changes(), [], "drawing is not using");

        assert!(bench.probe.focus(SETTINGS, "from"));
        hand.keys(&[UP]);
        let timed = |hour, minute| ("from".to_owned(), Change::Timed(time(hour, minute)));
        assert_eq!(bench.changes(), [timed(9, 10)]);
        // What is no time yet changes nothing.
        hand.keys(&[CONTROL, LETTER_A]);
        bench.settle();
        hand.keys(&[DELETE]);
        bench.settle();
        bench.probe.write(SETTINGS, "17:3");
        assert_eq!(bench.changes(), []);
        bench.probe.write(SETTINGS, "0");
        hand.keys(&[TAB]);
        assert_eq!(bench.changes(), [timed(17, 30)]);
        bench.update(shown(time(17, 30)), None);
        assert_eq!(written(bench), "17:30");
        assert_eq!(bench.changes(), []);
    }

    fn code_is_typed_as_it_is(bench: &mut Bench) {
        let code = Row::new(
            "code",
            "Code",
            Control::Text(TextField {
                text: "a".into(),
                kind: TextKind::Code(viareto_ui_model::Size::Large),
                ..TextField::default()
            }),
        );
        bench.open(Surface::ScriptEditor, Content::Form(form(vec![code])));
        assert!(bench.probe.focus(Surface::ScriptEditor, "code"));
        assert!(bench.probe.write(Surface::ScriptEditor, "\n\"b\""));
        let changes = bench.changes();
        assert!(
            matches!(&changes[..], [(key, Change::Typed(text))]
                if key == "code" && text.contains("\n\"b\"")),
            "{changes:?}"
        );
    }

    fn a_list_is_used(bench: &mut Bench) {
        bench.open(
            SETTINGS,
            Content::Form(form(vec![list(&["a", "b", "c"], &["a"])])),
        );
        let used = |change| vec![("list".to_owned(), change)];
        let key = |key: &str| Key::new(key);
        assert!(bench.probe.press(SETTINGS, "b"));
        assert_eq!(
            bench.changes().last(),
            used(Change::Selected(vec![key("b")])).last()
        );
        assert!(bench.probe.open_line(SETTINGS, "b"));
        assert_eq!(bench.changes(), used(Change::Opened(key("b"))));
        assert_eq!(
            bench.probe.line_menu(SETTINGS, "b"),
            ["Move Up", "Move Down", "Remove"]
        );
        for (line, label, change) in [
            (
                "b",
                "Move Up",
                Some(Change::Moved {
                    item: key("b"),
                    before: Some(key("a")),
                }),
            ),
            (
                "b",
                "Move Down",
                Some(Change::Moved {
                    item: key("b"),
                    before: None,
                }),
            ),
            ("a", "Move Up", None),
            ("c", "Remove", Some(Change::Removed(vec![key("c")]))),
        ] {
            assert!(bench.probe.choose_in_line(SETTINGS, line, label));
            let seen: Vec<_> = change.into_iter().flat_map(used).collect();
            assert_eq!(bench.changes(), seen, "{label} of {line}");
        }
        assert!(bench.probe.press(SETTINGS, "a/on"));
        assert_eq!(
            bench.changes(),
            [("a/on".to_owned(), Change::Switched(false))]
        );
        // Lines move, come and go, and the others stay as they are.
        assert!(bench.probe.focus(SETTINGS, "b"));
        bench.update(form(vec![list(&["b", "d", "a"], &["d"])]), None);
        let lines = bench.lines();
        let lines: Vec<&str> = lines
            .iter()
            .map(String::as_str)
            .filter(|line| line.starts_with("Line") || *line == ">")
            .collect();
        assert_eq!(lines, ["Line b", ">", "Line d", "Line a"]);
        assert_eq!(
            bench.probe.focused(SETTINGS).map(|focus| focus.0),
            Some("b".to_owned())
        );
        // The menu of a line that stays works for its new place.
        assert!(bench.probe.choose_in_line(SETTINGS, "a", "Move Up"));
        assert_eq!(
            bench.changes(),
            used(Change::Moved {
                item: key("a"),
                before: Some(key("d")),
            })
        );
        // The focus goes to the line that takes the place of the removed one.
        bench.update(form(vec![list(&["d", "a"], &[])]), None);
        assert_eq!(
            bench.probe.focused(SETTINGS).map(|focus| focus.0),
            Some("d".to_owned())
        );
        bench.update(form(vec![list(&[], &[])]), None);
        assert!(bench.lines().contains(&"Nothing here".to_owned()));
        assert_eq!(bench.changes(), []);
    }

    fn a_line_is_dragged(bench: &mut Bench) {
        let hand = Hand::new();
        let moved = |item: &str, before: Option<&str>| {
            let change = Change::Moved {
                item: item.into(),
                before: before.map(Key::new),
            };
            vec![("list".to_owned(), change)]
        };
        let lines = form(vec![list(&["a", "b", "c"], &[])]);
        bench.open(SETTINGS, Content::Form(lines));
        // The first line has the keyboard, and GTK selects it with that.
        bench.changes();
        // The upper half of a line means the place before it, and the lower
        // half the one after it.
        let near = |bench: &Bench, line: &str, down: i16| {
            let (x, y) = bench.middle(SETTINGS, line);
            (x, y + down)
        };
        for (from, to, down, expected) in [
            ("c", "a", -12, moved("c", Some("a"))),
            ("a", "b", 12, moved("a", Some("c"))),
            ("a", "c", 12, moved("a", None)),
            // It is there already.
            ("a", "b", -12, Vec::new()),
        ] {
            hand.drag(bench, near(bench, from, 0), near(bench, to, down));
            assert_eq!(bench.changes(), expected, "{from} to {to}");
        }
        // Let go beside the list, it stays where it was.
        let (x, y) = near(bench, "c", 0);
        hand.drag(bench, (x, y), (x, y + 200));
        assert_eq!(bench.changes(), []);
    }

    fn a_choice_is_made(bench: &mut Bench) {
        let mut options = vec![
            viareto_ui_model::Choice::new("one", "First").group("Group"),
            viareto_ui_model::Choice::new("two", "Second"),
        ];
        let choice = |options: &[viareto_ui_model::Choice], chosen: &str| {
            Row::new(
                "choice",
                "Choice",
                Control::Choice {
                    options: options.to_vec(),
                    chosen: Some(chosen.into()),
                },
            )
        };
        bench.open(SETTINGS, Content::Form(form(vec![choice(&options, "two")])));
        assert_eq!(bench.lines(), ["Choice = Second"]);
        assert!(bench.probe.select(SETTINGS, "choice", "First"));
        assert_eq!(
            bench.changes(),
            [("choice".to_owned(), Change::Chosen("one".into()))]
        );
        options.insert(0, viareto_ui_model::Choice::new("zero", "New"));
        bench.update(form(vec![choice(&options, "one")]), None);
        assert_eq!(bench.lines(), ["Choice = First"]);
        assert_eq!(bench.changes(), []);
    }

    fn a_managed_row_has_a_lock_and_the_others_no_gap(bench: &mut Bench) {
        let row = |is_managed: bool| {
            let mut row = Row::new("one", "One", Control::Switch(true)).help("Of the user");
            if is_managed {
                row.manage("Managed by Example Corp.");
            }
            let other = Row::new("two", "Two", Control::Switch(false)).help("Another");
            form(vec![row, other])
        };
        // Left edges of the texts, once the window has its layout.
        let places = |bench: &Bench, texts: [&str; 4]| {
            let left = |text| bench.probe.left_of_text(EDITOR, text).unwrap_or_default();
            let mut last = [0; 4];
            for _ in 0..50 {
                let now = texts.map(left);
                if now == last && now.iter().all(|left| *left > 0) {
                    break;
                }
                last = now;
                bench.probe.wait(Duration::from_millis(40));
            }
            last
        };
        let of_user = ["One", "Of the user", "Two", "Another"];
        bench.open(EDITOR, Content::Form(row(false)));
        let before = places(bench, of_user);
        assert!(before[0] > 0 && before == [before[0]; 4], "{before:?}");
        bench.update(row(true), None);
        let managed = places(bench, ["One", "Managed by Example Corp.", "Two", "Another"]);
        assert!(
            managed[0] > before[0] + 8 && managed[1] == managed[0],
            "{managed:?}"
        );
        assert_eq!(managed[2..], before[2..]);
        bench.update(row(false), None);
        assert_eq!(places(bench, of_user), before);
    }

    fn dialogs_are_answered(bench: &mut Bench) {
        let content = form(vec![text("one", "ab")]);
        bench.open(EDITOR, Content::Form(content.clone()));
        let question = |title: &str| {
            Dialog::Alert(Alert {
                title: title.into(),
                text: "Really".into(),
                tone: Tone::Warning,
                buttons: vec![
                    Button::new("delete", "Delete").role(ButtonRole::Destructive),
                    Button::new("cancel", "Cancel").role(ButtonRole::Cancel),
                ],
            })
        };
        bench.update(content.clone(), Some(question("Delete it?")));
        let lines = bench.lines();
        for wanted in ["Delete it?", "Really", "<Cancel>", "<Delete>"] {
            assert!(lines.iter().any(|line| line == wanted), "{lines:#?}");
        }
        assert!(bench.probe.answer(EDITOR, "delete"));
        assert_eq!(bench.changes(), [pressed("delete")]);
        bench.update(content.clone(), None);
        // Escape answers nothing.
        bench.update(content.clone(), Some(question("And this?")));
        bench.probe.close(EDITOR);
        bench.settle();
        let events: Vec<_> = bench
            .events()
            .into_iter()
            .map(|event| event.action)
            .collect();
        assert_eq!(events, [Action::Dismissed]);
        bench.update(content.clone(), None);
        // The application takes a dialog away without an answer.
        bench.update(content.clone(), Some(question("Gone?")));
        bench.update(content, None);
        assert_eq!(bench.events(), []);
        assert!(bench.lines().iter().all(|line| line != "Gone?"));
        for (surface, dialog) in samples::dialogs() {
            if !FORMS.contains(&surface) || matches!(dialog, Dialog::File(_)) {
                continue;
            }
            bench.open(surface, samples::content(surface));
            let form = bench.form();
            bench.update(form.clone(), Some(dialog.clone()));
            let lines = bench.lines();
            if let Dialog::Sheet(sheet) = &dialog {
                for button in &sheet.buttons {
                    let line = format!("<{}>", button.label);
                    assert!(
                        lines.iter().any(|other| other.starts_with(&line)),
                        "{line}: {lines:#?}"
                    );
                }
            }
            bench.update(form, None);
            assert_eq!(bench.events(), []);
        }
    }

    fn the_window_closes_only_when_told(bench: &mut Bench) {
        bench.open(SETTINGS, samples::content(SETTINGS));
        bench.probe.close(SETTINGS);
        bench.settle();
        assert!(bench.probe.is_open(SETTINGS));
        let events = bench.events();
        assert!(matches!(&events[..], [event] if event.action == Action::Dismissed));
        LinuxShell.hide(SETTINGS);
        bench.settle();
        assert!(!bench.probe.is_open(SETTINGS));
    }

    /// The settings fit the smallest window of the guidelines, and an editor
    /// fits the smallest one that the shell allows.
    fn every_page_fits_a_narrow_window(bench: &mut Bench) {
        for surface in FORMS {
            bench.open(surface, samples::content(surface));
            let least = if surface == SETTINGS { 360 } else { 480 };
            bench.probe.resize(surface, least, 400);
            for page in bench.form().pages {
                let mut form = bench.form();
                form.page = page.key.clone();
                bench.update(form, None);
                let what = format!("{} of {} in {least}", page.key, surface.name());
                bench.until(&what, || {
                    let width = bench.probe.least_width(surface);
                    width.is_some_and(|width| width <= least - FRAME)
                });
            }
        }
    }

    /// With texts twice as large nothing is cut off either.
    fn large_text_gets_larger_windows(bench: &mut Bench) {
        let entry = |bench: &mut Bench| {
            bench.open(PICKER, samples::content(PICKER));
            // It has its places only once it is on the screen.
            bench.probe.wait(Duration::from_millis(300));
            let key = sample_picker().entries[0].key.clone();
            let bounds = bench.probe.bounds(PICKER, key.as_str());
            bounds.expect("the first browser")[2]
        };
        let before = entry(bench);
        bench.probe.text_scale(2.0);
        let after = entry(bench);
        let mut narrow = Vec::new();
        for surface in FORMS {
            bench.open(surface, samples::content(surface));
            let least = if surface == SETTINGS { 720 } else { 960 };
            bench.probe.resize(surface, least, 400);
            for page in bench.form().pages {
                let mut form = bench.form();
                form.page = page.key.clone();
                bench.update(form, None);
                let width = bench.probe.least_width(surface);
                if width.is_none_or(|width| width > least - FRAME) {
                    narrow.push((surface.name(), page.key, width));
                }
            }
        }
        bench.probe.text_scale(1.0);
        assert_eq!(after, 2 * before);
        assert!(narrow.is_empty(), "{narrow:?}");
    }

    /// A pointer and a keyboard of the X server.
    struct Hand {
        connection: RustConnection,
        root: u32,
    }

    impl Hand {
        fn new() -> Hand {
            let (connection, screen) = x11rb::connect(None).expect("an X server");
            let root = connection.setup().roots[screen].root;
            Hand { connection, root }
        }

        fn send(&self, kind: u8, detail: u32, x: i16, y: i16) {
            let detail = u8::try_from(detail).expect("a small number");
            let sent = self
                .connection
                .xtest_fake_input(kind, detail, 0, self.root, x, y, 0);
            sent.expect("a connection")
                .check()
                .expect("the XTEST extension");
        }

        fn point(&self, x: i16, y: i16) {
            self.send(MOTION_NOTIFY_EVENT, 0, x, y);
        }

        fn click(&self, (x, y): (i16, i16), button: u32) {
            self.point(x, y);
            self.send(BUTTON_PRESS_EVENT, button, 0, 0);
            self.send(BUTTON_RELEASE_EVENT, button, 0, 0);
        }

        /// Drags from one place to another, in steps like a real hand.
        fn drag(&self, bench: &Bench, from: (i16, i16), to: (i16, i16)) {
            self.point(from.0, from.1);
            bench.settle();
            self.send(BUTTON_PRESS_EVENT, 1, 0, 0);
            for step in 1..=8 {
                let way = |from: i16, to: i16| from + (to - from) / 8 * step;
                self.point(way(from.0, to.0), way(from.1, to.1));
                bench.settle();
            }
            self.point(to.0, to.1);
            bench.settle();
            self.send(BUTTON_RELEASE_EVENT, 1, 0, 0);
            // The program that is left and the one that is reached are the
            // same, and they still talk through the X server.
            bench.probe.wait(Duration::from_millis(400));
        }

        /// Presses keys by the number of the kernel, one while the ones
        /// before it are down.
        fn keys(&self, codes: &[u32]) {
            for code in codes {
                self.send(KEY_PRESS_EVENT, code + 8, 0, 0);
            }
            for code in codes.iter().rev() {
                self.send(KEY_RELEASE_EVENT, code + 8, 0, 0);
            }
        }
    }

    const ESCAPE: u32 = 1;
    const DIGIT_1: u32 = 2;
    const TAB: u32 = 15;
    const RETURN: u32 = 28;
    const CONTROL: u32 = 29;
    const SHIFT: u32 = 42;
    const LETTER_C: u32 = 46;
    const SPACE_BAR: u32 = 57;
    const LETTER_A: u32 = 30;
    const RIGHT: u32 = 106;
    const LEFT: u32 = 105;
    const DOWN: u32 = 108;
    const UP: u32 = 103;
    const DELETE: u32 = 111;
    const F10: u32 = 68;
    const LETTER_W: u32 = 17;
    const LETTER_F: u32 = 33;
    const LETTER_L: u32 = 38;
    const LETTER_Q: u32 = 16;
    const LETTER_O: u32 = 24;
    const ALT: u32 = 56;
    const CAPS_LOCK: u32 = 58;
    const NUM_LOCK: u32 = 69;

    fn code_of(modifier: Modifier) -> u32 {
        match modifier {
            Modifier::Control => CONTROL,
            Modifier::Shift => SHIFT,
            Modifier::Alt => ALT,
            Modifier::Command => 125,
            Modifier::Fn => unreachable!("no such key on Linux"),
        }
    }

    fn sample_picker() -> Picker {
        match samples::content(PICKER) {
            Content::Picker(picker) => picker,
            _ => unreachable!("the sample of the picker"),
        }
    }

    fn the_picker_takes_the_keys(bench: &mut Bench) {
        let hand = Hand::new();
        let mut picker = sample_picker();
        // Tab stays with the entries when there is nothing else.
        picker.always = None;
        let key = |at: usize| picker.entries[at].key.to_string();
        let open = |bench: &mut Bench| {
            bench.open(PICKER, Content::Picker(picker.clone()));
            bench.probe.wait(Duration::from_millis(100));
            bench.signals.borrow_mut().clear();
        };
        let focus = picker.focus.clone().expect("an entry with the focus");
        open(bench);
        assert_eq!(
            bench.probe.focused(PICKER).map(|focus| focus.0),
            Some(focus.to_string())
        );
        hand.keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed(focus.as_str())]);
        hand.keys(&[DIGIT_1]);
        assert_eq!(bench.changes(), [pressed(&key(0))]);
        hand.keys(&[CONTROL, DIGIT_1 + 1]);
        assert_eq!(
            bench.changes(),
            [(key(1), Change::Pressed(vec![Modifier::Control]))]
        );
        let mut actions = picker.actions.iter().map(|action| &action.button);
        let copy = actions.find(|button| button.key.as_str() == "copy");
        let copy = copy.expect("the button to copy");
        let held = copy.shortcut.clone().expect("a shortcut").modifiers;
        let mut codes: Vec<u32> = held.iter().copied().map(code_of).collect();
        codes.push(LETTER_C);
        hand.keys(&codes);
        assert_eq!(
            bench.changes(),
            [(copy.key.to_string(), Change::Pressed(held))]
        );
        // The focus goes around at the ends.
        let at = picker.entries.iter().position(|entry| entry.key == focus);
        let at = at.expect("the entry with the focus");
        let count = picker.entries.len();
        for (codes, step) in [
            (&[RIGHT][..], 1),
            (&[TAB], 2),
            (&[CONTROL, TAB], 3),
            (&[SHIFT, TAB], 2),
        ] {
            hand.keys(codes);
            bench.settle();
            assert_eq!(
                bench.probe.focused(PICKER).map(|focus| focus.0),
                Some(key((at + step) % count)),
                "{codes:?}"
            );
        }
        hand.keys(&[SPACE_BAR]);
        assert_eq!(bench.changes(), [pressed(&key((at + 2) % count))]);
        hand.keys(&[ESCAPE]);
        bench.settle();
        let events: Vec<_> = bench
            .events()
            .into_iter()
            .map(|event| event.action)
            .collect();
        assert_eq!(events, [Action::Dismissed]);
    }

    /// The sample with waiting links, with the shortcuts of Linux.
    fn sample_waiting() -> Picker {
        let mut picker = samples::waiting();
        let waiting = picker.waiting.as_mut().expect("links wait");
        waiting.buttons[1].shortcut = Some(Shortcut::new(&[Modifier::Control], KeyName::Delete));
        picker
    }

    /// As many links as a program can open while nobody is there.
    fn many(picker: &mut Picker, count: usize) {
        let links = &mut picker.waiting.as_mut().expect("links wait").links;
        let first = links[0].clone();
        *links = (0..count)
            .map(|number| {
                let mut link = first.clone();
                link.check.key = Key::new(format!("waiting/{number}"));
                link.check.label = format!("https://links.example/{number}");
                link
            })
            .collect();
    }

    fn waiting_links_are_a_list(bench: &mut Bench) {
        let hand = Hand::new();
        let switched = |key: &str, on| vec![(key.to_owned(), Change::Switched(on))];
        let picker = sample_waiting();
        let waiting = picker.waiting.clone().expect("links wait");
        let open = |bench: &mut Bench| {
            bench.open(PICKER, Content::Picker(picker.clone()));
            bench.probe.wait(Duration::from_millis(100));
            bench.signals.borrow_mut().clear();
        };
        open(bench);
        let lines = bench.lines();
        for line in [
            "[-] 4 links are waiting",
            "[x] https://links.example/page?id=1 Chat Example, 09:41",
            "[ ] https://news.example/today Mail Example, 10:17",
        ] {
            assert!(lines.iter().any(|it| it == line), "{line} in {lines:?}");
        }
        for button in &waiting.buttons {
            assert!(lines.contains(&format!("<{}>", button.label)), "{lines:?}");
        }
        assert!(bench.probe.press(PICKER, "waiting/2"));
        assert_eq!(bench.changes(), switched("waiting/2", true));
        // The one for some of the links turns on.
        assert!(bench.probe.press(PICKER, "waiting"));
        assert_eq!(bench.changes(), switched("waiting", true));
        assert!(
            bench
                .lines()
                .contains(&"[x] 4 links are waiting".to_owned())
        );
        assert!(bench.probe.press(PICKER, "discard"));
        assert_eq!(bench.changes(), [pressed("discard")]);

        // The keyboard goes from the entries to the list and the buttons.
        open(bench);
        let key = |at: usize| picker.entries[at].key.to_string();
        let goes = |bench: &mut Bench, codes: &[u32], to: &str| {
            hand.keys(codes);
            bench.settle();
            let focused = bench.probe.focused(PICKER).map(|focus| focus.0);
            assert_eq!(focused.as_deref(), Some(to), "{codes:?}");
        };
        let focus = picker.focus.clone().expect("an entry with the focus");
        let at = picker.entries.iter().position(|entry| entry.key == focus);
        let next = key((at.expect("the entry") + 1) % picker.entries.len());
        goes(bench, &[RIGHT], &next);
        goes(bench, &[DOWN], "waiting");
        goes(bench, &[DOWN], "waiting/0");
        hand.keys(&[SPACE_BAR]);
        assert_eq!(bench.changes(), switched("waiting/0", false));
        // Return opens the links in the entry that had the focus.
        hand.keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed(&next)]);
        hand.keys(&[DIGIT_1]);
        assert_eq!(bench.changes(), [pressed(&key(0))]);
        goes(bench, &[TAB], "each");
        hand.keys(&[SPACE_BAR]);
        assert_eq!(bench.changes(), [pressed("each")]);
        goes(bench, &[TAB], &next);
        goes(bench, &[SHIFT, TAB], "each");
        goes(bench, &[SHIFT, TAB], "waiting");
        hand.keys(&[CONTROL, LETTER_A]);
        assert_eq!(bench.changes(), switched("waiting", true));
        hand.keys(&[CONTROL, DELETE]);
        let control = Change::Pressed(vec![Modifier::Control]);
        assert_eq!(bench.changes(), [("discard".to_owned(), control)]);
    }

    /// The application changes the open picker.
    fn redraw(bench: &mut Bench, change: &dyn Fn(&mut Picker)) {
        let Content::Picker(mut picker) = bench.screen().frame().content.clone() else {
            unreachable!("the picker is open");
        };
        change(&mut picker);
        if let Some(frame) = bench.screen().update(Content::Picker(picker), None) {
            LinuxShell.show(&frame.clone());
        }
        bench.probe.wait(Duration::from_millis(200));
    }

    /// What the application does when the user types: only the entries with
    /// this text are left.
    fn find(bench: &mut Bench, all: &Picker, text: &str) {
        redraw(bench, &|picker| {
            let found = all.entries.iter();
            let found = found.filter(|entry| entry.label.to_lowercase().contains(text));
            picker.entries = found.cloned().collect();
            for (at, entry) in picker.entries.iter_mut().enumerate() {
                entry.digit = char::from_digit(at as u32 + 1, 10);
            }
            picker.focus = picker.entries.first().map(|entry| entry.key.clone());
            if let Some(filter) = &mut picker.filter {
                text.clone_into(&mut filter.text);
            }
        });
    }

    fn typed(text: &str) -> (String, Change) {
        ("filter".into(), Change::Typed(text.into()))
    }

    fn a_browser_is_found_by_typing(bench: &mut Bench) {
        let hand = Hand::new();
        for (all, stays) in [(sample_picker(), false), (samples::list(), true)] {
            let focused = |bench: &Bench| bench.probe.focused(PICKER).map(|focus| focus.0);
            let first = all.focus.as_ref().expect("an entry").to_string();
            bench.open(PICKER, Content::Picker(all.clone()));
            bench.probe.wait(Duration::from_millis(200));
            assert_eq!(bench.probe.is_visible(PICKER, "filter"), stays);
            let before = bench.probe.area(PICKER).expect("the picker");
            bench.signals.borrow_mut().clear();
            // The letter goes into the field, and so does the next one.
            hand.keys(&[LETTER_W]);
            assert_eq!(bench.changes(), [typed("w")]);
            assert_eq!(focused(bench).as_deref(), Some("filter"));
            find(bench, &all, "w");
            hand.keys(&[LETTER_O]);
            assert_eq!(bench.changes(), [typed("wo")]);
            // Return waits for the entries that belong to the text.
            hand.keys(&[RETURN]);
            assert_eq!(bench.changes(), []);
            find(bench, &all, "wo");
            assert_eq!(bench.changes(), [pressed("chrome:work")]);
            // The window keeps the room for the others.
            let after = bench.probe.area(PICKER).expect("the picker");
            let grown = after[3] - before[3];
            assert!((0..60).contains(&grown), "{before:?} {after:?}");
            assert_eq!(after[2], before[2]);
            hand.keys(&[DIGIT_1]);
            assert_eq!(bench.changes(), [pressed("chrome:work")]);
            // Shift belongs to the text, and Control to the choice.
            hand.keys(&[SHIFT, LETTER_W]);
            assert_eq!(bench.changes(), [typed("woW")]);
            find(bench, &all, "nothing has this name");
            assert_eq!(
                bench.probe.written(PICKER, "filter").as_deref(),
                Some("woW")
            );
            find(bench, &all, "woW");
            hand.keys(&[RETURN]);
            assert_eq!(bench.changes(), []);
            // Escape goes back to all of them first, and closes after that.
            hand.keys(&[ESCAPE]);
            assert_eq!(bench.changes(), [typed("")]);
            find(bench, &all, "");
            assert_eq!(focused(bench), Some(first));
            assert_eq!(bench.probe.is_visible(PICKER, "filter"), stays);
            assert_eq!(bench.probe.area(PICKER), Some(before));
            hand.keys(&[ESCAPE]);
            bench.settle();
            let events = bench.events();
            let actions: Vec<_> = events.into_iter().map(|event| event.action).collect();
            assert_eq!(actions, [Action::Dismissed]);
        }
    }

    fn the_link_is_changed_in_a_field(bench: &mut Bench) {
        let hand = Hand::new();
        let edited = |text: &str| ("link".to_owned(), Change::Typed(text.into()));
        let focused = |bench: &Bench| bench.probe.focused(PICKER).map(|focus| focus.0);
        let picker = sample_picker();
        let first = picker.focus.clone().expect("an entry").to_string();
        let entries = picker.entries.clone();
        bench.open(PICKER, Content::Picker(picker));
        bench.probe.wait(Duration::from_millis(200));
        bench.signals.borrow_mut().clear();
        // The sample has the shortcuts of a Mac.
        let main = Modifier::Command;
        hand.keys(&[code_of(main), LETTER_L]);
        let shortcut =
            |key: &str, held: &[Modifier]| [(key.to_owned(), Change::Pressed(held.to_vec()))];
        assert_eq!(bench.changes(), shortcut("edit-link", &[main]));
        let editing = |problem| {
            let mut picker = samples::editing(problem);
            picker.entries.clone_from(&entries);
            picker
        };
        redraw(bench, &|picker| *picker = editing(None));
        // It has the keyboard, behind the text.
        assert_eq!(focused(bench).as_deref(), Some("link"));
        let link = "http://links.example/page?id=2";
        assert_eq!(bench.probe.link().0, Some(format!("Not encrypted {link}")));
        // A digit, a letter and the space are a part of it.
        for (key, text) in [(DIGIT_1, "1"), (LETTER_F, "1f"), (SPACE_BAR, "1f ")] {
            hand.keys(&[key]);
            assert_eq!(bench.changes(), [edited(&format!("{link}{text}"))]);
        }
        // The answer to a key does not take away what came after it.
        redraw(bench, &|picker| {
            picker.edit.as_mut().unwrap().text = format!("{link}1");
        });
        assert!(bench.probe.link().0.unwrap().ends_with("id=21f "));
        assert_eq!(bench.probe.marked(PICKER), Some(first.clone()));
        hand.keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed(&first)]);
        // Up and down go out of the text.
        for (key, at) in [
            (UP, first.as_str()),
            (DOWN, "link"),
            (DOWN, "always"),
            (UP, "link"),
        ] {
            hand.keys(&[key]);
            bench.settle();
            assert_eq!(focused(bench).as_deref(), Some(at));
        }
        hand.keys(&[LETTER_F]);
        assert_eq!(bench.changes(), [edited(&format!("{link}1f f"))]);

        // Nothing can be chosen for a text that is no link.
        let problem = "Begin with https://";
        redraw(bench, &|picker| *picker = editing(Some(problem)));
        assert_eq!(bench.probe.link().1, problem);
        assert_eq!(bench.probe.marked(PICKER), None);
        assert!(!bench.probe.press(PICKER, &first), "it is switched off");
        assert_eq!(focused(bench).as_deref(), Some("link"));
        // Escape brings the link back, and the entries get the keyboard.
        hand.keys(&[ESCAPE]);
        assert_eq!(bench.changes(), [pressed("edit-link")]);
        redraw(bench, &|picker| {
            *picker = editing(None);
            (picker.edit, picker.sign) = (None, None);
        });
        assert_eq!(focused(bench), Some(first));
        assert_eq!(bench.probe.link().0, None);
    }

    fn the_link_is_shown_as_a_code(bench: &mut Bench) {
        let hand = Hand::new();
        let picker = sample_picker();
        let first = picker.focus.clone().expect("an entry").to_string();
        bench.open(PICKER, Content::Picker(picker));
        bench.probe.wait(Duration::from_millis(200));
        bench.signals.borrow_mut().clear();
        assert_eq!(bench.probe.code(), None);
        let keys = [code_of(Modifier::Command), SHIFT, LETTER_C];
        hand.keys(&keys);
        let keys: Vec<String> = bench.changes().into_iter().map(|(key, _)| key).collect();
        assert_eq!(keys, ["code"]);
        let show = |turn: u32| {
            move |picker: &mut Picker| picker.code = samples::with_code(turn).code.clone()
        };
        redraw(bench, &show(1));
        bench.probe.wait(Duration::from_millis(400));
        let (words, width) = bench.probe.code().expect("the code is there");
        assert_eq!(words, "https://links.example/page?id=1");
        assert!((200..=280).contains(&width), "{width}");
        // Escape closes the code and not the picker.
        hand.keys(&[ESCAPE]);
        bench.probe.wait(Duration::from_millis(400));
        assert_eq!(bench.probe.code(), None);
        assert!(bench.events().is_empty());
        hand.keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed(&first)]);
        // The user wants it again. Then it goes with the picker.
        redraw(bench, &show(2));
        bench.probe.wait(Duration::from_millis(400));
        assert!(bench.probe.code().is_some());
        LinuxShell.hide(PICKER);
        bench.settle();
        assert_eq!(bench.probe.code(), None);
    }

    fn a_letter_of_the_user_opens_until_something_is_typed(bench: &mut Bench) {
        let hand = Hand::new();
        let mut all = sample_picker();
        all.entries[0].letter = Some('q');
        let first = all.entries[0].key.to_string();
        bench.open(PICKER, Content::Picker(all.clone()));
        bench.probe.wait(Duration::from_millis(200));
        bench.signals.borrow_mut().clear();
        hand.keys(&[LETTER_Q]);
        assert_eq!(bench.changes(), [pressed(&first)]);
        hand.keys(&[LETTER_W]);
        hand.keys(&[LETTER_Q]);
        assert_eq!(bench.changes(), [typed("w"), typed("wq")]);
        // The arrows go on from the entry that Return opens, and typing goes
        // on from there.
        find(bench, &all, "w");
        hand.keys(&[DOWN]);
        bench.settle();
        let focused = bench.probe.focused(PICKER).map(|focus| focus.0);
        assert_ne!(focused.as_deref(), Some("filter"));
        hand.keys(&[LETTER_Q]);
        assert_eq!(bench.changes(), [typed("wqq")]);
    }

    fn the_check_box_makes_a_rule_of_the_choice(bench: &mut Bench) {
        let hand = Hand::new();
        let picker = sample_picker();
        let first = picker.focus.clone().expect("an entry").to_string();
        bench.open(PICKER, Content::Picker(picker));
        bench.probe.wait(Duration::from_millis(200));
        bench.signals.borrow_mut().clear();
        hand.keys(&[DOWN]);
        bench.settle();
        let focused = |bench: &Bench| bench.probe.focused(PICKER).map(|focus| focus.0);
        assert_eq!(focused(bench).as_deref(), Some("always"));
        hand.keys(&[SPACE_BAR]);
        assert_eq!(bench.changes(), [("always".into(), Change::Switched(true))]);
        redraw(bench, &|picker| {
            let always = picker.always.as_mut().expect("the check box");
            always.check.on = Some(true);
            always.detail = Some("A rule opens it in Firefox".into());
        });
        // The answer of the application is no answer of the user, and the
        // keyboard stays. Return opens the marked entry.
        assert_eq!(bench.changes(), []);
        assert_eq!(focused(bench).as_deref(), Some("always"));
        hand.keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed(&first)]);
        hand.keys(&[UP]);
        bench.settle();
        assert_eq!(focused(bench), Some(first));
    }

    fn a_long_list_of_browsers_scrolls(bench: &mut Bench) {
        let hand = Hand::new();
        let mut picker = samples::list();
        hand.point(700, 500);
        bench.open(PICKER, Content::Picker(picker.clone()));
        bench.probe.wait(Duration::from_millis(200));
        // Fifteen fit on a common display, and here are more.
        let line = bench.probe.bounds(PICKER, "firefox").expect("an entry");
        assert!(picker.entries.len() >= 15);
        assert!(line[3] * 15 <= 800, "{line:?}");
        let last = picker.entries.last().expect("an entry").clone();
        for at in 100..140 {
            let key = format!("chrome:{at}").as_str().into();
            picker.entries.push(PickerEntry {
                key,
                ..last.clone()
            });
        }
        LinuxShell.hide(PICKER);
        bench.open(PICKER, Content::Picker(picker));
        bench.probe.wait(Duration::from_millis(200));
        let [_, top, _, height] = bench.probe.area(PICKER).expect("the picker");
        assert!(top >= 0 && top + height <= 1000, "{top} and {height}");
        for (keys, expected) in [(&[UP][..], "firefox"), (&[LEFT], "chrome:139")] {
            hand.keys(keys);
            bench.probe.wait(Duration::from_millis(400));
            let focused = bench.probe.focused(PICKER).map(|focus| focus.0);
            assert_eq!(focused.as_deref(), Some(expected));
            let line = bench.probe.bounds(PICKER, expected).expect("the entry");
            assert!(line[1] >= 0 && line[1] + line[3] <= height, "{line:?}");
        }
        hand.point(700, 300);
    }

    fn a_further_link_moves_no_entry(bench: &mut Bench) {
        let hand = Hand::new();
        let mut picker = sample_waiting();
        many(&mut picker, 2);
        let entry = picker.entries[0].key.to_string();
        // Where the control is on the screen.
        let place = |bench: &Bench, key: &str| {
            let [left, top, ..] = bench.probe.area(PICKER).expect("the picker");
            let inside = bench.probe.bounds(PICKER, key).expect("a control");
            [left + inside[0], top + inside[1], inside[2], inside[3]]
        };
        hand.point(700, 200);
        bench.open(PICKER, Content::Picker(picker));
        bench.probe.wait(Duration::from_millis(200));
        let before = place(bench, &entry);
        let holder = bench.probe.holder(PICKER);
        assert!(holder.is_some());
        redraw(bench, &|picker| many(picker, 3));
        assert_eq!(place(bench, &entry), before);
        // A screen reader does not read the entry again.
        assert_eq!(bench.probe.holder(PICKER), holder);

        // A long list scrolls, and it stays where the user has it.
        redraw(bench, &|picker| many(picker, 50));
        assert_eq!(place(bench, &entry), before);
        let [_, top, _, height] = bench.probe.area(PICKER).expect("the picker");
        assert!(top >= 0 && top + height <= 1000, "{top} and {height}");
        hand.keys(&[TAB]);
        for _ in 0..30 {
            hand.keys(&[DOWN]);
        }
        bench.probe.wait(Duration::from_millis(400));
        let focused = |bench: &Bench| bench.probe.focused(PICKER).map(|focus| focus.0);
        assert_eq!(focused(bench).as_deref(), Some("waiting/29"));
        let line = place(bench, "waiting/29");
        assert!(
            line[1] >= top && line[1] + line[3] <= top + height,
            "{line:?}"
        );
        redraw(bench, &|picker| many(picker, 51));
        assert_eq!(place(bench, "waiting/29"), line);
        assert_eq!(focused(bench).as_deref(), Some("waiting/29"));
        hand.point(700, 300);
    }

    fn a_further_link_replaces_no_control(bench: &mut Bench) {
        let mut waiting = sample_waiting();
        let list = waiting.waiting.take();
        waiting.link = Some("https://links.example/".into());
        bench.open(PICKER, Content::Picker(waiting.clone()));
        bench.probe.wait(Duration::from_millis(200));
        let holder = bench.probe.holder(PICKER);
        assert!(holder.is_some());
        for (link, list) in [(None, list), (waiting.link.clone(), None)] {
            let picker = Picker {
                link,
                waiting: list,
                ..waiting.clone()
            };
            let frame = bench.screen().update(Content::Picker(picker), None);
            LinuxShell.show(&frame.expect("something changed").clone());
            bench.probe.wait(Duration::from_millis(200));
            assert_eq!(bench.probe.holder(PICKER), holder);
        }

        // The larger window gets a row for each.
        let surface = Surface::Waiting;
        bench.open(surface, samples::content(surface));
        assert!(bench.probe.focus(surface, "link/2"));
        let holder = bench.probe.holder(surface);
        let mut form = bench.form();
        let rows = &mut form.pages[0].sections[1].rows;
        let mut row = rows[0].clone();
        row.key = "link/99".into();
        rows.push(row);
        bench.update(form, None);
        assert_eq!(bench.probe.holder(surface), holder);
        assert!(bench.probe.focus(surface, "link/99"));
    }

    /// Return must choose the same entry for every link.
    fn every_question_starts_at_its_own_entry(bench: &mut Bench) {
        let picker = sample_picker();
        let first = picker.focus.clone().expect("an entry with the focus");
        for _ in 0..3 {
            bench.open(PICKER, Content::Picker(picker.clone()));
            // The window is drawn several times meanwhile.
            bench.probe.wait(Duration::from_millis(200));
            assert_eq!(
                bench.probe.focused(PICKER).map(|focus| focus.0),
                Some(first.to_string())
            );
        }
    }

    fn a_key_that_stays_down_chooses_once(bench: &mut Bench) {
        let hand = Hand::new();
        let content = || Content::Picker(sample_picker());
        bench.open(PICKER, content());
        bench.probe.wait(Duration::from_millis(100));
        bench.signals.borrow_mut().clear();
        hand.send(KEY_PRESS_EVENT, DIGIT_1 + 8, 0, 0);
        // Longer than the keyboard waits before it repeats a key.
        bench.probe.wait(Duration::from_millis(1000));
        assert_eq!(bench.changes().len(), 1);
        // The next question comes while the key is still down.
        bench.open(PICKER, content());
        bench.probe.wait(Duration::from_millis(500));
        assert_eq!(bench.changes(), []);
        hand.send(KEY_RELEASE_EVENT, DIGIT_1 + 8, 0, 0);
        bench.settle();
        hand.keys(&[DIGIT_1]);
        assert_eq!(bench.changes().len(), 1);
    }

    /// The browser of the first link comes to the front while the next link
    /// waits for its answer.
    fn the_next_question_keeps_the_keyboard(bench: &mut Bench) {
        let hand = Hand::new();
        let content = || Content::Picker(sample_picker());
        let other = Screen::new(LOG, samples::content(LOG)).expect("the content fits");
        // Another window comes to the front. Does the picker get the key?
        let chooses = |bench: &mut Bench| {
            LinuxShell.hide(LOG);
            LinuxShell.show(other.frame());
            bench.probe.wait(Duration::from_millis(400));
            bench.signals.borrow_mut().clear();
            hand.keys(&[DIGIT_1]);
            bench.settle();
            let signals = bench.signals.take();
            let is_choice =
                |signal: &Signal| matches!(signal, Signal::Used(event) if event.surface == PICKER);
            signals.iter().any(is_choice)
        };
        bench.open(PICKER, content());
        // The first question does not fight for the keyboard.
        LinuxShell.hide(PICKER);
        bench.probe.wait(Duration::from_millis(1200));
        bench.open(PICKER, content());
        assert!(!chooses(bench));
        // The next one does, but not forever: the user may want to go away.
        bench.open(PICKER, content());
        for _ in 0..3 {
            assert!(chooses(bench));
        }
        assert!(!chooses(bench));
        // The application can bring it back.
        let frame = bench.screen().frame().clone();
        LinuxShell.show(&frame);
        bench.probe.wait(Duration::from_millis(400));
        bench.changes();
        hand.keys(&[DIGIT_1]);
        assert_eq!(bench.changes().len(), 1);
        LinuxShell.hide(LOG);
    }

    /// Nobody has asked for the window, and the user may be typing.
    fn a_quiet_picker_leaves_the_keyboard(bench: &mut Bench) {
        let hand = Hand::new();
        let mut quiet = sample_picker();
        let words = "Click here to use the keys".to_owned();
        quiet.quiet = Some(words.clone());
        let first = quiet.entries[0].key.to_string();
        let long = Duration::from_millis(400);
        let other = Screen::new(LOG, samples::content(LOG)).expect("the content fits");
        let only_picker = |bench: &mut Bench| {
            bench.settle();
            let is_other =
                |signal: &Signal| matches!(signal, Signal::Used(event) if event.surface == LOG);
            bench
                .signals
                .borrow_mut()
                .retain(|signal| !is_other(signal));
            bench.changes()
        };
        let is_quiet = |bench: &Bench| bench.probe.read(PICKER).1.contains(&words);
        let open = |bench: &mut Bench, picker: &Picker| {
            bench.open(PICKER, Content::Picker(sample_picker()));
            LinuxShell.hide(PICKER);
            LinuxShell.show(other.frame());
            bench.probe.wait(long);
            let screen = Screen::new(PICKER, Content::Picker(picker.clone()));
            let screen = screen.expect("the content fits");
            LinuxShell.show(screen.frame());
            bench.screen = Some(screen);
            bench.probe.wait(long);
            bench.signals.borrow_mut().clear();
        };
        open(bench, &quiet);
        assert!(is_quiet(bench));
        assert_eq!(bench.probe.marked(PICKER), None);
        hand.keys(&[DIGIT_1]);
        hand.keys(&[RETURN]);
        assert_eq!(only_picker(bench), []);
        // A click beside the browsers is enough.
        let [left, top, _, _] = bench.probe.area(PICKER).expect("the picker");
        let small = |number: i32| i16::try_from(number + 5).expect("a place on the screen");
        hand.click((small(left), small(top)), 1);
        bench.until("the keys count", || !is_quiet(bench));
        assert_eq!(bench.probe.marked(PICKER).as_ref(), Some(&first));
        hand.keys(&[DIGIT_1]);
        assert_eq!(only_picker(bench), [pressed(&first)]);
        LinuxShell.hide(PICKER);

        // One on a browser opens the link at once.
        open(bench, &quiet);
        hand.click(bench.middle(PICKER, &first), 1);
        assert_eq!(only_picker(bench), [pressed(&first)]);
        LinuxShell.hide(PICKER);

        // The user has clicked the next link.
        open(bench, &quiet);
        let content = Content::Picker(sample_picker());
        let frame = bench.screen().update(content, None).cloned();
        let frame = frame.expect("a change");
        LinuxShell.show(&frame);
        LinuxShell.show(&frame);
        bench.until("the keys count", || !is_quiet(bench));
        assert_eq!(bench.probe.marked(PICKER).as_ref(), Some(&first));
        hand.keys(&[DIGIT_1]);
        assert_eq!(only_picker(bench), [pressed(&first)]);
        LinuxShell.hide(LOG);
    }

    fn the_picker_is_at_the_pointer(bench: &mut Bench) {
        let hand = Hand::new();
        let picker = sample_picker();
        let first = picker.focus.clone().expect("an entry").to_string();
        // Without a window manager the window begins at the corner.
        for (x, y) in [(700, 300), (5, 300), (1395, 990)] {
            hand.point(x, y);
            bench.open(PICKER, Content::Picker(picker.clone()));
            bench.probe.wait(Duration::from_millis(200));
            let [left, top, width, height] = bench.probe.area(PICKER).expect("the picker");
            let (x, y) = (i32::from(x), i32::from(y));
            assert!(
                left >= 0 && left + width <= 1400,
                "{left} and {width} at {x}"
            );
            assert!(
                top >= 0 && top + height <= 1000,
                "{top} and {height} at {y}"
            );
            let [from, above, wide, high] = bench.probe.bounds(PICKER, &first).expect("the entry");
            let middle = (left + from + wide / 2, top + above + high / 2);
            let is_at_edge = left == 0 || left + width == 1400;
            assert!(is_at_edge || (middle.0 - x).abs() <= 2, "{middle:?} at {x}");
            let is_at_edge = top + height == 1000;
            assert!(
                is_at_edge || (middle.1 - y).abs() <= 12,
                "{middle:?} at {y}"
            );
        }
        // One that nobody asked for stays out of the way of a click.
        hand.point(700, 300);
        let quiet = Picker {
            quiet: Some("Click here to use the keys".into()),
            ..picker
        };
        LinuxShell.hide(PICKER);
        bench.open(PICKER, Content::Picker(quiet));
        bench.probe.wait(Duration::from_millis(200));
        assert_eq!(bench.probe.marked(PICKER), None);
        let [left, top, width, _] = bench.probe.area(PICKER).expect("the picker");
        assert_eq!(top, 312);
        assert!((left + width / 2 - 700).abs() <= 1, "{left} and {width}");
    }

    fn a_double_click_on_a_link_chooses_nothing(bench: &mut Bench) {
        let hand = Hand::new();
        let picker = sample_picker();
        let first = picker.focus.clone().expect("an entry").to_string();
        for layout in [Layout::Row, Layout::List] {
            let picker = Picker {
                layout,
                ..picker.clone()
            };
            hand.point(700, 300);
            LinuxShell.hide(PICKER);
            bench.open(PICKER, Content::Picker(picker));
            bench.probe.wait(Duration::from_millis(100));
            // The second half of a double click.
            hand.click((700, 300), 1);
            assert_eq!(bench.changes(), [], "{layout:?}");
            // GTK waits for 400 milliseconds.
            bench.probe.wait(Duration::from_millis(500));
            hand.click((700, 300), 1);
            assert_eq!(bench.changes(), [pressed(&first)], "{layout:?}");
        }
        // One at another place is not half of anything.
        let last = sample_picker().entries[1].key.to_string();
        LinuxShell.hide(PICKER);
        bench.open(PICKER, Content::Picker(sample_picker()));
        bench.probe.wait(Duration::from_millis(100));
        hand.click(bench.middle(PICKER, &last), 1);
        assert_eq!(bench.changes(), [pressed(&last)]);
        hand.point(700, 300);
    }

    fn the_pointer_marks_an_entry(bench: &mut Bench) {
        let hand = Hand::new();
        let picker = sample_picker();
        let keys: Vec<String> = picker.entries.iter().map(|it| it.key.to_string()).collect();
        // The window opens under a pointer that is at rest over the first one.
        hand.point(700, 300);
        let other = Picker {
            focus: Some(picker.entries[1].key.clone()),
            ..picker
        };
        bench.open(PICKER, Content::Picker(other));
        bench.probe.wait(Duration::from_millis(200));
        assert_eq!(bench.probe.marked(PICKER).as_ref(), Some(&keys[1]));
        let middle = bench.middle(PICKER, &keys[0]);
        hand.point(middle.0, middle.1);
        bench.settle();
        assert_eq!(bench.probe.marked(PICKER).as_ref(), Some(&keys[0]));
        hand.keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed(&keys[0])]);
        // The keys go on from there, and the pointer at rest changes nothing.
        hand.keys(&[RIGHT]);
        bench.settle();
        assert_eq!(bench.probe.marked(PICKER).as_ref(), Some(&keys[1]));
        redraw(bench, &|picker| picker.note = None);
        bench.probe.wait(Duration::from_millis(100));
        assert_eq!(bench.probe.marked(PICKER).as_ref(), Some(&keys[1]));
        // A check box keeps the keyboard.
        bench.probe.focus(PICKER, "always");
        hand.point(middle.0 + 4, middle.1);
        bench.settle();
        assert_eq!(bench.probe.marked(PICKER).as_ref(), Some(&keys[0]));
        let focused = bench.probe.focused(PICKER).map(|focus| focus.0);
        assert_eq!(focused.as_deref(), Some("always"));
        hand.point(700, 300);
    }

    fn the_held_keys_are_explained(bench: &mut Bench) {
        let hand = Hand::new();
        let picker = sample_picker();
        bench.open(PICKER, Content::Picker(picker.clone()));
        bench.probe.wait(Duration::from_millis(100));
        for held in &picker.held {
            let code = code_of(held.modifier);
            assert!(!bench.lines().contains(&held.label), "{}", held.label);
            hand.send(KEY_PRESS_EVENT, code + 8, 0, 0);
            bench.settle();
            assert!(bench.lines().contains(&held.label), "{}", held.label);
            hand.send(KEY_RELEASE_EVENT, code + 8, 0, 0);
            bench.settle();
        }
        // Each entry has the menu of the description.
        let mut menus = 0;
        for entry in picker.entries.iter().filter(|entry| !entry.menu.is_empty()) {
            menus += 1;
            assert!(bench.probe.press(PICKER, entry.key.as_str()));
        }
        assert!(menus > 0);
        bench.changes();
    }

    fn the_lists_are_drawn(bench: &mut Bench) {
        for surface in [HISTORY, LOG] {
            bench.open(surface, samples::content(surface));
            let Content::Table(table) = samples::content(surface) else {
                unreachable!("the sample of a list");
            };
            let lines = bench.lines();
            let records = table.groups.iter().flat_map(|group| &group.records);
            let cells = records.clone().flat_map(|record| &record.cells);
            let texts = cells.map(|cell| &cell.text);
            let titles = table.columns.iter().map(|column| &column.label);
            let groups = table.groups.iter().filter_map(|group| group.label.as_ref());
            for text in texts.chain(titles).chain(groups) {
                assert!(lines.contains(text), "{text} in {lines:?}");
            }
            for note in &table.notes {
                assert!(lines.iter().any(|line| line.contains(&note.label)));
            }
            let keys = table.tools.iter().map(|row| &row.key);
            let keys = keys.chain(table.buttons.iter().map(|button| &button.key));
            for key in keys.chain(records.map(|record| &record.key)) {
                assert!(bench.probe.has(surface, key.as_str()), "{key}");
            }
            assert_eq!(bench.changes(), [], "drawing is not using");
        }
    }

    fn a_list_to_read_is_used(bench: &mut Bench) {
        let hand = Hand::new();
        bench.open(HISTORY, samples::content(HISTORY));
        let one = |change: fn(Vec<Key>) -> Change| {
            [("opened".to_owned(), change(vec!["opened/1".into()]))]
        };
        hand.click(bench.middle(HISTORY, "opened/1"), 1);
        assert_eq!(bench.changes(), one(Change::Selected));
        bench.relist(|table| table.selected = vec!["opened/1".into()]);
        assert_eq!(bench.changes(), []);
        hand.keys(&[RETURN]);
        assert_eq!(
            bench.changes(),
            [("opened".to_owned(), Change::Opened("opened/1".into()))]
        );
        hand.keys(&[CONTROL, LETTER_C]);
        assert_eq!(bench.changes(), one(Change::Copied));
        // The menu has "Open In", "Copy Link" and "Remove".
        hand.keys(&[SHIFT, F10]);
        bench.probe.wait(Duration::from_millis(200));
        hand.keys(&[DOWN]);
        hand.keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed("opened/1/copy")]);
        bench.probe.wait(Duration::from_millis(200));
        hand.keys(&[DELETE]);
        assert_eq!(bench.changes(), one(Change::Removed));
        // The line goes, and the other one has the keyboard.
        bench.relist(|table| {
            table.groups[0].records.pop();
            table.selected.clear();
        });
        assert_eq!(bench.changes(), []);
        assert_eq!(
            bench.probe.focused_line(HISTORY).as_deref(),
            Some("opened/0")
        );
        // A right click selects the line that the menu is for.
        hand.click(bench.middle(HISTORY, "opened/0"), 3);
        assert_eq!(
            bench.changes(),
            [(
                "opened".to_owned(),
                Change::Selected(vec!["opened/0".into()])
            )]
        );
        hand.keys(&[ESCAPE]);
        bench.probe.wait(Duration::from_millis(200));
        // A letter begins a search.
        hand.keys(&[LETTER_C]);
        assert_eq!(
            bench.changes().last(),
            Some(&("search".to_owned(), Change::Typed("c".into())))
        );
        hand.keys(&[CONTROL, LETTER_W]);
        bench.settle();
        let events: Vec<_> = bench
            .events()
            .into_iter()
            .map(|event| event.action)
            .collect();
        assert_eq!(events, [Action::Dismissed]);
    }

    /// The log with as many lines, ten for each link.
    fn long_log(lines: Range<usize>) -> Vec<Group> {
        let mut groups: Vec<Group> = Vec::new();
        for at in lines {
            let label = Some(format!("Link {}", at / 10));
            let record = Record {
                key: Key::new(format!("event/{at}")),
                label: format!("Line {at}"),
                cells: ["Opened", "https://a.example/", "Firefox"]
                    .map(Cell::new)
                    .to_vec(),
                menu: Vec::new(),
            };
            match groups.last_mut().filter(|group| group.label == label) {
                Some(group) => group.records.push(record),
                None => groups.push(Group {
                    label,
                    records: vec![record],
                }),
            }
        }
        groups
    }

    fn lines_keep_their_place(bench: &mut Bench) {
        bench.open(LOG, samples::content(LOG));
        bench.relist(|table| table.groups = long_log(0..200));
        bench.probe.wait(Duration::from_millis(200));
        // The end is in view, and stays there.
        assert!(bench.probe.bounds(LOG, "event/199").is_some());
        bench.relist(|table| table.groups = long_log(0..203));
        assert!(bench.probe.bounds(LOG, "event/202").is_some());
        // In the middle the lines stay, also when the oldest ones go.
        assert!(bench.probe.go_to_line(LOG, "event/100"));
        bench.probe.wait(Duration::from_millis(200));
        let place = bench.probe.bounds(LOG, "event/100");
        assert!(place.is_some());
        for lines in [0..230, 25..260] {
            bench.relist(|table| table.groups = long_log(lines));
            bench.probe.wait(Duration::from_millis(100));
            assert_eq!(bench.probe.bounds(LOG, "event/100"), place);
            assert_eq!(bench.probe.focused_line(LOG).as_deref(), Some("event/100"));
        }
        // A line that is drawn again keeps the keyboard.
        bench.relist(|table| {
            let mut records = table.groups.iter_mut().flat_map(|group| &mut group.records);
            let line = records.find(|record| record.key.as_str() == "event/100");
            line.expect("the line").cells[2].text = "Chrome".into();
        });
        bench.probe.wait(Duration::from_millis(100));
        assert!(bench.lines().contains(&"Chrome".to_owned()));
        assert_eq!(bench.probe.focused_line(LOG).as_deref(), Some("event/100"));
        // The history has the newest line at the top.
        bench.open(HISTORY, samples::content(HISTORY));
        bench.relist(|table| table.groups = long_log(100..200));
        bench.probe.wait(Duration::from_millis(100));
        let first = bench.probe.bounds(HISTORY, "event/100");
        assert!(first.is_some());
        bench.relist(|table| table.groups = long_log(98..200));
        bench.probe.wait(Duration::from_millis(100));
        assert_eq!(bench.probe.bounds(HISTORY, "event/98"), first);
        assert_eq!(bench.changes(), []);
    }

    fn sample_tray(change: impl FnOnce(&mut Tray)) -> Content {
        let mut content = samples::content(TRAY);
        if let Content::Tray(tray) = &mut content {
            change(tray);
        }
        content
    }

    fn the_panel_has_the_icon_and_its_menu(bench: &mut Bench) {
        let mut host = Host::new();
        host.start();
        bench.settle();
        let letters = Badge::Initials("WP".into());
        let content = sample_tray(|tray| {
            for entry in &mut tray.entries {
                if let Entry::Command(command) = entry
                    && command.checked == Some(false)
                {
                    command.label = "My_Browser".into();
                    command.icon = Some(Icon::Symbol(viareto_ui_model::Symbol::Browser));
                    command.badge = Some(letters.clone());
                    break;
                }
            }
        });
        let Content::Tray(tray) = &content else {
            unreachable!("the sample of the tray");
        };
        let tray = tray.clone();
        bench.open(TRAY, content);
        bench.until("the icon is there", || host.item().is_some());

        let text = |name: &str| host.property(name).get::<String>().expect("a text");
        assert_eq!(text("Title"), "Viareto");
        let icon = Path::new(&text("IconThemePath")).join(format!("{}.svg", text("IconName")));
        assert!(icon.is_file(), "{icon:?}");
        assert_eq!(host.property("ItemIsMenu").get::<bool>(), Some(true));

        bench.signals.borrow_mut().clear();
        let entries = host.open();
        bench.settle();
        assert_eq!(*bench.signals.borrow(), [Signal::Opening(TRAY)]);
        fn labels(entries: &[Entry], into: &mut Vec<String>) {
            for entry in entries {
                match entry {
                    Entry::Command(command) => into.push(command.label.replace('_', "__")),
                    Entry::Heading(text) => into.push(text.clone()),
                    Entry::Submenu(submenu) => {
                        into.push(submenu.label.clone());
                        labels(&submenu.entries, into);
                    }
                    Entry::Separator => {}
                }
            }
        }
        let mut wanted = Vec::new();
        labels(&tray.entries, &mut wanted);
        let seen: Vec<String> = entries.iter().map(|entry| entry.label.clone()).collect();
        assert_eq!(seen, wanted);
        // The profile has a picture with its letters, a symbol only a name.
        let find = |label: &str| {
            let found = entries.iter().find(|entry| entry.label == label);
            found.unwrap_or_else(|| panic!("{label}")).clone()
        };
        let profile = find("My__Browser");
        assert_eq!(profile.checked, Some(false));
        assert!(profile.picture.starts_with(b"\x89PNG"), "{profile:?}");
        if let Some(folder) = std::env::var_os("VIARETO_TEST_PICTURES") {
            let file = Path::new(&folder).join("menu-entry.png");
            std::fs::write(file, &profile.picture).expect("the picture");
        }
        assert!(entries.iter().any(|entry| entry.checked == Some(true)));
        assert!(entries.iter().any(|entry| !entry.icon.is_empty()));
        assert!(entries.iter().any(|entry| !entry.enabled));

        bench.signals.borrow_mut().clear();
        bench.tokens.borrow_mut().clear();
        host.choose("Quit Viareto");
        assert_eq!(bench.changes(), [pressed("quit")]);
        // The panel gives the right to open a window, or it does not.
        assert_eq!(*bench.tokens.borrow(), Vec::<String>::new());
        host.pass("from the panel");
        host.choose("Quit Viareto");
        assert_eq!(bench.changes(), [pressed("quit")]);
        assert_eq!(*bench.tokens.borrow(), ["from the panel"]);
        // Another menu arrives while the icon is there.
        let label = "Another Entry";
        let content = sample_tray(|tray| {
            tray.entries = vec![Command::new("another", label).into()];
        });
        if let Some(frame) = bench.screen().update(content, None) {
            LinuxShell.show(&frame.clone());
        }
        bench.until("the new menu is there", || {
            host.open().iter().any(|entry| entry.label == label)
        });
        host.choose(label);
        assert_eq!(bench.changes(), [pressed("another")]);

        // A hidden icon goes.
        bench.add(TRAY, sample_tray(|tray| tray.visible = false));
        bench.until("the icon is gone", || host.item().is_none());
        host.stop();
    }

    fn the_panel_gets_a_picture_when_the_icon_has_no_name(bench: &mut Bench) {
        use gtk::prelude::TextureExt as _;
        const SIDE: i32 = 64;
        let folder = std::env::temp_dir().join(format!("viareto-icon-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let (picture, app) = (folder.join("icon.png"), folder.join("browser.desktop"));
        // A blue square.
        let bytes = [0, 0, 255, 255].repeat((SIDE * SIDE) as usize);
        let bytes = gtk::glib::Bytes::from_owned(bytes);
        let format = gtk::gdk::MemoryFormat::R8g8b8a8;
        let blue = gtk::gdk::MemoryTexture::new(SIDE, SIDE, format, &bytes, SIDE as usize * 4);
        std::fs::write(&picture, blue.save_to_png_bytes()).expect("a picture");
        let entry = "[Desktop Entry]\nType=Application\nName=Browser\nExec=/bin/true %u\nIcon=";
        std::fs::write(&app, format!("{entry}{}\n", picture.display())).expect("an entry");

        let mut host = Host::new();
        host.start();
        bench.settle();
        let sample = |icon: &Icon, is_marked: bool| {
            sample_tray(|tray| {
                tray.icon = icon.clone();
                tray.is_marked = is_marked;
            })
        };
        let of_app = Icon::App {
            id: "browser".to_owned(),
            path: app,
        };
        bench.open(TRAY, sample(&of_app, false));
        bench.until("the icon is there", || host.item().is_some());
        type Pictures = Vec<(i32, i32, Vec<u8>)>;
        let look = || {
            let name = host.property("IconName").get::<String>().expect("a text");
            let pictures = host.property("IconPixmap").get::<Pictures>();
            (name, pictures.expect("a list of pictures"))
        };
        // The alpha, red, green and blue at a place of the largest picture, in
        // parts of its side.
        let at = |pictures: &Pictures, (x, y): (f64, f64)| {
            let (width, _, bytes) = pictures.last().expect("a picture");
            let pixel = |part: f64| (part * f64::from(*width)) as usize;
            let start = (pixel(y) * *width as usize + pixel(x)) * 4;
            bytes[start..start + 4].to_vec()
        };
        const BLUE: [u8; 4] = [255, 0, 0, 255];
        let (name, pictures) = look();
        assert_eq!(name, "");
        let sides: Vec<_> = pictures.iter().map(|(x, y, _)| (*x, *y)).collect();
        assert_eq!(sides, [(24, 24), (32, 32), (64, 64)]);
        assert_eq!(at(&pictures, (0.1, 0.1)), BLUE);
        assert_eq!(at(&pictures, MARK.middle), BLUE);

        let mut show = |icon: &Icon, is_marked: bool| {
            if let Some(frame) = bench.screen().update(sample(icon, is_marked), None) {
                LinuxShell.show(&frame.clone());
            }
            bench.settle();
        };
        show(&of_app, true);
        let (name, pictures) = look();
        assert_eq!(name, "");
        assert_eq!(at(&pictures, (0.1, 0.1)), BLUE);
        let mark = at(&pictures, MARK.middle);
        assert!(mark[0] == 255 && mark[1] > 200 && mark[3] < 50, "{mark:?}");
        // The ring around the mark is free.
        let ring = MARK.middle.0 - (MARK.radius + MARK.free) / 2.0;
        assert_eq!(at(&pictures, (ring, MARK.middle.1))[0], 0);

        // The signs of Viareto have a drawing with the mark.
        for name in ["tray-outline", "tray-filled"] {
            let own = Icon::Viareto(name.into());
            show(&own, false);
            let (plain, _) = look();
            show(&own, true);
            let (marked, pictures) = look();
            assert_ne!(plain, marked);
            assert!(pictures.is_empty());
            let folder = host.property("IconThemePath").get::<String>();
            let file = Path::new(&folder.expect("a text")).join(format!("{marked}.svg"));
            assert!(file.is_file(), "{file:?}");
        }
        bench.add(TRAY, sample_tray(|tray| tray.visible = false));
        bench.until("the icon is gone", || host.item().is_none());
        host.stop();
        std::fs::remove_dir_all(&folder).expect("the folder of the test");
    }

    /// The last one, because the application is over after it.
    fn the_notices_go_with_the_application(bench: &mut Bench) {
        let service = Service::start();
        LinuxShell.notify(&Notice {
            action: "Show".to_owned(),
            key: "a".into(),
            title: "Another browser".to_owned(),
            text: "Firefox".to_owned(),
            buttons: Vec::new(),
        });
        bench.until("the notice comes", || !service.notices.borrow().is_empty());
        bench.settle();
        LinuxShell.quit();
        bench.until("the notice goes", || *service.closed.borrow() == [1]);
    }

    fn the_settings_have_the_menu_without_a_tray(bench: &mut Bench) {
        let has_button = |bench: &Bench| {
            let [button] = ["main-menu"].map(|key| bench.probe.is_visible(SETTINGS, key));
            button
        };
        bench.open(SETTINGS, samples::content(SETTINGS));
        bench.add(TRAY, sample_tray(|_| {}));
        bench.until("the menu is in the settings", || has_button(bench));
        let is_told = |bench: &Bench, is_there: bool| {
            bench.signals.borrow().last() == Some(&Signal::HasTray(is_there))
        };
        bench.until("the application knows", || is_told(bench, false));
        assert!(
            bench
                .probe
                .menu_of(SETTINGS, "main-menu")
                .contains(&"Quit Viareto".to_owned())
        );
        bench.signals.borrow_mut().clear();
        assert!(bench.probe.choose_in(SETTINGS, "main-menu", "Quit Viareto"));
        bench.settle();
        let signals = std::mem::take(&mut *bench.signals.borrow_mut());
        assert!(
            matches!(&signals[..], [Signal::Used(event)]
                if event.surface == TRAY
                && event.action == Action::Used("quit".into(), Change::Pressed(Vec::new()))),
            "{signals:?}"
        );
        // A panel can start later than Viareto, and again.
        let mut host = Host::new();
        for _ in 0..2 {
            host.start();
            bench.until("the icon is there", || host.item().is_some());
            bench.until("the icon has the menu", || !has_button(bench));
            bench.until("the application knows", || is_told(bench, true));
            host.stop();
            bench.until("the menu is back", || has_button(bench));
            bench.until("the application knows", || is_told(bench, false));
        }
        LinuxShell.hide(TRAY);
        bench.settle();
    }

    /// The menu in the panel is no window that the messages could stand in.
    fn the_menu_opens_the_messages(bench: &mut Bench) {
        bench.open(TRAY, samples::content(TRAY));
        let content = bench.screen().frame().content.clone();
        let messages = Dialog::Alert(Alert {
            title: "Messages".into(),
            text: "Something broke".into(),
            tone: Tone::Info,
            buttons: vec![Button::new("close", "OK").role(ButtonRole::Default)],
        });
        let show = |bench: &mut Bench, dialog: Option<Dialog>| {
            let frame = bench.screen().update(content.clone(), dialog).cloned();
            LinuxShell.show(&frame.expect("the dialog is new"));
            bench.settle();
        };
        for is_answered in [true, false] {
            show(bench, Some(messages.clone()));
            let lines = bench.probe.read(TRAY).1;
            for wanted in ["Messages", "Something broke", "<OK>"] {
                assert!(lines.iter().any(|line| line == wanted), "{lines:#?}");
            }
            let expected = if is_answered {
                assert!(bench.probe.answer(TRAY, "close"));
                Action::Used("close".into(), Change::Pressed(Vec::new()))
            } else {
                bench.probe.close(TRAY);
                Action::Dismissed
            };
            bench.settle();
            let actions = bench.events().into_iter().map(|event| event.action);
            assert_eq!(actions.collect::<Vec<_>>(), [expected]);
            show(bench, None);
            assert_eq!(bench.probe.read(TRAY).1, [""; 0]);
        }
        LinuxShell.hide(TRAY);
        bench.settle();
    }

    /// Another program that wants keys. Returns whether they were free.
    fn take_keys(hand: &Hand, held: ModMask, code: u32) -> bool {
        let code = u8::try_from(code + 8).expect("a small number");
        let mode = GrabMode::ASYNC;
        let asked = hand
            .connection
            .grab_key(false, hand.root, held, code, mode, mode);
        asked.expect("a connection").check().is_ok()
    }

    fn shortcuts_work_in_every_app(bench: &mut Bench) {
        for surface in FORMS.into_iter().chain(OTHERS) {
            LinuxShell.hide(surface);
        }
        bench.settle();
        let hand = Hand::new();
        let held = [Modifier::Control, Modifier::Alt];
        let keys = |place| Shortcut::new(&held, KeyName::Place(place));
        let press = |letter: u32| hand.keys(&[CONTROL, ALT, letter]);
        let both = ModMask::CONTROL | ModMask::M1;
        let listen = |bench: &Bench, wanted: &[(&'static str, &'static str)]| {
            bench.signals.borrow_mut().clear();
            let wanted: Vec<(Key, Shortcut)> = wanted
                .iter()
                .map(|(key, place)| ((*key).into(), keys(place)))
                .collect();
            LinuxShell.listen(&wanted);
            bench.settle();
            let signals = std::mem::take(&mut *bench.signals.borrow_mut());
            let [Signal::Listening(listened)] = &signals[..] else {
                panic!("{signals:?}");
            };
            let results = listened
                .iter()
                .map(|one| (one.key.to_string(), one.result.clone()));
            results.collect::<Vec<_>>()
        };
        let got = |bench: &Bench| {
            bench.settle();
            let signals = std::mem::take(&mut *bench.signals.borrow_mut());
            let keys = signals.into_iter().filter_map(|signal| match signal {
                Signal::Shortcut { key, closed_menu } => {
                    assert!(!closed_menu);
                    Some(key.to_string())
                }
                _ => None,
            });
            keys.collect::<Vec<_>>()
        };

        assert!(take_keys(&hand, both, LETTER_C));
        let results = listen(bench, &[("menu", "KeyC"), ("open", "KeyW")]);
        let taken = ("menu".to_owned(), Err(Taken::ByApp));
        assert_eq!(results, [taken, ("open".to_owned(), Ok(()))]);
        press(LETTER_W);
        press(LETTER_C);
        assert_eq!(got(bench), ["open"]);
        // Another key with them, or one less, is another shortcut.
        hand.keys(&[CONTROL, ALT, SHIFT, LETTER_W]);
        hand.keys(&[CONTROL, LETTER_W]);
        assert_eq!(got(bench), [""; 0]);
        for lock in [CAPS_LOCK, NUM_LOCK] {
            hand.keys(&[lock]);
            press(LETTER_W);
            hand.keys(&[lock]);
            assert_eq!(got(bench), ["open"], "{lock}");
        }
        // The keyboard repeats a key that stays down.
        for code in [CONTROL, ALT, LETTER_W] {
            hand.send(KEY_PRESS_EVENT, code + 8, 0, 0);
        }
        bench.probe.wait(Duration::from_millis(1000));
        for code in [LETTER_W, ALT, CONTROL] {
            hand.send(KEY_RELEASE_EVENT, code + 8, 0, 0);
        }
        assert_eq!(got(bench), ["open"]);

        // Two commands change their keys with each other.
        listen(bench, &[("open", "KeyW"), ("menu", "KeyD")]);
        let results = listen(bench, &[("open", "KeyD"), ("menu", "KeyW")]);
        assert!(
            results.iter().all(|(_, result)| result.is_ok()),
            "{results:?}"
        );
        press(LETTER_W);
        assert_eq!(got(bench), ["menu"]);

        // While a field waits, the same keys go into the field.
        bench.open(SETTINGS, Content::Form(form(vec![recorder(None)])));
        let button = bench.middle(SETTINGS, "field");
        hand.click(button, 1);
        bench.settle();
        press(LETTER_W);
        let recorded = Change::Recorded(Some(keys("KeyW")));
        assert_eq!(bench.changes(), [("field".to_owned(), recorded)]);
        press(LETTER_W);
        assert_eq!(got(bench), ["menu"]);

        // Keys that nobody wants any more are free at once.
        assert!(!take_keys(&hand, both, LETTER_W));
        assert_eq!(listen(bench, &[]), []);
        assert!(take_keys(&hand, both, LETTER_W));
    }

    fn recorder(shortcut: Option<Shortcut>) -> Row {
        let recorder = Recorder {
            shortcut,
            empty: "Record Shortcut".into(),
            waiting: "Press the keys".into(),
            clear: "Remove the shortcut".into(),
        };
        Row::new("field", "A command", Control::Shortcut(recorder))
    }

    fn a_shortcut_opens_the_menu(bench: &mut Bench) {
        let hand = Hand::new();
        bench.open(TRAY, samples::content(TRAY));
        let held = [Modifier::Control, Modifier::Alt];
        let wanted = ("menu".into(), Shortcut::new(&held, KeyName::Place("KeyW")));
        LinuxShell.listen(&[wanted]);
        let is_open = |bench: &Bench| !bench.probe.opened_menu().is_empty();
        let open = |bench: &mut Bench| {
            hand.point(300, 200);
            LinuxShell.open_menu();
            bench.until("the menu is there", || is_open(bench));
            bench.settle();
            bench.signals.borrow_mut().clear();
        };
        open(bench);
        let lines = bench.probe.opened_menu();
        assert!(lines.contains(&"Quit Viareto".to_owned()), "{lines:?}");
        // The keys next to an entry choose it.
        hand.keys(&[code_of(Modifier::Command), LETTER_Q]);
        assert_eq!(bench.answer(), [pressed("quit")]);
        bench.until("the menu is gone", || !is_open(bench));
        // The first entry has the focus, and it is the warning.
        open(bench);
        hand.keys(&[RETURN]);
        assert_eq!(bench.answer(), [pressed("become-default")]);
        bench.until("the menu is gone", || !is_open(bench));
        open(bench);
        hand.keys(&[ESCAPE]);
        bench.until("Escape closes the menu", || !is_open(bench));
        assert_eq!(bench.changes(), []);
        open(bench);
        hand.click((1200, 900), 1);
        bench.until("a click elsewhere closes the menu", || !is_open(bench));
        // The keys that have opened the menu close it.
        open(bench);
        hand.keys(&[CONTROL, ALT, LETTER_W]);
        bench.until("the shortcut closes the menu", || !is_open(bench));
        let closed = Signal::Shortcut {
            key: "menu".into(),
            closed_menu: true,
        };
        assert!(bench.signals.borrow().contains(&closed));
        LinuxShell.listen(&[]);
        LinuxShell.hide(TRAY);
        bench.settle();
    }

    fn pictures(bench: &mut Bench, folder: &Path, system: &str) {
        for is_dark in [false, true] {
            bench.probe.dark(is_dark);
            let look = if is_dark { "dark" } else { "light" };
            let place =
                |surface, part: &str| folder.join(samples::picture(surface, system, part, look));
            for surface in FORMS {
                bench.open(surface, samples::content(surface));
                let pages = bench.form().pages;
                for page in &pages {
                    let mut form = bench.form();
                    form.page = page.key.clone();
                    bench.update(form, None);
                    bench.probe.wait(Duration::from_millis(300));
                    let part = if pages.len() > 1 {
                        page.key.as_str()
                    } else {
                        ""
                    };
                    bench.probe.shoot(surface, &place(surface, part));
                }
            }
            // These rows are below the edge of the window.
            for (surface, page, rows, part) in [
                (EDITOR, None, ["app-window", "position"], "options"),
                (
                    SETTINGS,
                    Some("browsers"),
                    ["shown", "profiles-refused"],
                    "browsers-list",
                ),
            ] {
                bench.open(surface, samples::content(surface));
                let mut form = bench.form();
                form.page = page.map_or(form.page, Into::into);
                bench.update(form.clone(), None);
                form.reveal = Some(Reveal {
                    rows: rows.map(Into::into).to_vec(),
                    turn: 1,
                });
                bench.update(form, None);
                bench.probe.wait(Duration::from_millis(600));
                bench.probe.shoot(surface, &place(surface, part));
            }
            for surface in OTHERS {
                bench.open(surface, samples::content(surface));
                bench.probe.wait(Duration::from_millis(300));
                bench.probe.shoot(surface, &place(surface, ""));
            }
            bench.open(PICKER, Content::Picker(sample_waiting()));
            bench.probe.wait(Duration::from_millis(300));
            bench.probe.shoot(PICKER, &place(PICKER, "list"));
            bench.probe.nobody_clicks();
            for (part, picker) in [
                ("names", samples::list()),
                ("found", samples::filtered()),
                ("edit", samples::editing(None)),
                ("no-link", samples::editing(Some("Begin with https://"))),
                ("code", sample_picker()),
            ] {
                LinuxShell.hide(PICKER);
                bench.open(PICKER, Content::Picker(picker));
                bench.probe.wait(Duration::from_millis(300));
                if part == "code" {
                    // The button has its place by now.
                    redraw(bench, &|picker| picker.code = samples::with_code(1).code);
                }
                bench.probe.shoot(PICKER, &place(PICKER, part));
            }
            let mut quiet = sample_picker();
            quiet.quiet = Some("Click here to use the keys".into());
            LinuxShell.hide(PICKER);
            // On Wayland it is an ordinary picker after a second.
            bench.open(PICKER, Content::Picker(quiet));
            bench.probe.shoot(PICKER, &place(PICKER, "quiet"));
            for (at, (surface, dialog)) in samples::dialogs().into_iter().enumerate() {
                if !FORMS.contains(&surface) {
                    continue;
                }
                bench.open(surface, samples::content(surface));
                let form = bench.form();
                bench.update(form, Some(dialog));
                bench.probe.wait(Duration::from_millis(500));
                let name = format!("dialogs/{system}-{at}-{look}.png");
                bench.probe.shoot(surface, &folder.join(name));
            }
        }
        println!("scale {}", bench.probe.scale());
    }

    /// Shows a sample to a person. Nothing answers, so a switch stays as the
    /// user left it.
    fn try_window(bench: &mut Bench, name: &str, page: Option<&str>) {
        let surface = FORMS
            .into_iter()
            .chain(OTHERS)
            .find(|surface| surface.name() == name);
        let surface = surface.expect("the name of a surface, such as \"rule editor\"");
        bench.open(surface, samples::content(surface));
        if let Some(page) = page {
            let mut form = bench.form();
            form.page = page.into();
            bench.update(form, None);
        }
        loop {
            bench.settle();
            for event in std::mem::take(&mut *bench.signals.borrow_mut()) {
                println!("{event:?}");
                if matches!(&event, Signal::Used(event) if event.action == Action::Dismissed) {
                    return;
                }
            }
        }
    }

    /// What the user did with the notices since the last call.
    fn noticed(bench: &Bench) -> Vec<(String, Option<String>)> {
        bench.settle();
        let signals = std::mem::take(&mut *bench.signals.borrow_mut());
        let noticed = signals.into_iter().filter_map(|signal| match signal {
            Signal::Noticed { notice, button } => {
                Some((notice.to_string(), button.map(|key| key.to_string())))
            }
            _ => None,
        });
        noticed.collect()
    }

    fn a_notice_is_shown_and_answered(bench: &mut Bench) {
        let notice = |key: &str, text: &str| Notice {
            action: "Show This".to_owned(),
            key: key.into(),
            title: "Another browser".to_owned(),
            text: text.to_owned(),
            buttons: vec![Button::new("back", "Get Them Back")],
        };
        bench.signals.borrow_mut().clear();
        let service = Service::start();
        let shown = |count: usize| {
            bench.until("the notice comes", || {
                service.notices.borrow().len() == count
            });
            service.notices.borrow().last().cloned().expect("a notice")
        };
        // Two at once are two, and one with the same key takes the place of the
        // first. Plasma would not show it if it said that it replaces that one.
        LinuxShell.notify(&notice("a", "Firefox & <others>"));
        LinuxShell.notify(&notice("b", "Second"));
        LinuxShell.notify(&notice("a", "Third"));
        let last = shown(3);
        let first = service.notices.borrow()[0].clone();
        assert_eq!(first.title, "Another browser");
        assert_eq!(first.text, "Firefox &amp; &lt;others&gt;");
        assert_eq!(
            first.actions,
            ["default", "Show This", "back", "Get Them Back"]
        );
        assert_eq!(first.entry.as_deref(), Some("com.stokaro.viareto"));
        assert_eq!((first.old, last.old), (0, 0));
        assert_eq!(*service.closed.borrow(), [1]);
        let answer = Signal::Notices(Ok(()));
        bench.until("the shell says so", || {
            let signals = bench.signals.borrow();
            signals.iter().filter(|signal| **signal == answer).count() == 3
        });

        bench.tokens.borrow_mut().clear();
        // The first one is of another program.
        service.press(7, "back", Some("other"));
        service.press(3, "back", Some("token"));
        let pressed = |key: &str, button: Option<&str>| (key.to_owned(), button.map(str::to_owned));
        assert_eq!(noticed(bench), [pressed("a", Some("back"))]);
        assert_eq!(*bench.tokens.borrow(), ["token"]);
        service.press(2, "default", None);
        assert_eq!(noticed(bench), [pressed("b", None)]);

        // One that is gone needs no closing.
        LinuxShell.notify(&notice("a", "Fourth"));
        shown(4);
        assert_eq!(*service.closed.borrow(), [1]);
        LinuxShell.withdraw(&"a".into());
        LinuxShell.withdraw(&"b".into());
        bench.until("the notice goes", || service.closed.borrow().len() > 1);
        bench.settle();
        assert_eq!(*service.closed.borrow(), [1, 4]);

        let has_another = service.has_another();
        drop(service);
        bench.settle();
        bench.signals.borrow_mut().clear();
        LinuxShell.notify(&notice("a", "Fifth"));
        if !has_another {
            bench.until("the shell says so", || {
                let signals = bench.signals.borrow();
                signals
                    .iter()
                    .any(|signal| matches!(signal, Signal::Notices(Err(_))))
            });
        }
    }

    pub fn main() {
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
            println!(
                "skipped: the test would open windows on this screen, see the first lines of the file"
            );
            return;
        }
        // A bus of its own keeps the desktop of the user out of the test.
        if std::env::var_os("VIARETO_TEST_BUS").is_none() {
            let program = std::env::current_exe().expect("the path of the test");
            let mut again = std::process::Command::new("dbus-run-session");
            again
                .arg("--")
                .arg(program)
                .args(std::env::args_os().skip(1));
            let status = again.env("VIARETO_TEST_BUS", "1").status();
            let status = status.expect("dbus-run-session is installed");
            std::process::exit(status.code().unwrap_or(1));
        }
        let signals: Rc<RefCell<Vec<Signal>>> = Rc::default();
        let tokens: Rc<RefCell<Vec<String>>> = Rc::default();
        let probe = Probe::start({
            let (signals, tokens) = (signals.clone(), tokens.clone());
            move |signal| {
                signals.borrow_mut().push(match signal {
                    Signal::WithToken(token, signal) => {
                        tokens.borrow_mut().push(token);
                        *signal
                    }
                    signal => signal,
                });
            }
        })
        .expect("a display is there");
        let mut bench = Bench {
            probe,
            signals,
            tokens,
            screen: None,
        };
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        match arguments[..] {
            ["pictures", folder, system] => {
                return pictures(&mut bench, Path::new(folder), system);
            }
            ["try", surface] => return try_window(&mut bench, surface, None),
            ["try", surface, page] => return try_window(&mut bench, surface, Some(page)),
            _ => {}
        }
        let tests: [(&str, Test); 49] = [
            (
                "a managed row has a lock and the others no gap",
                a_managed_row_has_a_lock_and_the_others_no_gap,
            ),
            ("a_time_is_typed", a_time_is_typed),
            (
                "a_notice_is_shown_and_answered",
                a_notice_is_shown_and_answered,
            ),
            ("the_samples_are_drawn", the_samples_are_drawn),
            ("a_page_is_chosen", a_page_is_chosen),
            ("tab_leaves_the_list_of_pages", tab_leaves_the_list_of_pages),
            ("a_setting_is_found", a_setting_is_found),
            ("an_answer_comes_into_view", an_answer_comes_into_view),
            (
                "a_window_is_as_high_as_its_rows",
                a_window_is_as_high_as_its_rows,
            ),
            ("a_window_keeps_its_size", a_window_keeps_its_size),
            (
                "a_switch_goes_back_when_nothing_changed",
                a_switch_goes_back_when_nothing_changed,
            ),
            (
                "a_reason_leaves_the_field_its_room",
                a_reason_leaves_the_field_its_room,
            ),
            (
                "a_field_keeps_what_the_user_types",
                a_field_keeps_what_the_user_types,
            ),
            ("code_is_typed_as_it_is", code_is_typed_as_it_is),
            ("a_list_is_used", a_list_is_used),
            ("a_line_is_dragged", a_line_is_dragged),
            ("a_choice_is_made", a_choice_is_made),
            ("dialogs_are_answered", dialogs_are_answered),
            (
                "the_window_closes_only_when_told",
                the_window_closes_only_when_told,
            ),
            (
                "every_page_fits_a_narrow_window",
                every_page_fits_a_narrow_window,
            ),
            (
                "large_text_gets_larger_windows",
                large_text_gets_larger_windows,
            ),
            ("the_picker_takes_the_keys", the_picker_takes_the_keys),
            ("a_browser_is_found_by_typing", a_browser_is_found_by_typing),
            (
                "the_link_is_changed_in_a_field",
                the_link_is_changed_in_a_field,
            ),
            ("the_link_is_shown_as_a_code", the_link_is_shown_as_a_code),
            (
                "a_letter_of_the_user_opens_until_something_is_typed",
                a_letter_of_the_user_opens_until_something_is_typed,
            ),
            (
                "the_check_box_makes_a_rule_of_the_choice",
                the_check_box_makes_a_rule_of_the_choice,
            ),
            (
                "a_long_list_of_browsers_scrolls",
                a_long_list_of_browsers_scrolls,
            ),
            ("waiting_links_are_a_list", waiting_links_are_a_list),
            (
                "a_further_link_replaces_no_control",
                a_further_link_replaces_no_control,
            ),
            (
                "a_further_link_moves_no_entry",
                a_further_link_moves_no_entry,
            ),
            (
                "the_next_question_keeps_the_keyboard",
                the_next_question_keeps_the_keyboard,
            ),
            (
                "a_quiet_picker_leaves_the_keyboard",
                a_quiet_picker_leaves_the_keyboard,
            ),
            (
                "every_question_starts_at_its_own_entry",
                every_question_starts_at_its_own_entry,
            ),
            (
                "a_key_that_stays_down_chooses_once",
                a_key_that_stays_down_chooses_once,
            ),
            ("the_picker_is_at_the_pointer", the_picker_is_at_the_pointer),
            (
                "a_double_click_on_a_link_chooses_nothing",
                a_double_click_on_a_link_chooses_nothing,
            ),
            ("the_pointer_marks_an_entry", the_pointer_marks_an_entry),
            ("the_held_keys_are_explained", the_held_keys_are_explained),
            ("the_lists_are_drawn", the_lists_are_drawn),
            ("a_list_to_read_is_used", a_list_to_read_is_used),
            ("lines_keep_their_place", lines_keep_their_place),
            (
                "the_panel_has_the_icon_and_its_menu",
                the_panel_has_the_icon_and_its_menu,
            ),
            (
                "the_panel_gets_a_picture_when_the_icon_has_no_name",
                the_panel_gets_a_picture_when_the_icon_has_no_name,
            ),
            ("the_menu_opens_the_messages", the_menu_opens_the_messages),
            ("shortcuts_work_in_every_app", shortcuts_work_in_every_app),
            ("a_shortcut_opens_the_menu", a_shortcut_opens_the_menu),
            (
                "the_settings_have_the_menu_without_a_tray",
                the_settings_have_the_menu_without_a_tray,
            ),
            (
                "the_notices_go_with_the_application",
                the_notices_go_with_the_application,
            ),
        ];
        for (name, test) in tests {
            test(&mut bench);
            println!("test {name} ... ok");
        }
    }
}
