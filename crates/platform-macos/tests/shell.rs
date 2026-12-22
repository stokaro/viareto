//! Draws the samples with AppKit and uses them, without a window on the
//! screen. Run it with `--all-features`.
//!
//! `shell -- pictures FOLDER` writes pictures of the picker, and
//! `shell -- time` measures how long the picker takes.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;
    use std::path::Path;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use viareto_platform_macos::{MacShell, probe::Probe};
    use viareto_ui_model::{
        Action, Change, Content, Event, Modifier, Picker, Screen, Shell as _, Signal, Surface,
        samples,
    };

    const RETURN: u16 = 36;
    const TAB: u16 = 48;
    const SPACE: u16 = 49;
    const ESCAPE: u16 = 53;
    const RIGHT: u16 = 124;
    const LEFT: u16 = 123;

    struct Bench {
        probe: Probe,
        signals: Rc<RefCell<Vec<Signal>>>,
        screen: Option<Screen>,
    }

    impl Bench {
        fn wait(&self) {
            self.probe.wait(Duration::from_millis(30));
        }

        fn show(&mut self, surface: Surface, content: Content) {
            let screen = Screen::new(surface, content).expect("the content fits the surface");
            MacShell.show(screen.frame());
            self.screen = Some(screen);
            self.wait();
            self.signals.borrow_mut().clear();
        }

        fn picker(&mut self, change: impl FnOnce(&mut Picker)) {
            let Content::Picker(mut picker) = samples::content(Surface::Picker) else {
                unreachable!("the sample of the picker is a picker");
            };
            change(&mut picker);
            MacShell.hide(Surface::Picker);
            self.show(Surface::Picker, Content::Picker(picker));
        }

        /// What the user did since the last call. Every event has to pass the
        /// check of the application.
        fn used(&self) -> Vec<(String, Vec<Modifier>)> {
            let signals = std::mem::take(&mut *self.signals.borrow_mut());
            signals
                .into_iter()
                .filter_map(|signal| match signal {
                    Signal::Used(event) => Some(event),
                    _ => None,
                })
                .map(|event: Event| {
                    let screen = self.screen.as_ref().expect("a surface is open");
                    assert_eq!(screen.check(&event), Ok(()), "{event:?}");
                    match event.action {
                        Action::Used(key, Change::Pressed(held)) => (key.to_string(), held),
                        Action::Dismissed => ("dismissed".to_owned(), Vec::new()),
                        other => panic!("{other:?}"),
                    }
                })
                .collect()
        }

        fn key(&self, code: u16, typed: &str, held: &[Modifier]) -> Vec<(String, Vec<Modifier>)> {
            self.probe.key(code, typed, held, false);
            self.used()
        }
    }

    fn pressed(key: &str, held: &[Modifier]) -> Vec<(String, Vec<Modifier>)> {
        vec![(key.to_owned(), held.to_vec())]
    }

    fn the_keyboard_chooses(bench: &mut Bench) {
        bench.picker(|_| {});
        assert!(bench.probe.is_open());
        let (labels, focus) = bench.probe.labels();
        assert_eq!(labels, ["Firefox", "Chrome, profile Work"]);
        assert_eq!(focus.as_deref(), Some("Firefox"));

        assert_eq!(bench.key(19, "2", &[]), pressed("chrome:work", &[]));
        assert_eq!(bench.key(3, "f", &[]), pressed("firefox", &[]));
        // The digit row of a Czech keyboard types other characters.
        assert_eq!(bench.key(19, "ě", &[]), pressed("chrome:work", &[]));
        assert_eq!(bench.key(RETURN, "\r", &[]), pressed("firefox", &[]));
        assert_eq!(bench.key(RIGHT, "\u{f703}", &[]), []);
        assert_eq!(bench.key(SPACE, " ", &[]), pressed("chrome:work", &[]));
        // The focus goes around at the end.
        bench.key(TAB, "\t", &[Modifier::Control]);
        assert_eq!(bench.probe.labels().1.as_deref(), Some("Firefox"));
        bench.key(LEFT, "\u{f702}", &[]);
        assert_eq!(
            bench.probe.labels().1.as_deref(),
            Some("Chrome, profile Work")
        );
        assert_eq!(bench.key(ESCAPE, "\u{1b}", &[]), pressed("dismissed", &[]));

        let command = [Modifier::Command];
        assert_eq!(bench.key(18, "1", &command), pressed("firefox", &command));
        assert_eq!(bench.key(8, "c", &command), pressed("copy", &[]));
        // A key that is held down must not answer the next question as well.
        bench.probe.key(RETURN, "\r", &[], true);
        assert_eq!(bench.used(), []);
    }

    fn held_keys_explain_themselves(bench: &mut Bench) {
        bench.picker(|_| {});
        assert_eq!(bench.probe.line(), ("2 links".to_owned(), false));
        bench.probe.hold(&[Modifier::Command]);
        assert_eq!(bench.probe.line().0, "Opens in the background");
        bench.probe.hold(&[Modifier::Alt]);
        assert_eq!(
            bench.probe.line(),
            ("Copy or share the link".to_owned(), true)
        );
        bench.probe.hold(&[]);
        assert_eq!(bench.probe.line(), ("2 links".to_owned(), false));
    }

    fn the_mouse_and_the_context_menu_choose(bench: &mut Bench) {
        bench.picker(|_| {});
        assert!(bench.probe.click("Chrome, profile Work"));
        assert_eq!(bench.used()[0].0, "chrome:work");
        assert_eq!(
            bench.probe.context_menu("Firefox"),
            [
                "Open in New Window",
                "Open in Private Window",
                "---",
                "Always Open links.example Here"
            ]
        );
        assert!(
            bench
                .probe
                .choose_in_context("Firefox", "Open in Private Window")
        );
        assert_eq!(bench.used()[0].0, "firefox/private");
    }

    fn the_picker_closes_and_an_update_keeps_the_focus(bench: &mut Bench) {
        bench.picker(|_| {});
        bench.key(RIGHT, "\u{f703}", &[]);
        let mut screen = bench.screen.take().unwrap();
        let mut content = screen.frame().content.clone();
        if let Content::Picker(picker) = &mut content {
            picker.note = Some((viareto_ui_model::Tone::Plain, "3 links".into()));
        }
        MacShell.show(screen.update(content, None).expect("something changed"));
        bench.screen = Some(screen);
        bench.wait();
        assert_eq!(bench.probe.line().0, "3 links");
        assert_eq!(bench.key(RETURN, "\r", &[]), pressed("chrome:work", &[]));

        MacShell.hide(Surface::Picker);
        bench.wait();
        assert!(!bench.probe.is_open());
        assert_eq!(bench.key(RETURN, "\r", &[]), []);
        // The next question starts with its own focus.
        bench.picker(|_| {});
        assert_eq!(bench.probe.labels().1.as_deref(), Some("Firefox"));
    }

    fn the_menu_is_the_one_of_the_system(bench: &mut Bench) {
        bench.show(Surface::TrayMenu, samples::content(Surface::TrayMenu));
        let menu = bench.probe.menu();
        assert_eq!(
            menu[..9],
            [
                "Viareto Is Not the Default Browser…",
                "---",
                "Open Links In",
                "[x] Firefox <[Command] 1>",
                "Start Firefox <[Alt, Command] 1> (alternate)",
                "Chrome, Work <[Command] 2>",
                "Start Chrome, Work <[Alt, Command] 2> (alternate)",
                "Ask Every Time <[Command] 3>",
                "---",
            ],
            "{menu:#?}"
        );
        assert!(bench.probe.choose("Chrome, Work"));
        assert_eq!(bench.used(), pressed("primary/chrome:work", &[]));
        assert!(bench.probe.choose("Start Chrome, Work"));
        assert_eq!(
            bench.used(),
            pressed("primary/chrome:work", &[Modifier::Alt])
        );
    }

    fn the_entries_stand_side_by_side(bench: &mut Bench) {
        for (count, size) in [
            (2, viareto_ui_model::Size::Small),
            (6, viareto_ui_model::Size::Medium),
            (60, viareto_ui_model::Size::Large),
        ] {
            bench.picker(|picker| {
                let first = picker.entries[0].clone();
                picker.entries = (0..count)
                    .map(|number| {
                        let mut entry = first.clone();
                        entry.key = format!("entry-{number}").as_str().into();
                        entry
                    })
                    .collect();
                picker.focus = None;
                picker.icon_size = size;
            });
            let (cells, [width, height]) = bench.probe.layout();
            assert_eq!(cells.len(), count);
            for (index, [x, y, w, h]) in cells.iter().enumerate() {
                assert!(
                    *w > 60.0 && *h > 60.0 && *x >= 12.0 && *y >= 8.0,
                    "{count}: {cells:?}"
                );
                assert!(x + w <= width - 12.0 && y + h <= height - 8.0);
                for [other_x, other_y, other_w, other_h] in &cells[..index] {
                    let apart = x + 0.5 >= other_x + other_w
                        || y + 0.5 >= other_y + other_h
                        || other_y + 0.5 >= y + h;
                    assert!(apart, "{count}: {index} covers another entry");
                }
            }
        }
    }

    fn six(picker: &mut Picker) {
        let icons = ["Calendar", "Preview", "TextEdit", "Mail", "Maps", "Notes"];
        let first = picker.entries[0].clone();
        picker.entries = (1..)
            .zip(icons)
            .map(|(number, name)| {
                let mut entry = first.clone();
                entry.key = name.into();
                entry.name = name.to_owned();
                entry.label = name.to_owned();
                entry.icon = viareto_ui_model::Icon::App {
                    id: name.to_owned(),
                    path: format!("/System/Applications/{name}.app").into(),
                };
                entry.digit = char::from_digit(number, 10);
                entry.letter = None;
                entry
            })
            .collect();
        picker.entries[1].badge = Some(viareto_ui_model::Badge::Initials("DW".into()));
        picker.entries[2].badge = Some(viareto_ui_model::Badge::Picture(
            viareto_ui_model::Icon::Symbol(viareto_ui_model::Symbol::PrivateWindow),
        ));
        picker.focus = Some("Calendar".into());
    }

    fn pictures(bench: &mut Bench, folder: &Path) {
        for name in ["tray-outline", "tray-filled"] {
            let icon = viareto_ui_model::Icon::Viareto(name.into());
            let file = folder.join(format!("macos-{name}.png"));
            bench
                .probe
                .icon(&icon, 96.0, &file)
                .expect("the sign is written");
            println!("{}", file.display());
        }
        bench.picker(six);
        for (name, dark) in [("light", false), ("dark", true)] {
            let file = folder.join(format!("macos-{name}.png"));
            bench
                .probe
                .picture(&file, dark)
                .expect("the picture is written");
            println!("{}", file.display());
        }
    }

    fn time(bench: &mut Bench) {
        let mut times: Vec<Duration> = (0..30)
            .map(|_| {
                let Content::Picker(mut picker) = samples::content(Surface::Picker) else {
                    unreachable!("the sample of the picker is a picker");
                };
                six(&mut picker);
                let screen = Screen::new(Surface::Picker, Content::Picker(picker)).unwrap();
                let start = Instant::now();
                MacShell.show(screen.frame());
                while !bench.probe.is_open() {
                    bench.probe.wait(Duration::from_millis(1));
                }
                let time = start.elapsed();
                MacShell.hide(Surface::Picker);
                bench.wait();
                time
            })
            .collect();
        println!("the first: {:?}", times[0]);
        times.sort();
        println!("median {:?}, slowest {:?}", times[15], times[29]);
    }

    pub fn main() {
        let signals = Rc::new(RefCell::new(Vec::new()));
        let seen = Rc::clone(&signals);
        let Some(probe) = Probe::start(move |signal| seen.borrow_mut().push(signal)) else {
            println!("skipped: there is no window session");
            return;
        };
        let mut bench = Bench {
            probe,
            signals,
            screen: None,
        };
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        match arguments.first().map(String::as_str) {
            Some("pictures") => {
                return pictures(&mut bench, Path::new(arguments.get(1).expect("a folder")));
            }
            Some("time") => return time(&mut bench),
            _ => {}
        }
        for (name, test) in [
            (
                "the_keyboard_chooses",
                the_keyboard_chooses as fn(&mut Bench),
            ),
            ("held_keys_explain_themselves", held_keys_explain_themselves),
            (
                "the_entries_stand_side_by_side",
                the_entries_stand_side_by_side,
            ),
            (
                "the_mouse_and_the_context_menu_choose",
                the_mouse_and_the_context_menu_choose,
            ),
            (
                "the_picker_closes_and_an_update_keeps_the_focus",
                the_picker_closes_and_an_update_keeps_the_focus,
            ),
            (
                "the_menu_is_the_one_of_the_system",
                the_menu_is_the_one_of_the_system,
            ),
        ] {
            test(&mut bench);
            println!("test {name} ... ok");
        }
    }
}
