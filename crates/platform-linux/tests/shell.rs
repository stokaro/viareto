//! Draws the samples with GTK and uses them. The windows are on the screen
//! meanwhile, so the test runs only where nobody works: set
//! `VIARETO_TEST_SCREEN`, and give it a display such as Xvfb.
//!
//! `shell -- pictures FOLDER` writes a picture of every page and window.
//! `shell -- try SURFACE [PAGE]` shows a window until it is closed and prints
//! what the user does.

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() {
    linux::main();
}

#[cfg(target_os = "linux")]
mod linux {
    use std::cell::RefCell;
    use std::path::Path;
    use std::rc::Rc;
    use std::time::Duration;

    use viareto_platform_linux::LinuxShell;
    use viareto_platform_linux::probe::Probe;
    use viareto_ui_model::{
        Accepts, Action, Alert, Button, ButtonRole, Change, Content, Control, Dialog, Event, Form,
        Item, Items, Key, Page, Reorder, Row, Screen, Section, Shell as _, Signal, Surface,
        TextField, TextKind, Tone, samples,
    };

    type Test = fn(&mut Bench);

    const SETTINGS: Surface = Surface::Settings;
    /// What the frame of a window takes on both sides together.
    const FRAME: i32 = 10;
    const EDITOR: Surface = Surface::RuleEditor;
    const FORMS: [Surface; 4] = [
        Surface::Settings,
        Surface::RuleEditor,
        Surface::ScriptEditor,
        Surface::Welcome,
    ];

    /// The shell, with a screen that stands in for the application.
    struct Bench {
        probe: Probe,
        signals: Rc<RefCell<Vec<Signal>>>,
        screen: Option<Screen>,
    }

    impl Bench {
        fn open(&mut self, surface: Surface, content: Content) {
            for surface in FORMS {
                LinuxShell.hide(surface);
            }
            self.settle();
            self.signals.borrow_mut().clear();
            let screen = Screen::new(surface, content).expect("the content fits");
            LinuxShell.show(screen.frame());
            self.screen = Some(screen);
            self.settle();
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
            buttons: Vec::new(),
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
        assert_eq!(bench.probe.missing_symbols(), [""; 0]);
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
                    tone: Tone::Error,
                    text: "This is wrong.".into(),
                    buttons: Vec::new(),
                },
            ),
            text("one", "abcd"),
            text("two", "y"),
        ];
        bench.update(form(rows), None);
        assert_eq!(
            bench.probe.focused(EDITOR),
            Some(("one".to_owned(), Some(4)))
        );
        // Without the focus the field has the text of the description.
        assert!(bench.probe.focus(EDITOR, "two"));
        bench.update(form(vec![text("one", "new"), text("two", "y")]), None);
        assert_eq!(bench.probe.written(EDITOR, "one").as_deref(), Some("new"));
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
                let width = bench.probe.least_width(surface);
                assert!(
                    width.is_some_and(|width| width <= least - FRAME),
                    "{width:?} for {} of {}",
                    page.key,
                    surface.name()
                );
            }
        }
    }

    fn pictures(bench: &mut Bench, folder: &Path) {
        for is_dark in [false, true] {
            bench.probe.dark(is_dark);
            let look = if is_dark { "dark" } else { "light" };
            for surface in FORMS {
                bench.open(surface, samples::content(surface));
                for page in bench.form().pages {
                    let mut form = bench.form();
                    form.page = page.key.clone();
                    bench.update(form, None);
                    bench.probe.wait(Duration::from_millis(300));
                    let name = format!("{}-{}-{look}.png", surface.name(), page.key);
                    let file = folder.join(name.replace(' ', "-"));
                    bench.probe.photograph(surface, &file).expect("a picture");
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
                bench.probe.wait(Duration::from_millis(500));
                let file = folder.join(format!("dialog-{at}-{look}.png"));
                bench.probe.photograph(surface, &file).expect("a picture");
            }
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

    pub fn main() {
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
            println!(
                "skipped: the test would open windows on this screen, see the first lines of the file"
            );
            return;
        }
        let signals: Rc<RefCell<Vec<Signal>>> = Rc::default();
        let probe = Probe::start({
            let signals = signals.clone();
            move |signal| signals.borrow_mut().push(signal)
        })
        .expect("a display is there");
        let mut bench = Bench {
            probe,
            signals,
            screen: None,
        };
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        match arguments[..] {
            ["pictures", folder] => return pictures(&mut bench, Path::new(folder)),
            ["try", surface] => return try_window(&mut bench, surface, None),
            ["try", surface, page] => return try_window(&mut bench, surface, Some(page)),
            _ => {}
        }
        let tests: [(&str, Test); 10] = [
            ("the_samples_are_drawn", the_samples_are_drawn),
            ("a_page_is_chosen", a_page_is_chosen),
            (
                "a_switch_goes_back_when_nothing_changed",
                a_switch_goes_back_when_nothing_changed,
            ),
            (
                "a_field_keeps_what_the_user_types",
                a_field_keeps_what_the_user_types,
            ),
            ("code_is_typed_as_it_is", code_is_typed_as_it_is),
            ("a_list_is_used", a_list_is_used),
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
        ];
        for (name, test) in tests {
            test(&mut bench);
            println!("test {name} ... ok");
        }
    }
}
