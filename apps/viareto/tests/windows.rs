//! The application with its real windows, beside the screen, and a system in
//! memory. Run it with `--all-features`.
//!
//! `windows -- pictures FOLDER` writes a picture of every page into the
//! folders `settings` and `welcome` there.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[cfg(target_os = "macos")]
#[allow(dead_code, unused_imports, reason = "the program uses more of it")]
#[path = "../src/app/mod.rs"]
mod app;
#[cfg(target_os = "macos")]
#[allow(dead_code, unused_imports, reason = "the program uses more of it")]
#[path = "../src/work.rs"]
mod work;

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::path::Path;
    use std::rc::Rc;
    use std::time::Duration;

    use viareto_core::feature::Platform;
    use viareto_core::memory::Memory;
    use viareto_core::ports::fake::{FakeStore, FakeSystem};
    use viareto_core::ports::{Availability, DefaultBrowser};
    use viareto_core::request::Keys;
    use viareto_core::settings::{Settings, write};
    use viareto_core::target::{ProfilesUnknown, Target};
    use viareto_platform_macos::{MacShell, probe::Probe};
    use viareto_ui_model::{Shell as _, Signal, Surface};

    use crate::app::{App, Effect, Message};
    use crate::work::{Desk, run};

    const SETTINGS: Surface = Surface::Settings;
    const WELCOME: Surface = Surface::Welcome;
    const PAGES: [&str; 5] = ["general", "browsers", "picker", "links", "advanced"];

    struct Bench {
        probe: Probe,
        signals: Rc<RefCell<VecDeque<Signal>>>,
        system: FakeSystem,
        app: App<FakeStore>,
        /// How often the application asked to become the default browser.
        claims: usize,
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
            self.probe.wait(Duration::from_millis(20));
            self.signals.borrow_mut().clear();
            let mut settings = Settings::default();
            change(&mut settings);
            let content = String::from_utf8(write(&settings)).expect("settings are text");
            self.system = system();
            let store = FakeStore::with_settings(&content);
            let memory = Memory {
                welcomed,
                ..Memory::default()
            };
            memory.write(&store).expect("the memory is saved");
            self.app = App::new(store, Platform::Macos);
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
            for effect in self.app.handle(message) {
                match effect {
                    Effect::Show(frame) => MacShell.show(&frame),
                    Effect::Hide(surface) => MacShell.hide(surface),
                    Effect::Do(job) => {
                        let desk = Desk {
                            ports: self.system.ports(),
                            clipboard: &self.system,
                            registration: &self.system,
                            startup: &self.system,
                            platform: Platform::Macos,
                        };
                        outcomes.push(run(job, desk));
                    }
                    Effect::Claim => self.claims += 1,
                    // Nothing changes behind the back of these tests.
                    Effect::Wake => {}
                    Effect::Tell(message) => println!("told: {message}"),
                    Effect::Quit => {}
                }
            }
            for outcome in outcomes {
                self.send(Message::Done(outcome));
            }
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

    fn system() -> FakeSystem {
        let system = FakeSystem::with_browsers();
        for browser in system.browsers.borrow_mut().iter_mut() {
            let app = match browser.name.as_str() {
                "Chrome" => "Google Chrome",
                name => name,
            };
            browser.path = format!("/Applications/{app}.app").into();
        }
        system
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
        let last = 6;
        assert!(bench.probe.drag(SETTINGS, "shown", last, 0));
        bench.go();
        let lines = bench.lines();
        let at = |name: &str| lines.iter().position(|line| line == name);
        assert!(at("Safari") < at("Firefox"), "{lines:#?}");
        // The keyboard moves the line that is selected, again and again.
        assert!(bench.probe.select_line(SETTINGS, "shown", 0));
        bench.go();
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
        let refused = Signal::Claimed(Err("The user said no.".to_owned()));
        bench.signals.borrow_mut().push_back(refused);
        bench.go();
        assert!(has(bench, "The user said no."), "{:#?}", lines(bench));
        *bench.system.default_browser.borrow_mut() = Availability::Available(DefaultBrowser {
            http: true,
            https: true,
            current: None,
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

    fn pictures(bench: &mut Bench, folder: &Path) {
        for surface in ["settings", "welcome"] {
            std::fs::create_dir_all(folder.join(surface)).expect("the folder is there");
        }
        bench.start(false, |settings| {
            settings.primary = Some(Target::browser("safari"));
        });
        for (look, dark) in [("light", false), ("dark", true)] {
            let file = folder.join(format!("welcome/macos-{look}.png"));
            bench
                .probe
                .photograph(WELCOME, &file, dark)
                .expect("the picture is written");
        }
        bench.restart(|settings| {
            settings.primary = Some(Target::browser("safari"));
            settings.links.expand_hosts = vec!["go.example.com".to_owned()];
        });
        bench.system.browsers.borrow_mut()[0].profiles_unknown =
            Some(ProfilesUnknown::NotPermitted);
        bench.open();
        bench.page("browsers");
        bench.probe.focus(SETTINGS, "shown/browser:safari/letter");
        bench.probe.write(SETTINGS, "s");
        bench.go();
        bench.probe.focus(SETTINGS, "shown");
        bench.go();
        let shoot = |bench: &Bench, name: &str| {
            for (look, dark) in [("light", false), ("dark", true)] {
                let file = folder.join(format!("settings/macos-{name}-{look}.png"));
                bench
                    .probe
                    .photograph(SETTINGS, &file, dark)
                    .expect("the picture is written");
                println!("{}", file.display());
            }
        };
        for page in PAGES {
            bench.page(page);
            shoot(bench, page);
        }
    }

    pub fn main() {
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
            app: App::new(FakeStore::default(), Platform::Macos),
            claims: 0,
        };
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        if arguments.first().is_some_and(|word| word == "pictures") {
            return pictures(&mut bench, Path::new(arguments.get(1).expect("a folder")));
        }
        for (name, test) in [
            (
                "a_click_in_the_window_changes_the_settings",
                a_click_in_the_window_changes_the_settings as fn(&mut Bench),
            ),
            (
                "letters_are_typed_and_refused",
                letters_are_typed_and_refused,
            ),
            ("browsers_are_dragged", browsers_are_dragged),
            (
                "the_first_start_leads_to_the_default_browser",
                the_first_start_leads_to_the_default_browser,
            ),
            (
                "a_sheet_adds_a_service_and_an_alert_deletes_everything",
                a_sheet_adds_a_service_and_an_alert_deletes_everything,
            ),
        ] {
            test(&mut bench);
            println!("test {name} ... ok");
        }
    }
}
