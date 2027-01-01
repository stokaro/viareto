//! The application with its real windows and a system in memory.
//! Run it with `--all-features`.
//!
//! `windows -- pictures FOLDER` writes a picture of every page and window into
//! a folder for each topic there on macOS, beside the screen. On Linux and
//! Windows it adds the translated windows to the pictures of the shell on
//! a dedicated test desktop.

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn main() {}

#[cfg(any(all(target_os = "linux", feature = "gtk"), windows))]
#[path = "windows/translated.rs"]
mod pictures;
#[cfg(all(target_os = "linux", feature = "plasma", not(feature = "gtk")))]
#[path = "windows/plasma.rs"]
mod pictures;

#[cfg(target_os = "linux")]
fn main() {
    pictures::take();
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    pictures::take()
}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[allow(dead_code, unused_imports, reason = "the program uses more of it")]
#[path = "../src/app/mod.rs"]
mod app;
#[path = "../src/edition.rs"]
mod edition;
#[expect(
    dead_code,
    reason = "the window harness only sends the store replies it displays"
)]
#[path = "../src/shop.rs"]
mod shop;
#[allow(dead_code, reason = "no updater runs in the window harness")]
#[path = "../src/updates.rs"]
mod updates;
#[allow(dead_code, unused_imports, reason = "the program uses more of it")]
#[path = "../src/work.rs"]
mod work;

#[cfg(not(target_os = "macos"))]
const PROFILE_NOTICES: [&str; 2] = ["profiles-refused", "no-profiles"];

/// After the native layout pass, reveal both notices below the list.
#[cfg(not(target_os = "macos"))]
fn show_profiles(frame: &viareto_ui_model::Frame) -> viareto_ui_model::Frame {
    use viareto_ui_model::{Content, Reveal, Screen};
    let mut screen = Screen::new(frame.surface, frame.content.clone()).unwrap();
    let mut content = frame.content.clone();
    let Content::Form(form) = &mut content else {
        panic!("the Browsers page")
    };
    form.reveal = Some(Reveal {
        rows: PROFILE_NOTICES.into_iter().map(Into::into).collect(),
        turn: 1,
    });
    screen.update(content, None).unwrap().clone()
}

fn translated() -> [(&'static str, viareto_ui_model::Frame); 12] {
    let platform = viareto_system::host().expect("a desktop");
    let (automatic, english) = app::tests::translated_windows(platform, "en");
    let (settings, russian) = app::tests::translated_windows(platform, "ru");
    let (apps, diagnostics) = app::tests::slack_pages(platform, "en");
    let (apps_ru, diagnostics_ru) = app::tests::slack_pages(platform, "ru");
    [
        ("rule-en", english),
        ("rule-ru", russian),
        ("general-en", automatic.clone()),
        ("general-ru", settings),
        (
            "general-long",
            app::tests::layout::sample(automatic.clone(), false),
        ),
        ("general-rtl", app::tests::layout::sample(automatic, true)),
        ("profiles-en", app::tests::profile_page(platform, "en")),
        ("profiles-ru", app::tests::profile_page(platform, "ru")),
        ("slack-apps-en", apps),
        ("slack-apps-ru", apps_ru),
        ("slack-diagnostics-en", diagnostics),
        ("slack-diagnostics-ru", diagnostics_ru),
    ]
}

#[cfg(target_os = "macos")]
#[path = "windows"]
mod mac {
    mod folder;

    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::time::Duration;

    use viareto_core::event::Recorder;
    use viareto_core::feature::Platform;
    use viareto_core::import::{Setup, Tool};
    use viareto_core::memory::Memory;
    use viareto_core::ports::fake::{
        FakeCalendar, FakeFolder, FakeStore, FakeSystem, app, profile, slack,
    };
    use viareto_core::ports::{
        Availability, Calendar as _, DefaultBrowser, Record, ScriptEngine as _, Store as _,
        TitleAccess, Utc,
    };
    use viareto_core::request::Keys;
    use viareto_core::rules::{Join, Matcher, MatcherKind, Rule, SourceMatch};
    use viareto_core::settings::{Settings, Use, write};
    use viareto_core::target::{AutomationTarget, Extra, ProfilesUnknown, Target};
    use viareto_platform_macos::MacShell;
    use viareto_platform_macos::probe::{Probe, click_outside_menu, wait_for_menu};
    use viareto_script::Scripts;
    use viareto_ui_model::{
        Arrived, KeyName, Modifier, Sender, Shell as _, ShellProblem, Shortcut, Signal, Surface,
        Taken, Time,
    };

    use crate::app::{App, Effect, Message};
    use crate::work::{Desk, run};

    const SETTINGS: Surface = Surface::Settings;
    const WELCOME: Surface = Surface::Welcome;
    const EDITOR: Surface = Surface::RuleEditor;
    const SCRIPT: Surface = Surface::ScriptEditor;
    const HISTORY: Surface = Surface::History;
    const LOG: Surface = Surface::Log;
    /// The window with a destination for each link.
    const EACH: Surface = Surface::Waiting;
    // The places of the keys.
    const RETURN: u16 = 36;
    const BACKSPACE: u16 = 51;
    const ESCAPE: u16 = 53;
    const DAY: Duration = Duration::from_secs(86_400);
    const PAGES: [&str; 8] = [
        "general",
        "browsers",
        "picker",
        "links",
        "apps",
        "shortcuts",
        "diagnostics",
        "advanced",
    ];

    struct Bench {
        probe: Probe,
        signals: Rc<RefCell<VecDeque<Signal>>>,
        system: FakeSystem,
        calendar: FakeCalendar,
        app: App<FakeStore>,
        store: FakeStore,
        /// The folder for the settings of several computers.
        folder: FakeFolder,
        /// How often the application asked to become the default browser.
        claims: usize,
        /// The browsers that the links went back to.
        given: Vec<Option<PathBuf>>,
    }

    impl Bench {
        /// Starts again with these settings. The windows of the last case go
        /// first.
        fn restart(&mut self, change: impl FnOnce(&mut Settings)) {
            self.start(true, change);
        }

        fn start(&mut self, welcomed: bool, change: impl FnOnce(&mut Settings)) {
            MacShell.hide(SETTINGS);
            MacShell.hide(WELCOME);
            MacShell.hide(EDITOR);
            MacShell.hide(HISTORY);
            MacShell.hide(LOG);
            MacShell.hide(Surface::Picker);
            MacShell.hide(EACH);
            self.probe.wait(Duration::from_millis(20));
            self.signals.borrow_mut().clear();
            let mut settings = Settings::default();
            change(&mut settings);
            let content = String::from_utf8(write(&settings)).expect("settings are text");
            self.system = system();
            let store = FakeStore::with_settings(&content);
            self.store = store.clone();
            self.folder = FakeFolder::default();
            let memory = Memory {
                welcomed,
                ..Memory::default()
            };
            memory.write(&store).expect("the memory is saved");
            self.calendar = calendar();
            let calendar = Box::new(self.calendar.clone());
            self.app = App::new(store, calendar, Box::new(Utc), Platform::Macos);
            self.signals.borrow_mut().push_back(Signal::Started);
            self.go();
        }

        /// Lets the shell and the application talk until both are silent.
        fn go(&mut self) {
            loop {
                self.probe.wait(Duration::from_millis(20));
                let Some(signal) = self.signals.borrow_mut().pop_front() else {
                    return;
                };
                self.send(Message::Signal(signal, Availability::Available(Keys::NONE)));
            }
        }

        fn send(&mut self, message: Message) {
            // The answers come after everything the message brought.
            let mut outcomes = Vec::new();
            let events = Recorder::default();
            for effect in self.app.handle(message) {
                match effect {
                    Effect::Show(frame) => MacShell.show(&frame),
                    // macOS lets the application come forward by itself.
                    Effect::Pass(_) => {}
                    Effect::Hide(surface) => MacShell.hide(surface),
                    Effect::Prepare(picker) => MacShell.prepare(&picker),
                    Effect::Do(job) => {
                        let desk = Desk {
                            ports: self.system.ports(),
                            clipboard: &self.system,
                            files: &self.system,
                            registration: &self.system,
                            startup: &self.system,
                            keys: &self.system,
                            source_apps: &self.system,
                            store: &self.store,
                            folders: &self.folder,
                            surroundings: &self.system,
                            trials: &self.system,
                            page_hosts: &self.system,
                            windows_share: false,
                            platform: Platform::Macos,
                            now: self.calendar.now(),
                            zone: &Utc,
                            listener: &events,
                        };
                        outcomes.push(run(job, desk));
                    }
                    Effect::Claim => self.claims += 1,
                    Effect::GiveBack { path, .. } => self.given.push(path),
                    Effect::AskForNotices => MacShell.ask_for_notices(),
                    Effect::Notify(notice) => MacShell.notify(&notice),
                    Effect::Withdraw(notice) => MacShell.withdraw(&notice),
                    // Nothing changes behind the back of these tests.
                    Effect::Wake
                    | Effect::Gather
                    | Effect::LookLater
                    | Effect::Tick(..)
                    | Effect::Tidy(_)
                    | Effect::AskDesktop(_)
                    | Effect::AskStore(_)
                    | Effect::AskUpdater(_) => {}
                    Effect::Listen(shortcuts) => MacShell.listen(&shortcuts),
                    Effect::OpenMenu => MacShell.open_menu(),
                    Effect::Tell(message) => println!("told: {message}"),
                    // AppKit keeps the sizes itself.
                    Effect::Size(_) => {}
                    Effect::Say(surface, words) => MacShell.say(surface, &words),
                    Effect::Quit => {}
                }
            }
            let events = events.into_events();
            if !events.is_empty() {
                self.send(Message::Logged(events));
            }
            for outcome in outcomes {
                self.send(Message::Done(outcome));
            }
        }

        /// Brings a link that was clicked in this app.
        fn click(&mut self, link: &str, sender: Option<(&str, &str)>) {
            let arrived = Arrived {
                links: vec![link.to_owned()],
                sender: sender.map_or_else(Sender::default, |(id, name)| Sender::App {
                    id: id.to_owned(),
                    name: name.to_owned(),
                    is_certain: true,
                }),
                ..Arrived::default()
            };
            self.signals
                .borrow_mut()
                .push_back(Signal::Arrived(arrived));
            self.go();
        }

        fn has_line(&self, surface: Surface, wanted: &str) -> bool {
            let lines = self.probe.read(surface).1;
            lines.iter().any(|line| line == wanted)
        }

        fn open(&mut self) {
            assert!(self.probe.choose("Settings…"));
            self.go();
        }

        fn page(&mut self, page: &str) {
            assert!(self.probe.choose_pane(SETTINGS, page));
            self.go();
        }

        fn press(&mut self, key: &str) {
            assert!(self.probe.press(SETTINGS, key), "{key}");
            self.go();
        }

        fn lines(&self) -> Vec<String> {
            self.probe.read(SETTINGS).1
        }

        fn has(&self, line: &str) -> bool {
            self.lines().iter().any(|other| other == line)
        }
    }

    /// The first moment is at ten in the morning.
    fn calendar() -> FakeCalendar {
        let calendar = FakeCalendar::default();
        calendar.pass(DAY * 20 + Duration::from_secs(36_000));
        calendar
    }

    fn system() -> FakeSystem {
        let system = FakeSystem::with_browsers();
        system.script_engine(|input| Scripts.run(input));
        for browser in system.browsers.borrow_mut().iter_mut() {
            let app = match browser.name.as_str() {
                "Chrome" => "Google Chrome",
                name => name,
            };
            browser.path = format!("/Applications/{app}.app").into();
        }
        system
    }

    fn both_condition_numbers_fit(bench: &mut Bench) {
        bench.restart(|_| {});
        for (name, frame) in super::translated() {
            if frame.surface == EDITOR {
                MacShell.show(&frame);
                bench.probe.wait(Duration::from_millis(100));
                bench.probe.show_scroller(EDITOR, "matchers");
                bench.probe.wait(Duration::from_millis(100));
                assert_eq!(bench.probe.full_names(EDITOR, "matchers"), 2, "{name}");
                MacShell.hide(EDITOR);
            }
        }
    }

    fn check_marks(bench: &Bench, name: &str, rtl: bool) {
        for key in ["warn-default", "start-at-login", "full-address"] {
            let (mark, title) = bench.probe.check_edges(SETTINGS, key).expect("a check box");
            let before = if rtl { mark > title } else { mark < title };
            assert!(before, "{name} {key} mark at {mark}, title at {title}");
        }
    }

    fn the_label_and_its_control_change_sides(bench: &mut Bench) {
        bench.restart(|_| {});
        for (name, frame) in super::translated() {
            let label = match name {
                "general-long" => "App Language:",
                "general-rtl" => "اللغة:",
                _ => continue,
            };
            MacShell.show(&frame);
            bench.probe.wait(Duration::from_millis(100));
            let (left, right) = bench.probe.label_edges(SETTINGS, label).expect("a label");
            let keys = [
                "language",
                "warn-default",
                "start-at-login",
                "link-notices",
                "full-address",
            ];
            let (areas, room) = bench.probe.areas(SETTINGS, &keys);
            assert_eq!(areas.len(), keys.len());
            assert!(left >= 0.0 && right <= room[0]);
            let [x, _, width, _] = areas[0];
            let apart = if frame.is_rtl {
                x + width <= left
            } else {
                right <= x
            };
            assert!(
                apart,
                "{name} label {left}..{right}, control {x}..{}",
                x + width
            );
            check_marks(bench, name, frame.is_rtl);
            // The check boxes and the two pop-ups share the leading edge.
            for ([start, _, w, _], key) in areas.into_iter().zip(keys) {
                assert!(start >= 0.0 && start + w <= room[0], "{name} {key}");
                let gap = if frame.is_rtl {
                    start + w - x - width
                } else {
                    start - x
                };
                assert!(gap.abs() <= 1.0, "{name} {key} offset by {gap}");
            }
        }
        MacShell.hide(SETTINGS);
    }

    fn choosing_the_language_changes_the_open_window_and_the_menu(bench: &mut Bench) {
        bench.restart(|_| {});
        bench.open();
        assert!(bench.probe.select(SETTINGS, "language", "Русский"));
        bench.go();
        let (title, lines) = bench.probe.read(SETTINGS);
        assert_eq!(title, "Основные");
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("Ссылки из других приложений")),
            "{lines:#?}"
        );
        assert!(
            bench
                .probe
                .menu()
                .iter()
                .any(|line| line.contains("Настройки…"))
        );
        assert_eq!(bench.app.settings().language.as_deref(), Some("ru"));

        assert!(bench.probe.select(SETTINGS, "language", "Как в системе"));
        bench.go();
        let (title, lines) = bench.probe.read(SETTINGS);
        assert_eq!(title, "General");
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("Viareto is not the default browser,")),
            "{lines:#?}"
        );
        assert!(
            bench
                .probe
                .menu()
                .iter()
                .any(|line| line.contains("Settings…"))
        );
        assert_eq!(bench.app.settings().language, None);
    }

    fn a_click_in_the_window_changes_the_settings(bench: &mut Bench) {
        bench.restart(|_| {});
        bench.open();
        assert_eq!(bench.probe.read(SETTINGS).0, "General");
        bench.press("become-default");
        assert_eq!(bench.claims, 1);
        bench.page("links");
        bench.press("clean");
        assert!(!bench.app.settings().links.clean);
        assert!(
            bench.has("[ ] Remove tracking parameters"),
            "{:#?}",
            bench.lines()
        );
        bench.press("unwrap");
        assert!(bench.has("[ ] Use the destination for the rules only (disabled)"));

        bench.page("browsers");
        assert!(bench.probe.select(SETTINGS, "primary", "Safari"));
        bench.go();
        assert_eq!(
            bench.app.settings().primary,
            Some(Target::browser("safari"))
        );
        assert!(
            bench
                .probe
                .menu()
                .iter()
                .any(|line| line.starts_with("[x] Safari"))
        );

        // The window opens where the user left it.
        bench.probe.close(SETTINGS);
        bench.go();
        assert!(bench.lines().is_empty());
        bench.open();
        assert_eq!(bench.probe.read(SETTINGS).0, "Browsers");
    }

    fn a_mode_is_added_and_used(bench: &mut Bench) {
        bench.restart(|settings| settings.primary = Some(Target::browser("safari")));
        let in_menu = |bench: &Bench| {
            let mut menu = bench.probe.menu().into_iter();
            menu.any(|line| line.contains("Mode: "))
        };
        assert!(!in_menu(bench));
        bench.open();
        bench.page("modes");
        bench.press("mode-add");
        assert!(bench.probe.focus(SETTINGS, "mode-name"));
        bench.probe.write(SETTINGS, "Work");
        bench.go();
        assert!(bench.probe.select(SETTINGS, "mode-primary", "Firefox"));
        bench.go();
        bench.press("mode-add-period");
        let from = Time {
            hour: 9,
            minute: 45,
        };
        assert!(bench.probe.set_time(SETTINGS, "mode-period/0/from", from));
        bench.go();
        bench.press("mode-save");
        let settings = bench.app.settings();
        let mode = settings.modes.first().expect("the mode is there");
        assert_eq!(mode.name, "Work");
        assert_eq!(mode.primary, Some(Target::browser("firefox")));
        assert_eq!(mode.schedule[0].from.to_string(), "09:45");
        assert!(in_menu(bench), "{:#?}", bench.probe.menu());
    }

    fn a_browser_is_chosen_among_several(bench: &mut Bench) {
        bench.restart(|settings| settings.primary = Some(Target::browser("safari")));
        bench.open();
        bench.page("browsers");
        for (key, place) in [
            ("primary", "The running browser"),
            ("primary/add", "Chrome (Work)"),
            ("primary/add", "Firefox"),
        ] {
            assert!(bench.probe.select(SETTINGS, key, place), "{place}");
            bench.go();
        }
        let among = |bench: &Bench| match &bench.app.settings().primary {
            Some(Target::Running(several)) => {
                assert_eq!(several.otherwise, Some(Box::new(Target::browser("safari"))));
                several.among.iter().map(Target::label).collect::<Vec<_>>()
            }
            other => panic!("{other:?}"),
        };
        assert_eq!(among(bench).len(), 2);
        // The keyboard changes the order, and Delete takes a browser away.
        const LIST: &str = "primary/among";
        const UP: u16 = 126;
        assert!(bench.probe.select_line(SETTINGS, LIST, 1));
        bench.go();
        let alt = [viareto_ui_model::Modifier::Alt];
        bench.probe.key_in_list(SETTINGS, LIST, UP, &alt);
        bench.go();
        assert_eq!(among(bench)[0], "firefox");
        bench.probe.key_in_list(SETTINGS, LIST, BACKSPACE, &[]);
        bench.go();
        assert_eq!(among(bench).len(), 1);
        assert_ne!(among(bench)[0], "firefox");
        let menu = bench.probe.menu();
        assert!(
            menu.iter()
                .any(|line| line.starts_with("[x] Running Browser")),
            "{menu:#?}"
        );
    }

    fn letters_are_typed_and_refused(bench: &mut Bench) {
        bench.restart(|_| {});
        bench.open();
        bench.page("browsers");
        for (key, letter) in [("browser:firefox", "f"), ("browser:safari", "F")] {
            let field = format!("shown/{key}/letter");
            assert!(
                bench.probe.focus(SETTINGS, &field),
                "{field}: {:#?}",
                bench.lines()
            );
            bench.probe.write(SETTINGS, letter);
            bench.go();
        }
        assert!(bench.has("The letter F already belongs to Firefox."));
        assert_eq!(bench.probe.written(SETTINGS).as_deref(), Some("F"));
        // The next letter takes its place, and is stored in lower case.
        bench.probe.write(SETTINGS, "S");
        bench.go();
        assert!(!bench.has("The letter F already belongs to Firefox."));
        let letters: Vec<_> = bench
            .app
            .settings()
            .browsers
            .iter()
            .filter_map(|entry| entry.letter)
            .collect();
        assert_eq!(letters, ['f', 's']);
        assert!(bench.probe.focus(SETTINGS, "shown"));
        bench.go();
        assert!(
            bench.has("Letter for Safari = \"s\""),
            "{:#?}",
            bench.lines()
        );
    }

    fn browsers_are_dragged(bench: &mut Bench) {
        bench.restart(|_| {});
        bench.open();
        bench.page("browsers");
        let edges = bench.probe.name_edges(SETTINGS, "shown");
        assert_eq!(edges.len(), 7);
        assert!(edges.iter().all(|edge| *edge == edges[0]), "{edges:?}");
        let list = bench
            .probe
            .control(SETTINGS, "shown")
            .expect("the browser list");
        let last = 6;
        assert!(bench.probe.drag(SETTINGS, "shown", last, 0));
        bench.go();
        assert_eq!(
            Some(list),
            bench.probe.control(SETTINGS, "shown"),
            "moving Safari rebuilt the table"
        );
        let lines = bench.lines();
        let at = |name: &str| lines.iter().position(|line| line == name);
        assert!(at("Safari") < at("Firefox"), "{lines:#?}");
        for key in ["primary", "alternative"] {
            assert_eq!(bench.probe.options(SETTINGS, key)[0], "browser:safari");
        }
        // The keyboard follows Safari after a drag, without a second selection.
        for _ in 0..2 {
            bench
                .probe
                .key_in_list(SETTINGS, "shown", 125, &[viareto_ui_model::Modifier::Alt]);
            bench.go();
        }
        let labels: Vec<String> = bench
            .app
            .settings()
            .browsers
            .iter()
            .map(|entry| entry.target.label())
            .collect();
        assert_eq!(labels[2], "safari", "{labels:?}");

        // The arrows follow Safari, including at the first row. No second
        // selection is necessary after the application redraws the list.
        for (button, at) in [
            ("move-up:shown/browser:safari", 1),
            ("move-up:shown/browser:safari", 0),
            ("move-up:shown/browser:safari", 0),
            ("move-down:shown/browser:safari", 1),
        ] {
            bench.press(button);
            let settings = bench.app.settings();
            assert_eq!(settings.browsers[at].target.label(), "safari");
        }
        assert!(bench.probe.drag(SETTINGS, "shown", 1, 2));
        bench.go();
        assert_eq!(bench.app.settings().browsers[2].target.label(), "safari");
    }

    fn a_sheet_adds_a_service_and_an_alert_deletes_everything(bench: &mut Bench) {
        bench.restart(|_| {});
        bench.open();
        bench.page("links");
        bench.press("add-host");
        bench.probe.focus(SETTINGS, "host");
        bench.probe.write(SETTINGS, "no host");
        bench.go();
        bench.press("add");
        assert!(bench.has("Type a host such as go.example.com, or *.example.com."));
        bench.press("cancel");
        bench.press("add-host");
        assert!(bench.has("Host = \"\""), "{:#?}", bench.lines());
        bench.probe.focus(SETTINGS, "host");
        bench.probe.write(SETTINGS, "go.example.com");
        bench.go();
        bench.press("add");
        assert_eq!(bench.app.settings().links.expand_hosts, ["go.example.com"]);
        assert!(bench.has("go.example.com"));

        bench.page("advanced");
        bench.press("delete-data");
        let (_, buttons) = bench.probe.alert(SETTINGS).expect("the alert is open");
        assert!(buttons.iter().all(|(_, key)| key != "\r"), "{buttons:?}");
        // Cancel, then the other one.
        assert!(bench.probe.answer(SETTINGS, 1));
        bench.go();
        assert!(!bench.app.settings().links.expand_hosts.is_empty());
        bench.press("delete-data");
        assert!(bench.probe.answer(SETTINGS, 0));
        bench.go();
        assert_eq!(bench.app.settings(), &Settings::default());
    }

    fn the_settings_go_into_a_folder(bench: &mut Bench) {
        bench.restart(|settings| settings.links.https = true);
        bench.open();
        bench.page("advanced");
        bench.press("choose-folder");
        let [_, accept, _] = bench.probe.file_panel(SETTINGS).expect("the panel is open");
        assert_eq!(accept, "Use This Folder");
        assert!(bench.probe.chooses_folders(SETTINGS));
        assert!(bench.probe.pick(SETTINGS, None));
        bench.go();
        assert_eq!(*bench.folder.content.borrow(), None);
        bench.press("choose-folder");
        let folder = Path::new("/Users/me/Sync");
        assert!(bench.probe.pick(SETTINGS, Some(folder)));
        bench.go();
        assert!(bench.folder.content.borrow().is_some());
        let lines = bench.lines();
        let is_there = |text: &str| lines.iter().any(|line| line.contains(text));
        assert!(is_there("/Users/me/Sync"), "{lines:#?}");
        bench.press("leave-folder");
        assert!(bench.has("(Choose a Folder…)"), "{:#?}", bench.lines());
        assert!(bench.app.settings().links.https);
        // Now the folder has settings, and Return takes them.
        bench.press("choose-folder");
        assert!(bench.probe.pick(SETTINGS, Some(folder)));
        bench.go();
        let (title, buttons) = bench.probe.alert(SETTINGS).expect("the question is open");
        assert_eq!(title, "Use the settings that are in this folder?");
        assert_eq!(buttons[0], ("Use Them".to_owned(), "\r".to_owned()));
        assert!(bench.probe.answer(SETTINGS, 0));
        bench.go();
        assert!(bench.app.settings().links.https);
    }

    fn a_managed_setting_is_off_and_says_who_manages_it(bench: &mut Bench) {
        bench.restart(|_| {});
        bench.open();
        bench.page("links");
        assert!(
            bench.has("[x] Remove tracking parameters"),
            "{:#?}",
            bench.lines()
        );
        let policies =
            br#"{"Organization": "Example Corp", "Settings": {"links": {"clean": true}}}"#;
        let store = bench.store.clone();
        store
            .replace(Record::Managed, policies)
            .expect("the policies are there");
        bench.send(Message::SettingsChanged);
        bench.go();
        assert!(
            bench.has("[x] Remove tracking parameters (disabled)"),
            "{:#?}",
            bench.lines()
        );
        assert!(bench.has("Managed by Example Corp."));
        store.remove(Record::Managed).expect("the policies go");
        bench.send(Message::SettingsChanged);
        bench.go();
        assert!(bench.has("[x] Remove tracking parameters"));
    }

    fn the_first_start_leads_to_the_default_browser(bench: &mut Bench) {
        bench.start(false, |_| {});
        let lines = |bench: &Bench| bench.probe.read(WELCOME).1;
        let has = |bench: &Bench, line: &str| lines(bench).iter().any(|other| other == line);
        assert_eq!(bench.probe.read(WELCOME).0, "Welcome to Viareto");
        assert!(has(bench, "Viareto is not the default browser"));

        let claims = bench.claims;
        assert!(bench.probe.press(WELCOME, "become-default"));
        bench.go();
        assert_eq!(bench.claims, claims + 1);
        let refused = Signal::Claimed(Err(ShellProblem::System("The user said no.".to_owned())));
        bench.signals.borrow_mut().push_back(refused);
        bench.go();
        assert!(has(bench, "The user said no."), "{:#?}", lines(bench));
        *bench.system.default_browser.borrow_mut() = Availability::Available(DefaultBrowser {
            http: Some("viareto".into()),
            https: Some("viareto".into()),
        });
        bench
            .signals
            .borrow_mut()
            .push_back(Signal::Claimed(Ok(())));
        bench.go();
        assert!(has(bench, "Viareto is the default browser"));

        assert!(bench.probe.select(WELCOME, "primary", "Safari"));
        bench.go();
        assert_eq!(
            bench.app.settings().primary,
            Some(Target::browser("safari"))
        );
        assert!(bench.probe.press(WELCOME, "done"));
        bench.go();
        assert!(lines(bench).is_empty());
    }

    fn a_loss_is_told_and_the_links_go_back(bench: &mut Bench) {
        let holds = |app: &str| {
            Availability::Available(DefaultBrowser {
                http: Some(app.into()),
                https: Some(app.into()),
            })
        };
        let turn = |bench: &mut Bench, app: &str| {
            *bench.system.default_browser.borrow_mut() = holds(app);
            bench.send(Message::RoleChanged);
            bench.go();
        };
        bench.restart(|_| {});
        turn(bench, "viareto");
        assert!(bench.probe.notices().is_empty());

        turn(bench, "safari");
        let notices = bench.probe.notices();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].title, "Viareto is no longer the default browser");
        // The notice goes when its reason does.
        turn(bench, "viareto");
        assert!(bench.probe.notices().is_empty());

        turn(bench, "safari");
        let notice = "default-browser";
        assert!(!bench.probe.press_notice(notice, Some("no-such-button")));
        let claims = bench.claims;
        assert!(bench.probe.press_notice(notice, Some("become-default")));
        bench.go();
        assert_eq!(bench.claims, claims + 1);
        assert!(!bench.probe.press_notice(notice, None));

        turn(bench, "viareto");
        turn(bench, "safari");
        assert!(bench.probe.press_notice(notice, None));
        bench.go();
        let (title, lines) = bench.probe.read(SETTINGS);
        assert_eq!(title, "General");
        let has = |line: &str| lines.iter().any(|other| other == line);
        assert!(has("Viareto is not the default browser"), "{lines:#?}");

        turn(bench, "viareto");
        bench.page("advanced");
        bench.press("give-back");
        assert!(bench.probe.answer(SETTINGS, 0));
        bench.go();
        let path = bench.given.pop().expect("the links go").expect("a browser");
        assert!(path.ends_with("Safari.app"), "{path:?}");
        turn(bench, "safari");
        assert!(bench.probe.notices().is_empty());
        bench
            .signals
            .borrow_mut()
            .push_back(Signal::Claimed(Ok(())));
        bench.go();
    }

    fn a_rule_is_written_and_changed_with_the_keyboard(bench: &mut Bench) {
        bench.restart(|_| {});
        add_apps(&bench.system);
        bench.open();
        bench.page("rules");
        bench.press("rule-add");
        let type_into = |bench: &mut Bench, key: &str, typed: &str| {
            assert!(bench.probe.focus(EDITOR, key), "{key}");
            bench.probe.write(EDITOR, typed);
            bench.go();
        };
        let press = |bench: &mut Bench, key: &str| {
            assert!(bench.probe.press(EDITOR, key), "{key}");
            bench.go();
        };
        let has = |bench: &Bench, line: &str| {
            bench.probe.read(EDITOR).1.iter().any(|other| other == line)
        };
        press(bench, "save");
        assert!(has(bench, "Type a name."));
        type_into(bench, "name", "Wiki");
        // Safari cannot be asked for a new window.
        assert!(has(bench, "[ ] Open in a new window"));
        assert!(bench.probe.select(EDITOR, "target", "Safari"));
        bench.go();
        let lines = bench.probe.read(EDITOR).1;
        assert!(lines.contains(&"[ ] Open in the background".to_owned()));
        assert!(!lines.iter().any(|line| line.contains("new window")));
        assert!(
            bench
                .probe
                .select(EDITOR, "matcher/0/kind", "Regular expression")
        );
        bench.go();
        // The field keeps the text and the focus while the problem comes and
        // goes below it.
        type_into(bench, "matcher/0/value", "(wiki");
        assert!(has(bench, "Unclosed group."));
        bench.probe.write(EDITOR, r")\.example");
        bench.go();
        assert!(!has(bench, "Unclosed group."));
        type_into(bench, "sample", "wiki.example/start");
        assert!(has(
            bench,
            r"The rule matches by the expression (wiki)\.example."
        ));

        // Another app comes from the panel of the system.
        assert!(bench.probe.select(EDITOR, "target", "Another App…"));
        bench.go();
        let [message, accept, _] = bench.probe.file_panel(EDITOR).expect("the panel is open");
        assert_eq!(accept, "Choose");
        assert_eq!(message, "Choose the app that opens the links.");
        assert!(bench.probe.pick(EDITOR, None));
        bench.go();
        assert!(has(bench, "Open in = Safari"));
        assert!(bench.probe.select(EDITOR, "target", "Another App…"));
        bench.go();
        let facetime = Path::new("/System/Applications/FaceTime.app");
        assert!(bench.probe.pick(EDITOR, Some(facetime)));
        bench.go();
        assert!(has(bench, "Open in = FaceTime"));
        press(bench, "save");
        assert!(bench.probe.read(EDITOR).1.is_empty());
        assert_eq!(bench.app.settings().rules[0].name, "Wiki");
        assert!(
            bench.has(r"(wiki)\.example → FaceTime"),
            "{:#?}",
            bench.lines()
        );

        // Return opens the selected rule again.
        assert!(bench.probe.key_in_list(SETTINGS, "rule-list", 36, &[]));
        bench.go();
        assert_eq!(bench.probe.read(EDITOR).0, "Edit Rule");
        type_into(bench, "name", "Work wiki");
        bench.probe.close(EDITOR);
        bench.go();
        let (question, _) = bench
            .probe
            .alert(EDITOR)
            .expect("the changes would be lost");
        assert!(question.contains("Work wiki"), "{question}");
        assert!(bench.probe.answer(EDITOR, 0));
        bench.go();
        assert!(bench.probe.read(EDITOR).1.is_empty());
        assert_eq!(bench.app.settings().rules[0].name, "Work wiki");
    }

    fn a_rule_that_does_not_work_is_put_right(bench: &mut Bench) {
        bench.restart(|settings| settings.rules = rules());
        add_apps(&bench.system);
        bench.open();
        bench.page("rules");
        bench.press("rule-add");
        write_doubtful_rule(bench);
        let has = |bench: &Bench, text: &str| {
            let lines = bench.probe.read(EDITOR).1;
            lines.iter().any(|line| line.contains(text))
        };
        assert!(has(bench, "No link matches: links are compared without"));
        assert!(bench.probe.press(EDITOR, "save"));
        bench.go();
        let (title, _) = bench.probe.alert(EDITOR).expect("the rule never matches");
        assert!(title.contains("This rule will never match"), "{title}");
        assert_eq!(bench.app.settings().rules.len(), 4);
        // Cancel is the last one, and the window stays.
        assert!(bench.probe.answer(EDITOR, 2));
        bench.go();
        assert_eq!(bench.probe.read(EDITOR).0, "New Rule");

        assert!(bench.probe.select(EDITOR, "matcher/0/kind", "Domain"));
        bench.go();
        assert!(bench.probe.focus(EDITOR, "matcher/0/value"));
        bench.probe.write(EDITOR, "meet.example");
        bench.go();
        assert!(has(bench, "“Meetings” comes first"));
        assert!(bench.probe.press(EDITOR, "move-above"));
        bench.go();
        assert!(!has(bench, "comes first"));
        assert!(has(bench, "This rule goes above “Meetings”"));
        assert!(bench.probe.press(EDITOR, "save"));
        bench.go();
        assert!(bench.probe.read(EDITOR).1.is_empty());
        let names = bench.app.settings().rules.iter();
        let names: Vec<&str> = names.map(|rule| rule.name.as_str()).collect();
        assert_eq!(names[..3], ["Work wiki", "Code", "Meetings"]);
    }

    /// An expression with the scheme in it, which links are compared without.
    fn write_doubtful_rule(bench: &mut Bench) {
        assert!(bench.probe.focus(EDITOR, "name"));
        bench.probe.write(EDITOR, "Code");
        bench.go();
        let kind = "Regular expression";
        assert!(bench.probe.select(EDITOR, "matcher/0/kind", kind));
        bench.go();
        assert!(bench.probe.focus(EDITOR, "matcher/0/value"));
        bench.probe.write(EDITOR, r"^https://code\.example/");
        bench.go();
    }

    fn a_long_rule_stays_on_the_screen(bench: &mut Bench) {
        let hosts: Vec<Matcher> = (0..12)
            .map(|index| Matcher::new(MatcherKind::Prefix, &[&format!("{index}.example/")]))
            .collect();
        bench.restart(|settings| {
            let mut rule = Rule::new("long", "Long", Target::Prompt);
            rule.matchers = hosts;
            rule.sources = (0..9)
                .map(|index| SourceMatch {
                    app: format!("org.example.App{index}").as_str().into(),
                    label: Some(format!("App {index}")),
                    extra: Default::default(),
                })
                .collect();
            settings.rules = vec![rule];
        });
        bench
            .system
            .apps
            .borrow_mut()
            .push(viareto_core::ports::App {
                is_web_app: true,
                ..app("mail.page", "Mail")
            });
        bench.open();
        bench.page("rules");
        assert!(bench.probe.select_line(SETTINGS, "rule-list", 0));
        bench.go();
        bench.press("rule-edit");
        let (save, [_, height]) = bench.probe.areas(EDITOR, &["save"]);
        assert!(height <= bench.probe.room(), "{height}");
        assert!(save[0][1] > 0.0 && save[0][1] < 60.0, "{save:?}");
        // The page starts at its top and stays where the user has scrolled
        // it, also when a row is added.
        assert!(bench.probe.scroll(EDITOR, 0.0).abs() < 1.0);
        let place = bench.probe.scroll(EDITOR, 40.0);
        assert!(bench.probe.select(EDITOR, "target", "Another App…"));
        bench.go();
        assert!(
            bench
                .probe
                .pick(EDITOR, Some(Path::new("/Applications/Mail.app")))
        );
        bench.go();
        let lines = bench.probe.read(EDITOR).1;
        assert!(
            lines
                .iter()
                .any(|line| line.contains("made from a web page"))
        );
        let now = bench.probe.scroll(EDITOR, 0.0);
        assert!((now - place).abs() < 1.0, "{place} {now}");
        assert!(bench.probe.press(EDITOR, "cancel"));
        bench.go();
    }

    fn a_service_opens_where_the_user_wants(bench: &mut Bench) {
        bench.restart(|_| {});
        add_services(&bench.system);
        bench.open();
        bench.page("apps");
        let (_, [_, height]) = bench.probe.areas(SETTINGS, &["app/apple-music"]);
        assert!(height <= bench.probe.room().min(700.0), "{height}");
        let has = |bench: &Bench, wanted: &str| {
            let lines = bench.lines();
            assert!(lines.iter().any(|line| line == wanted), "{lines:#?}");
        };
        has(bench, "Apple Music = Music");
        has(bench, "Google Meet = Like any other link");
        has(bench, "Figma = Figma (not installed)");
        has(bench, "Slack = Slack");
        has(
            bench,
            "Signed in to Northwind Traders, Tailspin Toys. Links of other workspaces open in \
             the browser.",
        );

        let place = bench.probe.scroll(SETTINGS, 200.0);
        assert!(place > 0.0, "{place}");
        assert!(
            bench
                .probe
                .select(SETTINGS, "app/google-meet", "Chrome (Work)")
        );
        bench.go();
        let work = Use::Target(Target::profile("chrome", "Profile 1"));
        assert_eq!(bench.app.settings().apps.get("google-meet"), Some(&work));
        has(bench, "Google Meet = Chrome (Work)");
        // The page stays where the user has scrolled it.
        let now = bench.probe.scroll(SETTINGS, 0.0);
        assert!((now - place).abs() < 1.0, "{place} {now}");

        // Closing the panel leaves the choice as it was.
        assert!(
            bench
                .probe
                .select(SETTINGS, "app/google-meet", "Another App…")
        );
        bench.go();
        assert!(bench.probe.pick(SETTINGS, None));
        bench.go();
        assert_eq!(bench.app.settings().apps.get("google-meet"), Some(&work));
        has(bench, "Google Meet = Chrome (Work)");
    }

    /// Presses Control, Option and the key with this number.
    fn record(bench: &mut Bench, key: &str, code: u16) {
        bench.press(key);
        for is_down in [true, false] {
            let held = [Modifier::Control, Modifier::Alt];
            bench
                .probe
                .key_in_app(SETTINGS, code, &held, is_down, false);
        }
        bench.go();
    }

    fn a_shortcut_is_recorded_and_removed(bench: &mut Bench) {
        const M: u16 = 46;
        const O: u16 = 31;
        let keys = Shortcut::new(&[Modifier::Control, Modifier::Alt], KeyName::Place("KeyM"));
        bench.restart(|_| {});
        bench.open();
        bench.page("shortcuts");
        assert!(bench.has("(Open the menu: Record Shortcut)"));
        record(bench, "key-menu", M);
        assert!(bench.has("(Open the menu: ⌃⌥M)"), "{:#?}", bench.lines());
        let stored = &bench.app.settings().shortcuts;
        assert_eq!(stored.menu.map(|keys| keys.place.name()), Some("KeyM"));
        assert!(bench.probe.press_hot_key(&keys));

        // The refused keys are there with the reason, and the old ones work.
        let other = Shortcut::new(&keys.modifiers, KeyName::Place("KeyO"));
        let taken = vec![(other, Taken::BySystem)];
        bench.probe.pretend_hot_keys(Some(taken));
        record(bench, "key-menu", O);
        assert!(bench.has("(Open the menu: ⌃⌥O)"));
        let lines = bench.lines();
        assert!(
            lines
                .iter()
                .any(|line| line.contains("macOS has a command")),
            "{lines:#?}"
        );
        assert!(bench.probe.press_hot_key(&keys));
        bench.probe.pretend_hot_keys(Some(Vec::new()));

        bench.press("remove:key-menu");
        assert!(bench.has("(Open the menu: Record Shortcut)"));
        assert!(!bench.probe.press_hot_key(&keys));
        assert!(bench.app.settings().shortcuts.menu.is_none());
    }

    fn a_script_is_typed_and_tried(bench: &mut Bench) {
        bench.restart(|settings| settings.primary = Some(Target::browser("safari")));
        bench.open();
        bench.page("links");
        bench.press("edit-script");
        let (title, _) = bench.probe.read(SCRIPT);
        assert_eq!(title, "Script for Every Link");
        assert!(bench.probe.focus(SCRIPT, "code"));
        // The system must not make the quotes curly or the dashes long.
        let code = "// It's \"quoted\" -- once\nconsole.log('from', $.url.host)\n\
                    $.url.hostname = 'b.example'";
        bench.probe.write(SCRIPT, code);
        bench.go();
        assert_eq!(bench.probe.written(SCRIPT).as_deref(), Some(code));

        assert!(
            bench
                .probe
                .shortcut(SCRIPT, RETURN, "\r", &[Modifier::Command])
        );
        bench.go();
        let lines = bench.probe.read(SCRIPT).1;
        let has = |wanted: &str| lines.iter().any(|line| line == wanted);
        assert!(has("https://b.example/page?id=1"), "{lines:#?}");
        assert!(has("from example.com"), "{lines:#?}");
        // The text and the cursor are where they were.
        assert_eq!(bench.probe.written(SCRIPT).as_deref(), Some(code));
        let (_, [_, height]) = bench.probe.areas(SCRIPT, &["code"]);
        assert!(height <= bench.probe.room(), "{height}");

        assert!(bench.probe.press(SCRIPT, "save"));
        bench.go();
        assert_eq!(bench.app.settings().links.script, code);
        assert!(bench.app.settings().links.run_script);
        let lines = bench.lines();
        let on = "[x] Change every link with a script";
        assert!(lines.iter().any(|line| line.contains(on)), "{lines:#?}");
    }

    /// The system must not change them, also not when the field loses the
    /// keyboard to the button.
    fn arguments_stay_as_they_are_typed(bench: &mut Bench) {
        bench.restart(|settings| settings.primary = Some(Target::browser("safari")));
        bench.open();
        bench.page("browsers");
        assert!(bench.probe.select_line(SETTINGS, "shown", 0));
        bench.go();
        bench.press("arguments");
        assert!(bench.probe.focus(SETTINGS, "launch-arguments"));
        for line in ["--start-maximized\n", "--name='a' \"b\"\n", "-- ..."] {
            bench.probe.write(SETTINGS, line);
            bench.go();
        }
        // The system looks at the text a moment later.
        bench.probe.work(Duration::from_secs(1));
        bench.press("save-arguments");
        let browsers = &bench.app.settings().browsers;
        let launch = browsers.iter().map(|shown| &shown.launch);
        let mut launch = launch.filter(|launch| !launch.is_empty());
        assert_eq!(
            launch.next().expect("the first press saves").allowed(),
            ["--start-maximized", "--name='a' \"b\"", "-- ..."]
        );
    }

    /// The screen can be too low for the whole window.
    fn the_answer_of_a_script_comes_into_view(bench: &mut Bench) {
        bench.restart(|settings| settings.primary = Some(Target::browser("safari")));
        bench.open();
        bench.page("links");
        bench.press("edit-script");
        bench.probe.squeeze(SCRIPT, 320.0);
        assert!(bench.probe.focus(SCRIPT, "code"));
        bench.probe.write(SCRIPT, "console.log('one')");
        bench.go();
        let sees = |bench: &Bench, key: &str| bench.probe.is_in_view(SCRIPT, key);
        assert!(!sees(bench, "result") && !sees(bench, "console"));

        let run = |bench: &mut Bench| {
            let held = [Modifier::Command];
            assert!(bench.probe.shortcut(SCRIPT, RETURN, "\r", &held));
            bench.go();
        };
        run(bench);
        assert!(sees(bench, "result") && sees(bench, "console"));
        assert_eq!(bench.probe.focused(SCRIPT).as_deref(), Some("code"));

        // The same answer again is still an answer.
        assert!(bench.probe.scroll(SCRIPT, 1.0) < 2.0);
        assert!(!sees(bench, "result"));
        run(bench);
        assert!(sees(bench, "result") && sees(bench, "console"));
    }

    /// Three links of two days.
    fn fill_history(bench: &mut Bench) {
        bench.click(
            "https://news.example/2026/09/a-long-story-about-the-river",
            Some(("com.apple.mail", "Mail")),
        );
        bench.calendar.pass(DAY);
        bench.click("https://wiki.example/start", None);
        bench.calendar.pass(Duration::from_secs(780));
        bench.click(
            "https://docs.example/plan?id=7&utm_source=mail",
            Some(("com.apple.mail", "Mail")),
        );
    }

    fn links_open_again_from_the_history(bench: &mut Bench) {
        bench.restart(|settings| {
            settings.primary = Some(Target::browser("safari"));
            settings.history.keep = true;
        });
        add_apps(&bench.system);
        fill_history(bench);
        assert!(bench.probe.choose("History"));
        bench.go();
        let (title, lines) = bench.probe.read(HISTORY);
        assert_eq!(title, "History");
        let docs = "10:13 | https://docs.example/plan?id=7 | Mail | Safari";
        for line in ["Today", docs, "Yesterday"] {
            assert!(
                lines.iter().any(|other| other == line),
                "{line}: {lines:#?}"
            );
        }
        assert!(
            lines.contains(&"(Open Again) (disabled)".to_owned()),
            "{lines:#?}"
        );

        // The names of the days are lines that nobody can select.
        assert_eq!(bench.probe.select_all(HISTORY, "opened"), 3);
        bench.go();
        assert!(bench.has_line(HISTORY, "(Open Again)"));
        bench.probe.select_line(HISTORY, "opened", 1);
        bench.go();
        assert!(bench.probe.focus(HISTORY, "opened"));
        assert!(bench.probe.copy(HISTORY));
        bench.go();
        let copied = bench.system.clipboard.borrow().clone();
        assert_eq!(copied.as_deref(), Some("https://docs.example/plan?id=7"));

        // Return and a double click open the link again.
        let before = bench.system.launched.borrow().len();
        assert!(bench.probe.key_in_list(HISTORY, "opened", RETURN, &[]));
        bench.go();
        assert!(bench.probe.open_line(HISTORY, "opened", 1));
        bench.go();
        // The name of a day opens nothing.
        assert!(bench.probe.open_line(HISTORY, "opened", 0));
        bench.go();
        assert_eq!(bench.system.launched.borrow().len(), before + 2);

        let menu = bench.probe.line_menu(HISTORY, "opened", 1, None);
        assert_eq!(
            menu,
            [
                "Open Again",
                "Open In",
                "Copy Link",
                "---",
                "Remove from History"
            ]
        );
        assert!(bench.probe.line_menu(HISTORY, "opened", 0, None).is_empty());

        // The selection stays with its line when another one comes on top.
        let count = bench.probe.select_all(HISTORY, "opened");
        bench.go();
        bench.probe.select_line(HISTORY, "opened", 1);
        bench.go();
        assert!(bench.probe.key_in_list(HISTORY, "opened", BACKSPACE, &[]));
        bench.go();
        assert_eq!(bench.probe.select_all(HISTORY, "opened"), count - 1);
        bench.go();

        assert!(bench.probe.focus(HISTORY, "search"));
        bench.probe.write(HISTORY, "river");
        bench.go();
        assert_eq!(bench.probe.written(HISTORY).as_deref(), Some("river"));
        assert!(!bench.has_line(HISTORY, "Today"));
        assert!(bench.has_line(HISTORY, "Yesterday"));

        assert!(bench.probe.press(HISTORY, "clear"));
        bench.go();
        let (question, _) = bench.probe.alert(HISTORY).expect("it asks");
        assert!(question.contains("all"), "{question}");
        assert!(bench.probe.answer(HISTORY, 0));
        bench.go();
        assert!(bench.has_line(HISTORY, "No links yet."));
        bench.probe.close(HISTORY);
        bench.go();
        assert_eq!(bench.probe.read(HISTORY).0, "");
    }

    fn the_log_follows_its_end(bench: &mut Bench) {
        bench.restart(|settings| settings.primary = Some(Target::browser("safari")));
        assert!(bench.probe.choose("Log"));
        bench.go();
        assert!(bench.has_line(
            LOG,
            "Click a link in another app to see what happens to it."
        ));
        // The note goes, and the list stays the same.
        assert!(bench.probe.press(LOG, "got-it"));
        bench.go();
        assert!(
            !bench.has_line(LOG, "(OK)"),
            "{:#?}",
            bench.probe.read(LOG).1
        );
        bench.click("https://a.example/0?utm_source=mail", None);
        assert!(
            bench.has_line(LOG, "Opened | https://a.example/0 | Safari"),
            "{:#?}",
            bench.probe.read(LOG).1
        );
        for number in 1..15 {
            bench.click(&format!("https://a.example/{number}"), None);
        }
        let [first, after, end] = bench.probe.in_view(LOG, "events", None);
        assert!(first > 0 && after >= end, "{first}..{after} of {end}");

        // The user reads something further up, and the lines stay there.
        let [first, ..] = bench.probe.in_view(LOG, "events", Some(3));
        bench.click("https://a.example/late", None);
        assert_eq!(bench.probe.in_view(LOG, "events", None)[0], first);

        assert!(bench.probe.select(LOG, "filter", "Opened links"));
        bench.go();
        let lines = bench.probe.read(LOG).1;
        assert!(
            !lines.iter().any(|line| line.starts_with("Received")),
            "{lines:#?}"
        );
        assert!(bench.probe.press(LOG, "copy-log"));
        bench.go();
        let copied = bench.system.clipboard.borrow().clone().unwrap();
        assert_eq!(copied.lines().count(), 16, "{copied}");
        bench.probe.resize(LOG, 600.0, 300.0);
        bench.go();
        let (_, [width, height]) = bench.probe.areas(LOG, &[]);
        assert_eq!([width, height], [600.0, 300.0]);
        assert!(bench.probe.press(LOG, "clear-log"));
        bench.go();
        let (_, size) = bench.probe.areas(LOG, &[]);
        assert_eq!(size, [600.0, 300.0]);
    }

    fn rules_go_into_a_file_and_back(bench: &mut Bench) {
        bench.restart(|settings| settings.rules = rules());
        add_apps(&bench.system);
        bench.open();
        bench.page("rules");
        bench.press("rule-export");
        let [_, accept, name] = bench.probe.file_panel(SETTINGS).expect("the panel is open");
        assert_eq!(
            (accept.as_str(), name.as_str()),
            ("Export", "Rules.viareto-rules")
        );
        let file = Path::new("/Users/me/Rules.viareto-rules");
        assert!(bench.probe.pick(SETTINGS, Some(file)));
        bench.go();
        bench.press("rule-remove-all");
        assert!(bench.probe.answer(SETTINGS, 0));
        bench.go();
        assert_eq!(bench.app.settings().rules, []);
        bench.press("rule-import");
        assert!(bench.probe.pick(SETTINGS, Some(file)));
        bench.go();
        assert!(bench.has("Work wiki"), "{:#?}", bench.lines());
        bench.press("import-add");
        assert_eq!(bench.app.settings().rules.len(), 4);
    }

    /// What programs opened while nobody was there.
    fn links_come(bench: &mut Bench) {
        let agent = Some(("org.example.terminal", "Terminal"));
        let chat = Some(("org.example.chat", "Chat"));
        for (minutes, link, sender) in [
            (0, "https://github.com/stokaro/viareto/pull/184", agent),
            (4, "https://docs.example.com/handbook/onboarding", chat),
            (7, "https://github.com/stokaro/viareto/actions", agent),
            (2, "https://status.example.com/", agent),
            (9, "https://status.example.com/", agent),
            (6, "https://meet.example.com/abc-defg-hij", chat),
        ] {
            bench.calendar.pass(Duration::from_secs(minutes * 60));
            bench.click(link, sender);
        }
    }

    fn the_link_buttons_leave_the_browser_choice_open(bench: &mut Bench) {
        bench.restart(|settings| settings.primary = Some(Target::Prompt));
        bench
            .signals
            .borrow_mut()
            .push_back(Signal::Arrived(Arrived {
                links: vec!["https://one.example/page".into()],
                clicked: true,
                ..Arrived::default()
            }));
        bench.go();
        for (button, before) in [
            ("apply-link", "https://one.example/page"),
            ("cancel-edit", "https://one.example/page1"),
        ] {
            assert!(bench.probe.click_action("edit-link"));
            bench.go();
            assert_eq!(bench.probe.link().as_deref(), Some(before));
            bench.probe.key(18, "1", &[], false);
            bench.go();
            assert_eq!(bench.probe.link(), Some(format!("{before}1")));
            bench.probe.point_at(button);
            assert!(bench.probe.highlighted_action(button));
            assert!(bench.probe.click_action(button));
            bench.go();
            assert!(bench.probe.is_open());
            assert!(bench.system.opened().is_empty());
            assert!(!bench.probe.click_action(button));
            assert_eq!(
                bench.probe.marked(),
                None,
                "editing did not choose a browser"
            );
        }
        for shortcut in [false, true] {
            bench.system.clipboard.borrow_mut().take();
            if shortcut {
                assert!(bench.probe.key_before_menu(8, "c", &[Modifier::Command]));
            } else {
                assert!(bench.probe.click_action("copy"));
            }
            bench.go();
            assert_eq!(
                bench.system.clipboard.borrow().as_deref(),
                Some("https://one.example/page1")
            );
            assert!(bench.probe.is_open());
            assert!(bench.system.opened().is_empty());
        }
        assert!(bench.probe.click("Firefox"));
        bench.go();
        assert_eq!(
            bench.system.opened(),
            [(
                "Firefox".to_owned(),
                vec!["https://one.example/page1".to_owned()]
            )]
        );
        assert!(!bench.probe.is_open());
    }

    fn escape_cancels_but_leaving_keeps_the_link(bench: &mut Bench) {
        bench.restart(|settings| settings.primary = Some(Target::Prompt));
        for leave in [false, true] {
            bench
                .signals
                .borrow_mut()
                .push_back(Signal::Arrived(Arrived {
                    links: vec!["https://example.com/escape".into()],
                    clicked: true,
                    ..Arrived::default()
                }));
            bench.go();
            assert!(bench.probe.is_open());
            if leave {
                bench.probe.resign_picker();
                bench.go();
                assert!(!bench.probe.is_open());
                assert!(bench.probe.choose("Show 1 Waiting Link…"));
                bench.go();
                assert!(bench.probe.is_open());
            }
            bench.probe.key(ESCAPE, "\u{1b}", &[], false);
            bench.go();
            assert!(!bench.probe.is_open());
            assert!(bench.system.opened().is_empty());
            assert!(!bench.probe.choose("Show 1 Waiting Link…"));
        }
    }

    fn waiting_links_go_to_different_browsers(bench: &mut Bench) {
        bench.restart(|settings| settings.primary = Some(Target::Prompt));
        links_come(bench);
        let checks = bench.probe.checks();
        assert_eq!(checks.len(), 6);
        assert_eq!(checks[0], ("5 links are waiting".to_owned(), Some(true)));
        assert_eq!(bench.probe.details()[3], "Terminal, 10:22, 2 times");
        // Escape loses none of them.
        bench.probe.key(ESCAPE, "\u{1b}", &[], false);
        bench.go();
        assert!(!bench.probe.is_open());
        assert!(bench.probe.choose("Show 5 Waiting Links…"));
        bench.go();
        assert!(bench.probe.is_open());

        // A part opens at once, and the picker asks about the rest.
        for link in [
            "https://docs.example.com/handbook/onboarding",
            "https://meet.example.com/abc-defg-hij",
            "https://status.example.com/",
        ] {
            assert!(bench.probe.click_link(link), "{link}");
            bench.go();
        }
        assert_eq!(bench.probe.checks()[0].1, None);
        assert_eq!(bench.probe.line().0, "Opens 2 of 5 links");
        assert!(bench.probe.click("Firefox"));
        bench.go();
        assert_eq!(bench.probe.checks()[0].0, "3 links are waiting");

        // Each of them gets a browser of its own.
        assert!(bench.probe.click_link("Choose for Each…"));
        bench.go();
        assert!(!bench.probe.is_open());
        assert!(bench.probe.select(EACH, "all", "Safari"));
        bench.go();
        assert!(bench.probe.select(EACH, "link/4", "Later"));
        bench.go();
        assert!(bench.probe.select(EACH, "link/5", "Firefox"));
        bench.go();
        assert!(bench.probe.press(EACH, "open"));
        bench.go();
        let opened = bench.system.opened();
        let places: Vec<(&str, usize)> = opened
            .iter()
            .map(|(place, links)| (place.as_str(), links.len()))
            .collect();
        assert_eq!(places, [("Firefox", 2), ("Safari", 1), ("Firefox", 1)]);
        assert!(bench.probe.choose("Show 1 Waiting Link…"));
        bench.go();
        assert!(bench.probe.is_open() && bench.probe.checks().is_empty());
        bench.probe.key(ESCAPE, "\u{1b}", &[], false);
        bench.go();
    }

    fn pictures_of_waiting_links(bench: &mut Bench, folder: &Path) {
        bench.restart(|settings| settings.primary = Some(Target::Prompt));
        links_come(bench);
        bench
            .probe
            .click_link("https://meet.example.com/abc-defg-hij");
        bench.go();
        for (look, dark) in [("light", false), ("dark", true)] {
            let file = folder.join(format!("macos-list-{look}.png"));
            bench
                .probe
                .picture(&file, dark)
                .expect("the picture is written");
            println!("{}", file.display());
        }
        bench.probe.click_link("Choose for Each…");
        bench.go();
        for (link, place) in [(1, "Firefox"), (2, "Chrome (Work)"), (3, "Firefox")] {
            let key = format!("link/{link}");
            assert!(bench.probe.select(EACH, &key, place), "{place}");
            bench.go();
        }
        shoot(bench, EACH, folder, "each");
        bench.probe.press(EACH, "cancel");
        bench.go();
    }

    const MIRRORED_LINK: &str = "https://mirror.example/start";
    const REFERENCE_ERROR: &str = "The script failed: ReferenceError: missing is not defined (line 6). \
                           The link stays as it was.";

    /// The editor keeps an earlier answer while the user changes the code.
    /// Read the current result and the console from the native controls.
    fn script_answer(bench: &Bench, expected: &str) -> Result<(), Vec<String>> {
        let (_, lines) = bench.probe.read(SCRIPT);
        let has = |wanted: &str| lines.iter().any(|line| line == wanted);
        if has("Result:")
            && has(expected)
            && has("moved /start")
            && bench.probe.is_in_view(SCRIPT, "result")
            && bench.probe.is_in_view(SCRIPT, "console")
        {
            Ok(())
        } else {
            Err(lines)
        }
    }

    fn script_examples(bench: &mut Bench, save: impl Fn(&Bench, &str)) {
        bench.page("links");
        bench.press("edit-script");
        assert!(bench.probe.focus(SCRIPT, "code"));
        let code = "// Read the wiki on the mirror.\n\
                    if ($.url.hostname === 'wiki.example') {\n  \
                      $.url.hostname = 'mirror.example'\n  \
                      console.log('moved', $.url.pathname)\n\
                    }";
        bench.probe.write(SCRIPT, code);
        bench.go();
        assert!(bench.probe.focus(SCRIPT, "test-link"));
        bench.probe.write(SCRIPT, "https://wiki.example/start");
        bench.go();
        assert!(bench.probe.press(SCRIPT, "run"));
        bench.go();
        script_answer(bench, MIRRORED_LINK)
            .expect("the script changed the link and logged the path");
        save(bench, "result");

        assert!(bench.probe.focus(SCRIPT, "code"));
        bench.probe.write(SCRIPT, "\nmissing()");
        bench.go();
        assert!(
            script_answer(bench, MIRRORED_LINK).is_err(),
            "an earlier answer"
        );
        assert!(bench.probe.press(SCRIPT, "run"));
        bench.go();
        script_answer(bench, REFERENCE_ERROR).expect("the script failed on line six");
        save(bench, "error");
    }

    fn a_script_picture_requires_a_current_answer(bench: &mut Bench) {
        use viareto_core::ports::{ScriptError, ScriptOutput};

        bench.restart(|settings| settings.primary = Some(Target::browser("safari")));
        bench.open();
        script_examples(bench, |_, _| {});
        // A script can time out even after writing the expected console line.
        bench.system.script_engine(|_| ScriptOutput {
            link: Err(ScriptError::TimedOut),
            console: vec!["moved /start".into()],
        });
        assert!(bench.probe.press(SCRIPT, "run"));
        bench.go();
        let lines =
            script_answer(bench, REFERENCE_ERROR).expect_err("a timeout is the wrong error");
        assert!(
            lines.iter().any(|line| line.contains("ran too long")),
            "{lines:#?}"
        );
        assert!(script_answer(bench, MIRRORED_LINK).is_err());
        MacShell.hide(SCRIPT);
    }

    fn pictures(bench: &mut Bench, folder: &Path) {
        let translated = folder.join("translation");
        let sandbox = folder.join("sandbox");
        let preview = folder.join("store");
        for surface in [
            "settings",
            "rules",
            "welcome",
            "script-editor",
            "history",
            "log",
            "picker",
        ] {
            std::fs::create_dir_all(folder.join(surface)).expect("the folder is there");
        }
        pictures_of_waiting_links(bench, &folder.join("picker"));
        bench.start(false, |settings| {
            settings.primary = Some(Target::browser("safari"));
        });
        for (look, dark) in [("light", false), ("dark", true)] {
            let file = folder.join(format!("welcome/macos-{look}.png"));
            bench
                .probe
                .photograph(WELCOME, &file, dark)
                .expect("the picture is written");
            println!("{}", file.display());
        }
        bench.restart(|settings| {
            settings.primary = Some(Target::browser("safari"));
            settings.links.expand_hosts = vec!["go.example.com".to_owned()];
        });
        bench.system.browsers.borrow_mut()[0].profiles_unknown =
            Some(ProfilesUnknown::NotPermitted);
        for safari in bench.system.browsers.borrow_mut().iter_mut().skip(2) {
            safari.profiles_unknown = Some(ProfilesUnknown::MenuUnused);
        }
        let page = "System & App Protection Override";
        bench.system.titles.set(TitleAccess::Asks(page));
        add_services(&bench.system);
        bench.open();
        bench.page("browsers");
        bench.probe.focus(SETTINGS, "shown/browser:safari/letter");
        bench.probe.write(SETTINGS, "s");
        bench.go();
        bench.probe.focus(SETTINGS, "shown");
        bench.go();
        for page in PAGES {
            bench.page(page);
            if page == "shortcuts" {
                record(bench, "key-menu", 46);
                record(bench, "key-open-copied", 31);
                record(bench, "key-open-copied-alternative", 31);
            }
            shoot(bench, SETTINGS, &folder.join("settings"), page);
            // The end of a page that is longer than the window.
            for (long, name) in [("browsers", "browsers-end"), ("links", "clipboard")] {
                if page == long {
                    bench.probe.scroll(SETTINGS, 10_000.0);
                    shoot(bench, SETTINGS, &folder.join("settings"), name);
                }
            }
        }

        let policies = br#"{"Organization": "Example Corp",
            "Settings": {"links": {"open_protected": true, "expand": false}},
            "Rules": [{"name": "Intranet", "target": {"type": "browser", "browser": "firefox"},
                "matchers": [{"type": "domain", "values": ["corp.example"]}]}]}"#;
        let store = bench.store.clone();
        store
            .replace(Record::Managed, policies)
            .expect("the policies are there");
        bench.send(Message::SettingsChanged);
        bench.go();
        bench.page("links");
        shoot(bench, SETTINGS, &folder.join("settings"), "managed");
        bench.page("rules");
        shoot(bench, SETTINGS, &folder.join("settings"), "managed-rules");
        store.remove(Record::Managed).expect("the policies go");
        bench.send(Message::SettingsChanged);
        bench.go();

        bench.page("advanced");
        bench.press("show-report");
        shoot(bench, SETTINGS, &folder.join("settings"), "report");
        bench.press("cancel");

        bench.page("modes");
        bench.press("mode-add");
        bench.probe.focus(SETTINGS, "mode-name");
        bench.probe.write(SETTINGS, "Work");
        bench.go();
        bench
            .probe
            .select(SETTINGS, "mode-primary", "Chrome (Work)");
        bench.go();
        bench.press("mode-add-period");
        shoot(bench, SETTINGS, &folder.join("settings"), "mode");
        bench.press("mode-save");
        shoot(bench, SETTINGS, &folder.join("settings"), "modes");

        bench.page("browsers");
        for (key, place) in [
            ("primary", "The running browser"),
            ("primary/add", "Chrome (Work)"),
            ("primary/add", "Firefox"),
        ] {
            assert!(bench.probe.select(SETTINGS, key, place), "{place}");
            bench.go();
        }
        shoot(bench, SETTINGS, &folder.join("settings"), "running");
        assert!(bench.probe.select_line(SETTINGS, "shown", 1));
        bench.go();
        bench.press("arguments");
        assert!(bench.probe.focus(SETTINGS, "launch-arguments"));
        bench.probe.write(SETTINGS, "--start-maximized");
        bench.go();
        shoot(bench, SETTINGS, &folder.join("settings"), "arguments");
        bench.press("save-arguments");
        bench.probe.scroll(SETTINGS, 10_000.0);
        shoot(bench, SETTINGS, &folder.join("settings"), "arguments-list");

        let script_folder = folder.join("script-editor");
        script_examples(bench, |bench, name| {
            shoot(bench, SCRIPT, &script_folder, name);
        });

        // The user has allowed it, and Safari has shown its menu. The list has
        // room for the first ones only.
        let all = bench.system.browsers.borrow().clone();
        bench.system.browsers.borrow_mut().drain(..2);
        let names = [("DefaultProfile", "Personal"), ("Family", "Family")];
        let names = names.map(|(id, name)| profile(id, name));
        *bench.system.menu.borrow_mut() = (names.to_vec(), true);
        bench.system.titles.set(TitleAccess::Open);
        bench.page("browsers");
        bench.press("use-menus");
        bench.go();
        shoot(bench, SETTINGS, &folder.join("settings"), "browsers-safari");
        *bench.system.browsers.borrow_mut() = all;

        bench.restart(|settings| {
            settings.primary = Some(Target::browser("safari"));
            settings.history.keep = true;
            settings.rules = rules();
        });
        add_apps(&bench.system);
        assert!(bench.probe.choose("Log"));
        bench.go();
        fill_history(bench);
        shoot(bench, LOG, &folder.join("log"), "list");
        assert!(bench.probe.choose("History"));
        bench.go();
        bench.probe.focus(HISTORY, "opened");
        bench.probe.select_line(HISTORY, "opened", 1);
        bench.go();
        shoot(bench, HISTORY, &folder.join("history"), "list");

        bench.open();
        bench.page("rules");
        assert!(bench.probe.select_line(SETTINGS, "rule-list", 0));
        bench.go();
        let folder = folder.join("rules");
        shoot(bench, SETTINGS, &folder, "list");
        bench.press("rule-edit");
        assert!(bench.probe.focus(EDITOR, "sample"));
        bench.probe.write(EDITOR, "https://docs.example/start");
        bench.go();
        shoot(bench, EDITOR, &folder, "editor");

        let mut hidden = Rule::new("start", "Start page", Target::Prompt);
        hidden.matchers = vec![Matcher::new(MatcherKind::Domain, &["start.shop.example"])];
        let mut shop = hidden.clone();
        shop.id = "shop".to_owned();
        shop.name = "Shop".to_owned();
        shop.target = Target::browser("safari");
        shop.matchers[0].values = vec!["shop.example".to_owned()];
        bench.restart(|settings| settings.rules = vec![shop, hidden]);
        add_apps(&bench.system);
        bench.open();
        bench.page("rules");
        assert!(bench.probe.select_line(SETTINGS, "rule-list", 1));
        bench.go();
        shoot(bench, SETTINGS, &folder, "hidden-list");
        bench.press("rule-edit");
        shoot(bench, EDITOR, &folder, "hidden");
        assert!(bench.probe.press(EDITOR, "cancel"));
        bench.go();
        bench.press("rule-add");
        write_doubtful_rule(bench);
        shoot(bench, EDITOR, &folder, "never-matches");

        let mut work = Rule::new("work", "Issues of Acme", Target::browser("safari"));
        work.join = Join::All;
        work.matchers = vec![
            Matcher::new(MatcherKind::Domain, &["tracker.example"]),
            Matcher::new(MatcherKind::Contains, &["/issues/"]),
            Matcher::new(MatcherKind::Parameter, &["account=acme"]),
            Matcher::new(MatcherKind::Keys, &["none"]),
            Matcher::new(MatcherKind::WindowTitle, &["Acme"]),
        ];
        work.except.matchers = vec![Matcher::new(MatcherKind::Channel, &["clipboard"])];
        bench.restart(|settings| settings.rules = vec![work]);
        add_apps(&bench.system);
        bench.open();
        bench.page("rules");
        assert!(bench.probe.select_line(SETTINGS, "rule-list", 0));
        bench.go();
        bench.press("rule-edit");
        shoot(bench, EDITOR, &folder, "conditions");
        assert!(bench.probe.focus(EDITOR, "sample"));
        bench
            .probe
            .write(EDITOR, "https://tracker.example/issues/7?account=acme");
        bench.go();
        bench.probe.scroll(EDITOR, 10_000.0);
        shoot(bench, EDITOR, &folder, "exceptions");

        let file = Path::new("/Users/me/Rules.viareto-rules");
        bench.restart(|settings| settings.rules = rules()[2..3].to_vec());
        add_apps(&bench.system);
        let content = viareto_core::rules::file::write(&imported(), &[], Some(Platform::Windows));
        let mut files = bench.system.files.borrow_mut();
        files.insert(file.to_owned(), content);
        drop(files);
        bench.open();
        bench.page("rules");
        bench.press("rule-import");
        assert!(bench.probe.pick(SETTINGS, Some(file)));
        bench.go();
        shoot(bench, SETTINGS, &folder, "import");

        // The same for a router that is set up here.
        let file = Path::new("/Users/me/.finicky.js");
        bench.restart(|settings| {
            settings.primary = Some(Target::browser("safari"));
            settings.rules = rules()[2..3].to_vec();
        });
        let config = include_bytes!("finicky.js").to_vec();
        let mut files = bench.system.files.borrow_mut();
        files.insert(file.to_owned(), config);
        drop(files);
        let files = vec![file.to_owned()];
        let tool = Tool::Finicky;
        bench.system.setups.borrow_mut().push(Setup { tool, files });
        bench.open();
        bench.page("rules");
        shoot(bench, SETTINGS, &folder, "router");
        bench.press("import-from/finicky");
        bench.go();
        shoot(bench, SETTINGS, &folder, "import-router");

        // The rule came from a file, so nobody has allowed it yet.
        let mut later = Rule::new(
            "later",
            "Save for later",
            Target::Automation(AutomationTarget {
                run: "Read Later".to_owned(),
                arguments: Vec::new(),
                confirmed: false,
                extra: Extra::new(),
            }),
        );
        later.matchers = vec![Matcher::new(MatcherKind::Contains, &["/articles/"])];
        later.enabled = false;
        bench.restart(|settings| settings.rules = vec![later]);
        let shortcuts = ["Print an Article", "Read Later"].map(str::to_owned);
        bench
            .system
            .shortcuts
            .replace(Availability::Available(shortcuts.to_vec()));
        bench.open();
        bench.page("rules");
        assert!(bench.probe.select_line(SETTINGS, "rule-list", 0));
        bench.go();
        bench.press("rule-edit");
        shoot(bench, EDITOR, &folder, "automation");

        // This one came from a file too.
        let mut call = Rule::new("call", "Calls", Target::browser("chrome"));
        call.matchers = vec![Matcher::new(MatcherKind::Domain, &["call.example"])];
        call.app_window = true;
        call.launch.arguments = ["--mute-audio", "--lang=cs"].map(str::to_owned).to_vec();
        call.enabled = false;
        let mut closed = Rule::new("closed", "No advertising", Target::Nothing);
        closed.matchers = vec![Matcher::new(MatcherKind::Domain, &["ads.example"])];
        bench.restart(|settings| settings.rules = vec![call, closed]);
        bench.open();
        bench.page("rules");
        assert!(bench.probe.select_line(SETTINGS, "rule-list", 0));
        bench.go();
        bench.press("rule-edit");
        bench.probe.scroll(EDITOR, 10_000.0);
        shoot(bench, EDITOR, &folder, "arguments");
        assert!(bench.probe.press(EDITOR, "cancel"));
        bench.go();
        assert!(bench.probe.select_line(SETTINGS, "rule-list", 1));
        bench.go();
        bench.press("rule-edit");
        shoot(bench, EDITOR, &folder, "closed");
        std::fs::create_dir_all(&translated).expect("a folder for the translations");
        MacShell.hide(EDITOR);
        MacShell.hide(SETTINGS);
        for (name, frame) in super::translated() {
            MacShell.show(&frame);
            bench.probe.wait(Duration::from_millis(100));
            if name.starts_with("profiles-") {
                bench.probe.scroll(SETTINGS, 10_000.0);
            }
            shoot(bench, frame.surface, &translated, name);
            if matches!(name, "general-long" | "general-rtl") {
                check_marks(bench, name, frame.is_rtl);
            }
            MacShell.hide(frame.surface);
        }
        std::fs::create_dir_all(&preview).expect("a folder for the store preview");
        for tag in ["en", "ru"] {
            let direct = super::app::tests::edition::buying::download_offer(tag);
            for (name, frame) in super::app::tests::edition::frames(Platform::Macos, tag)
                .into_iter()
                .chain([("download", direct)])
            {
                MacShell.show(&frame);
                bench.probe.wait(Duration::from_millis(100));
                shoot(bench, frame.surface, &preview, &format!("{name}-{tag}"));
                MacShell.hide(frame.surface);
            }
        }
        std::fs::create_dir_all(&sandbox).expect("a folder for the sandbox pictures");
        for tag in ["en", "ru"] {
            let frame = super::app::tests::sandbox_editor(tag);
            MacShell.show(&frame);
            bench.probe.wait(Duration::from_millis(100));
            shoot(bench, EDITOR, &sandbox, &format!("rule-{tag}"));
            MacShell.hide(EDITOR);
        }
        println!("scale {}", bench.probe.scale());
    }

    /// Exercise the real status menu without sending input to the foreground
    /// app. Only the optional picture needs a dedicated desktop.
    fn try_the_menu(bench: &mut Bench, file: Option<&Path>) {
        bench.probe.appear();
        bench.restart(|settings| {
            settings.primary = Some(Target::browser("safari"));
            settings.history.keep = true;
        });
        bench.probe.work(Duration::from_secs(2));
        let file = file.map(Path::to_owned);
        let user = std::thread::spawn(move || {
            MacShell.open_menu();
            wait_for_menu(true);
            let taken = file.map(|file| {
                // Allow the appearance animation to finish for the picture.
                std::thread::sleep(Duration::from_secs(4));
                std::process::Command::new("/usr/sbin/screencapture")
                    .args(["-x", "-R", "624,0,400,450"])
                    .arg(file)
                    .status()
            });
            click_outside_menu();
            taken
        });
        while !user.is_finished() {
            bench.probe.work(Duration::from_millis(50));
        }
        if let Some(taken) = user.join().expect("the menu opened and closed") {
            assert!(taken.expect("the program is there").success());
        }
        println!("test a_click_outside_ends_native_menu_tracking ... ok");
    }

    fn shoot(bench: &Bench, surface: Surface, folder: &Path, name: &str) {
        for (look, dark) in [("light", false), ("dark", true)] {
            let file = folder.join(format!("macos-{name}-{look}.png"));
            if surface == Surface::Picker {
                bench.probe.picture(&file, dark)
            } else {
                bench.probe.photograph(surface, &file, dark)
            }
            .expect("the picture is written");
            println!("{}", file.display());
        }
    }

    /// The windows for the page in the Mac App Store.
    fn listing(bench: &Bench, tag: &str, folder: &Path) {
        std::fs::create_dir_all(folder).expect("a folder for the pictures");
        for (name, frame) in super::app::tests::listing::frames(tag) {
            MacShell.show(&frame);
            bench.probe.wait(Duration::from_millis(100));
            shoot(bench, frame.surface, folder, name);
            MacShell.hide(frame.surface);
        }
        println!("scale {}", bench.probe.scale());
    }

    /// The rules of the pictures.
    fn rules() -> Vec<Rule> {
        let rule = |name: &str, matchers: Vec<Matcher>, target: Target| {
            let mut rule = Rule::new(name, name, target);
            rule.matchers = matchers;
            rule
        };
        let mut wiki = rule(
            "Work wiki",
            vec![
                Matcher::new(MatcherKind::Domain, &["wiki.example", "docs.example"]),
                Matcher::new(MatcherKind::Prefix, &["code.example/work/"]),
            ],
            Target::profile("chrome", "Profile 1"),
        );
        wiki.sources = [
            ("com.apple.mail", "Mail"),
            ("com.apple.Terminal", "Terminal"),
        ]
        .map(|(app, name)| SourceMatch {
            app: app.into(),
            label: Some(name.to_owned()),
            extra: Default::default(),
        })
        .to_vec();
        let mut old = rule(
            "Old tickets",
            vec![Matcher::new(MatcherKind::Regex, &[r"tickets\.example/\d+"])],
            Target::browser("gone"),
        );
        old.enabled = false;
        vec![
            wiki,
            rule(
                "Meetings",
                vec![Matcher::new(MatcherKind::Domain, &["meet.example"])],
                Target::app("com.apple.FaceTime"),
            ),
            rule(
                "Shops",
                vec![Matcher::new(MatcherKind::Contains, &["/checkout/"])],
                Target::Prompt,
            ),
            old,
        ]
    }

    /// The rules of the file in the picture. One is there already, one runs
    /// something and one needs a newer version.
    fn imported() -> Vec<Rule> {
        let mut rules = rules()[..3].to_vec();
        let mut later = rules[1].clone();
        later.name = "Read later".to_owned();
        later.target = Target::Automation(AutomationTarget {
            run: "read-later.exe".to_owned(),
            arguments: Vec::new(),
            confirmed: true,
            extra: Default::default(),
        });
        rules.push(later);
        let mut newer = rules[1].clone();
        newer.name = "Weekend".to_owned();
        newer.matchers = vec![Matcher::new(
            MatcherKind::Unknown("weekday".to_owned()),
            &["6"],
        )];
        rules.push(newer);
        rules
    }

    /// Apps that every Mac has.
    fn add_apps(system: &FakeSystem) {
        for (id, name) in [
            ("com.apple.mail", "Mail"),
            ("com.apple.FaceTime", "FaceTime"),
        ] {
            let mut app = app(id, name);
            app.path = format!("/System/Applications/{name}.app").into();
            system.apps.borrow_mut().push(app);
        }
        let mut terminal = app("com.apple.Terminal", "Terminal");
        terminal.path = "/System/Applications/Utilities/Terminal.app".into();
        system.apps.borrow_mut().push(terminal);
    }

    /// Services whose apps every Mac has, and Slack with two workspaces.
    fn add_services(system: &FakeSystem) {
        let mut chat = slack(&[
            ("T01NORTH", "northwind", "Northwind Traders"),
            ("T02TAIL", "tailspin", "Tailspin Toys"),
        ]);
        chat.path = "/Applications/Slack.app".into();
        let taken = ("slack".to_owned(), chat.id.clone());
        system.schemes.borrow_mut().push(taken);
        system.apps.borrow_mut().push(chat);
        for (scheme, id, name) in [
            ("music", "com.apple.Music", "Music"),
            ("podcasts", "com.apple.podcasts", "Podcasts"),
            ("videos", "com.apple.TV", "TV"),
            ("macappstore", "com.apple.AppStore", "App Store"),
            ("facetime-open-link", "com.apple.FaceTime", "FaceTime"),
        ] {
            let mut app = app(id, name);
            app.path = format!("/System/Applications/{name}.app").into();
            system.apps.borrow_mut().push(app);
            let taken = (scheme.to_owned(), id.into());
            system.schemes.borrow_mut().push(taken);
        }
    }

    pub fn main() {
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        if arguments.first().is_some_and(|word| word == "folder-panel") {
            folder::require_runner(&arguments);
        }
        let signals = Rc::new(RefCell::new(VecDeque::new()));
        let seen = Rc::clone(&signals);
        let Some(probe) = Probe::start(move |signal| seen.borrow_mut().push_back(signal)) else {
            println!("skipped: there is no window session");
            return;
        };
        let mut bench = Bench {
            probe,
            signals,
            system: system(),
            calendar: calendar(),
            store: FakeStore::default(),
            folder: FakeFolder::default(),
            app: App::new(
                FakeStore::default(),
                Box::new(calendar()),
                Box::new(Utc),
                Platform::Macos,
            ),
            claims: 0,
            given: Vec::new(),
        };
        if let [test, step, name] = arguments.as_slice()
            && test == "folder-panel"
        {
            return folder::trial(&mut bench, step, name);
        }
        if arguments.first().is_some_and(|word| word == "pictures") {
            return pictures(&mut bench, Path::new(arguments.get(1).expect("a folder")));
        }
        if let [word, tag, folder] = arguments.as_slice()
            && word == "listing"
        {
            return listing(&bench, tag, Path::new(folder));
        }
        if arguments.first().is_some_and(|word| word == "menu") {
            return try_the_menu(&mut bench, arguments.get(1).map(Path::new));
        }
        for (name, test) in [
            (
                "a_click_in_the_window_changes_the_settings",
                a_click_in_the_window_changes_the_settings as fn(&mut Bench),
            ),
            ("both_condition_numbers_fit", both_condition_numbers_fit),
            (
                "the_label_and_its_control_change_sides",
                the_label_and_its_control_change_sides,
            ),
            (
                "choosing_the_language_changes_the_open_window_and_the_menu",
                choosing_the_language_changes_the_open_window_and_the_menu,
            ),
            (
                "a_loss_is_told_and_the_links_go_back",
                a_loss_is_told_and_the_links_go_back,
            ),
            (
                "the_link_buttons_leave_the_browser_choice_open",
                the_link_buttons_leave_the_browser_choice_open,
            ),
            (
                "escape_cancels_but_leaving_keeps_the_link",
                escape_cancels_but_leaving_keeps_the_link,
            ),
            (
                "waiting_links_go_to_different_browsers",
                waiting_links_go_to_different_browsers,
            ),
            ("a_mode_is_added_and_used", a_mode_is_added_and_used),
            (
                "a_browser_is_chosen_among_several",
                a_browser_is_chosen_among_several,
            ),
            (
                "letters_are_typed_and_refused",
                letters_are_typed_and_refused,
            ),
            ("browsers_are_dragged", browsers_are_dragged),
            (
                "a_rule_is_written_and_changed_with_the_keyboard",
                a_rule_is_written_and_changed_with_the_keyboard,
            ),
            (
                "a_rule_that_does_not_work_is_put_right",
                a_rule_that_does_not_work_is_put_right,
            ),
            (
                "a_long_rule_stays_on_the_screen",
                a_long_rule_stays_on_the_screen,
            ),
            (
                "a_service_opens_where_the_user_wants",
                a_service_opens_where_the_user_wants,
            ),
            (
                "a_shortcut_is_recorded_and_removed",
                a_shortcut_is_recorded_and_removed,
            ),
            ("a_script_is_typed_and_tried", a_script_is_typed_and_tried),
            (
                "a_script_picture_requires_a_current_answer",
                a_script_picture_requires_a_current_answer,
            ),
            (
                "arguments_stay_as_they_are_typed",
                arguments_stay_as_they_are_typed,
            ),
            (
                "the_answer_of_a_script_comes_into_view",
                the_answer_of_a_script_comes_into_view,
            ),
            (
                "links_open_again_from_the_history",
                links_open_again_from_the_history,
            ),
            ("the_log_follows_its_end", the_log_follows_its_end),
            (
                "rules_go_into_a_file_and_back",
                rules_go_into_a_file_and_back,
            ),
            (
                "the_first_start_leads_to_the_default_browser",
                the_first_start_leads_to_the_default_browser,
            ),
            (
                "a_sheet_adds_a_service_and_an_alert_deletes_everything",
                a_sheet_adds_a_service_and_an_alert_deletes_everything,
            ),
            (
                "the_settings_go_into_a_folder",
                the_settings_go_into_a_folder,
            ),
            (
                "a_managed_setting_is_off_and_says_who_manages_it",
                a_managed_setting_is_off_and_says_who_manages_it,
            ),
        ] {
            test(&mut bench);
            println!("test {name} ... ok");
        }
    }
}
