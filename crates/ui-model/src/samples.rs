//! One filled description per surface, with every setting, command and action
//! that Viareto plans. Tests use them, and a shell can be tried with them
//! before the application behind it exists.
//!
//! The data is invented. The texts are drafts: the application brings the
//! real ones.

use std::path::PathBuf;

use crate::{
    Alert, Always, Badge, Button, ButtonLook, ButtonRole, Cell, Check, Choice, Code, Column,
    Command, Content, Control, Dialog, Edit, Entry, FileDialog, FileKind, FileUse, Filter, Form,
    Group, Held, Icon, Item, Items, Key, KeyName, Layout, Modifier, Page, Picker, PickerAction,
    PickerEntry, Record, Recorder, Reorder, Room, Row, Search, Section, Sheet, Shortcut, Sign,
    Size, Submenu, Surface, Symbol, Table, TextField, TextKind, Time, Tone, Tray, Waiting,
    WaitingLink,
};

/// The sample of a surface.
pub fn content(surface: Surface) -> Content {
    match surface {
        Surface::TrayMenu => Content::Tray(tray()),
        Surface::Picker => Content::Picker(picker()),
        Surface::Waiting => Content::Form(each()),
        Surface::Settings => Content::Form(settings()),
        Surface::RuleEditor => Content::Form(rule_editor()),
        Surface::ScriptEditor => Content::Form(script_editor()),
        Surface::History => Content::Table(history()),
        Surface::Log => Content::Table(log()),
        Surface::Welcome => Content::Form(welcome()),
    }
}

/// Where a picture of a surface belongs, below the folder `screenshots`. The
/// system can have the name of a desktop, and the part is a page or a state.
pub fn picture(surface: Surface, system: &str, part: &str, look: &str) -> PathBuf {
    let (topic, first) = match surface {
        Surface::TrayMenu => ("menu", ""),
        Surface::Picker => ("picker", ""),
        Surface::Waiting => ("picker", "each"),
        Surface::Settings => ("settings", ""),
        // Beside the list of the rules.
        Surface::RuleEditor => ("rules", "editor"),
        Surface::ScriptEditor => ("script-editor", ""),
        Surface::History => ("history", "list"),
        Surface::Log => ("log", "list"),
        Surface::Welcome => ("welcome", ""),
    };
    let words = [system, first, part, look];
    let words: Vec<&str> = words.into_iter().filter(|word| !word.is_empty()).collect();
    PathBuf::from(topic).join(words.join("-") + ".png")
}

/// The dialogs, each with the surface it stands in front of.
pub fn dialogs() -> Vec<(Surface, Dialog)> {
    vec![
        (
            Surface::Settings,
            Dialog::Alert(Alert {
                title: "Remove all rules?".into(),
                text: "Links then open in the primary browser. Export the rules first if you want to keep them.".into(),
                tone: Tone::Warning,
                buttons: vec![
                    Button::new("cancel", "Cancel").role(ButtonRole::Cancel),
                    Button::new("confirm", "Remove All").role(ButtonRole::Destructive),
                ],
            }),
        ),
        (Surface::Settings, Dialog::Sheet(import_preview())),
        (
            Surface::Settings,
            Dialog::File(FileDialog {
                key: "rules-file".into(),
                title: "Export Rules".into(),
                accept: "Export".into(),
                purpose: FileUse::Save {
                    name: "Rules.viareto-rules".into(),
                },
                kinds: vec![FileKind {
                    label: "Viareto Rules".into(),
                    extensions: vec!["viareto-rules".into()],
                }],
            }),
        ),
        (
            Surface::RuleEditor,
            Dialog::File(FileDialog {
                key: "app-file".into(),
                title: "Choose an App".into(),
                accept: "Choose".into(),
                purpose: FileUse::App,
                kinds: Vec::new(),
            }),
        ),
        (
            Surface::RuleEditor,
            Dialog::Sheet(Sheet {
                title: "Add an App by Its Identity".into(),
                sections: vec![Section::new(vec![text(
                    "identity",
                    "Identity",
                    "",
                    "com.example.chat",
                    TextKind::Line,
                )])],
                buttons: vec![
                    Button::new("identity-cancel", "Cancel").role(ButtonRole::Cancel),
                    Button::new("identity-add", "Add").role(ButtonRole::Default),
                ],
            }),
        ),
        (
            Surface::RuleEditor,
            Dialog::Alert(Alert {
                title: "This rule will never match".into(),
                text: "No link matches: links are compared without https:// and www. at the start. Viareto can use “^wiki” instead.".into(),
                tone: Tone::Warning,
                buttons: vec![
                    Button::new("correct", "Correct and Save").role(ButtonRole::Default),
                    Button::new("save-anyway", "Save Anyway"),
                    Button::new("dialog-cancel", "Cancel").role(ButtonRole::Cancel),
                ],
            }),
        ),
        (Surface::Settings, Dialog::Sheet(mode_sheet())),
        (
            Surface::Settings,
            Dialog::File(FileDialog {
                key: "folder".into(),
                title: "Choose a Folder".into(),
                accept: "Use This Folder".into(),
                purpose: FileUse::Folder { start: None },
                kinds: Vec::new(),
            }),
        ),
        (Surface::Settings, Dialog::Sheet(report_sheet())),
    ]
}

/// A long text with lines of its own.
fn report_sheet() -> Sheet {
    let text = "Viareto 0.1.0\nSystem: Example System 1, aarch64\nDefault browser: Viareto\n\
                Starts at login: yes\n\nBrowsers\n- chrome (com.google.Chrome), profiles: 3\n\
                - firefox (org.mozilla.firefox), profiles: 1\n- safari (com.apple.Safari), profiles: 0\n\
                - others: 1\n\nSettings\n- on: picker.badges, picker.link, picker.names, links.clean, \
                links.expand, links.unwrap\n- off: picker.last_choice, picker.running_only, \
                notices.full_address, links.https, clipboard.clean, history.keep\n- primary: a profile\n\
                - alternative: ask every time\n- picker.layout: row\n- tray.icon: outline\n- rules: 12\n\
                - modes: 2\n\nChecks\n- failed: profiles\n- passed: registration, default-browser, \
                application, settings, browsers, rules, source-app\n- not applicable: window-titles\n\n\
                Last mistake of the program\n- version 0.1.0, on 2026-12-24\n- crates/core/src/route.rs:7\n";
    Sheet {
        title: "Report About This Computer".into(),
        sections: vec![
            Section::new(vec![Row::new(
                "report-note",
                "Nothing is sent",
                Control::Note {
                    spoken: None,
                    text: "Read the report, copy it, and paste it into your message or issue."
                        .into(),
                    tone: Tone::Info,
                    buttons: Vec::new(),
                },
            )]),
            Section::new(vec![Row::new(
                "report",
                "Report",
                Control::Value {
                    text: text.into(),
                    tone: Tone::Plain,
                    code: true,
                },
            )]),
        ],
        buttons: vec![
            Button::new("cancel", "Close").role(ButtonRole::Cancel),
            Button::new("copy-report", "Copy").role(ButtonRole::Default),
        ],
    }
}

/// The sheet for one mode, with a schedule of its own.
fn mode_sheet() -> Sheet {
    let mut browsers = destinations();
    browsers.insert(0, Choice::new("same", "As in the mode Default"));
    let days = options(&[
        ("work-days", "Monday to Friday"),
        ("weekend", "Saturday and Sunday"),
        ("every-day", "Every day"),
        ("some-days", "Some days"),
    ]);
    let time = |key: &str, label: &str, hour, minute| {
        Row::new(key, label, Control::Time(Time { hour, minute }))
    };
    let add = Button::new("mode-add-period", "Add a Time").icon(symbol(Symbol::Add));
    Sheet {
        title: "Edit Mode".into(),
        sections: vec![
            Section::new(vec![
                text("mode-name", "Name", "Work", "Work", TextKind::Line),
                choice(
                    "mode-primary",
                    "Primary browser",
                    browsers.clone(),
                    "chrome:work",
                )
                .help("Opens every link that no rule handles."),
                choice("mode-alternative", "Alternative browser", browsers, "same")
                    .help("Opens the link while you hold the key for it."),
            ]),
            Section::new(vec![
                choice("mode-period/0/days", "Days", days, "work-days"),
                time("mode-period/0/from", "From", 9, 0),
                time("mode-period/0/to", "To", 17, 30),
                Row::new(
                    "mode-period/0/this",
                    "This time",
                    Control::Buttons(vec![Button::new("mode-period/0/remove", "Remove")]),
                ),
            ])
            .title("Schedule"),
            Section::new(vec![
                Row::new(
                    "mode-schedule-add",
                    "Another time",
                    Control::Buttons(vec![add]),
                )
                .help(
                    "At these times the mode is in force by itself, unless you switch to \
                     another one.",
                ),
            ]),
        ],
        buttons: vec![
            Button::new("cancel", "Cancel").role(ButtonRole::Cancel),
            Button::new("mode-save", "Save").role(ButtonRole::Default),
        ],
    }
}

/// The rules of another link router, before they are added.
fn import_preview() -> Sheet {
    let list = |key: &str, label: &str, items: Vec<Item>| {
        let items = Items {
            items,
            ..Items::default()
        };
        Row::new(key, label, Control::Items(items))
    };
    let item = |key: &str, label: &str, detail: Option<&str>, problem: Option<&str>| {
        let mut item = Item::new(key, label);
        item.detail = detail.map(str::to_owned);
        item.problem = problem.map(str::to_owned);
        item
    };
    Sheet {
        title: "Import from Finicky".into(),
        sections: vec![
            Section::new(vec![list(
                "import",
                "New rules",
                vec![
                    item(
                        "import/0",
                        "wiki.example and 1 more",
                        Some("wiki.example, docs.example/team/ → Chrome (Work)"),
                        None,
                    ),
                    item(
                        "import/1",
                        "shop.example",
                        Some("shop.example → Orion"),
                        Some("“Orion” is not on this computer. The rule is switched off."),
                    ),
                    item(
                        "import/2",
                        "code.example/*/pull/*",
                        Some(r"^code\.example/.*/pull/.*$ → Firefox"),
                        None,
                    ),
                ],
            )])
            .title("New Rules")
            .note("They go to the end of the list, so your own rules decide first."),
            Section::new(vec![list(
                "import-refused",
                "Rules that cannot be used",
                vec![item(
                    "refused/0",
                    "Rule 4 (lines 12 to 15)",
                    None,
                    Some("The match in line 13 is a function."),
                )],
            )])
            .title("Left Out"),
            Section::new(vec![list(
                "import-changed",
                "Different in Viareto",
                vec![item(
                    "changed/0",
                    "code.example/*/pull/*",
                    Some(
                        "Viareto has no condition like “code.example/*/pull/*”, so it became a regular expression.",
                    ),
                    None,
                )],
            )])
            .title("Different in Viareto"),
            Section::new(vec![
                switch("import-primary", "Open all other links in Chrome (Work)", false)
                    .help("Now they open in Firefox."),
                switch("import-list", "Take over the list of browsers", true)
                    .help("The order in the picker and the menu, and what is hidden there."),
            ]),
        ],
        buttons: vec![
            Button::new("cancel", "Cancel").role(ButtonRole::Cancel),
            Button::new("import-add", "Add 3 Rules").role(ButtonRole::Default),
        ],
    }
}

fn app(id: &str) -> Icon {
    Icon::App {
        id: id.into(),
        path: PathBuf::from(format!("/apps/{id}")),
    }
}

fn symbol(symbol: Symbol) -> Icon {
    Icon::Symbol(symbol)
}

fn with(modifiers: &[Modifier], key: char) -> Shortcut {
    Shortcut::new(modifiers, KeyName::Character(key))
}

fn command(key: char) -> Shortcut {
    with(&[Modifier::Command], key)
}

fn switch(key: &str, label: &str, on: bool) -> Row {
    Row::new(key, label, Control::Switch(on))
}

fn text(key: &str, label: &str, text: &str, example: &str, kind: TextKind) -> Row {
    Row::new(
        key,
        label,
        Control::Text(TextField {
            text: text.into(),
            example: example.into(),
            kind,
        }),
    )
}

fn choice(key: &str, label: &str, options: Vec<Choice>, chosen: &str) -> Row {
    Row::new(
        key,
        label,
        Control::Choice {
            options,
            chosen: Some(chosen.into()),
        },
    )
}

fn options(options: &[(&str, &str)]) -> Vec<Choice> {
    options
        .iter()
        .map(|&(key, label)| Choice::new(key, label))
        .collect()
}

fn recorder(key: &str, label: &str, shortcut: Option<Shortcut>) -> Row {
    Row::new(
        key,
        label,
        Control::Shortcut(Recorder {
            shortcut,
            empty: "None".into(),
            waiting: "Press the keys".into(),
            clear: "Clear".into(),
        }),
    )
}

/// Everything a link can go to.
fn destinations() -> Vec<Choice> {
    vec![
        Choice::new("prompt", "Ask every time").icon(symbol(Symbol::Ask)),
        Choice::new("firefox", "Firefox")
            .icon(app("firefox"))
            .group("Browsers"),
        Choice::new("chrome:work", "Chrome, Work")
            .icon(app("chrome"))
            .badge(Badge::Initials("W".into()))
            .group("Browsers"),
        Choice::new("private:firefox", "Firefox, private window")
            .icon(symbol(Symbol::PrivateWindow))
            .group("Private windows"),
        Choice::new("other", "Another app").group("Other"),
        Choice::new("automation", "A shortcut").group("Other"),
        Choice::new("copy", "Copy the link").icon(symbol(Symbol::Copy)),
        Choice::new("nothing", "Do not open").icon(symbol(Symbol::Nothing)),
    ]
}

fn tray() -> Tray {
    let browser = |key: &str, label: &str, icon: Icon, digit: char| {
        Command::new(key, label)
            .icon(icon)
            .checked(key == "primary/firefox")
            .shortcut(command(digit))
    };
    let entries = vec![
        Command::new("become-default", "Viareto Is Not the Default Browser…")
            .icon(symbol(Symbol::Warning))
            .tone(Tone::Warning)
            .into(),
        Entry::Separator,
        Entry::Heading("Open Links In".into()),
        browser("primary/firefox", "Firefox", app("firefox"), '1')
            .alternate(Modifier::Alt, "Start Firefox")
            .into(),
        browser("primary/chrome:work", "Chrome, Work", app("chrome"), '2')
            .badge(Some(Badge::Initials("W".into())))
            .alternate(Modifier::Alt, "Start Chrome, Work")
            .into(),
        browser("primary/prompt", "Ask Every Time", symbol(Symbol::Ask), '3').into(),
        Entry::Separator,
        Entry::Heading("Safari until 14:30, 25 minutes left".into()),
        Command::new("while/more", "30 More Minutes").into(),
        Command::new("while/end", "End Now").into(),
        Entry::Separator,
        Entry::Submenu(Submenu {
            label: "Mode: Work".into(),
            icon: None,
            enabled: true,
            entries: vec![
                Command::new("mode/default", "Default")
                    .checked(false)
                    .into(),
                Command::new("mode/work", "Work").checked(true).into(),
                Entry::Separator,
                Entry::Heading("By schedule until 17:30, then Default".into()),
            ],
        }),
        Entry::Separator,
        Command::new("open-copied", "Open Copied Link")
            .shortcut(command('v'))
            .into(),
        Command::new("history", "History").into(),
        Command::new("settings", "Settings…")
            .shortcut(command(','))
            .into(),
        Entry::Submenu(Submenu {
            label: "More".into(),
            icon: None,
            enabled: true,
            entries: vec![
                Command::new("log", "Log").into(),
                Command::new("feedback", "Send Feedback…").into(),
                Command::new("updates", "Check for Updates…").into(),
            ],
        }),
        Entry::Separator,
        Command::new("quit", "Quit Viareto")
            .shortcut(command('q'))
            .into(),
    ];
    Tray {
        icon: Icon::Viareto("tray-fork".into()),
        is_marked: false,
        label: "Viareto".into(),
        visible: true,
        entries,
    }
}

fn picker() -> Picker {
    let entry = |key: &str, name: &str, label: &str, icon: &str, digit: char| {
        let command = |part: &str, label: &str| Command::new(Key::from(key).part(part), label);
        PickerEntry {
            key: key.into(),
            name: name.into(),
            detail: None,
            label: label.into(),
            icon: app(icon),
            badge: None,
            digit: Some(digit),
            letter: None,
            menu: vec![
                command("new-window", "Open in New Window")
                    .icon(symbol(Symbol::NewWindow))
                    .into(),
                command("private", "Open in Private Window")
                    .icon(symbol(Symbol::PrivateWindow))
                    .into(),
                Entry::Separator,
                command("rule", "Always Open links.example Here").into(),
            ],
        }
    };
    let mut firefox = entry("firefox", "Firefox", "Firefox", "firefox", '1');
    firefox.letter = Some('f');
    let mut work = entry("chrome:work", "Work", "Chrome, profile Work", "chrome", '2');
    work.detail = Some("Chrome".into());
    work.badge = Some(Badge::Picture(Icon::File("/profiles/work.png".into())));
    let link = "https://links.example/page?id=1";
    Picker {
        label: "Open the link in".into(),
        link: Some(link.into()),
        sign: None,
        edit: None,
        waiting: None,
        note: None,
        quiet: None,
        layout: Layout::Row,
        filter: Some(Filter {
            key: "filter".into(),
            label: "Find a browser".into(),
            text: String::new(),
            stays: false,
            all: 2,
            found: None,
        }),
        entries: vec![firefox, work],
        focus: Some("firefox".into()),
        icon_size: Size::Medium,
        show_names: true,
        always: Some(Always {
            check: Check {
                key: "always".into(),
                label: "Always use my choice for links.example".into(),
                on: Some(false),
            },
            detail: None,
        }),
        held: vec![
            Held {
                modifier: Modifier::Command,
                label: "Opens in the background".into(),
            },
            Held {
                modifier: Modifier::Shift,
                label: "Also creates a rule for links.example".into(),
            },
        ],
        actions: vec![
            PickerAction {
                button: Button::new("edit-link", "Edit Link")
                    .icon(symbol(Symbol::Edit))
                    .look(ButtonLook::Icon)
                    .shortcut(command('l')),
                before: true,
                share: None,
            },
            PickerAction {
                button: Button::new("code", "Show as QR Code")
                    .icon(symbol(Symbol::QrCode))
                    .look(ButtonLook::Icon)
                    .shortcut(Shortcut::new(
                        &[Modifier::Command, Modifier::Shift],
                        KeyName::Character('c'),
                    )),
                before: true,
                share: None,
            },
            PickerAction {
                button: Button::new("copy", "Copy Link")
                    .icon(symbol(Symbol::Copy))
                    .look(ButtonLook::Icon)
                    .shortcut(command('c')),
                before: false,
                share: None,
            },
            PickerAction {
                button: Button::new("share", "Share Link")
                    .icon(symbol(Symbol::Share))
                    .look(ButtonLook::Icon),
                before: false,
                share: Some(vec![link.into()]),
            },
        ],
        code: None,
    }
}

/// The picker after a press of the button for the code.
pub fn with_code(turn: u32) -> Picker {
    const ROWS: [&str; 25] = [
        "#######.#...#.#...#######",
        "#.....#...#.##..#.#.....#",
        "#.###.#..#...####.#.###.#",
        "#.###.#..##.##..#.#.###.#",
        "#.###.#..##.....#.#.###.#",
        "#.....#...##....#.#.....#",
        "#######.#.#.#.#.#.#######",
        "........#.#.###..........",
        "##.##.#..####.#...#.....#",
        ".###.#...###.###...#####.",
        "....#.#.#.##...###..##..#",
        "#...##...##.......#######",
        "..#...#..#.....##.##....#",
        "###.##..##.######...#..#.",
        "#####.#.#.#..#####..#####",
        "#.#.#..###.....#...#.##.#",
        "#...###.#.#####.#####.##.",
        "........#....#..#...#.##.",
        "#######..#.#....#.#.#...#",
        "#.....#..#.#.#..#...#..#.",
        "#.###.#.###.#.#######..#.",
        "#.###.#.#.##...#.##....##",
        "#.###.#....#..##.#..#####",
        "#.....#.#.###..#.#.##.###",
        "#######.##.##...#....#..#",
    ];
    let mut picker = picker();
    picker.code = Some(Code {
        turn,
        beside: "code".into(),
        side: ROWS.len(),
        dark: ROWS.concat().chars().map(|sign| sign == '#').collect(),
        text: "https://links.example/page?id=1".into(),
    });
    picker
}

/// The picker while the user changes a link that is not encrypted.
pub fn editing(problem: Option<&str>) -> Picker {
    let mut picker = picker();
    let link = "http://links.example/page?id=2";
    picker.link = Some(link.into());
    picker.sign = Some(Sign {
        symbol: Symbol::Warning,
        text: "Not encrypted".into(),
    });
    picker.edit = Some(Edit {
        key: "link".into(),
        label: "Link".into(),
        text: match problem {
            Some(_) => "links example".into(),
            None => link.into(),
        },
        problem: problem.map(str::to_owned),
        apply: None,
        cancel: "edit-link".into(),
    });
    picker
}

/// The Mac field with an explicit way to apply or cancel an edit.
pub fn editing_with_buttons(problem: Option<&str>) -> Picker {
    let mut picker = editing(problem);
    let edit = picker.edit.as_mut().expect("the sample has a field");
    let apply = Button::new("apply-link", "Apply Changes").enabled(problem.is_none());
    let cancel = Button::new("cancel-edit", "Cancel Changes").shortcut(command('l'));
    picker
        .actions
        .retain(|action| action.button.key != edit.cancel);
    edit.apply = Some(apply.key.clone());
    edit.cancel = cancel.key.clone();
    let buttons = [apply, cancel].map(|button| PickerAction {
        button,
        before: true,
        share: None,
    });
    picker.actions.splice(..0, buttons);
    picker
}

/// The picker as a list, for somebody with many profiles.
pub fn list() -> Picker {
    let mut picker = picker();
    let [firefox, work] = [&picker.entries[0], &picker.entries[1]].map(Clone::clone);
    let profile = |at: usize, name: &str| {
        let key = format!("chrome:{at}");
        PickerEntry {
            key: key.as_str().into(),
            name: name.into(),
            label: format!("Chrome, profile {name}"),
            badge: None,
            digit: None,
            menu: vec![Command::new(Key::from(key.as_str()).part("rule"), "Always").into()],
            ..work.clone()
        }
    };
    let names = [
        "Accounting",
        "Client: Northwind Traders",
        "Client: Tailspin Toys",
        "Conference",
        "Demo",
        "Family",
        "Home",
        "Marketing",
        "On Call",
        "Research",
        "School",
        "Shopping",
        "Staging",
        "Support",
        "Travel",
        "Volunteers",
    ];
    let more = names.iter().enumerate().map(|(at, name)| profile(at, name));
    picker.entries = [firefox.clone(), work.clone()]
        .into_iter()
        .chain(more)
        .collect();
    let shopping = picker.entries.iter_mut().find(|it| it.name == "Shopping");
    if let Some(shopping) = shopping {
        // A container of Firefox.
        shopping.label = "Firefox, container Shopping".into();
        shopping.detail = Some("Firefox".into());
        shopping.icon = firefox.icon;
        shopping.badge = Some(Badge::Colored("S".into(), [0xff, 0x4b, 0xda]));
    }
    for (at, entry) in picker.entries.iter_mut().enumerate().take(9) {
        entry.digit = char::from_digit(at as u32 + 1, 10);
    }
    picker.layout = Layout::List;
    picker.filter = picker.filter.map(|filter| Filter {
        stays: true,
        all: picker.entries.len(),
        ..filter
    });
    picker.always = picker.always.map(|always| Always {
        detail: Some("A rule opens it in Firefox".into()),
        ..always
    });
    picker
}

/// The same after the user has typed a part of a name.
pub fn filtered() -> Picker {
    let mut picker = list();
    picker.entries.retain(|entry| entry.name.contains("Client"));
    for (at, entry) in picker.entries.iter_mut().enumerate() {
        entry.digit = char::from_digit(at as u32 + 1, 10);
    }
    picker.focus = Some(picker.entries[0].key.clone());
    picker.filter = picker.filter.map(|filter| Filter {
        text: "cli".into(),
        found: Some("2 of 18 found".into()),
        ..filter
    });
    picker
}

/// The picker with links that came while nobody was there.
pub fn waiting() -> Picker {
    let links = [
        (
            "https://links.example/page?id=1",
            "Chat Example, 09:41",
            true,
        ),
        (
            "https://builds.example/projects/viareto/runs/1204/summary?from=mail",
            "Terminal, 10:02, 3 times",
            true,
        ),
        ("https://news.example/today", "Mail Example, 10:17", false),
        (
            "https://meet.example/abc-defg-hij",
            "Calendar Example, 10:25",
            true,
        ),
    ];
    let link = |(at, (link, detail, on)): (usize, (&str, &str, bool))| WaitingLink {
        check: Check {
            key: Key::from("waiting").part(&at.to_string()),
            label: link.into(),
            on: Some(on),
        },
        detail: detail.into(),
    };
    Picker {
        label: "Choose a browser for 3 links".into(),
        link: None,
        waiting: Some(Waiting {
            all: Check {
                key: "waiting".into(),
                label: "4 links are waiting".into(),
                on: None,
            },
            links: links.into_iter().enumerate().map(link).collect(),
            buttons: vec![
                Button::new("each", "Choose for Each…"),
                Button::new("discard", "Discard 3 Links")
                    .shortcut(Shortcut::new(&[Modifier::Command], KeyName::Backspace)),
            ],
        }),
        note: Some((Tone::Secondary, "Opens 3 of 4 links".into())),
        always: None,
        ..picker()
    }
}

/// The window where each waiting link gets its own destination.
fn each() -> Form {
    let options = || {
        let mut later = Choice::new("later", "Later");
        later.group = None;
        vec![
            later,
            Choice::new("firefox", "Firefox").icon(app("firefox")),
            Choice::new("chrome:work", "Chrome, Work").icon(app("chrome")),
            Choice::new("discard", "Discard").icon(symbol(Symbol::Remove)),
        ]
    };
    let row = |key: &str, label: &str, help: &str, chosen: &str| {
        let control = Control::Choice {
            options: options(),
            chosen: Some(chosen.into()),
        };
        Row::new(key, label, control).verbatim().help(help)
    };
    let mixed = Choice::new("mixed", "Different Destinations").enabled(false);
    let all = Control::Choice {
        options: std::iter::once(mixed).chain(options()).collect(),
        chosen: Some("mixed".into()),
    };
    Form {
        title: "Waiting Links".into(),
        page: "waiting".into(),
        pages: vec![Page::new(
            "waiting",
            "Waiting Links",
            vec![
                Section::new(vec![Row::new("all", "All links", all)]),
                Section::new(vec![
                    row(
                        "link/1",
                        "links.example/page?id=1",
                        "Chat Example, 09:41",
                        "firefox",
                    ),
                    row(
                        "link/2",
                        "builds.example/projects/viareto/runs/1204",
                        "Terminal, 10:02, 3 times",
                        "chrome:work",
                    ),
                    row(
                        "link/3",
                        "news.example/today",
                        "Mail Example, 10:17",
                        "later",
                    ),
                ]),
            ],
        )],
        search: None,
        buttons: vec![
            Button::new("cancel", "Cancel").role(ButtonRole::Cancel),
            Button::new("open", "Open 2 Links").role(ButtonRole::Default),
        ],
        reveal: None,
    }
}

/// A store offer in General and the two free-mode notices.
/// The regular settings sample is shared with the unrestricted Linux app.
pub fn free_mode() -> Content {
    let notice = |page: &str, title: &str, key: &str, text: &str| {
        let row = Row::new(
            key,
            "Free mode",
            Control::Note {
                text: text.into(),
                tone: Tone::Plain,
                spoken: None,
                buttons: Vec::new(),
            },
        );
        Page::new(page, title, vec![Section::new(vec![row])])
    };
    Content::Form(Form {
        title: "Settings".into(),
        page: "browsers".into(),
        pages: vec![
            Page::new(
                "general",
                "General",
                vec![Section::new(vec![Row::new(
                    "trial",
                    "Try All Features Free for 14 Days",
                    Control::Note {
                        text: "After 14 days you can still choose two browsers or profiles. Your rules stay saved but stop running. A one-time purchase of $1.00 keeps all features. There’s no automatic charge.".into(),
                        tone: Tone::Plain,
                        spoken: None,
                        buttons: vec![Button::new("start-trial", "Start Free Trial")],
                    },
                )])],
            ),
            notice(
                "browsers",
                "Browsers",
                "store-choices",
                "You can choose Firefox or Chrome. The first two checked browsers or profiles are active. Move an entry up to use it.",
            ),
            notice(
                "rules",
                "Rules",
                "license",
                "A one-time purchase lets you use custom rules and choose more than two browsers or profiles. Any rules you created stay saved in free mode.",
            ),
        ],
        search: None,
        buttons: Vec::new(),
        reveal: None,
    })
}

/// The direct download starts the trial locally and accepts a key by email.
pub fn direct_offer() -> Content {
    let Content::Form(mut form) = free_mode() else {
        unreachable!()
    };
    form.page = "general".into();
    form.pages[0].sections = vec![Section::new(vec![
        Row::new(
            "trial",
            "Free Trial",
            Control::Note {
                text: "Try all features without a card or account. After 14 days you can still choose two browsers or profiles. Your rules stay saved but stop running. You won’t be charged.".into(),
                tone: Tone::Plain,
                spoken: None,
                buttons: vec![Button::new("start-trial", "Start 14-Day Free Trial")],
            },
        ),
        Row::new(
            "purchase",
            "Full Version",
            Control::Note {
                text: "One payment unlocks all features. You’ll see the price on the website. Already bought Viareto? Copy the license key from your email and paste it here.".into(),
                tone: Tone::Plain,
                spoken: None,
                buttons: vec![
                    Button::new("buy", "Buy Online…"),
                    Button::new("activate-license", "Paste License Key"),
                ],
            },
        ),
    ])];
    form.pages[0].sections.push(updates());
    Content::Form(form)
}

fn settings() -> Form {
    Form {
        title: "Settings".into(),
        page: "general".into(),
        pages: vec![
            general().icon(symbol(Symbol::Settings)),
            browsers().icon(symbol(Symbol::Browser)),
            picker_page().icon(symbol(Symbol::Ask)),
            links().icon(symbol(Symbol::Link)),
            apps().icon(symbol(Symbol::App)),
            rules().icon(symbol(Symbol::Rule)),
            modes().icon(symbol(Symbol::Mode)),
            shortcuts().icon(symbol(Symbol::Keyboard)),
            diagnostics().icon(symbol(Symbol::Diagnostics)),
            advanced().icon(symbol(Symbol::Advanced)),
        ],
        search: Some(Search::new("Find a setting", "No setting has these words")),
        buttons: Vec::new(),
        reveal: None,
    }
}

fn general() -> Page {
    let styles = [
        ("fork", "Fork"),
        ("arrow", "Arrow"),
        ("browser", "Icon of the primary browser"),
    ];
    Page::new(
        "general",
        "General",
        vec![
            Section::new(vec![Row::new(
                "not-default",
                "Viareto is not the default browser",
                Control::Note {
                    spoken: Some("Warning".into()),
                    tone: Tone::Warning,
                    text: "Links do not reach it until you change that.".into(),
                    buttons: vec![Button::new("become-default", "Make Default…")],
                },
            )]),
            Section::new(vec![
                choice(
                    "language",
                    "Language",
                    options(&[
                        ("system", "System Default"),
                        ("en", "English"),
                        ("ru", "Русский"),
                    ]),
                    "system",
                ),
                switch("start-at-login", "Start at login", true).words("autostart, boot"),
                switch("tray-visible", "Show the icon in the menu bar", true)
                    .help("Start Viareto again to see the icon for a few seconds."),
                choice("tray-style", "Icon", options(&styles), "fork"),
            ]),
            updates(),
        ],
    )
}

/// In the editions that no store updates.
fn updates() -> Section {
    let check = Button::new("check-for-updates", "Check Now…");
    Section::new(vec![
        switch("updates", "Check for updates automatically", false).help(
            "Once a day Viareto asks viareto.com whether there is a new version. The request contains no links, settings or identifier. Nothing is installed without your confirmation.",
        ),
        Row::new(
            "version",
            "Viareto 1.0.0",
            Control::Note {
                text: "Last check: Today, 10:02".into(),
                tone: Tone::Plain,
                spoken: None,
                buttons: vec![check],
            },
        ),
    ])
    .title("Updates")
}

/// The rows below a choice that names several browsers.
fn running_browser(key: &str) -> [Row; 3] {
    let own = |part: &str| format!("{key}/{part}");
    let line = |of: &str, name: &str, icon: &str| {
        let mut item = Item::new(own(&format!("among/{of}")).as_str(), name);
        item.icon = Some(app(icon));
        item
    };
    let mut work = line("chrome:work", "Chrome, Work", "chrome");
    work.badge = Some(Badge::Initials("W".into()));
    let mut gone = line("vivaldi", "Vivaldi", "vivaldi");
    gone.problem = Some("It is not on this computer, so it is left out.".into());
    let among = Items {
        items: vec![work, line("firefox", "Firefox", "firefox"), gone],
        selected: Vec::new(),
        empty: "Every shown browser counts, until you add one.".into(),
        remove: Some("Remove".into()),
        reorder: Some(Reorder {
            row_buttons: false,
            up: "Move Up".into(),
            down: "Move Down".into(),
        }),
        buttons: Vec::new(),
    };
    [
        Row::new(
            own("among").as_str(),
            "Alternative browsers",
            Control::Items(among),
        )
        .help("The first one that has a window gets the link."),
        choice(
            &own("add"),
            "Add a browser",
            options(&[("nothing", "Choose…"), ("safari", "Safari")]),
            "nothing",
        ),
        choice(
            &own("otherwise"),
            "Otherwise",
            options(&[("default", "The primary browser"), ("firefox", "Firefox")]),
            "default",
        )
        .help("Opens the link when none of them has a window."),
    ]
}

fn browsers() -> Page {
    let mut alternatives = destinations();
    alternatives.extend([
        Choice::new("running", "The running browser").icon(symbol(Symbol::Browser)),
        Choice::new("last-used", "The browser used last").icon(symbol(Symbol::History)),
        Choice::new("shortlist", "Ask with a short list").icon(symbol(Symbol::Ask)),
    ]);
    let [among, add, otherwise] = running_browser("alternative");
    let mut firefox = Item::new("shown/firefox", "Firefox");
    firefox.icon = Some(app("firefox"));
    firefox.rows = vec![
        switch("shown/firefox/on", "Show Firefox", true),
        text(
            "shown/firefox/letter",
            "Letter for Firefox",
            "f",
            "",
            TextKind::Letter,
        ),
    ];
    let mut work = Item::new("shown/chrome:work", "Work");
    work.detail = Some("Chrome".into());
    work.icon = Some(app("chrome"));
    work.badge = Some(Badge::Initials("W".into()));
    work.problem = Some("The letter F already belongs to Firefox.".into());
    work.rows = vec![
        switch("shown/chrome:work/on", "Show Chrome, Work", true),
        text(
            "shown/chrome:work/letter",
            "Letter for Chrome, Work",
            "f",
            "",
            TextKind::Letter,
        ),
    ];
    let keys = [("fn", "Fn"), ("shift", "Shift"), ("alt", "Option")];
    Page::new(
        "browsers",
        "Browsers",
        vec![
            Section::new(vec![
                choice("primary", "Primary browser", destinations(), "firefox")
                    .help("Opens every link that no rule handles."),
                choice(
                    "alternative",
                    "Alternative browser",
                    alternatives,
                    "running",
                )
                .help("Opens the link while the key below is held."),
                among,
                add,
                otherwise,
                choice(
                    "alternative-key",
                    "Key for the alternative",
                    options(&keys),
                    "fn",
                )
                .help("Many apps give Shift and Option a meaning of their own in a click."),
            ]),
            Section::new(vec![Row::new(
                "shown",
                "Shown browsers",
                Control::Items(Items {
                    items: vec![firefox, work],
                    selected: vec!["shown/firefox".into()],
                    empty: "No browser was found.".into(),
                    remove: None,
                    reorder: Some(Reorder {
                        row_buttons: true,
                        up: "Move Up".into(),
                        down: "Move Down".into(),
                    }),
                    buttons: vec![Button::new("arguments", "Launch Arguments…")],
                }),
            )])
            .title("In the picker and the menu")
            .note("Drag a browser to change the order."),
            Section::new(vec![Row::new(
                "profiles-refused",
                "Browser profile access",
                Control::Note {
                    spoken: Some("Warning".into()),
                    tone: Tone::Warning,
                    text: "Profile access is off for Firefox and Chrome.".into(),
                    buttons: vec![Button::new("open-permissions", "Open Settings…")],
                },
            )]),
        ],
    )
}

fn picker_page() -> Page {
    let sizes = [("small", "Small"), ("medium", "Medium"), ("large", "Large")];
    Page::new(
        "picker",
        "Picker",
        vec![Section::new(vec![
            choice("icon-size", "Icon size", options(&sizes), "medium"),
            switch("names", "Show names", true),
            switch("link", "Show the link", true),
            switch("badges", "Mark profiles with their picture", true),
            switch("running-only", "Only browsers that are running", false),
            switch(
                "skip-when-locked",
                "Do not ask while the screen is locked",
                true,
            )
            .help("The link opens in the first browser of the list."),
        ])],
    )
}

/// A row that the user cannot change.
fn managed(mut row: Row) -> Row {
    row.manage("Managed by Example Corp.");
    row
}

fn links() -> Page {
    let host = |key: &str, label: &str| Item::new(key, label);
    Page::new(
        "links",
        "Links",
        vec![
            Section::new(vec![
                switch("unwrap", "Take links out of redirect pages", true),
                switch("open-protected", "Open protected links as they came", false),
                switch("expand", "Follow shortened links", true)
                    .help("Asks the shortening service. Without it, rules see the short link."),
                Row::new(
                    "expand-hosts",
                    "More shortening services",
                    Control::Items(Items {
                        items: vec![host("expand-hosts/0", "go.example")],
                        empty: "None".into(),
                        remove: Some("Remove".into()),
                        buttons: vec![Button::new("add-host", "Add…").icon(symbol(Symbol::Add))],
                        ..Items::default()
                    }),
                ),
                switch("clean", "Remove tracking parameters", true),
                switch("https", "Prefer HTTPS", false)
                    .help("For links that no rule handles, except local addresses."),
                managed(switch(
                    "answer-extension",
                    "Answer the browser extension",
                    true,
                )),
            ]),
            Section::new(vec![
                switch("run-script", "Change every link with a script", false),
                Row::new(
                    "script",
                    "Script",
                    Control::Buttons(vec![Button::new("edit-script", "Edit…")]),
                ),
            ])
            .title("Script"),
            Section::new(vec![
                switch("clean-copied", "Remove tracking parameters from copied links", false),
                switch(
                    "strip-mailto",
                    "Copy mail addresses without “mailto:”",
                    false,
                ),
                switch("convert-music", "Make copied music links work in every service", false)
                    .help("Links to songs and albums become links to song.link. Nothing is sent for this."),
            ])
            .title("Clipboard"),
        ],
    )
}

fn apps() -> Page {
    let targets = |own: Option<Choice>| {
        let mut targets = Vec::from_iter(own);
        targets.push(Choice::new("off", "Like any other link"));
        targets.extend(destinations());
        targets.push(Choice::new("choose-app", "Another App…").icon(symbol(Symbol::App)));
        targets
    };
    let meetings = Choice::new("own", "Meetings").icon(app("meetings"));
    let missing = Choice::new("own", "Design Example (not installed)");
    Page::new(
        "apps",
        "Apps",
        vec![
            Section::new(vec![
                choice(
                    "app/meetings",
                    "Meetings Example",
                    targets(Some(meetings)),
                    "own",
                )
                .help("The app cannot open every link. The others open in the browser."),
            ])
            .title("Installed Apps")
            .note("Links of a service open in its app. Your own rules can come first."),
            Section::new(vec![choice(
                "app/videos",
                "Videos Example",
                targets(None),
                "off",
            )])
            .title("Services Without an App"),
            Section::new(vec![choice(
                "app/design",
                "Design Example",
                targets(Some(missing)),
                "own",
            )])
            .title("Apps That Are Not Installed")
            .note("The links open like any other until the app is installed."),
        ],
    )
}

fn rules() -> Page {
    let mut wiki = Item::new("rule/wiki", "Work wiki");
    wiki.detail = Some("wiki.example → Chrome, Work".into());
    wiki.icon = Some(app("chrome"));
    wiki.rows = vec![switch("rule/wiki/on", "Use the rule Work wiki", true)];
    wiki.menu = vec![
        Command::new("rule/wiki/edit", "Edit…").into(),
        Command::new("rule/wiki/duplicate", "Duplicate").into(),
    ];
    let mut later = Item::new("rule/later", "Save for later");
    later.detail = Some("from Chat → the shortcut “Read Later”".into());
    later.rows = vec![switch(
        "rule/later/on",
        "Use the rule Save for later",
        false,
    )];
    later.problem = Some("Confirm the shortcut in the editor first.".into());
    let mut hidden = Item::new("rule/start", "Start page");
    hidden.detail = Some("start.wiki.example → Firefox".into());
    hidden.icon = Some(app("firefox"));
    hidden.rows = vec![switch("rule/start/on", "Use the rule Start page", true)];
    hidden.problem = Some("The rule “Work wiki” comes first and takes its links.".into());
    Page::new(
        "rules",
        "Rules",
        vec![Section::new(vec![
            Row::new(
            "rule-list",
            "Rules",
            Control::Items(Items {
                items: vec![wiki, later, hidden],
                selected: vec!["rule/wiki".into()],
                empty: "Links open in the primary browser. Add a rule for links that belong elsewhere.".into(),
                remove: Some("Delete".into()),
                reorder: Some(Reorder {
                    row_buttons: false,
                    up: "Move Up".into(),
                    down: "Move Down".into(),
                }),
                buttons: vec![
                    Button::new("rule-add", "Add…").icon(symbol(Symbol::Add)),
                    Button::new("rule-edit", "Edit…").icon(symbol(Symbol::Edit)),
                    Button::new("rule-duplicate", "Duplicate").icon(symbol(Symbol::Duplicate)),
                ],
            }),
        ),
            Row::new(
                "all-rules",
                "All rules",
                Control::Buttons(vec![
                    Button::new("rule-import", "Import…"),
                    Button::new("rule-export", "Export…"),
                    Button::new("rule-remove-all", "Remove All…").role(ButtonRole::Destructive),
                ]),
            ),
        ])
        .note("The first rule that matches decides.")],
    )
}

fn modes() -> Page {
    let now = [("mode/default", "Default"), ("mode/work", "Work")];
    let edit = |key: &str| vec![Command::new(Key::from(key).part("edit"), "Edit…").into()];
    let mut work = Item::new("own-mode:work", "Work");
    work.detail = Some("Chrome, Work · Monday to Friday, 09:00 to 17:30".into());
    work.icon = Some(app("chrome"));
    work.badge = Some(Badge::Initials("W".into()));
    work.menu = edit("own-mode:work");
    let mut home = Item::new("own-mode:home", "Home");
    home.detail = Some("Vivaldi".into());
    home.icon = Some(symbol(Symbol::Mode));
    home.problem = Some("Vivaldi is not installed.".into());
    home.menu = edit("own-mode:home");
    let list = Items {
        items: vec![work, home],
        selected: vec!["own-mode:work".into()],
        empty: "With modes, each has browsers of its own.".into(),
        remove: Some("Delete".into()),
        reorder: Some(Reorder {
            row_buttons: false,
            up: "Move Up".into(),
            down: "Move Down".into(),
        }),
        buttons: vec![
            Button::new("mode-add", "Add…").icon(symbol(Symbol::Add)),
            Button::new("mode-edit", "Edit…").icon(symbol(Symbol::Edit)),
        ],
    };
    Page::new(
        "modes",
        "Modes",
        vec![
            Section::new(vec![
                choice("mode", "Mode in force", options(&now), "mode/work")
                    .help("By schedule until 17:30, then Default."),
            ]),
            Section::new(vec![Row::new("mode-list", "Modes", Control::Items(list))])
                .title("Modes")
                .note("When the times of two modes overlap, the upper one counts."),
        ],
    )
}

fn shortcuts() -> Page {
    let open = Shortcut::new(&[Modifier::Control, Modifier::Alt], KeyName::Place("KeyO"));
    Page::new(
        "shortcuts",
        "Shortcuts",
        vec![Section::new(vec![
            recorder("key-menu", "Open the menu", None),
            recorder(
                "key-open-copied",
                "Open the copied link",
                Some(open.clone()),
            ),
            recorder(
                "key-open-copied-alternative",
                "Open the copied link in the alternative browser",
                Some(open),
            )
            .problem("Another shortcut of Viareto uses these keys."),
            recorder("key-next-mode", "Switch to the next mode", None),
        ])],
    )
}

fn diagnostics() -> Page {
    let row = |key: &str, label: &str, tone, text: &str, buttons| {
        let text = text.into();
        Row::new(
            key,
            label,
            Control::Note {
                spoken: match tone {
                    Tone::Success => Some("OK".into()),
                    Tone::Warning => Some("Warning".into()),
                    Tone::Error => Some("Problem".into()),
                    _ => None,
                },
                tone,
                text,
                buttons,
            },
        )
    };
    Page::new(
        "diagnostics",
        "Diagnostics",
        vec![
            Section::new(vec![
                row(
                    "summary",
                    "One problem was found",
                    Tone::Warning,
                    "This is what a link needs on its way.",
                    vec![Button::new("check-again", "Check Again")],
                ),
                row(
                    "check/profiles",
                    "Browser profiles",
                    Tone::Error,
                    "Profile access is off for Firefox and Chrome.",
                    vec![Button::new("fix/profiles", "Open Settings…")],
                ),
            ]),
            Section::new(vec![row(
                "test-link",
                "Test link",
                Tone::Plain,
                "Opens a link the way other apps do.",
                vec![Button::new("send-test-link", "Send Test Link")],
            )]),
            Section::new(vec![
                row(
                    "check/application",
                    "Running application",
                    Tone::Success,
                    "Viareto runs and takes links.",
                    Vec::new(),
                ),
                row(
                    "check/registration",
                    "Known to the system",
                    Tone::Info,
                    "The system gave no answer.",
                    Vec::new(),
                ),
            ])
            .title("Other Checks"),
        ],
    )
}

fn advanced() -> Page {
    Page::new(
        "advanced",
        "Advanced",
        vec![
            Section::new(vec![
                switch("keep-history", "Remember the last 100 links", false)
                    .help("They stay on this computer."),
                switch(
                    "extension-asks",
                    "Always ask for links from the browser extension",
                    false,
                ),
                Row::new(
                    "extension",
                    "Browser extension",
                    Control::Buttons(vec![
                        Button::new("get-extension", "Install…").look(ButtonLook::Link),
                    ]),
                )
                .help("Sends a page from inside a browser to Viareto."),
            ]),
            Section::new(vec![Row::new(
                "several-computers",
                "Settings for several computers",
                Control::Note {
                    spoken: None,
                    tone: Tone::Plain,
                    text: "Your settings and rules are in /home/me/Sync.".into(),
                    buttons: vec![Button::new("leave-folder", "Stop Using the Folder")],
                },
            )]),
            Section::new(vec![Row::new(
                "data",
                "Settings and data",
                Control::Buttons(vec![
                    Button::new("export-settings", "Export…"),
                    Button::new("import-settings", "Import…"),
                    Button::new("show-welcome", "Show Welcome Window"),
                    Button::new("delete-data", "Delete Everything…").role(ButtonRole::Destructive),
                ]),
            )]),
            Section::new(vec![
                Row::new(
                    "support",
                    "Support",
                    Control::Buttons(vec![
                        Button::new("show-report", "Show Report…"),
                        Button::new("feedback", "Send Feedback").look(ButtonLook::Link),
                        Button::new("privacy", "Privacy").look(ButtonLook::Link),
                    ]),
                )
                .help("The report has no link, no rule and no path in it."),
            ])
            .title("About"),
        ],
    )
}

fn rule_editor() -> Form {
    let kinds = [
        ("domain", "Domain"),
        ("hostname", "Exact host"),
        ("site", "Site in any country"),
        ("prefix", "Start of the link"),
        ("contains", "Text in the link"),
        ("parameter", "Parameter"),
        ("regex", "Regular expression"),
        ("keys", "Held keys"),
        ("channel", "Way it came"),
        ("window-title", "Window title"),
    ];
    let joins = [
        ("each", "One of each kind"),
        ("all", "All of them"),
        ("any", "Any of them"),
    ];
    let keys = [("none", "No key"), ("shift", "Shift"), ("alt", "Option")];
    let ways = [
        ("click", "A click in an app"),
        ("clipboard", "The clipboard"),
        ("airdrop", "AirDrop"),
    ];
    let matcher = |index: usize, kind: &str, value: &str, problem: Option<&str>| {
        let key = |name: &str| format!("matcher/{index}{name}");
        let mut item = Item::new(key("").as_str(), format!("Condition {}", index + 1));
        let mut field = text(
            &key("/value"),
            "Value",
            value,
            "example.com",
            TextKind::Line,
        );
        field.problem = problem.map(str::to_owned);
        match kind {
            "keys" => field = choice(&key("/value"), "Value", options(&keys), value),
            "channel" => field = choice(&key("/value"), "Value", options(&ways), value),
            _ => {}
        }
        item.rows = vec![choice(&key("/kind"), "Kind", options(&kinds), kind), field];
        item
    };
    let chat = {
        let mut item = Item::new("source/chat", "Chat Example");
        item.icon = Some(app("chat"));
        item
    };
    let positions = [
        ("before", "Before the desktop apps"),
        ("after", "After the desktop apps"),
    ];
    let list = |items: Vec<Item>, empty: &str, buttons: Vec<Button>| {
        Control::Items(Items {
            items,
            empty: empty.into(),
            remove: Some("Remove".into()),
            buttons,
            ..Items::default()
        })
    };
    let page = Page::new(
        "rule",
        "Rule",
        vec![
            Section::new(vec![
                text("name", "Name", "Work wiki", "Work links", TextKind::Line),
                choice(
                    "target",
                    "Open in",
                    {
                        let mut options = destinations();
                        options.push(Choice::new("app", "Reader Example").icon(app("reader")));
                        options.push(Choice::new("choose-app", "Another App…"));
                        options
                    },
                    "app",
                ),
                Row::new(
                    "web-app",
                    "Reader Example is an app made from a web page",
                    Control::Note {
                        spoken: Some("Warning".into()),
                        tone: Tone::Warning,
                        text: "It only takes links of its own site.".into(),
                        buttons: Vec::new(),
                    },
                ),
                text(
                    "target-automation",
                    "Shortcut",
                    "",
                    "Read Later",
                    TextKind::Line,
                ),
                text(
                    "automation-arguments",
                    "Arguments",
                    "--quiet\n{context}",
                    "{context}",
                    TextKind::Lines(Size::Small),
                ),
                switch("allow-automation", "Allow this rule to run it", false),
            ]),
            Section::new(vec![
                choice("join", "Needed", options(&joins), "each"),
                Row::new(
                    "matchers",
                    "Conditions",
                    list(
                        vec![
                            matcher(0, "domain", "wiki.example, docs.example", None),
                            matcher(
                            1,
                            "regex",
                            "^https://wiki",
                            Some("No link matches: links are compared without https:// and www. at the start."),
                        ),
                            matcher(2, "keys", "shift", None),
                            matcher(3, "window-title", "Team Acme", None),
                        ],
                        "Add a condition, or an app below.",
                        vec![Button::new("matcher-add", "Add Condition").icon(symbol(Symbol::Add))],
                    ),
                ),
                Row::new(
                    "hidden",
                    "“Documents” comes first",
                    Control::Note {
                        spoken: Some("Warning".into()),
                        tone: Tone::Warning,
                        text: "It matches the same links, so this rule does not get them.".into(),
                        buttons: vec![Button::new("move-above", "Move Above It")],
                    },
                ),
            ])
            .title("Conditions")
            .note(
                "At least one condition of each kind in the rule must match. The address and \
                 its parameters count as separate kinds.",
            ),
            Section::new(vec![
                Row::new(
                    "sources",
                    "Apps",
                    list(
                        vec![chat],
                        "A click in any app counts.",
                        vec![
                            Button::new("source-add", "Add App…").icon(symbol(Symbol::Add)),
                            Button::new("source-identity", "Add by Identity…"),
                        ],
                    ),
                ),
                Row::new(
                    "source-unsure",
                    "Terminals are not always recognized",
                    Control::Note {
                        spoken: None,
                        tone: Tone::Info,
                        text: "The system reports another app for them.".into(),
                        buttons: Vec::new(),
                    },
                ),
            ])
            .title("Clicked In"),
            Section::new(vec![Row::new(
                "exceptions",
                "Exceptions",
                list(
                    vec![matcher(4, "channel", "airdrop", None)],
                    "There are no exceptions.",
                    vec![
                        Button::new("exception-add", "Add Exception").icon(symbol(Symbol::Add)),
                        Button::new("exception-app", "Add App…"),
                    ],
                ),
            )])
            .title("Exceptions")
            .note("A link that matches an exception goes past this rule."),
            Section::new(vec![
                switch("in-mode/default", "Default", false),
                switch("in-mode/work", "Work", true).enabled(false),
            ])
            .title("Modes")
            .note("The rule applies only in the modes that are on."),
            Section::new(vec![
                switch("background", "Open in the background", false),
                switch("new-window", "Open in a new window", false),
                switch("app-window", "Open as an app window", true),
                text(
                    "launch-arguments",
                    "Launch arguments",
                    "--mute-audio\n--lang=cs",
                    "--start-maximized",
                    TextKind::Lines(Size::Small),
                ),
                switch("allow-arguments", "Allow these arguments", false),
                choice("position", "Order", options(&positions), "after"),
                switch("rule-script-on", "Change the link with a script", false),
                Row::new(
                    "rule-script",
                    "Script",
                    Control::Buttons(vec![Button::new("rule-script-edit", "Edit…")]),
                )
                .enabled(false),
            ])
            .title("Options"),
            Section::new(vec![
                text(
                    "sample",
                    "Try a link",
                    "https://wiki.example/start",
                    "https://example.com/",
                    TextKind::Line,
                ),
                choice("sample-keys", "Held keys", options(&keys), "shift"),
                text(
                    "sample-title",
                    "Window title",
                    "Team Acme",
                    "Team Acme",
                    TextKind::Line,
                ),
                Row::new(
                    "sample-result",
                    "Result",
                    Control::Value {
                        text: "The rule matches by the domain wiki.example.".into(),
                        tone: Tone::Success,
                        code: false,
                    },
                ),
            ])
            .title("Test"),
        ],
    );
    editor("Edit Rule", page)
}

fn editor(title: &str, page: Page) -> Form {
    Form {
        title: title.into(),
        page: page.key.clone(),
        pages: vec![page],
        search: None,
        buttons: vec![
            Button::new("cancel", "Cancel").role(ButtonRole::Cancel),
            Button::new("save", "Save").role(ButtonRole::Default),
        ],
        reveal: None,
    }
}

fn script_editor() -> Form {
    let value = |key: &str, label: &str, text: &str, tone: Tone| {
        Row::new(
            key,
            label,
            Control::Value {
                text: text.into(),
                tone,
                code: true,
            },
        )
    };
    let page = Page::new(
        "script",
        "Script",
        vec![
            Section::new(vec![
                text(
                    "code",
                    "Script",
                    "url.host = 'mirror.example';\nconsole.log(url.href);",
                    "",
                    TextKind::Code(Size::Large),
                ),
                Row::new(
                    "help",
                    "Help",
                    Control::Buttons(vec![
                        Button::new("open-help", "What a script can do").look(ButtonLook::Link),
                    ]),
                ),
            ]),
            Section::new(vec![
                text(
                    "test-link",
                    "Test link",
                    "https://news.example/today",
                    "https://example.com/",
                    TextKind::Line,
                ),
                Row::new(
                    "test",
                    "Test",
                    Control::Buttons(vec![
                        Button::new("run", "Run")
                            .shortcut(Shortcut::new(&[Modifier::Command], KeyName::Return)),
                        Button::new("copy-result", "Copy Result"),
                        Button::new("open-result", "Open Result"),
                    ]),
                ),
                value(
                    "result",
                    "Result",
                    "https://mirror.example/today",
                    Tone::Success,
                ),
                value(
                    "console",
                    "Console",
                    "https://mirror.example/today",
                    Tone::Plain,
                ),
            ])
            .title("Test"),
        ],
    );
    editor("Edit Script", page)
}

fn columns(columns: &[(&str, &str)]) -> Vec<Column> {
    let room = |example: &str| match example {
        "" => Room::Rest,
        example => Room::For(example.into()),
    };
    columns
        .iter()
        .map(|(label, example)| Column::new(*label, room(example)))
        .collect()
}

fn history() -> Table {
    let record = |index: usize, time: &str, link: &str, browser: &str| {
        let key = Key::new(format!("opened/{index}"));
        Record {
            label: format!("{link}, opened in {browser} at {time}"),
            cells: vec![
                Cell::new(time).tone(Tone::Secondary),
                Cell::new(link),
                Cell::new("Chat Example").icon(app("chat")),
                Cell::new(browser).icon(app("firefox")),
            ],
            menu: vec![
                Entry::Submenu(Submenu {
                    label: "Open In".into(),
                    icon: None,
                    enabled: true,
                    entries: vec![Command::new(key.part("open/firefox"), "Firefox").into()],
                }),
                Command::new(key.part("copy"), "Copy Link").into(),
                Command::new(key.part("remove"), "Remove").into(),
            ],
            key,
        }
    };
    Table {
        title: "History".into(),
        key: "opened".into(),
        label: "Opened links".into(),
        tools: vec![text("search", "Search", "", "Search", TextKind::Search)],
        notes: Vec::new(),
        columns: columns(&[
            ("Time", "10:00 PM"),
            ("Link", ""),
            ("From", "Chat Example"),
            ("Opened in", "Firefox, Personal"),
        ]),
        groups: vec![Group {
            label: Some("Today".into()),
            records: vec![
                record(0, "10:02", "https://wiki.example/start", "Firefox"),
                record(1, "09:41", "https://news.example/today", "Firefox"),
            ],
        }],
        selected: vec!["opened/0".into()],
        removes: true,
        empty: "No links yet.".into(),
        follows: false,
        buttons: vec![Button::new("clear", "Clear History…").role(ButtonRole::Destructive)],
    }
}

fn log() -> Table {
    let events = [
        (
            "Received",
            "https://go.example/a?utm_source=mail",
            "from Chat Example",
            Tone::Plain,
        ),
        (
            "Mode",
            "https://go.example/a?utm_source=mail",
            "Work, by its schedule",
            Tone::Plain,
        ),
        (
            "Expanded",
            "https://wiki.example/start?utm_source=mail",
            "by go.example",
            Tone::Plain,
        ),
        (
            "Cleaned",
            "https://wiki.example/start",
            "utm_source",
            Tone::Plain,
        ),
        (
            "Script failed",
            "https://wiki.example/start",
            "x is not defined",
            Tone::Error,
        ),
        (
            "Rule matched",
            "https://wiki.example/start",
            "Work wiki",
            Tone::Plain,
        ),
        (
            "Opened",
            "https://wiki.example/start",
            "Chrome, Work",
            Tone::Success,
        ),
    ];
    let records = events
        .into_iter()
        .enumerate()
        .map(|(index, (what, link, detail, tone))| Record {
            key: Key::new(format!("event/{index}")),
            label: format!("{what}: {link}, {detail}"),
            cells: vec![
                Cell::new(what).tone(tone),
                Cell::new(link),
                Cell::new(detail),
            ],
            menu: Vec::new(),
        })
        .collect();
    let filters = [
        ("all", "Everything"),
        ("changes", "Changes"),
        ("errors", "Errors"),
    ];
    Table {
        title: "Log".into(),
        key: "events".into(),
        label: "What happened to each link".into(),
        tools: vec![
            choice("filter", "Show", options(&filters), "all"),
            text("search", "Search", "", "Search", TextKind::Search),
        ],
        notes: vec![Row::new(
            "log-note",
            "The log is only kept while this window is open",
            Control::Note {
                spoken: None,
                tone: Tone::Info,
                text: "Nothing is written to a file.".into(),
                buttons: vec![Button::new("log-note-close", "Got It")],
            },
        )],
        columns: columns(&[("Event", "Rule matched"), ("Link", ""), ("Details", "")]),
        groups: vec![Group {
            label: Some("10:02:31".into()),
            records,
        }],
        selected: Vec::new(),
        removes: false,
        empty: "Click a link in another app.".into(),
        follows: true,
        buttons: vec![
            Button::new("copy-log", "Copy as Text").icon(symbol(Symbol::Copy)),
            Button::new("clear-log", "Clear"),
        ],
    }
}

fn welcome() -> Form {
    let page = Page::new(
        "welcome",
        "Welcome",
        vec![
            Section::new(vec![Row::new(
                "default",
                "Make Viareto the default browser",
                Control::Note {
                    spoken: None,
                    tone: Tone::Info,
                    text: "Your system sends it every link then, and your rules decide where it opens.".into(),
                    buttons: vec![Button::new("become-default", "Make Default…")],
                },
            )]),
            Section::new(vec![
                switch("start-at-login", "Start at login", true),
                Row::new(
                    "inside-browsers",
                    "Links inside a browser stay there",
                    Control::Note {
                        spoken: None,
                        tone: Tone::Plain,
                        text: "Use the browser extension, or copy the link and open it from the menu.".into(),
                        buttons: vec![
                            Button::new("get-extension", "Browser Extension").look(ButtonLook::Link),
                        ],
                    },
                ),
                Row::new(
                    "default-command",
                    "Command for the terminal",
                    Control::Value {
                        text: "xdg-settings set default-web-browser com.stokaro.viareto.desktop".into(),
                        tone: Tone::Plain,
                        code: true,
                    },
                )
                .help("Only where the desktop does not let an app ask."),
            ]),
        ],
    );
    Form {
        title: "Welcome to Viareto".into(),
        page: page.key.clone(),
        pages: vec![page],
        search: None,
        buttons: vec![Button::new("done", "Done").role(ButtonRole::Default)],
        reveal: None,
    }
}
