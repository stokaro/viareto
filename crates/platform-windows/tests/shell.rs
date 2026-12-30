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
    use std::ops::Range;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::path::Path;
    use std::process::ExitCode;
    use std::sync::mpsc::Receiver;
    use std::time::{Duration, Instant};

    use viareto_platform_windows::WindowsShell;
    use viareto_platform_windows::probe::{self, Probe, audit};
    use viareto_ui_model::{
        self as ui, Accepts, Action, Alert, Button, ButtonRole, Change, Choice, Content, Control,
        Dialog, Entry, Event, Extent, Form, Group, Icon, Item, Items, Key, KeyName, Layout,
        Listened, Modifier, Page, Picker, PickerEntry, Record, Recorder, Reorder, Reveal, Row,
        Screen, Section, Shell as _, Shortcut, Signal, Size, Surface, Table, Taken, TextField,
        TextKind, Time, Tone, Tray, samples,
    };

    type Case = fn(&mut Bench);

    /// What a case needs besides the windows. A screen reader gets on without
    /// the keyboard and the pointer, which another program can hold.
    #[derive(Clone, Copy, Eq, PartialEq)]
    enum Uses {
        Reader,
        Hands,
    }

    const CASES: [(&str, Uses, Case); 48] = [
        ("no key stays down", Uses::Reader, no_key_stays_down),
        ("the samples are drawn", Uses::Reader, the_samples_are_drawn),
        ("a page is chosen", Uses::Reader, a_page_is_chosen),
        ("a setting is found", Uses::Hands, a_setting_is_found),
        (
            "an answer comes into view",
            Uses::Hands,
            an_answer_comes_into_view,
        ),
        (
            "a window keeps its size",
            Uses::Reader,
            a_window_keeps_its_size,
        ),
        (
            "a managed row has a lock and the others no gap",
            Uses::Reader,
            a_managed_row_has_a_lock_and_the_others_no_gap,
        ),
        (
            "a switch goes back when nothing changed",
            Uses::Reader,
            a_switch_goes_back_when_nothing_changed,
        ),
        (
            "a list says what it is and what is wrong",
            Uses::Reader,
            a_list_says_what_it_is_and_what_is_wrong,
        ),
        (
            "a reason leaves the field its room",
            Uses::Reader,
            a_reason_leaves_the_field_its_room,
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
        ("a time is picked", Uses::Hands, a_time_is_picked),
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
            "a panel for files is taken away",
            Uses::Reader,
            a_panel_for_files_is_taken_away,
        ),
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
        ("the picker is drawn", Uses::Reader, the_picker_is_drawn),
        (
            "the picker takes the keys",
            Uses::Hands,
            the_picker_takes_the_keys,
        ),
        (
            "waiting links are a list",
            Uses::Hands,
            waiting_links_are_a_list,
        ),
        (
            "a further link moves no entry",
            Uses::Hands,
            a_further_link_moves_no_entry,
        ),
        (
            "every question starts at its own entry",
            Uses::Hands,
            every_question_starts_at_its_own_entry,
        ),
        (
            "a key that stays down chooses once",
            Uses::Hands,
            a_key_that_stays_down_chooses_once,
        ),
        (
            "the next question keeps the keyboard",
            Uses::Hands,
            the_next_question_keeps_the_keyboard,
        ),
        (
            "a quiet picker leaves the keyboard",
            Uses::Hands,
            a_quiet_picker_leaves_the_keyboard,
        ),
        (
            "the picker is at the pointer",
            Uses::Hands,
            the_picker_is_at_the_pointer,
        ),
        (
            "a double click on a link chooses nothing",
            Uses::Hands,
            a_double_click_on_a_link_chooses_nothing,
        ),
        (
            "the pointer marks an entry",
            Uses::Hands,
            the_pointer_marks_an_entry,
        ),
        (
            "a browser is found by typing",
            Uses::Hands,
            a_browser_is_found_by_typing,
        ),
        (
            "the link is changed in a field",
            Uses::Hands,
            the_link_is_changed_in_a_field,
        ),
        (
            "the link is shown as a code",
            Uses::Hands,
            the_link_is_shown_as_a_code,
        ),
        (
            "the check box makes a rule of the choice",
            Uses::Hands,
            the_check_box_makes_a_rule_of_the_choice,
        ),
        (
            "a long list of browsers scrolls",
            Uses::Hands,
            a_long_list_of_browsers_scrolls,
        ),
        (
            "the held keys are explained",
            Uses::Hands,
            the_held_keys_are_explained,
        ),
        ("the lists are drawn", Uses::Reader, the_lists_are_drawn),
        (
            "a list to read is used",
            Uses::Hands,
            a_list_to_read_is_used,
        ),
        (
            "lines keep their place",
            Uses::Hands,
            lines_keep_their_place,
        ),
        ("a column is dragged", Uses::Hands, a_column_is_dragged),
        ("the icon has a menu", Uses::Hands, the_icon_has_a_menu),
        (
            "the menu takes the keys",
            Uses::Hands,
            the_menu_takes_the_keys,
        ),
        (
            "the icon comes and goes",
            Uses::Hands,
            the_icon_comes_and_goes,
        ),
        ("a message is read", Uses::Hands, a_message_is_read),
        (
            "a shortcut works everywhere",
            Uses::Hands,
            a_shortcut_works_everywhere,
        ),
    ];

    const SETTINGS: Surface = Surface::Settings;
    const EDITOR: Surface = Surface::RuleEditor;
    const PICKER: Surface = Surface::Picker;
    const TRAY: Surface = Surface::TrayMenu;
    const HISTORY: Surface = Surface::History;
    const LOG: Surface = Surface::Log;
    const FORMS: [Surface; 5] = [
        Surface::Waiting,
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
    const RIGHT: u16 = 0x27;
    const LEFT: u16 = 0x25;
    const DIGIT_1: u16 = 0x31;
    const LETTER_A: u16 = 0x41;
    const LETTER_C: u16 = 0x43;
    const LETTER_F: u16 = 0x46;
    const LETTER_L: u16 = 0x4C;
    const LETTER_Q: u16 = 0x51;
    const LETTER_W: u16 = 0x57;
    const PAD_2: u16 = 0x62;
    const F4: u16 = 0x73;
    const F10: u16 = 0x79;

    /// The shell, with a screen that stands in for the application.
    struct Bench {
        probe: Probe,
        signals: Receiver<Signal>,
        screen: Option<Screen>,
    }

    impl Bench {
        fn open(&mut self, surface: Surface, content: Content) {
            for surface in FORMS.into_iter().chain([PICKER, HISTORY, LOG, TRAY]) {
                WindowsShell.hide(surface);
            }
            self.settle();
            let screen = Screen::new(surface, content).expect("the content fits");
            WindowsShell.show(screen.frame());
            self.screen = Some(screen);
            self.probe.wait(Duration::from_millis(400));
            if surface == PICKER || surface == TRAY {
                self.signals();
                return;
            }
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

        /// The window of another program that does not give the keyboard to
        /// a new window. A new machine of GitHub opens some at any time, and
        /// most of them go again.
        fn stranger(&mut self) -> Option<String> {
            for _ in 0..5 {
                self.open(SETTINGS, Content::Form(form(vec![text("one", "")])));
                probe::stranger()?;
                self.probe.wait(Duration::from_secs(1));
            }
            probe::stranger()
        }

        /// Shows other lines or another selection.
        fn relist(&mut self, change: impl FnOnce(&mut Table)) {
            let mut content = self.screen().frame().content.clone();
            if let Content::Table(table) = &mut content {
                change(table);
            }
            if let Some(frame) = self.screen().update(content, None) {
                WindowsShell.show(&frame.clone());
            }
            self.probe.wait(Duration::from_millis(400));
        }

        /// Waits for a control to get the keyboard. A part of WinUI has the
        /// name that it has there.
        #[track_caller]
        fn wait_for_focus(&self, key: &str) {
            let start = Instant::now();
            while self.probe.focused().as_deref() != Some(key) {
                // The first message on a new machine needs more than five.
                let has_time = start.elapsed() < Duration::from_secs(30);
                assert!(has_time, "{key}: {:?}", self.probe.focused());
                self.settle();
            }
        }

        /// WinUI can finish opening a flyout after the redraw. Wait for
        /// layout as well, without asking the picker to show it again.
        #[track_caller]
        fn wait_for_code(&self, shown: bool) {
            let start = Instant::now();
            loop {
                let found = self.probe.code();
                match &found {
                    None if !shown => return,
                    Some((words, width)) if shown && *width > 0.0 => {
                        assert_eq!(words, "https://links.example/page?id=1");
                        assert!((200.0..=290.0).contains(width), "{width}");
                        return;
                    }
                    _ => {}
                }
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "expected QR flyout visible = {shown}, found {found:?}"
                );
                self.settle();
            }
        }

        /// Points at a line, near its start.
        fn point_at(&self, surface: Surface, line: &str) {
            let [left, top, _, bottom] = self.probe.bounds(surface, line).expect(line);
            probe::point((left + 60, (top + bottom) / 2));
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
                    Signal::Opening(_) | Signal::Listening(_) | Signal::Sized(..) => {}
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
                Action::FocusLost => panic!("unexpected picker focus event"),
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
            search: None,
            buttons: Vec::new(),
            reveal: None,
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
                row_buttons: false,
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
    /// Another program can take the keyboard in the middle of a case. The next
    /// one must not start with its keys.
    fn no_key_stays_down(bench: &mut Bench) {
        probe::hold(CONTROL);
        probe::hold(SHIFT);
        bench.settle();
        assert!(probe::held().contains(&CONTROL) && probe::held().contains(&SHIFT));
        probe::let_go_of_all();
        bench.settle();
        assert_eq!(probe::held(), []);
    }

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

    fn search_settings(bench: &Bench, typed: &str) {
        probe::keys(&[CONTROL, LETTER_F]);
        // The text box inside the AutoSuggestBox.
        bench.wait_for_focus("TextBox");
        probe::write(typed);
    }

    const TRACKING_RESULTS: [&str; 2] = [
        "Remove tracking parameters",
        "Remove tracking parameters from copied links",
    ];

    fn wait_for_tracking_results(bench: &Bench) {
        // WinUI can draw the query before the popup. Each lookup waits up
        // to five seconds for the actual result in the automation tree.
        for title in TRACKING_RESULTS {
            assert!(bench.probe.has_text(title), "missing suggestion: {title}");
        }
    }

    fn a_setting_is_found(bench: &mut Bench) {
        bench.open(SETTINGS, samples::content(SETTINGS));
        search_settings(bench, "tracking remove");
        wait_for_tracking_results(bench);
        // Nothing but the text of the search has changed.
        bench.quiet();
        probe::keys(&[DOWN]);
        probe::keys(&[DOWN]);
        probe::keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed("links")]);
        let mut form = bench.form();
        form.page = "links".into();
        bench.update(form, None);
        bench.wait_for_focus("clean-copied");

        // Return takes the first row, even before the list has it. The page is
        // there already.
        search_settings(bench, "redirect");
        probe::keys(&[RETURN]);
        bench.wait_for_focus("unwrap");
        bench.quiet();
        let is_left = |line: &String| line.ends_with(" = redirect");
        assert!(!bench.lines().iter().any(is_left), "{:?}", bench.lines());

        search_settings(bench, "xyz");
        assert!(bench.probe.has_text("No setting has these words"));
        probe::keys(&[RETURN]);
        bench.quiet();
    }

    /// Many rows, and the answer to what the user did in some of them.
    fn answered(turn: usize, rows: &[&str]) -> Form {
        let fields = (0..30).map(|at| text(&format!("field-{at}"), "text"));
        let mut form = form(fields.collect());
        form.reveal = (turn > 0).then(|| Reveal {
            rows: rows.iter().map(|row| Key::new(*row)).collect(),
            turn,
        });
        form
    }

    fn an_answer_comes_into_view(bench: &mut Bench) {
        let sees = |bench: &Bench, key: &str| {
            let [_, top, _, bottom] = bench.probe.bounds(SETTINGS, key).expect("a row");
            let [_, start, _, end] = bench.probe.frame(SETTINGS).expect("a window");
            top >= start && bottom <= end && top < bottom
        };
        // The reader learns of the new place with one of the next pictures.
        let wait_for = |bench: &Bench, keys: &[&str]| {
            let start = Instant::now();
            while !keys.iter().all(|key| sees(bench, key)) {
                let has_time = start.elapsed() < Duration::from_secs(5);
                let places = keys.iter().map(|key| bench.probe.bounds(SETTINGS, key));
                assert!(
                    has_time,
                    "{keys:?} are at {:?} in {:?}",
                    places.collect::<Vec<_>>(),
                    bench.probe.frame(SETTINGS)
                );
                bench.settle();
            }
        };
        bench.open(SETTINGS, Content::Form(answered(0, &[])));
        bench.probe.resize(SETTINGS, 700.0, 500.0);
        bench.settle();
        assert!(sees(bench, "field-1") && !sees(bench, "field-28"));
        assert!(bench.probe.focus(SETTINGS, "field-1"));
        // WinUI brings the field into view a little after it got the keyboard.
        bench.settle();

        bench.update(answered(1, &["field-27", "field-28"]), None);
        wait_for(bench, &["field-27", "field-28"]);
        assert!(!sees(bench, "field-1"));
        assert_eq!(bench.probe.focused().as_deref(), Some("field-1"));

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
        wait_for(bench, &["field-2"]);
        assert!(!sees(bench, "field-29"));
    }

    fn a_window_keeps_its_size(bench: &mut Bench) {
        let extent = |width, height| Extent { width, height };
        let sizes = |bench: &Bench| {
            WindowsShell.hide(SETTINGS);
            bench.settle();
            let sizes = bench
                .signals()
                .into_iter()
                .filter_map(|signal| match signal {
                    Signal::Sized(surface, extent) => Some((surface, extent)),
                    _ => None,
                });
            sizes.collect::<Vec<_>>()
        };
        // The window of the test before tells its own size.
        sizes(bench);
        WindowsShell.size(&[(SETTINGS, extent(900, 600))]);
        bench.open(SETTINGS, samples::content(SETTINGS));
        assert_eq!(sizes(bench), [], "it has the size from before");
        bench.open(SETTINGS, samples::content(SETTINGS));
        bench.probe.resize(SETTINGS, 960.0, 640.0);
        assert_eq!(sizes(bench), [(SETTINGS, extent(960, 640))]);
        WindowsShell.size(&[]);
    }

    fn a_switch_goes_back_when_nothing_changed(bench: &mut Bench) {
        let switch = Row::new("switch", "Switch", Control::Switch(true)).help("What it does");
        bench.open(SETTINGS, Content::Form(form(vec![switch])));
        assert!(bench.says("[x] Switch"), "{:?}", bench.lines());
        assert!(bench.says("What it does"));
        let described = |bench: &Bench| bench.probe.description(SETTINGS, "switch");
        assert_eq!(described(bench).as_deref(), Some("What it does"));
        assert!(bench.probe.press(SETTINGS, "switch"));
        let switched = ("switch".to_owned(), Change::Switched(false));
        assert_eq!(bench.changes(), [switched]);
        assert!(bench.says("[ ] Switch"));
        // The application did not take it and shows the frame again.
        let frame = bench.screen().frame().clone();
        WindowsShell.show(&frame);
        bench.quiet();
        assert!(bench.says("[x] Switch"));

        // A problem takes the place of the help for a screen reader too.
        let button = Button::new("press", "Press");
        let mut row = Row::new("buttons", "Buttons", Control::Buttons(vec![button])).help("More");
        bench.update(form(vec![row.clone()]), None);
        let described = |bench: &Bench| bench.probe.description(SETTINGS, "press");
        assert_eq!(described(bench).as_deref(), Some("More"));
        row.problem = Some("It is wrong".into());
        bench.update(form(vec![row]), None);
        assert_eq!(described(bench).as_deref(), Some("It is wrong"));

        // A note keeps its words, and its button has all of them.
        let note = Control::Note {
            spoken: Some("Warning".into()),
            tone: Tone::Warning,
            text: "Do it now.".into(),
            buttons: vec![Button::new("do", "Do It")],
        };
        let row = Row::new("note", "Note", note).problem("It was refused.");
        bench.update(form(vec![row]), None);
        let described = bench.probe.description(SETTINGS, "do");
        let words = "Note: Do it now.\nIt was refused.";
        assert_eq!(described.as_deref(), Some(words));
        let is_shown = |line: &String| line.contains("refused");
        assert!(bench.lines().iter().any(is_shown), "{:?}", bench.lines());
    }

    fn a_list_says_what_it_is_and_what_is_wrong(bench: &mut Bench) {
        let items = Items {
            items: vec![Item::new("line", "A line")],
            empty: "Nothing".into(),
            ..Items::default()
        };
        let list =
            Row::new("lines", "Some lines", Control::Items(items)).help("They have an order.");
        let count = |bench: &mut Bench, words: &str| {
            let lines = bench.lines();
            lines.iter().filter(|line| line.contains(words)).count()
        };
        // The title of the page speaks for a list that comes first.
        bench.open(EDITOR, Content::Form(form(vec![list.clone()])));
        let before = count(bench, "Some lines");
        assert_eq!(count(bench, "They have an order."), 1);
        let switch = Row::new("switch", "Switch", Control::Switch(true));
        bench.update(form(vec![switch.clone(), list.clone()]), None);
        assert_eq!(count(bench, "Some lines"), before + 1);
        let wrong = list.problem("There is one too many.");
        bench.update(form(vec![switch, wrong]), None);
        assert_eq!(count(bench, "They have an order."), 0);
        assert_eq!(count(bench, "There is one too many."), 1);
        let described = bench.probe.description(EDITOR, "lines");
        assert_eq!(described.as_deref(), Some("There is one too many."));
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
                options: vec![Choice::new("regex", "Regular expression")],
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
        let before = sides(bench);
        bench.update(list(Some(WHY)), None);
        let lines = bench.lines();
        assert!(lines.iter().any(|line| line.contains(WHY)), "{lines:?}");
        let after = sides(bench);
        assert_eq!((after[0], after[2]), (before[0], before[2]));
        bench.update(list(None), None);
        assert!(!bench.lines().iter().any(|line| line.contains(WHY)));
        // Windows rounds the place of a row to whole pixels.
        let near = |(one, other): (&i32, &i32)| (one - other).abs() <= 1;
        let now = sides(bench);
        assert!(now.iter().zip(&before).all(near), "{now:?} and {before:?}");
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
            spoken: Some("Problem".into()),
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

    fn a_time_is_picked(bench: &mut Bench) {
        let time = |hour, minute| Time { hour, minute };
        let shown = |time| form(vec![Row::new("from", "From", Control::Time(time))]);
        bench.open(SETTINGS, Content::Form(shown(time(0, 0))));
        bench.update(shown(time(9, 5)), None);
        bench.quiet();
        // Windows puts marks for the direction of the text between the parts.
        let has = |bench: &mut Bench, time: &str| {
            let lines = bench.lines().join("\n").replace('\u{200e}', "");
            assert!(lines.contains(time), "{lines}");
        };
        has(bench, "From 9:05 AM");

        // Opening the flyout and scrolling to the next hour both take
        // time. Wait for the selection instead of repeating the key.
        let wait_for_hour = |expected: u8| {
            let start = Instant::now();
            loop {
                let found = bench.probe.selected_hour();
                let other = probe::stranger();
                if other.is_none()
                    && found.as_deref().and_then(|s| s.parse().ok()) == Some(expected)
                {
                    return;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "expected hour {expected}, found {found:?}, other window {other:?}"
                );
                bench.settle();
            }
        };
        assert!(bench.probe.open_time(SETTINGS, "from"));
        wait_for_hour(9);
        probe::keys(&[DOWN]);
        wait_for_hour(10);
        bench
            .probe
            .accept_time(10)
            .expect("confirm the selected hour");
        let timed = ("from".to_owned(), Change::Timed(time(10, 5)));
        assert_eq!(bench.changes(), [timed]);
        bench.update(shown(time(10, 5)), None);
        has(bench, "From 10:05 AM");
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

    fn a_panel_for_files_is_taken_away(bench: &mut Bench) {
        let content = form(vec![text("one", "ab")]);
        bench.open(EDITOR, Content::Form(content.clone()));
        let mut titles = Vec::new();
        for (_, dialog) in samples::dialogs() {
            let Dialog::File(file) = &dialog else {
                continue;
            };
            let title = file.title.clone();
            bench.update(content.clone(), Some(dialog));
            assert!(bench.probe.sees(&title, true), "{title} does not come");
            bench.update(content.clone(), None);
            assert!(bench.probe.sees(&title, false), "{title} stays");
            titles.push(title);
        }
        assert_eq!(titles.len(), 3);
        // One that is not wanted any more before it has come.
        let (_, dialog) = samples::dialogs().remove(2);
        bench.update(content.clone(), Some(dialog));
        bench.update(content.clone(), None);
        bench.probe.wait(Duration::from_millis(2000));
        assert!(bench.probe.sees(&titles[0], false), "{} came", titles[0]);
        // Nobody has chosen a file.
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
        bench.open(EDITOR, Content::Form(row(false)));
        let left = |bench: &Bench, text: &str| {
            let bounds = bench.probe.bounds_of_text(EDITOR, text);
            bounds.unwrap_or_else(|| panic!("there is no {text}"))[0]
        };
        let label = left(bench, "One");
        assert_eq!(left(bench, "Of the user"), label);
        assert_eq!((left(bench, "Two"), left(bench, "Another")), (label, label));
        bench.update(row(true), None);
        assert!(left(bench, "Managed by Example Corp.") > label + 8);
        assert_eq!((left(bench, "Two"), left(bench, "Another")), (label, label));
        bench.update(row(false), None);
        assert_eq!(
            (left(bench, "One"), left(bench, "Of the user")),
            (label, label)
        );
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
        // The Escape key is the way out, once the question has the keyboard.
        bench.wait_for_focus("CloseButton");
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
        // What gives way is the value of a condition, and not the button that
        // removes the line.
        bench.open(EDITOR, samples::content(EDITOR));
        bench.probe.resize(EDITOR, 100.0, 900.0);
        for part in ["matcher/0/value", "matcher/0/remove", "matcher/2/value"] {
            let bounds = bench.probe.bounds(EDITOR, part);
            let width = bounds.map_or(0, |bounds| bounds[2] - bounds[0]);
            assert!(width >= 24, "{part}: {bounds:?}");
        }
    }

    /// The sample, with the shortcuts that the application gives it on
    /// Windows.
    fn sample_picker() -> Picker {
        let Content::Picker(mut picker) = samples::content(PICKER) else {
            unreachable!("the sample of the picker");
        };
        let actions = picker.actions.iter_mut();
        for shortcut in actions.filter_map(|action| action.button.shortcut.as_mut()) {
            for modifier in &mut shortcut.modifiers {
                if *modifier == Modifier::Command {
                    *modifier = Modifier::Control;
                }
            }
        }
        picker
    }

    /// Asks again, as the application does for the next link.
    fn ask(bench: &mut Bench, picker: Picker) {
        bench.open(PICKER, Content::Picker(picker));
    }

    fn the_picker_is_drawn(bench: &mut Bench) {
        let mut picker = sample_picker();
        ask(bench, picker.clone());
        let (title, lines) = bench.probe.read(PICKER);
        assert_eq!(title, picker.label);
        for entry in &picker.entries {
            assert!(bench.probe.has(PICKER, entry.key.as_str()));
            assert!(lines.contains(&format!("<{}>", entry.label)), "{lines:?}");
        }
        // The link, once.
        let link = picker.link_text().expect("a link");
        let links = lines.iter().filter(|line| *line == link);
        assert_eq!(links.count(), 1, "{lines:?}");
        for action in &picker.actions {
            let button = format!("<{}>", action.button.label);
            assert!(lines.contains(&button), "{lines:?}");
        }
        assert!(bench.probe.press(PICKER, "firefox"));
        assert_eq!(bench.changes(), [pressed("firefox")]);
        // Many entries take several rows, and all of them are on the screen.
        let entry = picker.entries[0].clone();
        picker.entries = (0..40)
            .map(|at| PickerEntry {
                key: Key::new(format!("entry/{at}")),
                ..entry.clone()
            })
            .collect();
        ask(bench, picker);
        let (left, top, right, bottom, _) = bench.probe.area();
        for at in 0..40 {
            let bounds = bench.probe.bounds(PICKER, &format!("entry/{at}"));
            let [from, above, to, below] = bounds.expect("an entry");
            assert!(from >= left && to <= right && above >= top && below <= bottom);
        }
    }

    fn the_picker_takes_the_keys(bench: &mut Bench) {
        let picker = Picker {
            always: None,
            ..sample_picker()
        };
        let key = |at: usize| picker.entries[at].key.to_string();
        let focus = picker.focus.clone().expect("an entry with the focus");
        ask(bench, picker.clone());
        assert_eq!(bench.probe.focused().as_deref(), Some(focus.as_str()));
        probe::keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed(focus.as_str())]);
        probe::keys(&[DIGIT_1]);
        assert_eq!(bench.changes(), [pressed(&key(0))]);
        probe::keys(&[PAD_2]);
        assert_eq!(bench.changes(), [pressed(&key(1))]);
        probe::keys(&[LETTER_F]);
        assert_eq!(bench.changes(), [pressed(&key(0))]);
        probe::keys(&[CONTROL, DIGIT_1 + 1]);
        let control = Change::Pressed(vec![Modifier::Control]);
        assert_eq!(bench.changes(), [(key(1), control.clone())]);
        probe::keys(&[ALT, DIGIT_1]);
        let alt = Change::Pressed(vec![Modifier::Alt]);
        assert_eq!(bench.changes(), [(key(0), alt)]);
        probe::keys(&[CONTROL, LETTER_C]);
        assert_eq!(bench.changes(), [("copy".to_owned(), control)]);
        // Alt alone opens the menu of a window elsewhere.
        probe::keys(&[ALT]);
        probe::keys(&[DIGIT_1]);
        assert_eq!(bench.changes(), [pressed(&key(0))]);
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
            probe::keys(codes);
            bench.settle();
            let focused = bench.probe.focused();
            assert_eq!(focused, Some(key((at + step) % count)), "{codes:?}");
        }
        probe::keys(&[SPACE]);
        assert_eq!(bench.changes(), [pressed(&key((at + 2) % count))]);
        for codes in [&[ESCAPE][..], &[ALT, F4]] {
            probe::keys(codes);
            let actions = bench.events().into_iter().map(|event| event.action);
            assert_eq!(actions.collect::<Vec<_>>(), [Action::Dismissed]);
        }
        // An update of the question leaves the focus where the user put it.
        probe::keys(&[RIGHT]);
        bench.settle();
        let before = bench.probe.focused();
        let mut more = picker.clone();
        more.note = Some((Tone::Plain, "3 links".into()));
        if let Some(frame) = bench.screen().update(Content::Picker(more), None) {
            WindowsShell.show(&frame.clone());
        }
        bench.settle();
        assert!(bench.says("3 links"), "{:?}", bench.lines());
        assert_eq!(bench.probe.focused(), before);
    }

    /// The sample with waiting links, with the shortcuts of Windows.
    fn sample_waiting() -> Picker {
        let mut picker = samples::waiting();
        picker.actions = sample_picker().actions;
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
        let switched = |key: &str, on| vec![(key.to_owned(), Change::Switched(on))];
        let picker = sample_waiting();
        let waiting = picker.waiting.clone().expect("links wait");
        ask(bench, picker.clone());
        assert!(bench.says("[x] https://links.example/page?id=1, Chat Example, 09:41"));
        assert!(bench.says("[ ] https://news.example/today, Mail Example, 10:17"));
        for button in &waiting.buttons {
            assert!(bench.says(&format!("<{}>", button.label)));
        }
        // The one for some of the links turns on.
        assert!(bench.probe.press(PICKER, "waiting/2"));
        assert_eq!(bench.changes(), switched("waiting/2", true));
        assert!(bench.probe.press(PICKER, "waiting"));
        assert_eq!(bench.changes(), switched("waiting", true));
        assert!(bench.says("[x] 4 links are waiting"));
        assert!(bench.probe.press(PICKER, "discard"));
        assert_eq!(bench.changes(), [pressed("discard")]);

        // The keyboard goes from the entries to the list and the buttons.
        ask(bench, picker.clone());
        let key = |at: usize| picker.entries[at].key.to_string();
        let goes = |bench: &mut Bench, codes: &[u16], to: &str| {
            probe::keys(codes);
            bench.settle();
            assert_eq!(bench.probe.focused().as_deref(), Some(to), "{codes:?}");
        };
        let focus = picker.focus.clone().expect("an entry with the focus");
        let at = picker.entries.iter().position(|entry| entry.key == focus);
        let next = key((at.expect("the entry") + 1) % picker.entries.len());
        goes(bench, &[RIGHT], &next);
        goes(bench, &[DOWN], "waiting");
        goes(bench, &[DOWN], "waiting/0");
        probe::keys(&[SPACE]);
        assert_eq!(bench.changes(), switched("waiting/0", false));
        // Return opens the links in the entry that had the focus.
        probe::keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed(&next)]);
        probe::keys(&[DIGIT_1]);
        assert_eq!(bench.changes(), [pressed(&key(0))]);
        goes(bench, &[TAB], "each");
        probe::keys(&[SPACE]);
        assert_eq!(bench.changes(), [pressed("each")]);
        goes(bench, &[TAB], &next);
        goes(bench, &[SHIFT, TAB], "each");
        goes(bench, &[SHIFT, TAB], "waiting");
        probe::keys(&[CONTROL, LETTER_A]);
        assert_eq!(bench.changes(), switched("waiting", true));
        probe::keys(&[CONTROL, DELETE]);
        let control = Change::Pressed(vec![Modifier::Control]);
        assert_eq!(bench.changes(), [("discard".to_owned(), control)]);
    }

    fn a_further_link_moves_no_entry(bench: &mut Bench) {
        let redraw = |bench: &mut Bench, change: &dyn Fn(&mut Picker)| {
            let Content::Picker(mut picker) = bench.screen().frame().content.clone() else {
                unreachable!("the picker is open");
            };
            change(&mut picker);
            if let Some(frame) = bench.screen().update(Content::Picker(picker), None) {
                WindowsShell.show(&frame.clone());
            }
            bench.settle();
        };
        let mut picker = sample_waiting();
        many(&mut picker, 2);
        let entry = picker.entries[0].key.to_string();
        let (left, top, right, bottom, _) = bench.probe.area();
        probe::point((left + (right - left) / 2, top + (bottom - top) / 4));
        ask(bench, picker);
        let entry_at = |bench: &Bench| bench.probe.bounds(PICKER, &entry).expect("an entry");
        let before = entry_at(bench);
        redraw(bench, &|picker| many(picker, 3));
        assert_eq!(entry_at(bench), before);

        // A long list scrolls, and it stays where the user has it.
        redraw(bench, &|picker| many(picker, 50));
        assert_eq!(entry_at(bench), before);
        let [_, above, _, below] = bench.probe.frame(PICKER).expect("the picker");
        assert!(above >= top && below <= bottom, "{above} to {below}");
        probe::keys(&[TAB]);
        for _ in 0..30 {
            probe::keys(&[DOWN]);
        }
        bench.settle();
        let line_at = |bench: &Bench| bench.probe.bounds(PICKER, "waiting/29").expect("a line");
        assert_eq!(bench.probe.focused().as_deref(), Some("waiting/29"));
        bench.probe.wait(Duration::from_millis(400));
        let line = line_at(bench);
        assert!(line[1] >= above && line[3] <= below, "{line:?}");
        redraw(bench, &|picker| many(picker, 51));
        assert_eq!(line_at(bench), line);
        assert_eq!(bench.probe.focused().as_deref(), Some("waiting/29"));
    }

    /// Return must choose the same entry for every link.
    fn every_question_starts_at_its_own_entry(bench: &mut Bench) {
        let picker = sample_picker();
        for _ in 0..3 {
            for entry in &picker.entries {
                let mut picker = picker.clone();
                picker.focus = Some(entry.key.clone());
                ask(bench, picker);
                probe::keys(&[RETURN]);
                assert_eq!(bench.changes(), [pressed(entry.key.as_str())]);
            }
        }
    }

    fn a_key_that_stays_down_chooses_once(bench: &mut Bench) {
        ask(bench, sample_picker());
        for _ in 0..5 {
            probe::hold(DIGIT_1);
        }
        assert_eq!(bench.changes().len(), 1);
        // The next question comes while the key is still down.
        ask(bench, sample_picker());
        for _ in 0..5 {
            probe::hold(DIGIT_1);
        }
        bench.quiet();
        probe::let_go(DIGIT_1);
        probe::keys(&[DIGIT_1]);
        assert_eq!(bench.changes().len(), 1);
    }

    /// The browser of the first link comes to the front while the next link
    /// waits for its answer.
    fn the_next_question_keeps_the_keyboard(bench: &mut Bench) {
        let other = Screen::new(EDITOR, samples::content(EDITOR)).expect("the content fits");
        // Another window comes to the front. Does the picker get the key?
        let chooses = |bench: &mut Bench| {
            WindowsShell.hide(EDITOR);
            bench.settle();
            WindowsShell.show(other.frame());
            bench.probe.wait(Duration::from_millis(500));
            bench.signals();
            probe::keys(&[DIGIT_1]);
            bench.settle();
            let is_choice =
                |signal: &Signal| matches!(signal, Signal::Used(event) if event.surface == PICKER);
            bench.signals().iter().any(is_choice)
        };
        ask(bench, sample_picker());
        // The first question does not fight for the keyboard.
        WindowsShell.hide(PICKER);
        bench.probe.wait(Duration::from_millis(1200));
        ask(bench, sample_picker());
        assert!(!chooses(bench), "the first question");
        // The next one does, but not forever: the user may want to go away.
        ask(bench, sample_picker());
        for at in 1..=3 {
            assert!(chooses(bench), "window {at}");
        }
        assert!(!chooses(bench), "after three windows");
        // The application can bring it back.
        let frame = bench.screen().frame().clone();
        WindowsShell.show(&frame);
        bench.probe.wait(Duration::from_millis(400));
        bench.signals();
        probe::keys(&[DIGIT_1]);
        assert_eq!(bench.changes().len(), 1, "after the application showed it");
        WindowsShell.hide(EDITOR);
    }

    /// Nobody has asked for the window, and the user may be typing.
    fn a_quiet_picker_leaves_the_keyboard(bench: &mut Bench) {
        let other = Screen::new(EDITOR, samples::content(EDITOR)).expect("the content fits");
        let mut quiet = sample_picker();
        let words = "Click here to use the keys";
        quiet.quiet = Some(words.to_owned());
        let first = quiet.entries[0].key.to_string();
        let long = Duration::from_millis(500);
        let open = |bench: &mut Bench| {
            WindowsShell.hide(PICKER);
            WindowsShell.hide(EDITOR);
            bench.settle();
            WindowsShell.show(other.frame());
            bench.probe.wait(long);
            let screen = Screen::new(PICKER, Content::Picker(quiet.clone()));
            let screen = screen.expect("the content fits");
            WindowsShell.show(screen.frame());
            bench.screen = Some(screen);
            bench.probe.wait(long);
            assert!(bench.probe.is_open(PICKER) && bench.says(words));
            bench.signals();
        };
        // What the picker got from the keyboard.
        let chosen = |bench: &mut Bench| {
            probe::keys(&[DIGIT_1]);
            bench.probe.wait(long);
            let signals = bench.signals().into_iter();
            let mine = signals.filter_map(|signal| match signal {
                Signal::Used(event) if event.surface == PICKER => Some(event.action),
                _ => None,
            });
            mine.collect::<Vec<_>>()
        };
        let choice = || Action::Used(first.as_str().into(), Change::Pressed(Vec::new()));
        open(bench);
        assert_eq!(chosen(bench), []);
        assert!(bench.says(words));
        assert_eq!(bench.probe.marked(), None);
        // A click beside the browsers is enough.
        let [left, top, _, _] = bench.probe.frame(PICKER).expect("the picker");
        probe::point((left + 14, top + 8));
        probe::press_pointer();
        probe::release();
        bench.probe.wait(long);
        assert!(!bench.says(words), "after a click");
        assert_eq!(bench.probe.marked().as_ref(), Some(&first));
        let focus = quiet.focus.as_ref().map(Key::as_str);
        assert_eq!(bench.probe.focused().as_deref(), focus);
        assert_eq!(chosen(bench), [choice()]);

        // The user has clicked the next link.
        open(bench);
        let content = Content::Picker(sample_picker());
        let frame = bench.screen().update(content, None).cloned();
        let frame = frame.expect("a change");
        WindowsShell.show(&frame);
        WindowsShell.show(&frame);
        bench.probe.wait(long);
        assert!(!bench.says(words), "after a click on a link");
        assert_eq!(chosen(bench), [choice()]);
        WindowsShell.hide(EDITOR);
    }

    fn the_picker_is_at_the_pointer(bench: &mut Bench) {
        let (left, top, right, bottom, scale) = bench.probe.area();
        let middle = (left + (right - left) / 2, top + (bottom - top) / 3);
        let slack = (3.0 * scale) as i32;
        for layout in [Layout::Row, Layout::List] {
            for point in [middle, (left + 5, middle.1), (right - 5, bottom - 10)] {
                probe::point(point);
                let start = Instant::now();
                let picker = Picker {
                    layout,
                    ..sample_picker()
                };
                let first = picker.focus.clone().expect("an entry").to_string();
                ask(bench, picker);
                println!("asked in {:.1?}", start.elapsed());
                let [from, above, to, below] = bench.probe.frame(PICKER).expect("the picker");
                assert!(from >= left && to <= right, "{from} to {to}");
                assert!(above >= top && below <= bottom, "{above} to {below}");
                // The marked entry is below the pointer.
                let entry = bench.probe.bounds(PICKER, &first).expect("the entry");
                let (x, y) = point;
                let is_inside =
                    (entry[0]..=entry[2]).contains(&x) && (entry[1]..=entry[3]).contains(&y);
                assert!(point != middle || is_inside, "{entry:?} at {point:?}");
                if point == middle && layout == Layout::Row {
                    let across = (entry[0] + entry[2]) / 2;
                    assert!((across - x).abs() <= slack, "{across} at {x}");
                }
            }
        }
        // One that nobody asked for stays out of the way of a click.
        probe::point(middle);
        let quiet = Picker {
            quiet: Some("Click here to use the keys".into()),
            ..sample_picker()
        };
        ask(bench, quiet);
        let [from, above, to, _] = bench.probe.frame(PICKER).expect("the picker");
        assert!((from..=to).contains(&middle.0), "{from} to {to}");
        let gap = (12.0 * scale) as i32;
        // The shadow of the window takes a few points of its size.
        let about = gap - 1..=gap + (8.0 * scale) as i32;
        let distance = above - middle.1;
        assert!(about.contains(&distance), "{above} at {}", middle.1);
    }

    fn click() {
        probe::press_pointer();
        probe::release();
    }

    fn a_double_click_on_a_link_chooses_nothing(bench: &mut Bench) {
        let (left, top, right, bottom, _) = bench.probe.area();
        let middle = (left + (right - left) / 2, top + (bottom - top) / 3);
        let first = sample_picker().focus.expect("an entry").to_string();
        probe::point(middle);
        WindowsShell.hide(PICKER);
        bench.settle();
        bench.signals();
        // Windows waits for half a second.
        let screen = Screen::new(PICKER, Content::Picker(sample_picker()));
        let screen = screen.expect("the content fits");
        WindowsShell.show(screen.frame());
        bench.screen = Some(screen);
        bench.settle();
        click();
        assert_eq!(bench.changes(), []);
        bench.probe.wait(Duration::from_millis(700));
        click();
        assert_eq!(bench.changes(), [pressed(&first)]);

        // One at another place is not half of anything.
        ask(bench, sample_picker());
        let last = sample_picker().entries[1].key.to_string();
        let [from, above, to, below] = bench.probe.bounds(PICKER, &last).expect("the entry");
        probe::point(((from + to) / 2, (above + below) / 2));
        bench.settle();
        click();
        assert_eq!(bench.changes(), [pressed(&last)]);
        probe::point(middle);
    }

    fn the_pointer_marks_an_entry(bench: &mut Bench) {
        let (left, top, right, bottom, _) = bench.probe.area();
        let middle = (left + (right - left) / 2, top + (bottom - top) / 3);
        let picker = sample_picker();
        let keys: Vec<String> = picker.entries.iter().map(|it| it.key.to_string()).collect();
        probe::point(middle);
        ask(bench, picker);
        assert_eq!(bench.probe.marked().as_ref(), Some(&keys[0]));
        let [from, above, to, below] = bench.probe.bounds(PICKER, &keys[1]).expect("the entry");
        let other = ((from + to) / 2, (above + below) / 2);
        probe::point(other);
        bench.settle();
        assert_eq!(bench.probe.marked().as_ref(), Some(&keys[1]));
        probe::keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed(&keys[1])]);
        // The keys go on from there, and the pointer at rest changes nothing.
        probe::keys(&[RIGHT]);
        bench.settle();
        assert_eq!(bench.probe.marked().as_ref(), Some(&keys[0]));
        // A check box keeps the keyboard.
        assert!(bench.probe.focus(PICKER, "always"));
        probe::point((other.0 + 6, other.1));
        bench.settle();
        assert_eq!(bench.probe.marked().as_ref(), Some(&keys[1]));
        assert_eq!(bench.probe.focused().as_deref(), Some("always"));
        probe::point(middle);
    }

    fn redraw(bench: &mut Bench, change: &dyn Fn(&mut Picker)) {
        let Content::Picker(mut picker) = bench.screen().frame().content.clone() else {
            unreachable!("the picker is open");
        };
        change(&mut picker);
        if let Some(frame) = bench.screen().update(Content::Picker(picker), None) {
            WindowsShell.show(&frame.clone());
        }
        bench.settle();
    }

    /// What the application does for a text: it leaves the entries with it.
    fn found(bench: &mut Bench, all: &Picker, words: &str) {
        redraw(bench, &|picker| {
            let entries = all.entries.iter();
            let entries = entries.filter(|entry| entry.label.to_lowercase().contains(words));
            picker.entries = entries.cloned().collect();
            for (at, entry) in picker.entries.iter_mut().enumerate() {
                entry.digit = char::from_digit(at as u32 + 1, 10);
            }
            picker.focus = picker.entries.first().map(|entry| entry.key.clone());
            if let Some(filter) = &mut picker.filter {
                words.clone_into(&mut filter.text);
            }
        });
    }

    fn a_browser_is_found_by_typing(bench: &mut Bench) {
        let typed = |words: &str| ("filter".to_owned(), Change::Typed(words.to_owned()));
        for (all, stays) in [(sample_picker(), false), (samples::list(), true)] {
            ask(bench, all.clone());
            assert_eq!(bench.probe.has(PICKER, "filter"), stays);
            // A key that belongs to nothing else goes into the field.
            probe::keys(&[LETTER_W]);
            bench.settle();
            assert_eq!(bench.changes(), [typed("w")]);
            // The field inside the control.
            assert_eq!(bench.probe.focused().as_deref(), Some("TextBox"));
            let size = bench.probe.frame(PICKER).map(|[a, b, c, d]| (c - a, d - b));
            // The answer takes a moment, and Return waits for it.
            probe::keys(&[RETURN]);
            bench.settle();
            assert_eq!(bench.changes(), []);
            found(bench, &all, "w");
            let first = bench.probe.marked().expect("a find");
            assert_eq!(bench.changes(), [pressed(&first)]);
            let now = bench.probe.frame(PICKER).map(|[a, b, c, d]| (c - a, d - b));
            assert_eq!(now, size, "the window keeps its size");
            // The letter of an entry is a letter in the field, and a digit
            // chooses there too.
            probe::keys(&[LETTER_F]);
            bench.settle();
            assert_eq!(bench.changes(), [typed("wf")]);
            found(bench, &all, "wf");
            assert_eq!(bench.probe.marked(), None);
            probe::keys(&[RETURN]);
            bench.settle();
            assert_eq!(bench.changes(), []);
            probe::keys(&[BACKSPACE]);
            bench.settle();
            assert_eq!(bench.changes(), [typed("w")]);
            found(bench, &all, "w");
            probe::keys(&[DIGIT_1]);
            bench.settle();
            assert_eq!(bench.changes(), [pressed(&first)]);
            // Escape empties the field, and then closes the window.
            probe::keys(&[ESCAPE]);
            bench.settle();
            assert_eq!(bench.changes(), [typed("")]);
            found(bench, &all, "");
            assert_eq!(bench.probe.has(PICKER, "filter"), stays);
            assert_eq!(bench.probe.focused(), bench.probe.marked());
            probe::keys(&[LETTER_F]);
            bench.settle();
            assert_eq!(bench.changes(), [pressed("firefox")]);
            probe::keys(&[ESCAPE]);
            let actions = bench.events().into_iter().map(|event| event.action);
            assert_eq!(actions.collect::<Vec<_>>(), [Action::Dismissed]);
        }
    }

    fn the_link_is_changed_in_a_field(bench: &mut Bench) {
        let edited = |text: &str| ("link".to_owned(), Change::Typed(text.to_owned()));
        let all = sample_picker();
        let first = all.focus.clone().expect("an entry").to_string();
        let editing = |problem| {
            let mut picker = samples::editing(problem);
            picker.actions.clone_from(&all.actions);
            picker
        };
        ask(bench, all.clone());
        probe::keys(&[CONTROL, LETTER_L]);
        let control = Change::Pressed(vec![Modifier::Control]);
        assert_eq!(bench.changes(), [("edit-link".to_owned(), control)]);
        redraw(bench, &|picker| *picker = editing(None));
        // It has the keyboard, behind the text.
        assert_eq!(bench.probe.focused().as_deref(), Some("link"));
        let link = "http://links.example/page?id=2";
        assert_eq!(bench.probe.written(PICKER, "link").as_deref(), Some(link));
        assert!(bench.says("Not encrypted"), "{:?}", bench.lines());
        // A digit, a letter and the space are a part of it.
        for (key, text) in [(DIGIT_1, "1"), (LETTER_F, "1f"), (SPACE, "1f ")] {
            probe::keys(&[key]);
            bench.settle();
            assert_eq!(bench.changes(), [edited(&format!("{link}{text}"))]);
        }
        // The answer to a key does not take away what came after it.
        redraw(bench, &|picker| {
            picker.edit.as_mut().unwrap().text = format!("{link}1");
        });
        let there = bench.probe.written(PICKER, "link");
        assert_eq!(there, Some(format!("{link}1f ")));
        assert_eq!(bench.probe.marked(), Some(first.clone()));
        probe::keys(&[RETURN]);
        bench.settle();
        assert_eq!(bench.changes(), [pressed(&first)]);
        // Up and down go out of the text.
        for (key, at) in [
            (UP, first.as_str()),
            (DOWN, "link"),
            (DOWN, "always"),
            (UP, "link"),
        ] {
            probe::keys(&[key]);
            bench.settle();
            assert_eq!(bench.probe.focused().as_deref(), Some(at));
        }
        probe::keys(&[LETTER_F]);
        bench.settle();
        assert_eq!(bench.changes(), [edited(&format!("{link}1f f"))]);

        // Nothing can be chosen for a text that is no link.
        let problem = "Begin with https://";
        redraw(bench, &|picker| *picker = editing(Some(problem)));
        assert!(bench.says(problem), "{:?}", bench.lines());
        let spoken = bench.probe.description(PICKER, "link");
        assert_eq!(spoken.as_deref(), Some(problem));
        assert_eq!(bench.probe.marked(), None);
        bench.probe.press(PICKER, &first);
        assert_eq!(bench.changes(), [], "it is switched off");
        assert_eq!(bench.probe.focused().as_deref(), Some("link"));
        // Escape brings the link back, and the entries get the keyboard.
        probe::keys(&[ESCAPE]);
        bench.settle();
        assert_eq!(bench.changes(), [pressed("edit-link")]);
        redraw(bench, &|picker| *picker = all.clone());
        assert_eq!(bench.probe.focused(), Some(first));
        assert!(!bench.probe.has(PICKER, "link"));
    }

    fn the_link_is_shown_as_a_code(bench: &mut Bench) {
        let picker = sample_picker();
        let first = picker.focus.clone().expect("an entry").to_string();
        ask(bench, picker);
        assert_eq!(bench.probe.code(), None);
        probe::keys(&[CONTROL, SHIFT, LETTER_C]);
        bench.settle();
        let keys: Vec<String> = bench.changes().into_iter().map(|(key, _)| key).collect();
        assert_eq!(keys, ["code"]);
        let show = |turn: u32| {
            move |picker: &mut Picker| picker.code = samples::with_code(turn).code.clone()
        };
        redraw(bench, &show(1));
        bench.wait_for_code(true);
        // Escape closes the code and not the picker.
        probe::keys(&[ESCAPE]);
        bench.wait_for_code(false);
        assert!(bench.events().is_empty());
        probe::keys(&[RETURN]);
        bench.settle();
        assert_eq!(bench.changes(), [pressed(&first)]);
        // The user wants it again, and it goes when the link is another one.
        redraw(bench, &show(2));
        bench.wait_for_code(true);
        redraw(bench, &|picker| picker.code = None);
        bench.wait_for_code(false);
        // Then it goes with the picker.
        redraw(bench, &show(3));
        bench.wait_for_code(true);
        WindowsShell.hide(PICKER);
        bench.wait_for_code(false);
    }

    fn the_check_box_makes_a_rule_of_the_choice(bench: &mut Bench) {
        let switched = |on| ("always".to_owned(), Change::Switched(on));
        let picker = sample_picker();
        let first = picker.focus.clone().expect("an entry").to_string();
        ask(bench, picker);
        assert!(bench.says("[ ] Always use my choice for links.example"));
        assert!(bench.probe.press(PICKER, "always"));
        assert_eq!(bench.changes(), [switched(true)]);
        redraw(bench, &|picker| {
            let always = picker.always.as_mut().expect("a site");
            always.check.on = Some(true);
            always.detail = Some("A rule opens it in Firefox".into());
        });
        assert!(bench.says("[x] Always use my choice for links.example"));
        let words = bench.probe.description(PICKER, "always");
        assert_eq!(words.as_deref(), Some("A rule opens it in Firefox"));
        // The keyboard gets there below the entries, and Return still opens
        // the marked one.
        probe::keys(&[DOWN]);
        bench.settle();
        assert_eq!(bench.probe.focused().as_deref(), Some("always"));
        probe::keys(&[SPACE]);
        assert_eq!(bench.changes(), [switched(false)]);
        assert_eq!(bench.probe.marked().as_ref(), Some(&first));
        probe::keys(&[RETURN]);
        assert_eq!(bench.changes(), [pressed(&first)]);
        // Links to several sites have no rule in common.
        redraw(bench, &|picker| picker.always = None);
        assert!(!bench.probe.has(PICKER, "always"));
        assert_eq!(bench.probe.focused(), Some(first));
    }

    fn a_long_list_of_browsers_scrolls(bench: &mut Bench) {
        let mut picker = samples::list();
        let last = picker.entries.last().expect("an entry").clone();
        for at in 100..150 {
            picker.entries.push(PickerEntry {
                key: Key::new(format!("chrome:{at}")),
                ..last.clone()
            });
        }
        let (_, top, _, bottom, _) = bench.probe.area();
        ask(bench, picker);
        let [_, above, _, below] = bench.probe.frame(PICKER).expect("the picker");
        assert!(above >= top && below <= bottom, "{above} to {below}");
        for (code, wanted) in [(LEFT, "chrome:149"), (RIGHT, "firefox")] {
            probe::keys(&[code]);
            bench.probe.wait(Duration::from_millis(500));
            assert_eq!(bench.probe.marked().as_deref(), Some(wanted));
            assert_eq!(bench.probe.focused().as_deref(), Some(wanted));
            let line = bench.probe.bounds(PICKER, wanted).expect("the entry");
            assert!(line[1] >= above && line[3] <= below, "{line:?}");
        }
    }

    fn the_held_keys_are_explained(bench: &mut Bench) {
        let mut picker = sample_picker();
        // The Windows key opens the start menu of the machine.
        picker.held[0].modifier = Modifier::Control;
        ask(bench, picker.clone());
        for held in &picker.held {
            let code = match held.modifier {
                Modifier::Control => CONTROL,
                Modifier::Shift => SHIFT,
                _ => ALT,
            };
            assert!(!bench.says(&held.label), "{}", held.label);
            probe::hold(code);
            bench.settle();
            assert!(bench.says(&held.label), "{}", held.label);
            if let Some(folder) = std::env::var_os("VIARETO_TEST_PICTURES") {
                let name = format!("held-{:?}.png", held.modifier);
                bench.probe.picture(PICKER, &Path::new(&folder).join(name));
            }
            probe::let_go(code);
            bench.settle();
        }
        bench.quiet();
        // Each entry has the menu of the description.
        probe::keys(&[SHIFT, F10]);
        bench.probe.wait(Duration::from_millis(400));
        let labels = [
            "Open in New Window",
            "Open in Private Window",
            "Always Open links.example Here",
        ];
        assert_eq!(bench.probe.menu(), labels);
        assert!(bench.probe.choose(labels[1]));
        bench.settle();
        assert_eq!(bench.changes(), [pressed("firefox/private")]);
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
            // The buttons are in one line, whatever the width of the window.
            for width in [2000.0, 100.0] {
                bench.probe.resize(surface, width, 480.0);
                let [left, _, right, _] = bench.probe.frame(surface).expect("a window");
                let buttons = table.buttons.iter();
                let places = buttons.map(|button| bench.probe.bounds(surface, button.key.as_str()));
                let places: Vec<_> = places.map(|place| place.expect("a button")).collect();
                assert!(places.iter().all(|place| place[1] == places[0][1]));
                assert!(
                    places
                        .iter()
                        .all(|place| place[0] >= left && place[2] <= right)
                );
            }
            // The next window of this kind opens as large as this one was.
            bench.probe.resize(surface, 860.0, 480.0);
            bench.quiet();
        }
    }

    fn a_list_to_read_is_used(bench: &mut Bench) {
        bench.open(HISTORY, samples::content(HISTORY));
        let used = |change| [("opened".to_owned(), change)];
        let keys = |keys: &[&str]| keys.iter().map(|key| Key::new(*key)).collect::<Vec<_>>();
        let second = keys(&["opened/1"]);
        bench.point_at(HISTORY, "opened/1");
        probe::press_pointer();
        probe::release();
        assert_eq!(bench.changes(), used(Change::Selected(second.clone())));
        bench.relist(|table| table.selected.clone_from(&second));
        bench.quiet();
        probe::keys(&[RETURN]);
        assert_eq!(bench.changes(), used(Change::Opened("opened/1".into())));
        probe::keys(&[CONTROL, LETTER_C]);
        assert_eq!(bench.changes(), used(Change::Copied(second.clone())));
        probe::keys(&[SHIFT, F10]);
        assert_eq!(bench.probe.menu(), ["Open In", "Copy Link", "Remove"]);
        assert!(bench.probe.choose("Copy Link"));
        assert_eq!(bench.changes(), [pressed("opened/1/copy")]);
        // The title of a day is no line that could be chosen.
        assert!(bench.probe.focus(HISTORY, "opened/1"));
        probe::keys(&[CONTROL, LETTER_A]);
        let both = keys(&["opened/0", "opened/1"]);
        assert_eq!(
            bench.changes().last(),
            used(Change::Selected(both.clone())).last()
        );
        probe::keys(&[DELETE]);
        assert_eq!(bench.changes(), used(Change::Removed(both)));
        // The line goes, and the other one has the keyboard.
        bench.relist(|table| {
            table.groups[0].records.pop();
            table.selected.clear();
        });
        bench.quiet();
        assert_eq!(bench.probe.focused().as_deref(), Some("opened/0"));
        // A click with the other button selects the line that the menu is for.
        let first = keys(&["opened/0"]);
        bench.point_at(HISTORY, "opened/0");
        probe::click_right();
        assert_eq!(bench.changes(), used(Change::Selected(first.clone())));
        assert_eq!(bench.probe.menu(), ["Open In", "Copy Link", "Remove"]);
        probe::keys(&[ESCAPE]);
        bench.probe.wait(Duration::from_millis(400));
        bench.relist(|table| table.selected = first);
        for _ in 0..2 {
            probe::press_pointer();
            probe::release();
        }
        assert_eq!(bench.changes(), used(Change::Opened("opened/0".into())));
        probe::keys(&[CONTROL, LETTER_F]);
        bench.settle();
        probe::write("c");
        let typed = ("search".to_owned(), Change::Typed("c".into()));
        assert_eq!(bench.changes(), [typed]);
        // Every line is gone, and a text says so.
        bench.relist(|table| {
            if let Control::Text(search) = &mut table.tools[0].control {
                search.text = "c".into();
            }
            table.groups.clear();
            table.selected.clear();
        });
        assert!(bench.says("No links yet."), "{:?}", bench.lines());
        probe::keys(&[ALT, F4]);
        let events = bench.events().into_iter().map(|event| event.action);
        assert_eq!(events.collect::<Vec<_>>(), [Action::Dismissed]);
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
                    .map(ui::Cell::new)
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
        /// Where a line begins, if the user sees all of it.
        fn place(bench: &Bench, surface: Surface, line: &str) -> Option<i32> {
            let list = if surface == LOG { "events" } else { "opened" };
            let [_, top, _, bottom] = bench.probe.bounds(surface, list)?;
            let [_, first, _, last] = bench.probe.bounds(surface, line)?;
            (first < last && top <= first && last <= bottom).then_some(first)
        }
        bench.open(LOG, samples::content(LOG));
        bench.relist(|table| table.groups = long_log(0..200));
        // The end is in view, and stays there.
        assert!(place(bench, LOG, "event/199").is_some());
        bench.relist(|table| table.groups = long_log(0..203));
        assert!(place(bench, LOG, "event/202").is_some());
        // In the middle the lines stay, also when the oldest ones go.
        assert!(bench.probe.go_to_line(LOG, "event/100"));
        bench.probe.wait(Duration::from_millis(400));
        let middle = place(bench, LOG, "event/100");
        assert!(middle.is_some());
        for lines in [0..230, 25..260] {
            bench.relist(|table| table.groups = long_log(lines.clone()));
            assert_eq!(place(bench, LOG, "event/100"), middle, "{lines:?}");
            let focused = bench.probe.focused();
            assert_eq!(focused.as_deref(), Some("event/100"), "{lines:?}");
        }
        // A line that is drawn again keeps the keyboard.
        bench.relist(|table| {
            let mut records = table.groups.iter_mut().flat_map(|group| &mut group.records);
            let line = records.find(|record| record.key.as_str() == "event/100");
            line.expect("the line").cells[2].text = "Chrome".into();
        });
        assert!(bench.says("Chrome"));
        assert_eq!(bench.probe.focused().as_deref(), Some("event/100"));
        // The history has the newest line at the top.
        bench.open(HISTORY, samples::content(HISTORY));
        bench.relist(|table| table.groups = long_log(100..200));
        let first = place(bench, HISTORY, "event/100");
        assert!(first.is_some());
        bench.relist(|table| table.groups = long_log(98..200));
        let newest = place(bench, HISTORY, "event/98");
        // The two are rounded apart.
        let distance = newest.zip(first).map(|(now, then)| (now - then).abs());
        assert!(distance.is_some_and(|by| by <= 1), "{newest:?}, {first:?}");
    }

    fn a_column_is_dragged(bench: &mut Bench) {
        let start = |bench: &Bench, text: &str| {
            let bounds = bench.probe.bounds_of_text(HISTORY, text);
            bounds.expect(text)
        };
        bench.open(HISTORY, samples::content(HISTORY));
        let [left, top, _, bottom] = start(bench, "Link");
        let last = start(bench, "Opened in")[0];
        let (_, _, _, _, scale) = bench.probe.area();
        let edge = left - (6.0 * scale) as i32;
        probe::point((edge, (top + bottom) / 2));
        probe::press_pointer();
        for step in 1..=5 {
            probe::point((edge + 10 * step, (top + bottom) / 2));
            bench.settle();
        }
        probe::release();
        bench.settle();
        for text in ["Link", "https://wiki.example/start"] {
            let moved = start(bench, text)[0] - left;
            assert!((45..=55).contains(&moved), "{text}: {moved}");
        }
        // The other columns stay, and the window remembers it.
        assert_eq!(start(bench, "Opened in")[0], last);
        let widened = start(bench, "Link")[0] - bench.probe.frame(HISTORY).expect("a window")[0];
        bench.open(HISTORY, samples::content(HISTORY));
        let again = start(bench, "Link")[0] - bench.probe.frame(HISTORY).expect("a window")[0];
        assert_eq!(again, widened);
        bench.quiet();
    }

    fn sample_tray(change: impl FnOnce(&mut Tray)) -> Content {
        let mut content = samples::content(TRAY);
        if let Content::Tray(tray) = &mut content {
            // The samples have the keys of macOS.
            for entry in &mut tray.entries {
                if let Entry::Command(command) = entry
                    && let Some(shortcut) = &mut command.shortcut
                {
                    shortcut.modifiers = vec![Modifier::Control];
                }
            }
            change(tray);
        }
        content
    }

    /// The names in the menu while it is closed.
    fn names(entries: &[Entry]) -> Vec<String> {
        let name = |entry: &Entry| match entry {
            Entry::Command(command) => Some(command.label.clone()),
            Entry::Submenu(submenu) => Some(submenu.label.clone()),
            Entry::Heading(title) => Some(title.clone()),
            Entry::Separator => None,
        };
        entries.iter().filter_map(name).collect()
    }

    /// A place for the menu, at the end of the screen where the clock is.
    fn corner(bench: &Bench) -> (i32, i32) {
        let (_, _, right, bottom, _) = bench.probe.area();
        (right - 200, bottom + 10)
    }

    /// Clicks the icon. The first signal says that the menu opens.
    fn open_tray(bench: &mut Bench) {
        bench.probe.click_icon(corner(bench));
        assert!(!bench.probe.menu().is_empty(), "the menu opens");
        assert_eq!(bench.signals(), [Signal::Opening(TRAY)]);
    }

    fn entries_of(content: &Content) -> &[Entry] {
        match content {
            Content::Tray(tray) => &tray.entries,
            _ => unreachable!("the sample of the tray"),
        }
    }

    fn the_icon_has_a_menu(bench: &mut Bench) {
        let content = sample_tray(|_| {});
        let wanted = names(entries_of(&content));
        bench.open(TRAY, content.clone());
        assert!(bench.probe.icon().is_some());
        open_tray(bench);
        assert_eq!(bench.probe.menu(), wanted);
        // A screen reader says the title of the window behind the menu.
        let titles = bench.probe.titles();
        assert!(titles.iter().any(|title| title == "Viareto"), "{titles:?}");
        // The menu has the keyboard, and Escape closes it.
        probe::keys(&[ESCAPE]);
        bench.probe.wait(Duration::from_millis(600));
        assert!(!bench.probe.has_menu());
        bench.quiet();
        // The other entries come while it is open.
        open_tray(bench);
        let label = "Another Entry";
        let other = ui::Command::new("another", label).into();
        let content = sample_tray(|tray| tray.entries = vec![other]);
        if let Some(frame) = bench.screen().update(content, None) {
            WindowsShell.show(&frame.clone());
        }
        bench.probe.wait(Duration::from_millis(400));
        assert_eq!(bench.probe.menu(), [label]);
        assert!(bench.probe.choose(label));
        assert_eq!(bench.changes(), [pressed("another")]);
        bench.probe.wait(Duration::from_millis(600));
        assert!(!bench.probe.has_menu());
        // Another click on the icon closes the menu.
        open_tray(bench);
        bench.probe.click_icon(corner(bench));
        bench.probe.wait(Duration::from_millis(600));
        assert!(!bench.probe.has_menu());
        // The application opens it without a click, such as for a shortcut.
        WindowsShell.open_menu();
        assert_eq!(bench.probe.menu(), [label]);
        assert_eq!(bench.signals(), [Signal::Opening(TRAY)]);
        // A window that the user goes to closes it.
        let settings = Screen::new(SETTINGS, samples::content(SETTINGS)).expect("a form");
        WindowsShell.show(settings.frame());
        bench.probe.wait(Duration::from_millis(1000));
        assert!(!bench.probe.has_menu());
        WindowsShell.hide(SETTINGS);
        bench.quiet();
    }

    fn the_menu_takes_the_keys(bench: &mut Bench) {
        let content = sample_tray(|_| {});
        let commands: Vec<ui::Command> = entries_of(&content)
            .iter()
            .filter_map(|entry| match entry {
                Entry::Command(command) => Some(command.clone()),
                _ => None,
            })
            .collect();
        bench.open(TRAY, content);
        // The arrow keys and Return, as in every menu.
        open_tray(bench);
        probe::keys(&[UP]);
        probe::keys(&[RETURN]);
        let last = commands.iter().rfind(|command| command.enabled);
        assert_eq!(
            bench.changes(),
            [pressed(last.expect("a command").key.as_str())]
        );
        bench.probe.wait(Duration::from_millis(600));
        // The keys next to an entry.
        let quit = commands.iter().find(|command| {
            let shortcut = command.shortcut.as_ref();
            shortcut.is_some_and(|shortcut| shortcut.key == KeyName::Character('q'))
        });
        let quit = quit.expect("an entry with Q").key.clone();
        open_tray(bench);
        probe::keys(&[CONTROL, LETTER_Q]);
        assert_eq!(bench.changes(), [pressed(quit.as_str())]);
        bench.probe.wait(Duration::from_millis(600));
        assert!(!bench.probe.has_menu());
        // With the key for the other meaning of the entry.
        open_tray(bench);
        probe::keys(&[CONTROL, ALT, DIGIT_1 + 1]);
        let wanted = Change::Pressed(vec![Modifier::Alt]);
        assert_eq!(
            bench.changes(),
            [("primary/chrome:work".to_owned(), wanted)]
        );
        bench.probe.wait(Duration::from_millis(600));
        // An entry says what it does while a key is held.
        let two = commands
            .iter()
            .find_map(|command| Some((command.clone(), command.alternate.clone()?)));
        let (command, other) = two.expect("an entry with two meanings");
        open_tray(bench);
        probe::hold(ALT);
        bench.probe.wait(Duration::from_millis(400));
        let held = bench.probe.menu();
        assert!(held.contains(&other.label), "{held:?}");
        if let Some(folder) = std::env::var_os("VIARETO_TEST_PICTURES") {
            bench.probe.screen(&Path::new(&folder).join("tray-alt.png"));
        }
        assert!(bench.probe.choose(&other.label));
        let wanted = (
            command.key.to_string(),
            Change::Pressed(vec![Modifier::Alt]),
        );
        let changes = bench.changes();
        probe::let_go(ALT);
        assert_eq!(changes, [wanted]);
        bench.probe.wait(Duration::from_millis(600));
        // The key was part of the shortcut that opened the menu. It goes up
        // before the menu is there, while it opens, or later.
        // The shell is busy at that time, or at work.
        let times = [0, 20, 50, 100, 200, 400, 800].into_iter();
        for (held, is_busy) in times.flat_map(|held| [(held, true), (held, false)]) {
            probe::hold(ALT);
            WindowsShell.open_menu();
            if is_busy {
                std::thread::sleep(Duration::from_millis(held));
            } else {
                // The answer of the application to `Signal::Opening`.
                let more = ui::Command::new("more", format!("After {held} ms"));
                let content = sample_tray(|tray| tray.entries.push(more.into()));
                if let Some(frame) = bench.screen().update(content, None) {
                    WindowsShell.show(&frame.clone());
                }
                bench.probe.wait(Duration::from_millis(held));
            }
            probe::let_go(ALT);
            bench.probe.wait(Duration::from_millis(600));
            let names = bench.probe.menu();
            assert!(names.contains(&command.label), "{held} ms: {names:?}");
            assert!(!names.contains(&other.label), "{held} ms: {names:?}");
            probe::keys(&[ESCAPE]);
            bench.probe.wait(Duration::from_millis(600));
        }
        bench.quiet();
    }

    fn the_icon_comes_and_goes(bench: &mut Bench) {
        bench.open(TRAY, sample_tray(|_| {}));
        assert!(bench.probe.icon().is_some());
        bench.probe.renew_bar();
        bench.probe.wait(Duration::from_millis(600));
        assert!(bench.probe.icon().is_some());
        // Every kind of icon that the settings have.
        let icons = [
            Icon::Viareto("tray-outline".into()),
            Icon::Viareto("tray-filled".into()),
            Icon::Symbol(ui::Symbol::Ask),
            Icon::App {
                id: "notepad".into(),
                path: r"C:\Windows\System32\notepad.exe".into(),
            },
        ];
        for icon in icons {
            let content = sample_tray(|tray| tray.icon = icon);
            if let Some(frame) = bench.screen().update(content, None) {
                WindowsShell.show(&frame.clone());
            }
            bench.probe.wait(Duration::from_millis(300));
            assert!(bench.probe.icon().is_some());
        }
        let hidden = sample_tray(|tray| tray.visible = false);
        let wanted = names(entries_of(&hidden));
        assert!(!wanted.is_empty());
        if let Some(frame) = bench.screen().update(hidden, None) {
            WindowsShell.show(&frame.clone());
        }
        bench.probe.wait(Duration::from_millis(300));
        assert!(bench.probe.icon().is_none());
        assert_eq!(bench.signals(), []);
        // Even without an icon the flyout activates a window. Losing the
        // keyboard can dismiss it before a screen reader sees any entries.
        WindowsShell.open_menu();
        let menu = bench.probe.menu();
        let signals = bench.signals();
        assert_eq!(
            menu,
            wanted,
            "foreground outside the test: {:?}, signals: {signals:?}",
            probe::stranger()
        );
        assert_eq!(signals, [Signal::Opening(TRAY)]);
        // The program can be asked to end, and goes on until the application
        // agrees.
        bench.probe.ask_to_end();
        bench.probe.wait(Duration::from_millis(300));
        assert_eq!(bench.signals(), [Signal::Ending]);
        assert_eq!(bench.probe.menu(), wanted);
    }

    fn a_message_is_read(bench: &mut Bench) {
        let alert = |text: &str| {
            Dialog::Alert(Alert {
                title: "A link was not opened".into(),
                text: text.into(),
                tone: Tone::Error,
                // The button in the title bar is called "Close".
                buttons: vec![Button::new("close", "Go On").role(ButtonRole::Default)],
            })
        };
        bench.open(TRAY, sample_tray(|_| {}));
        let tell = |bench: &mut Bench, dialog: Option<Dialog>| {
            let frame = bench.screen().update(sample_tray(|_| {}), dialog);
            WindowsShell.show(&frame.expect("a change").clone());
        };
        tell(bench, Some(alert("The first reason.")));
        // A press that comes before the message is ready gets lost.
        bench.wait_for_focus("CommandButton_100");
        assert!(bench.probe.has_text("The first reason."));
        if let Some(folder) = std::env::var_os("VIARETO_TEST_PICTURES") {
            bench.probe.wait(Duration::from_millis(500));
            bench
                .probe
                .screen(&Path::new(&folder).join("tray-message.png"));
        }
        // The message is still there, with another text.
        tell(bench, Some(alert("The second reason.")));
        assert!(bench.probe.has_text("The second reason."));
        bench.quiet();
        assert!(bench.probe.press_named("Go On"));
        assert_eq!(bench.changes(), [pressed("close")]);
        tell(bench, None);
        // Escape is the way out without an answer.
        tell(bench, Some(alert("The third reason.")));
        assert!(bench.probe.has_text("The third reason."));
        bench.probe.wait(Duration::from_millis(500));
        probe::keys(&[ESCAPE]);
        let events = bench.events().into_iter().map(|event| event.action);
        assert_eq!(events.collect::<Vec<_>>(), [Action::Dismissed]);
        tell(bench, None);
        // The application takes one away without an answer.
        tell(bench, Some(alert("The fourth reason.")));
        assert!(bench.probe.has_text("The fourth reason."));
        tell(bench, None);
        bench.probe.wait(Duration::from_millis(800));
        assert!(!bench.probe.has_button("Go On"));
        bench.quiet();
    }

    fn a_shortcut_works_everywhere(bench: &mut Bench) {
        let held = [Modifier::Control, Modifier::Alt, Modifier::Shift];
        let shortcut = Shortcut::new(&held, KeyName::Place("KeyL"));
        let keys = [CONTROL, ALT, SHIFT, LETTER_L];
        let pressed = |closed_menu| Signal::Shortcut {
            key: "first".into(),
            closed_menu,
        };
        let listen = |wanted: &[&str]| {
            let wanted = wanted.iter();
            let wanted: Vec<_> = wanted
                .map(|key| (Key::from(*key), shortcut.clone()))
                .collect();
            WindowsShell.listen(&wanted);
        };
        let listened = |result: &[(&str, Result<(), Taken>)]| {
            let result = result.iter().map(|(key, result)| Listened {
                key: (*key).into(),
                shortcut: shortcut.clone(),
                result: result.clone(),
            });
            Signal::Listening(result.collect())
        };
        // Two commands cannot have the same keys.
        listen(&["first", "second"]);
        bench.probe.wait(Duration::from_millis(300));
        let answer = listened(&[("first", Ok(())), ("second", Err(Taken::ByApp))]);
        assert_eq!(bench.signals(), [answer]);
        listen(&["first"]);
        bench.probe.wait(Duration::from_millis(300));
        let works = listened(&[("first", Ok(()))]);
        assert_eq!(bench.signals(), std::slice::from_ref(&works));
        // Viareto has no window in front.
        WindowsShell.hide(SETTINGS);
        bench.probe.wait(Duration::from_millis(300));
        probe::keys(&keys);
        bench.probe.wait(Duration::from_millis(500));
        assert_eq!(bench.signals(), [pressed(false)]);
        // It closes the menu.
        bench.open(TRAY, sample_tray(|_| {}));
        open_tray(bench);
        probe::keys(&keys);
        bench.probe.wait(Duration::from_millis(800));
        assert!(!bench.probe.has_menu());
        assert_eq!(bench.signals(), [pressed(true)]);
        // A field gets the keys while it waits for some.
        let recorder = Recorder {
            shortcut: None,
            empty: "None".into(),
            waiting: "Press the keys".into(),
            clear: "Clear".into(),
        };
        let row = Row::new("keys", "Keys", Control::Shortcut(recorder));
        bench.open(SETTINGS, Content::Form(form(vec![row])));
        assert!(bench.probe.focus(SETTINGS, "keys"));
        probe::keys(&[SPACE]);
        bench.settle();
        probe::keys(&keys);
        bench.probe.wait(Duration::from_millis(500));
        let signals = bench.signals();
        let [Signal::Used(event), again] = &signals[..] else {
            panic!("{signals:?}");
        };
        let recorded = Change::Recorded(Some(shortcut.clone()));
        assert_eq!(event.action, Action::Used("keys".into(), recorded));
        assert_eq!(*again, works);
        // And after that they work again, until nobody wants them.
        probe::keys(&keys);
        bench.probe.wait(Duration::from_millis(500));
        assert_eq!(bench.signals(), [pressed(false)]);
        listen(&[]);
        bench.probe.wait(Duration::from_millis(300));
        assert_eq!(bench.signals(), [Signal::Listening(Vec::new())]);
        probe::keys(&keys);
        bench.probe.wait(Duration::from_millis(500));
        assert_eq!(bench.signals(), []);
    }

    fn pictures(bench: &mut Bench, folder: &Path, look: &str) {
        for topic in [
            "settings",
            "rules",
            "script-editor",
            "history",
            "log",
            "welcome",
            "picker",
            "menu",
            "dialogs",
        ] {
            std::fs::create_dir_all(folder.join(topic)).expect("a folder for the pictures");
        }
        let place = |surface, part: &str| {
            let file = folder.join(samples::picture(surface, "windows", part, look));
            println!("{}", file.display());
            file
        };
        for surface in FORMS {
            bench.open(surface, samples::content(surface));
            let pages = bench.form().pages;
            for page in &pages {
                let mut form = bench.form();
                form.page = page.key.clone();
                bench.update(form, None);
                bench.probe.wait(Duration::from_millis(400));
                let part = if pages.len() > 1 {
                    page.key.as_str()
                } else {
                    ""
                };
                bench.probe.picture(surface, &place(surface, part));
                audit(&format!("{}-{part}", surface.name().replace(' ', "-")));
            }
        }
        // The window begins with what every rule has.
        bench.open(EDITOR, samples::content(EDITOR));
        let mut form = bench.form();
        form.reveal = Some(Reveal {
            rows: vec!["matchers".into(), "hidden".into()],
            turn: 1,
        });
        bench.update(form, None);
        bench.probe.wait(Duration::from_millis(400));
        bench.probe.picture(EDITOR, &place(EDITOR, "conditions"));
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
            bench.probe.picture(surface, &place(surface, part));
        }
        bench.open(SETTINGS, samples::content(SETTINGS));
        search_settings(bench, "tracking");
        wait_for_tracking_results(bench);
        bench.settle();
        bench
            .probe
            .picture_of_search(TRACKING_RESULTS, &place(SETTINGS, "search"));
        wait_for_tracking_results(bench);
        for surface in [HISTORY, LOG] {
            bench.open(surface, samples::content(surface));
            bench.probe.picture(surface, &place(surface, ""));
            audit(surface.name());
        }
        let (left, top, right, bottom, scale) = bench.probe.area();
        for size in [Size::Small, Size::Medium, Size::Large] {
            probe::point(((left + right) / 2, (top + bottom) / 3));
            let mut picker = sample_picker();
            picker.icon_size = size;
            ask(bench, picker);
            let size = format!("{size:?}").to_lowercase();
            bench.probe.picture(PICKER, &place(PICKER, &size));
        }
        for (part, picker) in [
            ("names", samples::list()),
            ("found", samples::filtered()),
            ("edit", samples::editing(None)),
            ("no-link", samples::editing(Some("Begin with https://"))),
        ] {
            ask(bench, picker);
            bench.probe.picture(PICKER, &place(PICKER, part));
        }
        // The code belongs to a picker that is there already.
        ask(bench, sample_picker());
        redraw(bench, &|picker| picker.code = samples::with_code(1).code);
        bench.wait_for_code(true);
        // Keep the opening animation out of the picture.
        bench.probe.wait(Duration::from_millis(600));
        bench
            .probe
            .picture_with(PICKER, [100, 340], &place(PICKER, "code"));
        audit("picker-code");
        audit("picker-names");
        ask(bench, sample_waiting());
        bench.probe.picture(PICKER, &place(PICKER, "list"));
        audit("picker-list");
        let mut quiet = sample_picker();
        quiet.quiet = Some("Click here to use the keys".into());
        WindowsShell.hide(PICKER);
        ask(bench, quiet);
        bench.probe.picture(PICKER, &place(PICKER, "quiet"));
        ask(bench, sample_picker());
        audit("picker");
        if bench.probe.press(PICKER, "share") {
            // The dialog of Windows is over the picker, not in it.
            bench.probe.wait(Duration::from_millis(3000));
            println!("shared: {:?}", bench.signals());
            bench.probe.screen(&place(PICKER, "share"));
        }
        bench.open(TRAY, sample_tray(|_| {}));
        bench.probe.click_icon(corner(bench));
        bench.probe.menu();
        bench.probe.wait(Duration::from_millis(600));
        bench.probe.screen(&place(TRAY, ""));
        probe::keys(&[ESCAPE]);
        for (at, (surface, dialog)) in samples::dialogs().into_iter().enumerate() {
            if !FORMS.contains(&surface) {
                continue;
            }
            bench.open(surface, samples::content(surface));
            let form = bench.form();
            // The panels for files belong to Windows.
            let panel = match &dialog {
                Dialog::File(file) => Some(file.title.clone()),
                _ => None,
            };
            bench.update(form, Some(dialog));
            if let Some(title) = &panel {
                // The first file chooser can take longer than the animation.
                assert!(bench.probe.sees(title, true), "{title} did not open");
            }
            bench.probe.wait(Duration::from_millis(700));
            let file = folder.join(format!("dialogs/windows-{at}-{look}.png"));
            println!("{}", file.display());
            bench.probe.picture(surface, &file);
            if panel.is_none() {
                audit(&format!("dialog-{at}"));
            }
            let form = bench.form();
            bench.update(form, None);
            if let Some(title) = panel {
                assert!(bench.probe.sees(&title, false), "{title} stays");
            }
        }
        println!("scale {scale}");
    }

    /// Shows a sample to a person. Nothing answers, so a switch stays as the
    /// user left it.
    fn try_window(bench: &mut Bench, name: &str, page: Option<&str>) {
        let mut surfaces = FORMS.into_iter().chain([HISTORY, LOG]);
        let surface = surfaces.find(|surface| surface.name() == name);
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

    /// A real Share source on the disposable desktop. The Windows test
    /// driver chooses the packaged target and checks the receiving browser.
    fn share_to_package(bench: &mut Bench, mode: &str, done: &Path) {
        let links = match mode {
            "one" => vec!["https://one.example/share"],
            "pair" => vec!["https://two.example/share", "https://three.example/share"],
            _ => panic!("expected one or pair"),
        };
        let mut picker = sample_picker();
        picker.link = Some(links[0].to_owned());
        let share = picker
            .actions
            .iter_mut()
            .find(|action| action.share.is_some());
        share.expect("the share action").share =
            Some(links.into_iter().map(str::to_owned).collect());
        ask(bench, picker);
        assert!(bench.probe.press(PICKER, "share"));
        let start = Instant::now();
        let mut pictured = false;
        while !done.exists() {
            assert!(
                start.elapsed() < Duration::from_secs(120),
                "share timed out"
            );
            for signal in bench.signals() {
                assert!(!matches!(signal, Signal::Failed(_)), "{signal:?}");
            }
            // The share window belongs to Windows. Keep a picture only
            // on the disposable desktop, for the failure artifact.
            if !pictured
                && start.elapsed() > Duration::from_secs(4)
                && std::env::var("RUNNER_ENVIRONMENT").as_deref() == Ok("github-hosted")
            {
                bench.probe.screen(&done.with_extension("png"));
                pictured = true;
            }
            bench.probe.wait(Duration::from_millis(200));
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
            ["share-to-package", mode, done] => {
                share_to_package(&mut bench, mode, Path::new(done));
                return 0;
            }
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
            if uses == Uses::Hands
                && let Some(other) = bench.stranger()
            {
                println!("FAILED: {name}: \"{other}\" has the keyboard");
                failed += 1;
                continue;
            }
            let start = Instant::now();
            // The message is there already, and the next case opens a window
            // of its own.
            let run = |bench: &mut Bench| {
                probe::let_go_of_all();
                catch_unwind(AssertUnwindSafe(|| case(bench)))
            };
            // Only a window that comes during the case disturbs it.
            bench.probe.newcomer();
            let mut result = run(&mut bench);
            if uses == Uses::Hands
                && result.is_err()
                && let Some(other) = probe::stranger().or_else(|| bench.probe.newcomer())
            {
                println!("AGAIN: {name}: \"{other}\" has taken the keyboard");
                result = run(&mut bench);
            }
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

    pub fn main() -> ExitCode {
        probe::run_tests("viareto-shell-test.exe", work)
    }
}
