//! Draws the samples with WinUI and uses them. The windows are on the screen
//! meanwhile, so the test runs only where nobody works: set
//! `VIARETO_TEST_SCREEN`. WinUI can start once in a process, so the cases
//! share one run.
//!
//! `shell -- NAME` runs the cases with this in their name.
//! `shell -- pictures FOLDER LOOK` writes a picture of every page and window.
//! The look of Windows, which the user has chosen, is in the names only.
//! `shell -- try SURFACE [PAGE]` shows a window until it is closed and prints
//! what the user does.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    windows::main()
}

#[cfg(windows)]
mod windows {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::path::Path;
    use std::process::{Command, ExitCode};
    use std::sync::mpsc::{self, Receiver};
    use std::time::{Duration, Instant};

    use viareto_platform_windows::probe::{self, Probe};
    use viareto_platform_windows::{WindowsShell, run};
    use viareto_ui_model::{
        self as ui, Accepts, Action, Alert, Button, ButtonRole, Change, Choice, Content, Control,
        Dialog, Entry, Event, Form, Item, Items, Key, Page, Recorder, Reorder, Row, Screen,
        Section, Shell as _, Shortcut, Signal, Size, Surface, TextField, TextKind, Tone, samples,
    };

    type Case = fn(&mut Bench);

    /// What a case needs besides the windows. A screen reader gets on without
    /// the keyboard and the pointer, which another program can hold.
    #[derive(Clone, Copy, Eq, PartialEq)]
    enum Uses {
        Reader,
        Hands,
    }

    const CASES: [(&str, Uses, Case); 13] = [
        ("the samples are drawn", Uses::Reader, the_samples_are_drawn),
        ("a page is chosen", Uses::Reader, a_page_is_chosen),
        (
            "a switch goes back when nothing changed",
            Uses::Reader,
            a_switch_goes_back_when_nothing_changed,
        ),
        (
            "a field keeps what the user types",
            Uses::Hands,
            a_field_keeps_what_the_user_types,
        ),
        (
            "code is typed as it is",
            Uses::Hands,
            code_is_typed_as_it_is,
        ),
        ("a list is used", Uses::Hands, a_list_is_used),
        ("a list takes the keys", Uses::Hands, a_list_takes_the_keys),
        ("a line is dragged", Uses::Hands, a_line_is_dragged),
        ("a choice is made", Uses::Reader, a_choice_is_made),
        (
            "a combination is recorded",
            Uses::Hands,
            a_combination_is_recorded,
        ),
        ("dialogs are answered", Uses::Hands, dialogs_are_answered),
        (
            "the window closes only when told",
            Uses::Hands,
            the_window_closes_only_when_told,
        ),
        (
            "every page fits a narrow window",
            Uses::Reader,
            every_page_fits_a_narrow_window,
        ),
    ];

    const SETTINGS: Surface = Surface::Settings;
    const EDITOR: Surface = Surface::RuleEditor;
    const FORMS: [Surface; 4] = [
        Surface::Settings,
        Surface::RuleEditor,
        Surface::ScriptEditor,
        Surface::Welcome,
    ];

    // Virtual key codes.
    const BACKSPACE: u16 = 0x08;
    const TAB: u16 = 0x09;
    const RETURN: u16 = 0x0D;
    const SHIFT: u16 = 0x10;
    const CONTROL: u16 = 0x11;
    const ALT: u16 = 0x12;
    const ESCAPE: u16 = 0x1B;
    const SPACE: u16 = 0x20;
    const UP: u16 = 0x26;
    const DOWN: u16 = 0x28;
    const DELETE: u16 = 0x2E;
    const F4: u16 = 0x73;
    const LETTER_L: u16 = 0x4C;

    /// The shell, with a screen that stands in for the application.
    struct Bench {
        probe: Probe,
        signals: Receiver<Signal>,
        screen: Option<Screen>,
    }

    impl Bench {
        fn open(&mut self, surface: Surface, content: Content) {
            for surface in FORMS {
                WindowsShell.hide(surface);
            }
            self.settle();
            let screen = Screen::new(surface, content).expect("the content fits");
            WindowsShell.show(screen.frame());
            self.screen = Some(screen);
            self.probe.wait(Duration::from_millis(400));
            // Windows gives the keyboard to the window that the user clicks.
            let [left, top, _, _] = self.probe.frame(surface).expect("a window");
            probe::point((left + 200, top + 16));
            probe::press_pointer();
            probe::release();
            self.settle();
            self.signals();
        }

        fn settle(&self) {
            self.probe.wait(Duration::from_millis(150));
        }

        fn signals(&self) -> Vec<Signal> {
            self.signals.try_iter().collect()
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
            let has_dialog = dialog.is_some();
            if let Some(frame) = self.screen().update(Content::Form(form), dialog) {
                WindowsShell.show(&frame.clone());
            }
            self.settle();
            if has_dialog {
                self.probe.wait(Duration::from_millis(400));
            }
        }

        /// What has arrived since the last call.
        fn arrived(&mut self) -> Vec<Event> {
            self.settle();
            let mut events = Vec::new();
            for signal in self.signals() {
                match signal {
                    Signal::Used(event) => {
                        let result = self.screen().check(&event);
                        assert_eq!(result, Ok(()), "{event:?}");
                        events.push(event);
                    }
                    Signal::Opening(_) => {}
                    signal => panic!("{signal:?}"),
                }
            }
            events
        }

        /// The same for something that has to come. A busy machine needs its
        /// time.
        fn events(&mut self) -> Vec<Event> {
            let mut events = self.arrived();
            let start = Instant::now();
            while events.is_empty() && start.elapsed() < Duration::from_secs(5) {
                events = self.arrived();
                if !events.is_empty() {
                    events.extend(self.arrived());
                }
            }
            events
        }

        /// Nothing has happened.
        #[track_caller]
        fn quiet(&mut self) {
            assert_eq!(self.arrived(), []);
        }

        /// What the user did since the last call. Each event passes the check
        /// of the contract.
        fn changes(&mut self) -> Vec<(String, Change)> {
            let events = self.events().into_iter();
            let changes = events.filter_map(|event| match event.action {
                Action::Used(key, change) => Some((key.to_string(), change)),
                Action::Dismissed => None,
            });
            changes.collect()
        }

        fn lines(&mut self) -> Vec<String> {
            let surface = self.screen().frame().surface;
            self.probe.read(surface).1
        }

        /// Whether the window has a line with this text.
        fn says(&mut self, text: &str) -> bool {
            self.lines().iter().any(|line| line == text)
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
            buttons: Vec::new(),
        }
    }

    fn text(key: &str, value: &str) -> Row {
        let field = TextField {
            text: value.into(),
            ..TextField::default()
        };
        Row::new(key, format!("Field {key}"), Control::Text(field))
    }

    fn list(keys: &[&str], selected: &[&str]) -> Row {
        let items = keys.iter().map(|key| {
            let mut item = Item::new(*key, format!("Line {key}"));
            let switch = Key::new(*key).part("on");
            item.rows = vec![Row::new(switch, "On", Control::Switch(true))];
            let copy = Key::new(*key).part("copy");
            item.menu = vec![ui::Command::new(copy, "Duplicate").into()];
            item
        });
        let items = Items {
            items: items.collect(),
            selected: selected.iter().map(|key| Key::new(*key)).collect(),
            empty: "Nothing here".into(),
            remove: Some("Remove".into()),
            reorder: Some(Reorder {
                up: "Move Up".into(),
                down: "Move Down".into(),
            }),
            buttons: vec![Button::new("add", "Add…")],
        };
        Row::new("list", "List", Control::Items(items))
    }

    /// The same with the name of the list, as the events have it.
    fn used(change: Change) -> Vec<(String, Change)> {
        vec![("list".to_owned(), change)]
    }

    fn moved(item: &str, before: Option<&str>) -> Change {
        Change::Moved {
            item: item.into(),
            before: before.map(Key::new),
        }
    }

    /// The keys of the commands in the menus of the lines.
    fn entries(page: &Page) -> Vec<Key> {
        let rows = page.sections.iter().flat_map(|section| &section.rows);
        let items = rows.filter_map(|row| match &row.control {
            Control::Items(items) => Some(&items.items),
            _ => None,
        });
        let entries = items.flatten().flat_map(|item| &item.menu);
        let commands = entries.filter_map(|entry| match entry {
            Entry::Command(command) => Some(command.key.clone()),
            _ => None,
        });
        commands.collect()
    }

    /// Every control of the samples that the user sees is there, with the
    /// name of its key.
    fn the_samples_are_drawn(bench: &mut Bench) {
        for surface in FORMS {
            bench.open(surface, samples::content(surface));
            for page in bench.form().pages {
                // Entries are there when their menu opens.
                let in_menus = entries(&page);
                let mut form = bench.form();
                form.page = page.key.clone();
                form.pages.retain(|other| other.key == page.key);
                let shown = Screen::new(surface, Content::Form(form)).expect("a form");
                let mut form = bench.form();
                form.page = page.key.clone();
                bench.update(form, None);
                for part in shown.frame().parts() {
                    let is_there = bench.probe.has(surface, part.key.as_str())
                        // Rows with buttons, and the only page of a window, are
                        // no controls. Options are there when their list opens.
                        || matches!(part.accepts, Accepts::Nothing | Accepts::Files)
                        || *part.key == page.key;
                    let in_menu = in_menus.iter().any(|key| key == part.key);
                    assert!(is_there || in_menu, "{} of {}", part.key, surface.name());
                }
            }
            bench.quiet();
        }
    }

    fn a_page_is_chosen(bench: &mut Bench) {
        bench.open(SETTINGS, samples::content(SETTINGS));
        assert!(bench.probe.press(SETTINGS, "links"));
        assert_eq!(bench.changes(), [pressed("links")]);
    }

    fn a_switch_goes_back_when_nothing_changed(bench: &mut Bench) {
        let switch = Row::new("switch", "Switch", Control::Switch(true)).help("What it does");
        bench.open(SETTINGS, Content::Form(form(vec![switch])));
        assert!(bench.says("[x] Switch"), "{:?}", bench.lines());
        assert!(bench.says("What it does"));
        assert!(bench.probe.press(SETTINGS, "switch"));
        let switched = ("switch".to_owned(), Change::Switched(false));
        assert_eq!(bench.changes(), [switched]);
        assert!(bench.says("[ ] Switch"));
        // The application did not take it and shows the frame again.
        let frame = bench.screen().frame().clone();
        WindowsShell.show(&frame);
        bench.quiet();
        assert!(bench.says("[x] Switch"));
    }

    fn a_field_keeps_what_the_user_types(bench: &mut Bench) {
        let rows = |one: &str, two: &str| vec![text("one", one), text("two", two)];
        bench.open(EDITOR, Content::Form(form(rows("ab", "x"))));
        assert!(bench.probe.focus(EDITOR, "one"));
        probe::keys(&[0x23]);
        probe::write("c");
        let typed = |text: &str| ("one".to_owned(), Change::Typed(text.into()));
        assert_eq!(bench.changes(), [typed("abc")]);
        probe::write("d");
        bench.settle();
        bench.signals();
        // A slow answer for "abc" arrives after "d", with another field.
        bench.update(form(rows("abc", "y")), None);
        assert_eq!(bench.probe.written(EDITOR, "one").as_deref(), Some("abcd"));
        assert_eq!(bench.probe.written(EDITOR, "two").as_deref(), Some("y"));
        assert_eq!(bench.changes(), [typed("abcd")]);
        // A row that comes does not take the focus or the cursor away.
        let note = Control::Note {
            tone: Tone::Error,
            text: "This is wrong.".into(),
            buttons: Vec::new(),
        };
        let mut all = vec![Row::new("note", "Wrong", note)];
        all.extend(rows("abcd", "y"));
        bench.update(form(all), None);
        assert_eq!(bench.probe.focused().as_deref(), Some("one"));
        probe::write("e");
        assert_eq!(bench.changes(), [typed("abcde")]);
        // Without the focus the field has the text of the description.
        assert!(bench.probe.focus(EDITOR, "two"));
        bench.update(form(rows("new", "y")), None);
        assert_eq!(bench.probe.written(EDITOR, "one").as_deref(), Some("new"));
        bench.quiet();
    }

    fn code_is_typed_as_it_is(bench: &mut Bench) {
        let surface = Surface::ScriptEditor;
        let code = TextField {
            text: "a\nb".into(),
            kind: TextKind::Code(Size::Large),
            ..TextField::default()
        };
        let mut content = form(vec![
            Row::new("code", "Code", Control::Text(code)),
            text("next", ""),
        ]);
        content.buttons = vec![
            Button::new("save", "Save").role(ButtonRole::Default),
            Button::new("cancel", "Cancel").role(ButtonRole::Cancel),
        ];
        bench.open(surface, Content::Form(content));
        assert!(bench.probe.focus(surface, "code"));
        probe::keys(&[CONTROL, 0x23]);
        probe::keys(&[RETURN]);
        probe::keys(&[TAB]);
        probe::write("\"c\"");
        let changes = bench.changes();
        let last = Change::Typed("a\nb\n\t\"c\"".into());
        assert_eq!(changes.last(), Some(&("code".to_owned(), last)));
        assert!(changes.iter().all(|(key, _)| key == "code"), "{changes:?}");
        probe::keys(&[CONTROL, TAB]);
        bench.settle();
        assert_eq!(bench.probe.focused().as_deref(), Some("next"));
        // The keys that stand for the buttons.
        probe::keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed("save")]);
        probe::keys(&[ESCAPE]);
        assert_eq!(bench.changes(), [pressed("cancel")]);
    }

    fn a_list_is_used(bench: &mut Bench) {
        let content = form(vec![list(&["a", "b", "c"], &["a"])]);
        bench.open(SETTINGS, Content::Form(content));
        assert!(bench.probe.press(SETTINGS, "b"));
        assert_eq!(bench.changes(), used(Change::Selected(vec!["b".into()])));
        for (line, label, change) in [
            ("b", "Move Up", Some(moved("b", Some("a")))),
            ("b", "Move Down", Some(moved("b", None))),
            ("a", "Move Up", None),
            ("c", "Remove", Some(Change::Removed(vec!["c".into()]))),
        ] {
            assert!(bench.probe.open_menu(SETTINGS, line), "{line}");
            let labels = ["Duplicate", "Move Up", "Move Down", "Remove"];
            assert_eq!(bench.probe.menu(), labels);
            assert!(bench.probe.choose(label), "{label}");
            bench.settle();
            match change {
                Some(change) => assert_eq!(bench.changes(), used(change), "{label} of {line}"),
                None => bench.quiet(),
            }
        }
        assert!(bench.probe.open_menu(SETTINGS, "a"));
        assert!(bench.probe.choose("Duplicate"));
        bench.settle();
        assert_eq!(bench.changes(), [pressed("a/copy")]);
        assert!(bench.probe.press(SETTINGS, "a/on"));
        let switched = ("a/on".to_owned(), Change::Switched(false));
        assert_eq!(bench.changes(), [switched]);
        // Lines move, come and go, and the others stay as they are.
        assert!(bench.probe.focus(SETTINGS, "b"));
        bench.arrived();
        bench.update(form(vec![list(&["b", "d", "a"], &["d"])]), None);
        let lines = bench.lines();
        let lines: Vec<&str> = lines
            .iter()
            .map(String::as_str)
            .filter(|line| line.starts_with("Line") || *line == ">")
            .collect();
        assert_eq!(lines, ["Line b", ">", "Line d", "Line a"]);
        assert_eq!(bench.probe.focused().as_deref(), Some("b"));
        // The menu of a line that stays works for its new place.
        assert!(bench.probe.open_menu(SETTINGS, "a"));
        assert!(bench.probe.choose("Move Up"));
        bench.settle();
        assert_eq!(bench.changes(), used(moved("a", Some("d"))));
        bench.update(form(vec![list(&[], &[])]), None);
        assert!(bench.says("Nothing here"));
        bench.quiet();
    }

    fn a_list_takes_the_keys(bench: &mut Bench) {
        let content = form(vec![list(&["a", "b", "c"], &[])]);
        bench.open(SETTINGS, Content::Form(content));
        assert!(bench.probe.focus(SETTINGS, "b"));
        bench.arrived();
        for (keys, wanted) in [
            (&[ALT, UP][..], used(moved("b", Some("a")))),
            (&[ALT, DOWN], used(moved("b", None))),
            (&[DELETE], used(Change::Removed(vec!["b".into()]))),
            (&[RETURN], used(Change::Opened("b".into()))),
            (&[SPACE], vec![("b/on".to_owned(), Change::Switched(false))]),
        ] {
            probe::keys(keys);
            assert_eq!(bench.changes(), wanted, "{keys:?}");
        }
    }

    fn a_line_is_dragged(bench: &mut Bench) {
        let content = form(vec![list(&["a", "b", "c"], &[])]);
        bench.open(SETTINGS, Content::Form(content));
        let middle = |line: &str| {
            let [left, top, _, bottom] = bench.probe.bounds(SETTINGS, line).expect("a line");
            (left + 60, (top + bottom) / 2)
        };
        let (from, to) = (middle("a"), middle("c"));
        probe::point(from);
        bench.settle();
        probe::press_pointer();
        for step in 1..=20 {
            probe::point((from.0, from.1 + (to.1 + 14 - from.1) * step / 20));
            std::thread::sleep(Duration::from_millis(30));
        }
        bench.settle();
        bench.settle();
        probe::release();
        bench.probe.wait(Duration::from_millis(600));
        let changes = bench.changes();
        let moves = changes
            .iter()
            .filter(|(_, change)| matches!(change, Change::Moved { .. }));
        let moves: Vec<_> = moves.cloned().collect();
        assert_eq!(moves, used(moved("a", None)), "{changes:?}");
        // The application did not take it: the lines go back.
        let frame = bench.screen().frame().clone();
        WindowsShell.show(&frame);
        bench.settle();
        let lines = bench.lines();
        let lines: Vec<&String> = lines
            .iter()
            .filter(|line| line.starts_with("Line"))
            .collect();
        assert_eq!(lines, ["Line a", "Line b", "Line c"]);
    }

    fn a_choice_is_made(bench: &mut Bench) {
        let mut options = vec![
            Choice::new("one", "First").group("Group"),
            Choice::new("two", "Second"),
        ];
        let choice = |options: &[Choice], chosen: &str| {
            let control = Control::Choice {
                options: options.to_vec(),
                chosen: Some(chosen.into()),
            };
            Row::new("choice", "Choice", control)
        };
        bench.open(SETTINGS, Content::Form(form(vec![choice(&options, "two")])));
        assert!(bench.says("Choice = Second"), "{:?}", bench.lines());
        assert!(bench.probe.select(SETTINGS, "choice", "First"));
        let chosen = ("choice".to_owned(), Change::Chosen("one".into()));
        assert_eq!(bench.changes(), [chosen]);
        probe::keys(&[ESCAPE]);
        options.insert(0, Choice::new("zero", "New"));
        bench.update(form(vec![choice(&options, "one")]), None);
        assert!(bench.says("Choice = First"), "{:?}", bench.lines());
        bench.quiet();
    }

    fn a_combination_is_recorded(bench: &mut Bench) {
        let recorder = |shortcut: Option<Shortcut>| {
            let control = Recorder {
                shortcut,
                empty: "None".into(),
                waiting: "Press the keys".into(),
                clear: "Clear".into(),
            };
            vec![Row::new("keys", "Keys", Control::Shortcut(control))]
        };
        bench.open(SETTINGS, Content::Form(form(recorder(None))));
        assert!(!bench.probe.has(SETTINGS, "keys/clear"));
        assert!(bench.probe.focus(SETTINGS, "keys"));
        probe::keys(&[SPACE]);
        bench.settle();
        probe::keys(&[CONTROL, SHIFT, LETTER_L]);
        let changes = bench.changes();
        let [(key, Change::Recorded(Some(shortcut)))] = &changes[..] else {
            panic!("{changes:?}");
        };
        assert_eq!(key, "keys");
        assert_eq!(shortcut.modifiers.len(), 2, "{shortcut:?}");
        bench.update(form(recorder(Some(shortcut.clone()))), None);
        assert!(bench.probe.has(SETTINGS, "keys/clear"));
        assert!(bench.says("<Keys: Ctrl+Shift+L>"), "{:?}", bench.lines());
        // Escape ends it, and Backspace takes the combination away.
        probe::keys(&[SPACE]);
        probe::keys(&[ESCAPE]);
        bench.quiet();
        probe::keys(&[SPACE]);
        probe::keys(&[BACKSPACE]);
        let nothing = ("keys".to_owned(), Change::Recorded(None));
        assert_eq!(bench.changes(), std::slice::from_ref(&nothing));
        assert!(bench.probe.press(SETTINGS, "keys/clear"));
        assert_eq!(bench.changes(), [nothing]);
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
        for wanted in ["Delete it?", "Really", "<Cancel>", "<Delete>"] {
            assert!(bench.says(wanted), "{wanted}: {:#?}", bench.lines());
        }
        assert!(bench.probe.answer(EDITOR, "Delete"));
        assert_eq!(bench.changes(), [pressed("delete")]);
        bench.update(content.clone(), None);
        // Another question comes before the first one has gone.
        bench.update(content.clone(), Some(question("One?")));
        bench.update(content.clone(), Some(question("Two?")));
        bench.probe.wait(Duration::from_millis(500));
        assert!(
            bench.says("Two?") && !bench.says("One?"),
            "{:#?}",
            bench.lines()
        );
        // The Escape key is the way out.
        probe::keys(&[ESCAPE]);
        assert_eq!(bench.changes(), [pressed("cancel")]);
        // Many of them come before the window has shown any.
        for title in ["Three?", "Four?", "Five?"] {
            let question = Some(question(title));
            if let Some(frame) = bench
                .screen()
                .update(Content::Form(content.clone()), question)
            {
                WindowsShell.show(&frame.clone());
            }
        }
        bench.probe.wait(Duration::from_millis(1500));
        let lines = bench.lines();
        let questions = lines.iter().filter(|line| line.ends_with('?'));
        assert_eq!(questions.collect::<Vec<_>>(), ["Five?"]);
        // The application takes a dialog away without an answer.
        bench.update(content, None);
        bench.probe.wait(Duration::from_millis(500));
        bench.quiet();
        assert!(!bench.says("Five?"));
        for (surface, dialog) in samples::dialogs() {
            if !FORMS.contains(&surface) || matches!(dialog, Dialog::File(_)) {
                continue;
            }
            bench.open(surface, samples::content(surface));
            let form = bench.form();
            bench.update(form.clone(), Some(dialog.clone()));
            let buttons = match &dialog {
                Dialog::Alert(alert) => &alert.buttons,
                Dialog::Sheet(sheet) => &sheet.buttons,
                Dialog::File(_) => continue,
            };
            let lines = bench.lines();
            for button in buttons {
                let line = format!("<{}>", button.label);
                assert!(
                    lines.iter().any(|other| other.starts_with(&line)),
                    "{line}: {lines:#?}"
                );
            }
            bench.update(form, None);
            bench.quiet();
        }
    }

    fn the_window_closes_only_when_told(bench: &mut Bench) {
        bench.open(SETTINGS, samples::content(SETTINGS));
        probe::keys(&[ALT, F4]);
        let events = bench.events();
        let events: Vec<_> = events.into_iter().map(|event| event.action).collect();
        assert_eq!(events, [Action::Dismissed]);
        assert!(bench.probe.is_open(SETTINGS));
        WindowsShell.hide(SETTINGS);
        bench.settle();
        assert!(!bench.probe.is_open(SETTINGS));
    }

    /// In the smallest window that the shell allows, nothing is beyond the
    /// edge.
    fn every_page_fits_a_narrow_window(bench: &mut Bench) {
        for surface in FORMS {
            bench.open(surface, samples::content(surface));
            bench.probe.resize(surface, 100.0, 600.0);
            let [left, _, right, _] = bench.probe.frame(surface).expect("a window");
            for page in bench.form().pages {
                let mut form = bench.form();
                form.page = page.key.clone();
                bench.update(form, None);
                let frame = bench.screen().frame().clone();
                for part in frame.parts() {
                    let bounds = bench.probe.bounds(surface, part.key.as_str());
                    // What is scrolled out of the window has no place.
                    let Some([from, _, to, _]) = bounds.filter(|bounds| bounds[2] > 0) else {
                        continue;
                    };
                    assert!(
                        from >= left && to <= right,
                        "{} of {}: {from} to {to} in {left} to {right}",
                        part.key,
                        surface.name()
                    );
                }
            }
        }
    }

    fn pictures(bench: &mut Bench, folder: &Path, look: &str) {
        std::fs::create_dir_all(folder).expect("a folder for the pictures");
        for surface in FORMS {
            bench.open(surface, samples::content(surface));
            for page in bench.form().pages {
                let mut form = bench.form();
                form.page = page.key.clone();
                bench.update(form, None);
                bench.probe.wait(Duration::from_millis(400));
                let name = format!("{}-{}-{look}.png", surface.name(), page.key);
                let file = folder.join(name.replace(' ', "-"));
                bench.probe.picture(surface, &file);
                println!("{}", file.display());
            }
        }
        for (at, (surface, dialog)) in samples::dialogs().into_iter().enumerate() {
            if !FORMS.contains(&surface) {
                continue;
            }
            bench.open(surface, samples::content(surface));
            let form = bench.form();
            bench.update(form, Some(dialog));
            bench.probe.wait(Duration::from_millis(700));
            let file = folder.join(format!("dialog-{at}-{look}.png"));
            bench.probe.picture(surface, &file);
        }
    }

    /// Shows a sample to a person. Nothing answers, so a switch stays as the
    /// user left it.
    fn try_window(bench: &mut Bench, name: &str, page: Option<&str>) {
        let surface = FORMS.into_iter().find(|surface| surface.name() == name);
        let surface = surface.expect("the name of a surface, such as \"rule editor\"");
        bench.open(surface, samples::content(surface));
        if let Some(page) = page {
            let mut form = bench.form();
            form.page = page.into();
            bench.update(form, None);
        }
        for signal in &bench.signals {
            println!("{signal:?}");
            if matches!(&signal, Signal::Used(event) if event.action == Action::Dismissed) {
                return;
            }
        }
    }

    /// Runs what the arguments ask for. The number of cases that failed.
    fn work(signals: Receiver<Signal>) -> usize {
        let started = signals.recv_timeout(Duration::from_secs(60));
        assert_eq!(started, Ok(Signal::Started));
        let mut bench = Bench {
            probe: Probe::new(),
            signals,
            screen: None,
        };
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        match &arguments[..] {
            ["pictures", folder, look] => {
                pictures(&mut bench, Path::new(folder), look);
                return 0;
            }
            ["try", name, page @ ..] => {
                try_window(&mut bench, name, page.first().copied());
                return 0;
            }
            _ => {}
        }
        let mut failed = 0;
        for (name, uses, case) in CASES {
            if !arguments.iter().all(|part| name.contains(part)) {
                continue;
            }
            if uses == Uses::Hands {
                bench.open(SETTINGS, Content::Form(form(vec![text("one", "")])));
                if let Some(other) = probe::stranger() {
                    println!("FAILED: {name}: \"{other}\" has the keyboard");
                    failed += 1;
                    continue;
                }
            }
            let start = Instant::now();
            // The message is there already, and the next case opens a window
            // of its own.
            let result = catch_unwind(AssertUnwindSafe(|| case(&mut bench)));
            let result = match result {
                Ok(()) => "ok",
                Err(_) => {
                    failed += 1;
                    if let Some(folder) = std::env::var_os("VIARETO_TEST_PICTURES")
                        && let Some(screen) = &bench.screen
                    {
                        let file = Path::new(&folder).join(format!("failed-{failed}.png"));
                        let surface = screen.frame().surface;
                        let shot = AssertUnwindSafe(|| bench.probe.picture(surface, &file));
                        let _ = catch_unwind(shot);
                    }
                    "FAILED"
                }
            };
            println!("{result}: {name} ({:.1?})", start.elapsed());
        }
        failed
    }

    /// Windows looks for the files of WinUI beside the program, and Cargo puts
    /// a test into a folder of its own. So the test runs again where the files
    /// are.
    fn beside_the_files() -> Option<ExitCode> {
        let own = std::env::current_exe().expect("a program has a path");
        let Some(folder) = option_env!("VIARETO_PROGRAMS") else {
            panic!("run cargo xtask windows-runtime before the build");
        };
        let there = Path::new(folder).join("viareto-shell-test.exe");
        if own.file_name() == there.file_name() {
            return None;
        }
        std::fs::copy(&own, &there).expect("the folder can be written to");
        let status = Command::new(&there)
            .args(std::env::args_os().skip(1))
            .status()
            .expect("the test starts");
        let code = u8::try_from(status.code().unwrap_or(1)).unwrap_or(1);
        Some(ExitCode::from(code))
    }

    pub fn main() -> ExitCode {
        // Nobody wants windows on their screen because of a test.
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
            println!("skipped: set VIARETO_TEST_SCREEN to use the screen of this machine");
            return ExitCode::SUCCESS;
        }
        if let Some(code) = beside_the_files() {
            return code;
        }
        let (sender, signals) = mpsc::channel();
        // The windows have this thread, so the cases need another one.
        let cases = std::thread::spawn(move || {
            let result = catch_unwind(|| work(signals));
            WindowsShell.quit();
            result.unwrap_or(1)
        });
        let result = run(move |signal| {
            let _ = sender.send(signal);
        });
        result.expect("WinUI starts");
        match cases.join() {
            Ok(0) => ExitCode::SUCCESS,
            _ => ExitCode::FAILURE,
        }
    }
}
