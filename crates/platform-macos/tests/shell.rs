//! Draws the samples with AppKit and uses them, without a window on the
//! screen. Run it with `--all-features`.
//!
//! `shell -- pictures FOLDER` writes pictures of the picker and the menu, and
//! `shell -- time` measures how long the picker takes. `shell -- time-order`
//! measures a browser move with a long list and a menu that follows it.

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

    use viareto_platform_macos::MacShell;
    use viareto_platform_macos::probe::{
        Handed, Probe, click_status, drag_for_real, holds_modifiers, may_press, press_for_real,
    };
    use viareto_ui_model::{
        Action, Button, ButtonRole, Change, Command, Content, Control, Dialog, Entry, Event, Form,
        Items, KeyName, Listened, Modifier, Origin, Picker, Piece, Row, Screen, Section, Sender,
        Sheet, Shell as _, Shortcut, Signal, Surface, Taken, TextField, Time, samples,
    };

    const RETURN: u16 = 36;
    const TAB: u16 = 48;
    const SPACE: u16 = 49;
    const ESCAPE: u16 = 53;
    const RIGHT: u16 = 124;
    const LEFT: u16 = 123;
    const DOWN: u16 = 125;
    const UP: u16 = 126;
    const F5: u16 = 96;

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
                        Action::FocusLost => ("focus-lost".to_owned(), Vec::new()),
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

    fn the_menu_does_not_wait_for_the_picker(bench: &mut Bench) {
        bench.show(Surface::TrayMenu, samples::content(Surface::TrayMenu));
        assert!(!bench.probe.menu().is_empty());
        assert!(!bench.probe.has_panel());
        // A link may arrive before the first browser scan finishes.
        // AppKit can build the empty panel while the application routes it.
        assert!(
            bench
                .probe
                .hand_over("NSUserActivityTypeBrowsingWeb", Some("https://a.example/"))
        );
        bench.wait();
        assert!(bench.probe.has_panel());
        assert!(!bench.probe.is_open());
        bench.picker(|_| {});
        assert!(bench.probe.is_open());
        assert_eq!(bench.key(RETURN, "\r", &[]), pressed("firefox", &[]));
        MacShell.hide(Surface::TrayMenu);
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
        bench.key(RIGHT, "\u{f703}", &[]);
        assert_eq!(bench.focus(), "Firefox");
        bench.key(LEFT, "\u{f702}", &[]);
        assert_eq!(bench.focus(), "Chrome, profile Work");
        // After the last entry Tab goes on to what is below.
        bench.key(TAB, "\t", &[Modifier::Control]);
        assert_eq!(bench.focus(), "always");
        assert_eq!(bench.key(ESCAPE, "\u{1b}", &[]), pressed("dismissed", &[]));

        let command = [Modifier::Command];
        assert_eq!(bench.key(18, "1", &command), pressed("firefox", &command));
        assert_eq!(bench.key(8, "c", &command), pressed("copy", &[]));
        // The main menu has a command with this key too.
        assert!(bench.probe.key_before_menu(8, "c", &command));
        assert_eq!(bench.used(), pressed("copy", &[]));
        // The picker leaves the other keys to the menu.
        assert!(!bench.probe.key_before_menu(12, "q", &command));
        assert_eq!(bench.used(), []);
        // A key that is held down must not answer the next question as well.
        bench.probe.key(RETURN, "\r", &[], true);
        assert_eq!(bench.used(), []);
    }

    fn cancel_and_focus_loss_are_different(bench: &mut Bench) {
        bench.picker(|_| {});
        assert!(bench.probe.cancel_picker());
        assert_eq!(bench.used(), pressed("dismissed", &[]));
        bench.probe.key(ESCAPE, "\u{1b}", &[], true);
        assert!(bench.used().is_empty());

        bench.picker(|_| {});
        bench.probe.resign_picker();
        bench.wait();
        assert_eq!(bench.used(), pressed("focus-lost", &[]));

        // A notification during normal teardown belongs to the old question.
        MacShell.hide(Surface::Picker);
        bench.wait();
        bench.probe.resign_picker();
        bench.wait();
        assert!(bench.used().is_empty());
    }

    fn held_keys_explain_themselves(bench: &mut Bench) {
        bench.picker(|_| {});
        let link = "links.example/page?id=1";
        assert_eq!(bench.probe.line(), (link.to_owned(), 4));
        assert_eq!(bench.probe.link(), None);
        let is_in_the_middle = |bench: &Bench| bench.probe.line_offset().abs() <= 1.0;
        assert!(is_in_the_middle(bench), "{}", bench.probe.line_offset());
        let (_, size) = bench.probe.layout();
        bench.probe.hold(&[Modifier::Command]);
        assert_eq!(bench.probe.line().0, "Opens in the background");
        bench.wait();
        // The panel keeps its size, and the buttons are always there.
        assert_eq!(bench.probe.layout().1, size);
        assert!(is_in_the_middle(bench), "{}", bench.probe.line_offset());
        bench.probe.hold(&[]);
        assert_eq!(bench.probe.line(), (link.to_owned(), 4));
        bench.wait();
        assert_eq!(bench.probe.layout().1, size);

        // The link stays when there is something else to say.
        bench.redraw(|picker| {
            picker.note = Some((viareto_ui_model::Tone::Plain, "It says more".into()));
        });
        assert_eq!(bench.probe.line().0, "It says more");
        assert_eq!(bench.probe.link().as_deref(), Some(link));
    }

    fn the_pointer_marks_an_entry(bench: &mut Bench) {
        bench.picker(|_| {});
        let marked = |bench: &Bench| bench.probe.marked().expect("an entry has the mark");
        assert_eq!(bench.probe.marked(), None);
        bench.probe.point_at("Firefox");
        assert_eq!(marked(bench), "Firefox");
        bench.probe.point_at("Chrome, profile Work");
        assert_eq!(marked(bench), "Chrome, profile Work");
        assert_eq!(bench.focus(), "Chrome, profile Work");
        assert_eq!(bench.key(RETURN, "\r", &[]), pressed("chrome:work", &[]));
        // The keys go on from there.
        bench.key(RIGHT, "\u{f703}", &[]);
        assert_eq!(marked(bench), "Firefox");
        // The field and the check box keep the keyboard.
        bench.probe.key(13, "w", &[], false);
        assert_eq!(bench.changes(), typed("w"));
        assert_eq!(bench.focus(), "filter");
        bench.probe.point_at("Chrome, profile Work");
        assert_eq!(marked(bench), "Chrome, profile Work");
        assert_eq!(bench.focus(), "filter");
    }

    fn the_picker_opens_unmarked_and_waits_for_a_choice(bench: &mut Bench) {
        for layout in [
            viareto_ui_model::Layout::Row,
            viareto_ui_model::Layout::List,
        ] {
            for count in [1, 2] {
                bench.picker(|picker| {
                    picker.layout = layout;
                    picker.entries.truncate(count);
                });
                assert_eq!(bench.probe.marked(), None);
                assert!(bench.probe.ignores_click(0.0));
                bench.redraw(|picker| {
                    picker.note = Some((viareto_ui_model::Tone::Plain, "Updated".into()))
                });
                assert_eq!(bench.probe.marked(), None);
                assert!(bench.key(RIGHT, "\u{f703}", &[]).is_empty());
                let expected = if count == 1 {
                    "Firefox"
                } else {
                    "Chrome, profile Work"
                };
                assert_eq!(bench.probe.marked().as_deref(), Some(expected));
            }
        }
    }

    fn leaving_the_picker_clears_the_mark_until_the_next_choice(bench: &mut Bench) {
        for (layout, key, text) in [
            (viareto_ui_model::Layout::Row, LEFT, "\u{f702}"),
            (viareto_ui_model::Layout::List, UP, "\u{f700}"),
        ] {
            bench.picker(|picker| picker.layout = layout);
            let name = "Chrome, profile Work";
            bench.probe.point_at(name);
            assert_eq!(bench.probe.marked().as_deref(), Some(name));
            bench.probe.leave_picker();
            assert_eq!(bench.probe.marked(), None);
            assert_eq!(bench.focus(), name);
            assert_eq!(bench.key(RETURN, "\r", &[]), pressed("chrome:work", &[]));
            bench.redraw(|picker| {
                picker.note = Some((viareto_ui_model::Tone::Plain, "Updated".into()))
            });
            assert_eq!(bench.probe.marked(), None);
            bench.probe.point_at(name);
            assert_eq!(bench.probe.marked().as_deref(), Some(name));
            bench.probe.leave_picker();
            assert_eq!(bench.probe.marked(), None);
            assert!(bench.key(key, text, &[]).is_empty());
            assert_eq!(bench.probe.marked().as_deref(), Some("Firefox"));
            assert_eq!(bench.key(RETURN, "\r", &[]), pressed("firefox", &[]));
        }
    }

    fn a_late_tick_finishes_the_picker_fade(bench: &mut Bench) {
        // Keep the main loop busy past the final frame. Other events can
        // run first, so observe the first change in opacity after the pause.
        fn miss_frames(bench: &Bench, millis: u64) {
            let before = bench.probe.picker_appearance().2;
            std::thread::sleep(Duration::from_millis(millis));
            let deadline = Instant::now() + Duration::from_millis(300);
            while bench.probe.picker_appearance().2 == before && Instant::now() < deadline {
                bench.probe.wait(Duration::from_millis(8));
            }
        }

        let screen = Screen::new(Surface::Picker, samples::content(Surface::Picker)).unwrap();
        bench.probe.dismiss_offscreen();
        bench.probe.animate_offscreen(true);
        bench.probe.draw_now(screen.frame());
        assert_eq!(bench.probe.picker_appearance(), (true, false, 0.5));
        miss_frames(bench, 100);
        assert_eq!(bench.probe.picker_appearance(), (true, false, 1.0));
        bench.probe.dismiss_offscreen();
        assert!(bench.probe.picker_appearance().1);
        miss_frames(bench, 150);
        assert_eq!(bench.probe.picker_appearance(), (false, true, 0.0));
        bench.probe.animate_offscreen(false);
    }

    fn a_fading_picker_releases_input_and_cannot_hide_a_new_link(bench: &mut Bench) {
        bench.probe.animate_offscreen(true);
        bench.picker(|_| {});
        bench.probe.dismiss_offscreen();
        assert!(!bench.probe.is_open());
        assert!(
            bench.probe.picker_appearance().1,
            "a closing picker still takes clicks"
        );
        assert!(!bench.probe.picker_has_keyboard());

        bench.show(Surface::Picker, samples::content(Surface::Picker));
        bench.probe.wait(Duration::from_millis(300));
        assert_eq!(bench.probe.picker_appearance(), (true, false, 1.0));
        assert_eq!(bench.key(RETURN, "\r", &[]), pressed("firefox", &[]));
        bench.probe.dismiss_offscreen();
        bench.probe.wait(Duration::from_millis(300));
        assert!(!bench.probe.picker_appearance().0);

        // Reduced motion still restores the opacity and input on reuse.
        bench.probe.animate_offscreen(false);
        bench.picker(|_| {});
        assert_eq!(bench.probe.picker_appearance(), (true, false, 1.0));
        bench.probe.dismiss_offscreen();
        assert!(!bench.probe.picker_appearance().0);

        // A change in the system setting can interrupt the last fade.
        bench.probe.animate_offscreen(true);
        bench.picker(|_| {});
        bench.probe.dismiss_offscreen();
        bench.probe.animate_offscreen(false);
        bench.picker(|_| {});
        bench.probe.wait(Duration::from_millis(300));
        assert_eq!(bench.probe.picker_appearance(), (true, false, 1.0));
        bench.probe.dismiss_offscreen();
    }

    fn a_quiet_picker_follows_only_the_pointer(bench: &mut Bench) {
        let hint = "Click here to use the keys";
        for layout in [
            viareto_ui_model::Layout::Row,
            viareto_ui_model::Layout::List,
        ] {
            bench.picker(|picker| {
                picker.quiet = Some(hint.into());
                picker.layout = layout;
            });
            let holder = bench.probe.holder(Surface::Picker);
            assert_eq!(bench.probe.marked(), None);
            for name in ["Firefox", "Chrome, profile Work"] {
                bench.probe.point_at(name);
                assert_eq!(bench.probe.marked().as_deref(), Some(name));
                assert!(!bench.probe.picker_has_keyboard());
                assert_eq!(bench.probe.holder(Surface::Picker), holder);
                assert_eq!(bench.probe.line().0, hint);
            }
            bench.probe.leave_picker();
            assert_eq!(bench.probe.marked(), None);
            bench.probe.point_at("Chrome, profile Work");
            bench.probe.point_at("copy");
            assert_eq!(bench.probe.marked(), None);
            assert!(bench.used().is_empty());
            // Hovering over a profile did not select it for the keyboard.
            bench.probe.point_at("Chrome, profile Work");
            bench.redraw(|picker| picker.quiet = None);
            assert_eq!(bench.probe.marked(), None);
            assert_eq!(bench.key(RETURN, "\r", &[]), pressed("firefox", &[]));
        }
    }

    fn pointing_at_an_action_does_not_press_it(bench: &mut Bench) {
        let actions = ["edit-link", "code", "copy", "share"];
        for quiet in [true, false] {
            bench.picker(|picker| picker.quiet = quiet.then(|| "Click for keys".into()));
            let holder = bench.probe.holder(Surface::Picker);
            let marked = bench.probe.marked();
            for name in actions {
                bench.probe.point_at(name);
                for other in actions {
                    assert_eq!(
                        bench.probe.highlighted_action(other),
                        other == name,
                        "{other}"
                    );
                }
                assert_eq!(bench.probe.marked(), marked);
                assert_eq!(bench.probe.holder(Surface::Picker), holder);
                assert!(!bench.probe.picker_has_keyboard());
            }
            bench.probe.leave_picker();
            assert!(!bench.probe.highlighted_action("share"));
            bench.probe.point_at("copy");
            bench.probe.point_at("Firefox");
            assert!(!bench.probe.highlighted_action("copy"));
            bench.redraw(|picker| picker.actions[0].button.enabled = false);
            bench.probe.point_at("edit-link");
            assert!(!bench.probe.highlighted_action("edit-link"));
            assert!(bench.used().is_empty());
            bench.probe.point_at("copy");
            assert!(bench.probe.click_action("copy"));
            assert_eq!(bench.used(), pressed("copy", &[]));
            bench.probe.leave_picker();
            assert!(!bench.probe.highlighted_action("copy"));
        }

        bench.picker(|picker| *picker = samples::waiting());
        bench.probe.point_at("each");
        assert!(bench.probe.highlighted_action("each"));
        bench.probe.point_at("discard");
        assert!(!bench.probe.highlighted_action("each"));
        assert!(bench.probe.highlighted_action("discard"));
        assert!(bench.used().is_empty());
        bench.redraw(|picker| {
            picker.waiting.as_mut().unwrap().buttons[1].enabled = false;
        });
        assert!(!bench.probe.highlighted_action("discard"));
    }

    fn a_background_link_puts_settings_away(bench: &mut Bench) {
        bench.show(SETTINGS, samples::content(SETTINGS));
        bench.probe.show_offscreen(SETTINGS);
        assert!(bench.probe.window_visible(SETTINGS));
        bench.picker(|picker| picker.quiet = Some("Click for keys".into()));
        assert!(bench.probe.is_open());
        assert!(!bench.probe.picker_has_keyboard());
        assert!(!bench.probe.window_visible(SETTINGS));
        // Settings is still available, with the same controls.
        bench.probe.show_offscreen(SETTINGS);
        assert!(bench.probe.window_visible(SETTINGS));
        MacShell.hide(Surface::Picker);
        MacShell.hide(SETTINGS);
        bench.wait();
    }

    fn a_double_click_on_a_link_chooses_nothing(bench: &mut Bench) {
        // On a busy machine a window can take longer than a double click.
        let opens_in_time = |bench: &mut Bench| {
            (0..10).any(|_| {
                bench.picker(|_| {});
                bench.probe.ignores_click(3.0)
            })
        };
        assert!(opens_in_time(bench));
        assert!(!bench.probe.ignores_click(30.0));
        // Even after the double-click interval, a big picker must not
        // take a click at rest. Moving away and back is intentional.
        bench.probe.wait(Duration::from_millis(1500));
        assert!(bench.probe.ignores_click(0.0));
        bench.probe.point_at("Firefox");
        assert!(!bench.probe.ignores_click(0.0));
        assert!(opens_in_time(bench));
        assert!(bench.probe.ignores_click(0.0));
    }

    /// What the application does for a text: it leaves the entries with it.
    fn found(bench: &mut Bench, all: &Picker, words: &str) {
        bench.redraw(|picker| {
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

    fn typed(words: &str) -> Vec<(String, Change)> {
        vec![("filter".to_owned(), Change::Typed(words.to_owned()))]
    }

    fn escape_stops_a_pending_choice(bench: &mut Bench) {
        bench.picker(|_| {});
        let Content::Picker(all) = samples::content(Surface::Picker) else {
            unreachable!()
        };
        bench.probe.key(13, "w", &[], false);
        assert_eq!(bench.changes(), typed("w"));
        assert_eq!(bench.key(RETURN, "\r", &[]), []);
        assert!(bench.probe.cancel_picker());
        assert_eq!(bench.changes(), typed(""));
        found(bench, &all, "w");
        found(bench, &all, "");
        assert!(bench.used().is_empty());
        assert!(bench.probe.cancel_picker());
        assert_eq!(bench.used(), pressed("dismissed", &[]));
    }

    fn a_browser_is_found_by_typing(bench: &mut Bench) {
        let Content::Picker(row) = samples::content(Surface::Picker) else {
            unreachable!("the sample of the picker is a picker");
        };
        for (all, stays) in [(row, false), (samples::list(), true)] {
            let shown = all.clone();
            bench.picker(|picker| *picker = shown);
            assert_eq!(bench.probe.search().is_some(), stays);
            bench.probe.leave_picker();
            assert_eq!(bench.probe.marked(), None);
            // A key that belongs to nothing else goes into the field.
            bench.probe.key(13, "w", &[], false);
            assert_eq!(bench.changes(), typed("w"));
            assert_eq!(bench.focus(), "filter");
            let (_, size) = bench.probe.layout();
            // The answer takes a moment, and Return waits for it.
            assert_eq!(bench.key(RETURN, "\r", &[]), []);
            found(bench, &all, "w");
            let first = bench.probe.marked().expect("a find");
            assert!(first.to_lowercase().contains('w'), "{first}");
            assert_eq!(bench.probe.layout().1, size, "the panel keeps its size");
            let picker = match &bench.screen.as_ref().unwrap().frame().content {
                Content::Picker(picker) => picker.clone(),
                _ => unreachable!("the picker is open"),
            };
            let key = picker.entries[0].key.to_string();
            assert_eq!(bench.used(), pressed(&key, &[]));
            // The letter of an entry is a letter in the field, and a digit
            // chooses there too.
            bench.probe.key(3, "f", &[], false);
            assert_eq!(bench.changes(), typed("wf"));
            found(bench, &all, "wf");
            assert_eq!(bench.probe.marked(), None);
            assert_eq!(bench.key(RETURN, "\r", &[]), []);
            bench.probe.key(51, "\u{7f}", &[], false);
            assert_eq!(bench.changes(), typed("w"));
            found(bench, &all, "w");
            assert_eq!(bench.key(18, "1", &[Modifier::Shift]), pressed(&key, &[]));
            // Escape empties the field, and then closes the panel.
            bench.probe.key(ESCAPE, "\u{1b}", &[], false);
            assert_eq!(bench.changes(), typed(""));
            found(bench, &all, "");
            assert_eq!(bench.probe.search().is_some(), stays);
            assert_ne!(bench.focus(), "filter");
            assert_eq!(bench.key(3, "f", &[]), pressed("firefox", &[]));
            assert_eq!(bench.key(ESCAPE, "\u{1b}", &[]), pressed("dismissed", &[]));
        }
    }

    fn the_link_is_changed_in_a_field(bench: &mut Bench) {
        let edited = |text: &str| vec![("link".to_owned(), Change::Typed(text.to_owned()))];
        bench.picker(|_| {});
        let l = bench.key(37, "l", &[Modifier::Command]);
        assert_eq!(l, pressed("edit-link", &[]));
        let (_, before) = bench.probe.layout();
        let editing = samples::editing_with_buttons(None);
        bench.redraw(|picker| *picker = editing);
        // It has the keyboard, behind the text.
        assert_eq!(bench.focus(), "link");
        assert!(!bench.probe.click_action("edit-link"));
        for key in ["apply-link", "cancel-edit"] {
            bench.probe.point_at(key);
            assert!(bench.probe.highlighted_action(key));
            assert!(bench.probe.click_action(key));
            assert_eq!(bench.used(), pressed(key, &[]));
        }
        assert_eq!(
            bench.probe.link().as_deref(),
            Some("Not encrypted http://links.example/page?id=2")
        );
        assert!(bench.probe.layout().1[1] > before[1], "a line more");
        // A digit, the letter of an entry and the space are a part of it.
        for (code, typed, text) in [
            (18, "1", "http://links.example/page?id=21"),
            (3, "f", "http://links.example/page?id=21f"),
            (SPACE, " ", "http://links.example/page?id=21f "),
        ] {
            bench.probe.key(code, typed, &[], false);
            assert_eq!(bench.changes(), edited(text));
        }
        // The answer to a key does not take away what came after it.
        bench.redraw(|picker| {
            picker.edit.as_mut().unwrap().text = "http://links.example/page?id=21".into();
        });
        let line = bench.probe.link().unwrap();
        assert!(line.ends_with("id=21f "), "{line}");
        assert_eq!(bench.probe.marked(), None);
        assert_eq!(bench.key(RETURN, "\r", &[]), pressed("firefox", &[]));

        // The arrows go through the text, and up and down out of it.
        assert_eq!(bench.key(LEFT, "\u{f702}", &[]), []);
        assert_eq!(bench.focus(), "link");
        bench.key(UP, "\u{f700}", &[]);
        assert_eq!(bench.focus(), "Firefox");
        bench.key(DOWN, "\u{f701}", &[]);
        assert_eq!(bench.focus(), "link");
        bench.key(DOWN, "\u{f701}", &[]);
        assert_eq!(bench.focus(), "always");
        bench.key(UP, "\u{f700}", &[]);

        // Nothing can be chosen for a text that is no link.
        let refused = samples::editing_with_buttons(Some("Begin with https://"));
        bench.redraw(|picker| *picker = refused);
        assert_eq!(bench.focus(), "link");
        assert_eq!(bench.probe.line().0, "Begin with https://");
        assert_eq!(bench.probe.marked(), None);
        assert!(!bench.probe.click("Firefox") || bench.used().is_empty());

        bench.probe.point_at("apply-link");
        assert!(!bench.probe.highlighted_action("apply-link"));
        assert!(bench.probe.click_action("apply-link"));
        assert!(bench.used().is_empty());
        assert!(bench.probe.click_action("cancel-edit"));
        assert_eq!(bench.used(), pressed("cancel-edit", &[]));
        // Escape brings the link back, and the entries get the keyboard.
        assert_eq!(
            bench.key(ESCAPE, "\u{1b}", &[]),
            pressed("cancel-edit", &[])
        );
        bench.picker(|_| {});
        assert_eq!(bench.focus(), "Firefox");
        assert_eq!(bench.probe.link(), None);
    }

    fn the_link_is_shown_as_a_code(bench: &mut Bench) {
        bench.picker(|_| {});
        assert_eq!(bench.probe.code(), None);
        assert!(bench.probe.click_action("code"));
        assert_eq!(bench.used(), pressed("code", &[]));
        bench.redraw(|picker| *picker = samples::with_code(1));
        let (words, width) = bench.probe.code().expect("the code is there");
        assert_eq!(words, "https://links.example/page?id=1");
        assert!((200.0..=280.0).contains(&width), "{width}");
        // Escape closes the code and not the picker.
        assert_eq!(bench.key(ESCAPE, "\u{1b}", &[]), []);
        assert_eq!(bench.probe.code(), None);
        assert!(bench.probe.is_open());
        assert_eq!(bench.key(ESCAPE, "\u{1b}", &[]), pressed("dismissed", &[]));
        // The user wants it again. Then it goes with the picker.
        bench.redraw(|picker| *picker = samples::with_code(2));
        assert!(bench.probe.code().is_some());
        MacShell.hide(Surface::Picker);
        bench.wait();
        assert_eq!(bench.probe.code(), None);
    }

    fn the_check_box_makes_a_rule_of_the_choice(bench: &mut Bench) {
        let switched = |on| vec![("always".to_owned(), Change::Switched(on))];
        bench.picker(|_| {});
        let label = "Always use my choice for links.example";
        let always = (label.to_owned(), false, String::new());
        assert_eq!(bench.probe.always(), Some(always));
        bench.probe.click_always();
        assert_eq!(bench.changes(), switched(true));
        assert!(bench.probe.always().unwrap().1);
        // The keyboard gets there below the entries, and Return still opens
        // the marked one.
        bench.key(DOWN, "\u{f701}", &[]);
        assert_eq!(bench.focus(), "always");
        bench.redraw(|picker| {
            let always = picker.always.as_mut().expect("a site");
            always.check.on = Some(true);
            always.detail = Some("A rule opens it in Firefox".into());
        });
        assert_eq!(
            bench.probe.always().unwrap().2,
            "A rule opens it in Firefox"
        );
        bench.probe.key(SPACE, " ", &[], false);
        assert_eq!(bench.changes(), switched(false));
        assert_eq!(bench.probe.marked().as_deref(), Some("Firefox"));
        assert_eq!(bench.key(RETURN, "\r", &[]), pressed("firefox", &[]));
        // Links to several sites have no rule in common.
        bench.redraw(|picker| picker.always = None);
        assert_eq!(bench.probe.always(), None);
        assert_eq!(bench.focus(), "Firefox");
    }

    fn a_long_list_of_browsers_scrolls(bench: &mut Bench) {
        let mut picker = samples::list();
        let last = picker.entries.last().expect("an entry").clone();
        assert!(picker.entries.len() >= 15);
        let shown = picker.clone();
        bench.picker(|picker| *picker = shown);
        let [_, _, all] = bench.probe.choices_scrolled().expect("a list");
        let line = all / picker.entries.len() as f64;
        assert!(
            line * 15.0 <= 620.0,
            "fifteen fit on a common display: {line}"
        );
        for at in 100..160 {
            picker.entries.push(viareto_ui_model::PickerEntry {
                key: format!("chrome:{at}").as_str().into(),
                label: format!("Profile {at}"),
                ..last.clone()
            });
        }
        bench.picker(|new| *new = picker);
        let [top, shown, all] = bench.probe.choices_scrolled().expect("a list");
        assert!(top == 0.0 && shown < all, "{top}, {shown} of {all}");
        bench.key(LEFT, "\u{f702}", &[]);
        assert_eq!(bench.probe.marked().as_deref(), Some("Profile 159"));
        let [top, shown, all] = bench.probe.choices_scrolled().expect("a list");
        assert!((top + shown - all).abs() <= 1.0, "{top}, {shown} of {all}");
        bench.key(DOWN, "\u{f701}", &[]);
        assert_eq!(bench.focus(), "always");
        bench.key(UP, "\u{f700}", &[]);
        bench.key(RIGHT, "\u{f703}", &[]);
        assert_eq!(bench.probe.choices_scrolled().unwrap()[0], 0.0);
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

    fn check_row(cells: &[[f64; 4]], width: f64) {
        let left = cells[0][0];
        let [x, _, w, _] = *cells.last().unwrap();
        let offset = (left + x + w - width) / 2.0;
        assert!(
            offset.abs() <= 1.0,
            "row offset {offset} in {width}: {cells:?}"
        );
        let mut gaps = cells
            .windows(2)
            .map(|pair| pair[1][0] - (pair[0][0] + pair[0][2]));
        let first = gaps.next().unwrap();
        assert!(
            gaps.all(|gap| (gap - first).abs() <= 1.0),
            "uneven gaps: {cells:?}"
        );
    }

    fn long_links_keep_the_same_compact_row(bench: &mut Bench) {
        let host = format!("{}example.com", "department.".repeat(18));
        let path = format!("plan?ref={}#end", "abcd".repeat(1024));
        let short = "docs.example";
        let [first, query, domain, back] = [
            (short, "plan"),
            (short, path.as_str()),
            (&host, "plan"),
            (short, "plan"),
        ]
        .map(|(site, path)| {
            let address = format!("{site}/{path}");
            bench.picker(|picker| {
                picker.link = Some(format!("https://{address}"));
                picker.held[1].label = format!("Also creates a rule for {site}");
                picker.always.as_mut().unwrap().check.label =
                    format!("Always use my choice for {site}");
            });
            assert_eq!(bench.probe.line().0, address);
            let (cells, size) = bench.probe.layout();
            assert_eq!(cells.len(), 2);
            check_row(&cells, size[0]);
            let (stretched, panel, inset) = bench.probe.stretched_row();
            check_row(&stretched, panel);
            // An inset on the reused buttons can survive the move of the
            // row itself and shift them a second time on the first frame.
            assert!(inset.abs() <= 1.0, "extra inset {inset}");
            size
        });
        assert_eq!(first, query);
        assert_eq!(first, domain);
        assert_eq!(first, back);
    }

    fn long_links_fit_in_their_own_line_and_in_the_editor(bench: &mut Bench) {
        let long = format!("http://links.example/{}?last=yes", "part/".repeat(820));
        let [short, wide] = ["http://links.example/page", long.as_str()].map(|address| {
            bench.picker(|picker| {
                picker.quiet = Some("Click here to use the keys".into());
                picker.link = Some(address.into());
            });
            assert_eq!(bench.probe.link().as_deref(), Some(address));
            let quiet = bench.probe.layout().1;
            bench.redraw(|picker| {
                *picker = samples::editing_with_buttons(None);
                picker.link = Some(address.into());
                picker.edit.as_mut().unwrap().text = address.into();
            });
            assert_eq!(
                bench.probe.link().unwrap(),
                format!("Not encrypted {address}")
            );
            let edit = bench.probe.layout().1;
            bench.waiting(|picker| links(picker)[0].check.label = address.into());
            [quiet, edit, bench.probe.layout().1]
        });
        assert_eq!(short, wide);
    }

    fn the_prepared_buttons_serve_the_first_and_later_links(bench: &mut Bench) {
        let Content::Picker(mut picker) = samples::content(Surface::Picker) else {
            unreachable!();
        };
        // At startup the destination is known, but there is no site yet.
        picker.entries[0].menu.clear();
        MacShell.hide(Surface::Picker);
        MacShell.prepare(&picker);
        bench.wait();
        let prepared = bench.probe.picker_buttons("Firefox", "copy").unwrap();
        assert!(!bench.probe.is_open());

        bench.picker(|_| {});
        assert_eq!(
            bench.probe.picker_buttons("Firefox", "copy").unwrap(),
            prepared
        );
        assert!(
            bench
                .probe
                .context_menu("Firefox")
                .last()
                .unwrap()
                .contains("links.example")
        );
        bench.picker(|picker| {
            picker.link = Some("https://second.example/".into());
            let Entry::Command(rule) = picker.entries[0].menu.last_mut().unwrap() else {
                unreachable!();
            };
            rule.label = "Always Open second.example Here".into();
        });
        assert_eq!(
            bench.probe.picker_buttons("Firefox", "copy").unwrap(),
            prepared
        );
        assert_eq!(bench.probe.line().0, "second.example");
        assert!(
            bench
                .probe
                .choose_in_context("Firefox", "Always Open second.example Here")
        );
        assert_eq!(bench.used()[0].0, "firefox/rule");

        bench.picker(|picker| picker.entries[0].menu.clear());
        assert!(bench.probe.context_menu("Firefox").is_empty());
        bench.picker(|picker| picker.entries[0].label = "Firefox Nightly".into());
        assert!(!bench.probe.click("Firefox"));
        assert!(bench.probe.click("Firefox Nightly"));
        assert_eq!(bench.used()[0].0, "firefox");
    }

    fn the_picker_closes_and_an_update_keeps_the_focus(bench: &mut Bench) {
        bench.picker(|_| {});
        assert!(bench.probe.has_switcher_background());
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
        assert!(bench.probe.has_switcher_background());
        assert_eq!(bench.key(RETURN, "\r", &[]), pressed("chrome:work", &[]));

        MacShell.hide(Surface::Picker);
        bench.wait();
        assert!(!bench.probe.is_open());
        assert_eq!(bench.key(RETURN, "\r", &[]), []);
        // The next question starts with its own focus.
        bench.picker(|_| {});
        assert_eq!(bench.probe.labels().1.as_deref(), Some("Firefox"));
    }

    fn a_picker_gets_ready_out_of_sight(bench: &mut Bench) {
        let Content::Picker(mut other) = samples::content(Surface::Picker) else {
            unreachable!("the sample of the picker is a picker");
        };
        other.entries.truncate(1);
        MacShell.hide(Surface::Picker);
        MacShell.prepare(&other);
        bench.wait();
        assert!(!bench.probe.is_open());
        assert_eq!(bench.key(RETURN, "\r", &[]), []);

        bench.picker(|_| {});
        let labels = bench.probe.labels();
        assert!(labels.0.len() > 1, "{labels:?}");
        // A question of the user is never replaced.
        MacShell.prepare(&other);
        bench.wait();
        assert_eq!(bench.probe.labels(), labels);
        assert_eq!(bench.key(RETURN, "\r", &[]), pressed("firefox", &[]));
    }

    impl Bench {
        /// Shows the sample with waiting links.
        fn waiting(&mut self, change: impl FnOnce(&mut Picker)) {
            let mut picker = samples::waiting();
            change(&mut picker);
            MacShell.hide(Surface::Picker);
            self.show(Surface::Picker, Content::Picker(picker));
        }

        /// Changes the open picker, as the application does.
        fn redraw(&mut self, change: impl FnOnce(&mut Picker)) {
            let screen = self.screen.as_mut().expect("the picker is open");
            let Content::Picker(mut picker) = screen.frame().content.clone() else {
                unreachable!("the picker is open");
            };
            change(&mut picker);
            if let Some(frame) = screen.update(Content::Picker(picker), None) {
                MacShell.show(frame);
            }
            self.wait();
        }

        fn focus(&self) -> String {
            self.probe.labels().1.expect("something has the focus")
        }
    }

    fn links(picker: &mut Picker) -> &mut Vec<viareto_ui_model::WaitingLink> {
        &mut picker.waiting.as_mut().expect("links wait").links
    }

    /// As many links as a program can open while nobody is there.
    fn many(picker: &mut Picker, count: usize) {
        let first = links(picker)[0].clone();
        *links(picker) = (0..count)
            .map(|number| {
                let mut link = first.clone();
                link.check.key = format!("waiting/{number}").as_str().into();
                link.check.label = format!("https://links.example/{number}");
                link
            })
            .collect();
    }

    fn waiting_links_are_a_list(bench: &mut Bench) {
        let switched = |key: &str, on| vec![(key.to_owned(), Change::Switched(on))];
        bench.waiting(|_| {});
        let checks = bench.probe.checks();
        assert_eq!(checks.len(), 5);
        assert_eq!(checks[0], ("4 links are waiting".to_owned(), None));
        assert_eq!(
            checks[3],
            ("https://news.example/today".to_owned(), Some(false))
        );
        assert_eq!(bench.probe.details()[1], "Terminal, 10:02, 3 times");
        // The mouse turns a check box, and the one for some turns on.
        assert!(bench.probe.click_link("https://news.example/today"));
        assert_eq!(bench.changes(), switched("waiting/2", true));
        assert!(bench.probe.click_link("4 links are waiting"));
        assert_eq!(bench.changes(), switched("waiting", true));
        assert_eq!(bench.probe.checks()[0].1, Some(true));
        assert!(bench.probe.click_link("Discard 3 Links"));
        assert_eq!(bench.used(), pressed("discard", &[]));

        // The keyboard goes from the entries to the list and the buttons.
        bench.waiting(|_| {});
        assert_eq!(bench.focus(), "Firefox");
        bench.key(RIGHT, "\u{f703}", &[]);
        bench.key(DOWN, "\u{f701}", &[]);
        assert_eq!(bench.focus(), "4 links are waiting");
        bench.key(DOWN, "\u{f701}", &[]);
        assert_eq!(bench.focus(), "https://links.example/page?id=1");
        bench.probe.key(SPACE, " ", &[], false);
        assert_eq!(bench.changes(), switched("waiting/0", false));
        // Return opens the links in the entry that had the focus.
        assert_eq!(bench.key(RETURN, "\r", &[]), pressed("chrome:work", &[]));
        assert_eq!(bench.key(18, "1", &[]), pressed("firefox", &[]));
        bench.key(TAB, "\t", &[]);
        assert_eq!(bench.focus(), "Choose for Each…");
        assert_eq!(bench.key(SPACE, " ", &[]), pressed("each", &[]));
        bench.key(TAB, "\t", &[]);
        assert_eq!(bench.focus(), "Chrome, profile Work");

        let command = [Modifier::Command];
        bench.probe.key(0, "a", &command, false);
        assert_eq!(bench.changes(), switched("waiting", true));
        let discard = bench.key(51, "\u{7f}", &command);
        assert_eq!(discard, pressed("discard", &command));
    }

    /// The panel of a test never has the keyboard.
    fn a_quiet_picker_says_so(bench: &mut Bench) {
        let words = "Click here to use the keys";
        bench.picker(|picker| picker.quiet = Some(words.into()));
        assert_eq!(bench.probe.line().0, words);
        // The user has clicked the next link.
        let Content::Picker(sample) = samples::content(Surface::Picker) else {
            unreachable!("the sample of the picker is a picker");
        };
        // The link has a line of its own, and nothing is marked.
        assert_eq!(bench.probe.link().as_deref(), sample.link_text());
        let offset = bench.probe.link_offset();
        assert!(offset.abs() <= 1.0, "{offset}");
        bench.redraw(|picker| picker.sign = samples::editing_with_buttons(None).sign);
        assert!(bench.probe.link_offset() > 1.0);
        bench.redraw(|picker| picker.sign = None);
        assert!(bench.probe.link_offset().abs() <= 1.0);
        assert_eq!(bench.probe.marked(), None);
        bench.redraw(|picker| picker.quiet = None);
        assert_eq!(Some(&*bench.probe.line().0), sample.link_text());
        assert_eq!(bench.probe.marked(), None);
    }

    fn a_further_link_replaces_no_control(bench: &mut Bench) {
        // The first one has no list below it.
        bench.picker(|_| {});
        bench.key(RIGHT, "\u{f703}", &[]);
        let focus = bench.focus();
        let holder = bench.probe.holder(Surface::Picker);
        assert!(holder.is_some());
        let Content::Picker(waiting) = samples::content(Surface::Picker) else {
            unreachable!("the sample of the picker is a picker");
        };
        let list = samples::waiting().waiting;
        bench.redraw(|picker| {
            picker.link = None;
            picker.waiting = list;
        });
        assert_eq!(bench.probe.checks().len(), 5);
        assert_eq!(bench.focus(), focus);
        assert_eq!(bench.probe.holder(Surface::Picker), holder);
        let (_, [_, tall]) = bench.probe.layout();
        // The others are answered.
        bench.redraw(|picker| {
            picker.link = waiting.link;
            picker.waiting = None;
        });
        assert_eq!(bench.probe.checks(), []);
        assert_eq!(bench.probe.holder(Surface::Picker), holder);
        let (_, [_, low]) = bench.probe.layout();
        assert!(low < tall, "{low} and {tall}");
        // Other entries are drawn anew.
        bench.redraw(|picker| picker.entries[0].label = "Another".into());
        assert_eq!(bench.probe.labels().0[0], "Another");
        assert_eq!(bench.focus(), focus);
        assert_ne!(bench.probe.holder(Surface::Picker), holder);
        MacShell.hide(Surface::Picker);
        bench.wait();

        // The larger window gets a row for each.
        let surface = Surface::Waiting;
        bench.show(surface, samples::content(surface));
        let first = bench.probe.read(surface).1.len();
        let holder = |bench: &Bench| {
            assert!(bench.probe.focus(surface, "link/2"));
            bench.probe.holder(surface)
        };
        let before = holder(bench);
        bench.update(
            |form| {
                let rows = &mut form.pages[0].sections[1].rows;
                let mut row = rows[0].clone();
                row.key = "link/99".into();
                row.label = "https://links.example/one-with-a-much-longer-name".into();
                rows.push(row);
            },
            None,
        );
        assert!(bench.probe.read(surface).1.len() > first);
        assert_eq!(holder(bench), before);
        assert!(bench.probe.focus(surface, "link/99"));
        MacShell.hide(surface);
        bench.wait();
        bench.changes();
    }

    fn a_further_link_moves_no_entry(bench: &mut Bench) {
        bench.waiting(|picker| {
            six(picker);
            picker.entries.truncate(5);
            many(picker, 2);
        });
        let (cells, width, inset) = bench.probe.stretched_row();
        check_row(&cells, width);
        assert!(inset > 1.0, "waiting list did not stretch the row");
        let (entries, [_, before]) = bench.probe.layout();
        bench.redraw(|picker| {
            many(picker, 3);
            links(picker)[0].check.on = Some(false);
        });
        let checks = bench.probe.checks();
        assert_eq!(checks.len(), 4);
        assert_eq!(checks[1].1, Some(false));
        let (now, [_, after]) = bench.probe.layout();
        assert!(after > before);
        // They are measured from below, and the upper edge stays.
        for (old, new) in entries.iter().zip(&now) {
            assert_eq!((old[0], before - old[1]), (new[0], after - new[1]));
        }

        // A long list scrolls, and it stays where the user has it.
        bench.redraw(|picker| many(picker, 50));
        let [top, shown, all] = bench.probe.scrolled();
        assert!(
            top == 0.0 && shown > 60.0 && all > 5.0 * shown,
            "{shown} of {all}"
        );
        let (_, [_, tall]) = bench.probe.layout();
        assert!(tall < 600.0, "{tall}");
        bench.key(TAB, "\t", &[]);
        for _ in 0..30 {
            bench.key(DOWN, "\u{f701}", &[]);
        }
        assert_eq!(bench.focus(), "https://links.example/29");
        let [down, ..] = bench.probe.scrolled();
        assert!(down > 0.0);
        bench.redraw(|picker| {
            many(picker, 51);
            links(picker)[29].check.on = Some(false);
        });
        assert_eq!(bench.probe.scrolled()[0], down);
        assert_eq!(bench.focus(), "https://links.example/29");
    }

    fn an_open_menu_keeps_its_items_until_the_user_clicks_away(bench: &mut Bench) {
        let surface = Surface::TrayMenu;
        bench.show(surface, samples::content(surface));
        let shown = bench.probe.menu();
        bench.probe.track_menu(true);
        // Browser discovery can finish while the user is in the menu.
        for title in ["One change", "The last change"] {
            let Content::Tray(mut tray) = samples::content(surface) else {
                unreachable!()
            };
            tray.entries = vec![Entry::Heading(title.into())];
            bench.show(surface, Content::Tray(tray));
            assert_eq!(
                bench.probe.menu(),
                shown,
                "the menu changed under the pointer"
            );
        }
        bench.probe.track_menu(false);
        bench.wait();
        assert_eq!(bench.probe.menu(), ["The last change"]);
        assert!(bench.used().is_empty());

        // The close callback can precede dispatch of the command. An
        // unrelated refresh must not swallow a click on Settings.
        bench.show(surface, samples::content(surface));
        bench.probe.track_menu(true);
        let Content::Tray(mut tray) = samples::content(surface) else {
            unreachable!()
        };
        tray.entries.push(Entry::Heading("Updated".into()));
        bench.show(surface, Content::Tray(tray));
        bench.probe.track_menu(false);
        assert!(bench.probe.choose("Settings…"));
        assert_eq!(bench.used(), pressed("settings", &[]));
        bench.wait();

        // Never reinterpret the same key as a changed command.
        bench.probe.track_menu(true);
        let Content::Tray(mut tray) = samples::content(surface) else {
            unreachable!()
        };
        tray.entries = vec![Entry::Command(Command::new(
            "settings",
            "Different command",
        ))];
        bench.show(surface, Content::Tray(tray));
        assert!(bench.probe.choose("Settings…"));
        assert!(bench.used().is_empty());
        bench.probe.track_menu(false);
        bench.wait();
    }

    fn a_click_in_the_front_app_closes_the_menu_without_switching_apps(bench: &mut Bench) {
        let surface = Surface::TrayMenu;
        MacShell.listen(&[]);
        bench.show(surface, samples::content(surface));
        let mut previous = bench.probe.click_in_other_app();
        assert!(!previous());
        for update in ["First refresh", "Second refresh"] {
            bench.probe.track_menu(true);
            let Content::Tray(mut tray) = samples::content(surface) else {
                unreachable!()
            };
            tray.entries = vec![Entry::Heading(update.into())];
            bench.show(surface, Content::Tray(tray));
            assert!(!previous(), "a late click closed the new menu");
            assert_ne!(bench.probe.menu(), [update]);
            let click = bench.probe.click_in_other_app();
            assert!(click(), "the menu stayed open");
            bench.wait();
            assert_eq!(bench.probe.menu(), [update]);
            assert!(!click());
            assert!(bench.used().is_empty());
            previous = click;
        }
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
        // The names of all places start at one line.
        for place in ["Firefox", "Chrome, Work", "Ask Every Time"] {
            assert_eq!(bench.probe.menu_icon(place), Some([24.0, 24.0]), "{place}");
            assert!(
                bench.probe.menu_shows_icon(place),
                "hidden icon for {place}"
            );
        }
        assert!(bench.probe.choose("Chrome, Work"));
        assert_eq!(bench.used(), pressed("primary/chrome:work", &[]));
        assert!(bench.probe.choose("Start Chrome, Work"));
        assert_eq!(
            bench.used(),
            pressed("primary/chrome:work", &[Modifier::Alt])
        );
    }

    fn entries(picker: &mut Picker, count: usize, size: viareto_ui_model::Size) {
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
    }

    fn all_nine_browsers_stay_visible_after_a_long_link(bench: &mut Bench) {
        let long = format!("https://docs.example/plan?search={}", "a".repeat(512));
        let file = "file:///Users/Shared/Documents/Launch-Project-58.html";
        for address in [long.as_str(), file, file] {
            bench.picker(|picker| {
                entries(picker, 9, viareto_ui_model::Size::Small);
                picker.link = Some(address.into());
                if address == file {
                    picker.sign = Some(viareto_ui_model::Sign {
                        symbol: viareto_ui_model::Symbol::Info,
                        text: "On this computer".into(),
                    });
                    picker.always = None;
                    picker.note = Some((
                        viareto_ui_model::Tone::Secondary,
                        "9 links more in the menu".into(),
                    ));
                }
            });
            let (cells, [width, _]) = bench.probe.layout();
            assert_eq!(cells.len(), 9);
            check_row(&cells, width);
            assert!(width <= 664.0, "{width}");
            assert!(
                cells
                    .iter()
                    .all(|[x, _, w, _]| *x >= 8.0 && x + w <= width - 8.0)
            );
        }
    }

    fn the_entries_stand_side_by_side(bench: &mut Bench) {
        for (count, size) in [
            (2, viareto_ui_model::Size::Small),
            (6, viareto_ui_model::Size::Medium),
            (9, viareto_ui_model::Size::Medium),
            (60, viareto_ui_model::Size::Large),
        ] {
            bench.picker(|picker| entries(picker, count, size));
            let (cells, [width, height]) = bench.probe.layout();
            assert_eq!(cells.len(), count);
            if count == 9 {
                // A row of five profiles and four browsers. Allow for
                // small differences in control height between macOS versions.
                check_row(&cells, width);
                assert!(width <= 700.0 && height <= 176.0, "{width} × {height}");
                assert!(cells.iter().all(|[_, _, w, h]| *w >= 74.0 && *h >= 96.0));
            }
            for (index, [x, y, w, h]) in cells.iter().enumerate() {
                assert!(
                    *w > 60.0 && *h > 60.0 && *x >= 8.0 && *y >= 8.0,
                    "{count}: {cells:?}"
                );
                assert!(x + w <= width - 8.0 && y + h <= height - 8.0);
                for [other_x, other_y, other_w, other_h] in &cells[..index] {
                    let apart = x + 0.5 >= other_x + other_w
                        || y + 0.5 >= other_y + other_h
                        || other_y + 0.5 >= y + h;
                    assert!(apart, "{count}: {index} covers another entry");
                }
            }
        }
    }

    const SETTINGS: Surface = Surface::Settings;

    impl Bench {
        /// Opens the sample of the settings window at a page.
        fn settings(&mut self, page: &str, change: impl FnOnce(&mut Form)) {
            let Content::Form(mut form) = samples::content(SETTINGS) else {
                unreachable!("the sample of the settings is a form");
            };
            form.page = page.into();
            change(&mut form);
            MacShell.hide(SETTINGS);
            self.show(SETTINGS, Content::Form(form));
        }

        /// Brings the open window up to date, as the application does.
        fn update(&mut self, change: impl FnOnce(&mut Form), dialog: Option<Dialog>) {
            let screen = self.screen.as_mut().expect("a window is open");
            let Content::Form(mut form) = screen.frame().content.clone() else {
                unreachable!("the window has a form");
            };
            change(&mut form);
            if let Some(frame) = screen.update(Content::Form(form), dialog) {
                MacShell.show(frame);
            }
            self.wait();
        }

        /// What the user changed since the last call.
        fn changes(&self) -> Vec<(String, Change)> {
            let signals = std::mem::take(&mut *self.signals.borrow_mut());
            signals
                .into_iter()
                .filter_map(|signal| match signal {
                    Signal::Used(event) => Some(event),
                    _ => None,
                })
                .map(|event| {
                    let screen = self.screen.as_ref().expect("a surface is open");
                    assert_eq!(screen.check(&event), Ok(()), "{event:?}");
                    match event.action {
                        Action::Used(key, change) => (key.to_string(), change),
                        Action::Dismissed => ("dismissed".to_owned(), Change::Pressed(Vec::new())),
                        Action::FocusLost => panic!("unexpected picker focus event"),
                    }
                })
                .collect()
        }

        fn lines(&self) -> Vec<String> {
            self.probe.read(SETTINGS).1
        }
    }

    fn row<'a>(form: &'a mut Form, key: &str) -> &'a mut Row {
        form.pages
            .iter_mut()
            .flat_map(|page| &mut page.sections)
            .flat_map(|section| &mut section.rows)
            .find(|row| row.key.as_str() == key)
            .expect("the row is in the sample")
    }

    fn items<'a>(form: &'a mut Form, key: &str) -> &'a mut Items {
        match &mut row(form, key).control {
            Control::Items(items) => items,
            other => panic!("{other:?}"),
        }
    }

    fn change(key: &str, change: Change) -> Vec<(String, Change)> {
        vec![(key.to_owned(), change)]
    }

    fn the_settings_are_a_window_with_panes(bench: &mut Bench) {
        bench.settings("general", |_| {});
        let (title, lines) = bench.probe.read(SETTINGS);
        assert_eq!(title, "General");
        for line in [
            "Viareto is not the default browser",
            "(Make Default…)",
            "[x] Start at login",
            "Icon = Fork",
            "[ ] Look for updates",
        ] {
            assert!(lines.contains(&line.to_owned()), "{line}: {lines:#?}");
        }
        assert!(bench.probe.press(SETTINGS, "become-default"));
        assert!(bench.probe.press(SETTINGS, "updates"));
        assert!(bench.probe.select(SETTINGS, "tray-style", "Arrow"));
        assert_eq!(
            bench.changes(),
            [
                ("become-default".to_owned(), Change::Pressed(Vec::new())),
                ("updates".to_owned(), Change::Switched(true)),
                ("tray-style".to_owned(), Change::Chosen("arrow".into())),
            ]
        );

        assert!(bench.probe.choose_pane(SETTINGS, "picker"));
        assert_eq!(
            bench.changes(),
            change("picker", Change::Pressed(Vec::new()))
        );
        let corner = bench.probe.corner(SETTINGS);
        bench.update(|form| form.page = "picker".into(), None);
        assert_eq!(bench.probe.read(SETTINGS).0, "Picker");
        assert_eq!(bench.probe.corner(SETTINGS), corner);

        // The window closes when the application says so.
        bench.probe.close(SETTINGS);
        assert_eq!(bench.changes()[0].0, "dismissed");
        assert!(!bench.lines().is_empty());
        MacShell.hide(SETTINGS);
        bench.wait();
        assert!(bench.lines().is_empty());
    }

    /// AppKit finds the controls for Tab only in a window on the screen.
    fn another_page_takes_the_keyboard(bench: &mut Bench) {
        bench.settings("general", |_| {});
        for page in ["browsers", "rules", "general", "browsers"] {
            bench.update(|form| form.page = page.into(), None);
            // Without the option of macOS for the keyboard, only lists and
            // fields of a page take it, and this one has none.
            if page == "general" {
                continue;
            }
            assert!(bench.probe.focused(SETTINGS).is_some(), "{page}");
            assert!(bench.probe.tab(SETTINGS).is_some(), "{page}");
        }
        MacShell.hide(SETTINGS);
        bench.wait();
        bench.changes();
    }

    fn an_update_puts_the_controls_back(bench: &mut Bench) {
        bench.settings("links", |_| {});
        let help = |bench: &Bench| bench.probe.help(SETTINGS, "https");
        let first = help(bench).expect("the option has a help");
        assert!(bench.probe.press(SETTINGS, "clean"));
        assert!(
            bench
                .lines()
                .contains(&"[ ] Remove tracking parameters".to_owned())
        );
        // The application did not take the change and shows the same frame.
        MacShell.show(bench.screen.as_ref().unwrap().frame());
        bench.wait();
        assert!(
            bench
                .lines()
                .contains(&"[x] Remove tracking parameters".to_owned())
        );
        bench.changes();

        bench.update(
            |form| {
                row(form, "unwrap").control = Control::Switch(false);
                row(form, "open-protected").enabled = false;
                row(form, "https").problem = Some("Not now.".into());
            },
            None,
        );
        // A problem takes the place of the help for a screen reader too.
        assert_ne!(first, "Not now.");
        assert_eq!(help(bench).as_deref(), Some("Not now."));
        let lines = bench.lines();
        for line in [
            "[ ] Take links out of redirect pages",
            "[ ] Open protected links as they came (disabled)",
            "Not now.",
        ] {
            assert!(lines.contains(&line.to_owned()), "{line}: {lines:#?}");
        }
        // Changes that come from the application are not the user's.
        assert_eq!(bench.changes(), []);

        // The button of a note says why it is there.
        bench.settings("general", |form| {
            row(form, "not-default").problem = Some("It was refused.".into());
        });
        let words = bench.probe.help(SETTINGS, "become-default").unwrap();
        assert!(words.ends_with("\nIt was refused."), "{words}");
    }

    fn a_field_keeps_what_the_user_types(bench: &mut Bench) {
        let letter = "shown/chrome:work/letter";
        bench.settings("browsers", |form| items(form, "shown").selected.clear());
        assert!(bench.probe.focus(SETTINGS, letter));
        bench.probe.write(SETTINGS, "g");
        assert_eq!(bench.changes(), change(letter, Change::Typed("g".into())));
        // A letter takes the place of the one before it.
        bench.update(
            |form| {
                let line = &mut items(form, "shown").items[1];
                line.problem = None;
                let Control::Text(field) = &mut line.rows[1].control else {
                    unreachable!("the letter is a text");
                };
                field.text = "g".into();
            },
            None,
        );
        bench.probe.focus(SETTINGS, "shown/firefox/on");
        bench.probe.focus(SETTINGS, letter);
        bench.probe.write(SETTINGS, "h");
        assert_eq!(bench.probe.written(SETTINGS).as_deref(), Some("h"));
        assert_eq!(bench.changes(), change(letter, Change::Typed("h".into())));

        // The answer to an older letter arrives late. The field reports what
        // it has, with the new serial number.
        bench.update(
            |form| items(form, "shown").items[1].problem = Some("Late.".into()),
            None,
        );
        assert_eq!(bench.probe.written(SETTINGS).as_deref(), Some("h"));
        assert_eq!(bench.changes(), change(letter, Change::Typed("h".into())));

        // The lines are drawn again, because one of them has another name.
        bench.update(
            |form| items(form, "shown").items[0].label = "Fox".into(),
            None,
        );
        assert_eq!(bench.probe.written(SETTINGS).as_deref(), Some("h"));
        bench.changes();
        assert!(bench.lines().contains(&"Fox".to_owned()));

        // Without the focus the field shows what the application has.
        bench.probe.focus(SETTINGS, "shown");
        bench.wait();
        let line = "Letter for Chrome, Work = \"g\"".to_owned();
        assert!(bench.lines().contains(&line), "{:#?}", bench.lines());
    }

    fn a_time_is_changed(bench: &mut Bench) {
        let time = |hour, minute| Time { hour, minute };
        let show = |form: &mut Form, time| row(form, "unwrap").control = Control::Time(time);
        let line = |text: &str| format!("Take links out of redirect pages = {text}");
        bench.settings("links", |form| show(form, time(0, 0)));
        assert!(
            bench.lines().contains(&line("00:00")),
            "{:#?}",
            bench.lines()
        );
        bench.update(|form| show(form, time(9, 5)), None);
        assert!(
            bench.lines().contains(&line("09:05")),
            "{:#?}",
            bench.lines()
        );
        assert_eq!(bench.changes(), [], "drawing is not using");
        assert!(bench.probe.set_time(SETTINGS, "unwrap", time(23, 59)));
        let timed = Change::Timed(time(23, 59));
        assert_eq!(bench.changes(), change("unwrap", timed));
    }

    fn many_browsers(form: &mut Form) {
        let list = items(form, "shown");
        let sample = list.items[0].clone();
        list.items = (0..32)
            .map(|index| {
                let mut browser = sample.clone();
                browser.key = viareto_ui_model::Key::new(format!("shown/{index}"));
                browser.label = format!("Browser {index}");
                browser.rows[0].key = browser.key.part("on");
                browser.rows[1].key = browser.key.part("letter");
                browser
            })
            .collect();
        list.selected = vec![list.items[0].key.clone()];
    }

    fn browser_arrows_line_up_with_launch_arguments(bench: &mut Bench) {
        bench.settings("browsers", |form| {
            many_browsers(form);
            let list = items(form, "shown");
            list.items.truncate(3);
            list.items[1].label = "Firefox (private window)".into();
            list.items[1].detail = Some("--start-maximized".into());
            list.selected = vec![list.items[1].key.clone()];
        });
        // A short screen can leave the table below the fold. AppKit only
        // creates the cells in view, including after a row moves.
        bench.probe.squeeze(SETTINGS, 384.0);
        bench.wait();
        let check = |bench: &Bench, order: [usize; 3]| {
            bench.probe.scroll(SETTINGS, 10_000.0);
            bench.wait();
            assert_eq!(bench.probe.in_view(SETTINGS, "shown", None), [0, 3, 3]);
            let rows = order
                .into_iter()
                .enumerate()
                .map(|(row, id)| {
                    let key = format!("shown/{id}");
                    let keys = [
                        format!("{key}/letter"),
                        format!("move-up:{key}"),
                        format!("move-down:{key}"),
                    ];
                    let keys = keys.each_ref().map(String::as_str);
                    let start = Instant::now();
                    loop {
                        if let Some(columns) =
                            bench.probe.line_columns(SETTINGS, "shown", row, &keys)
                        {
                            break columns;
                        }
                        assert!(
                            start.elapsed() < Duration::from_secs(1),
                            "missing {keys:?} in row {row}"
                        );
                        bench.wait();
                    }
                })
                .collect::<Vec<_>>();
            for row in &rows[1..] {
                for (left, other) in rows[0].iter().zip(row) {
                    assert!((left - other).abs() < 1.0, "{order:?}: {rows:?}");
                }
            }
        };
        check(bench, [0, 1, 2]);
        bench.update(|form| items(form, "shown").items.swap(1, 2), None);
        check(bench, [0, 2, 1]);
    }

    fn moving_a_browser_keeps_the_list_in_place(bench: &mut Bench) {
        bench.settings("browsers", many_browsers);
        bench.probe.squeeze(SETTINGS, 348.0);
        bench.wait();
        let page_top = bench.probe.scroll(SETTINGS, 290.0);
        assert!(page_top > 0.0);
        let [first, end, count] = bench.probe.in_view(SETTINGS, "shown", Some(21));
        assert!(
            first > 0 && end < count && first + 3 < end,
            "page {page_top}, rows {first}..{end} of {count}"
        );
        let middle = first.midpoint(end);
        let key = format!("shown/{middle}");
        let before = bench
            .probe
            .line_view(SETTINGS, "shown", middle)
            .expect("a row");
        let top = bench.probe.list_top(SETTINGS, "shown");
        // A drop in the middle must not scroll to the old selection at the top.
        assert!(bench.probe.drag(
            SETTINGS,
            "shown",
            middle.cast_signed(),
            middle.cast_signed() + 1
        ));
        assert_eq!(
            bench.changes(),
            change(
                "shown",
                Change::Moved {
                    item: key.as_str().into(),
                    before: Some(viareto_ui_model::Key::new(format!("shown/{}", middle + 2))),
                }
            )
        );
        bench.update(
            |form| items(form, "shown").items.swap(middle, middle + 1),
            None,
        );
        let after = bench.probe.list_top(SETTINGS, "shown");
        assert!(
            (top - after).abs() < 1.0,
            "list jumped from {top} to {after}"
        );
        assert_eq!(
            Some(before),
            bench.probe.line_view(SETTINGS, "shown", middle + 1)
        );
        assert!(bench.changes().is_empty());

        // The same arrow now belongs to the new position. No click on
        // the name or check box is needed first.
        assert!(bench.probe.press(SETTINGS, &format!("move-up:{key}")));
        let neighbor = viareto_ui_model::Key::new(format!("shown/{}", middle + 1));
        assert_eq!(
            bench.changes(),
            change(
                "shown",
                Change::Moved {
                    item: key.as_str().into(),
                    before: Some(neighbor),
                }
            )
        );
        bench.update(
            |form| {
                let list = items(form, "shown");
                list.items.swap(middle, middle + 1);
                list.selected = vec![key.as_str().into()];
            },
            None,
        );
        assert!((bench.probe.list_top(SETTINGS, "shown") - top).abs() < 1.0);
        assert!((bench.probe.scroll(SETTINGS, 0.0) - page_top).abs() < 1.0);

        // Option+Down reveals the moved line as it crosses the bottom edge.
        let [_, end, _] = bench.probe.in_view(SETTINGS, "shown", None);
        for at in middle..end {
            bench
                .probe
                .key_in_list(SETTINGS, "shown", DOWN, &[Modifier::Alt]);
            assert!(matches!(bench.changes().as_slice(),
                [(_, Change::Moved { item, .. })] if item.as_str() == key
            ));
            bench.update(|form| items(form, "shown").items.swap(at, at + 1), None);
        }
        let [start, after, _] = bench.probe.in_view(SETTINGS, "shown", None);
        assert!(
            start > first && start <= middle && after > end,
            "expected to reveal row {end} after {first}..{end}, got {start}..{after}"
        );
        assert!((bench.probe.scroll(SETTINGS, 0.0) - page_top).abs() < 1.0);
    }

    // Times the native update alone. The wait between frames is outside the measurement.
    fn time_order(bench: &mut Bench) {
        bench.settings("browsers", many_browsers);
        let [first, end, _] = bench.probe.in_view(SETTINGS, "shown", Some(21));
        let middle = first.midpoint(end);
        let mut times = Vec::new();
        for _ in 0..20 {
            let screen = bench.screen.as_mut().expect("settings");
            let Content::Form(mut form) = screen.frame().content.clone() else {
                unreachable!()
            };
            items(&mut form, "shown").items.swap(middle, middle + 1);
            let Control::Choice { options, .. } = &mut row(&mut form, "primary").control else {
                unreachable!()
            };
            options.swap(1, 2);
            let frame = screen.update(Content::Form(form), None).expect("a change");
            let start = Instant::now();
            bench.probe.draw_now(frame);
            times.push(start.elapsed());
            bench.wait();
        }
        times.sort();
        println!(
            "20 moves in 32 browser rows, median {:?}, slowest {:?}",
            times[10], times[19]
        );
    }

    fn a_list_is_ordered_by_mouse_and_keyboard(bench: &mut Bench) {
        const UP: u16 = 126;
        const DOWN: u16 = 125;
        let moved = |item: &str, before: Option<&str>| {
            change(
                "shown",
                Change::Moved {
                    item: item.into(),
                    before: before.map(Into::into),
                },
            )
        };
        bench.settings("browsers", |form| items(form, "shown").selected.clear());
        assert!(bench.probe.drag(SETTINGS, "shown", 1, 0));
        assert_eq!(
            bench.changes(),
            moved("shown/chrome:work", Some("shown/firefox"))
        );

        // A drop on the next row must move down. Inserting just above
        // it would leave the order unchanged.
        assert!(bench.probe.drag(SETTINGS, "shown", 0, 1));
        assert_eq!(bench.changes(), moved("shown/firefox", None));
        assert!(bench.probe.select_line(SETTINGS, "shown", 0));
        let selected = Change::Selected(vec!["shown/firefox".into()]);
        assert_eq!(bench.changes(), change("shown", selected));
        // Each arrow belongs to its row even with another row selected.
        assert!(!bench.probe.press(SETTINGS, "move-up:shown"));
        assert!(bench.probe.press(SETTINGS, "move-up:shown/chrome:work"));
        assert_eq!(
            bench.changes(),
            moved("shown/chrome:work", Some("shown/firefox"))
        );
        assert!(bench.probe.press(SETTINGS, "move-down:shown/chrome:work"));
        assert_eq!(bench.changes(), []);
        assert!(bench.probe.press(SETTINGS, "move-up:shown/firefox"));
        assert_eq!(bench.changes(), []);
        assert!(bench.probe.press(SETTINGS, "move-down:shown/firefox"));
        assert_eq!(bench.changes(), moved("shown/firefox", None));
        let alt = [Modifier::Alt];
        bench.probe.key_in_list(SETTINGS, "shown", DOWN, &alt);
        assert_eq!(bench.changes(), moved("shown/firefox", None));
        // It is the first one already.
        bench.probe.key_in_list(SETTINGS, "shown", UP, &alt);
        assert_eq!(bench.changes(), []);
        bench.probe.key_in_list(SETTINGS, "shown", SPACE, &[]);
        assert_eq!(
            bench.changes(),
            change("shown/firefox/on", Change::Switched(false))
        );

        let menu = bench.probe.line_menu(SETTINGS, "shown", 1, Some("Move Up"));
        assert_eq!(menu, ["Move Up", "Move Down (disabled)"]);
        assert_eq!(
            bench.changes(),
            moved("shown/chrome:work", Some("shown/firefox"))
        );
    }

    fn lines_are_removed_from_a_list(bench: &mut Bench) {
        // A list that comes first is named by its title.
        bench.settings("browsers", |_| {});
        let lines = bench.lines();
        assert!(
            lines.contains(&"Alternative browsers:".to_owned()),
            "{lines:#?}"
        );
        assert!(!lines.contains(&"Shown browsers:".to_owned()), "{lines:#?}");
        bench.settings("links", |_| {});
        assert!(bench.lines().contains(&"(Remove) (disabled)".to_owned()));
        assert!(bench.probe.select_line(SETTINGS, "expand-hosts", 0));
        bench.changes();
        assert!(bench.lines().contains(&"(Remove)".to_owned()));
        bench.probe.key_in_list(SETTINGS, "expand-hosts", 51, &[]);
        let removed = Change::Removed(vec!["expand-hosts/0".into()]);
        assert_eq!(bench.changes(), change("expand-hosts", removed));
        bench.update(|form| items(form, "expand-hosts").items.clear(), None);
        let lines = bench.lines();
        assert!(lines.contains(&"None".to_owned()), "{lines:#?}");
        assert!(lines.contains(&"(Remove) (disabled)".to_owned()));
    }

    fn dialogs_are_sheets_and_alerts(bench: &mut Bench) {
        bench.settings("advanced", |_| {});
        let dialogs = samples::dialogs();
        let alert = dialogs
            .iter()
            .find(|(_, dialog)| matches!(dialog, Dialog::Alert(_)))
            .map(|(_, dialog)| dialog.clone());
        bench.update(|_| {}, alert);
        let (title, buttons) = bench.probe.alert(SETTINGS).expect("the alert is there");
        assert_eq!(title, "Remove all rules?");
        // Return must not delete anything.
        let expected = [("Cancel", "\u{1b}"), ("Remove All", "")];
        assert_eq!(
            buttons,
            expected.map(|(title, key)| (title.to_owned(), key.to_owned()))
        );
        assert!(bench.probe.answer(SETTINGS, 1));
        assert_eq!(
            bench.changes(),
            change("confirm", Change::Pressed(Vec::new()))
        );
        bench.update(|_| {}, None);

        let field = |typed: &str, problem: Option<&str>| {
            let text = TextField {
                text: typed.into(),
                ..TextField::default()
            };
            let mut row = Row::new("host", "Host", Control::Text(text));
            row.problem = problem.map(str::to_owned);
            Dialog::Sheet(Sheet {
                title: "Add".into(),
                sections: vec![Section::new(vec![row])],
                buttons: vec![Button::new("add", "Add").role(ButtonRole::Default)],
            })
        };
        bench.update(|_| {}, Some(field("", None)));
        assert_eq!(bench.lines(), ["Add", "Host:", "Host = \"\"", "(Add)"]);
        assert!(bench.probe.focus(SETTINGS, "host"));
        bench.probe.write(SETTINGS, "x");
        assert_eq!(bench.changes(), change("host", Change::Typed("x".into())));
        bench.update(|_| {}, Some(field("x", Some("That is no host."))));
        // The field is the same one, so the user goes on typing.
        bench.probe.write(SETTINGS, "y");
        assert_eq!(bench.changes(), change("host", Change::Typed("xy".into())));
        assert!(bench.lines().contains(&"That is no host.".to_owned()));
        bench.probe.press(SETTINGS, "add");
        assert_eq!(bench.changes(), change("add", Change::Pressed(Vec::new())));
        bench.update(|_| {}, None);
        assert!(bench.lines().len() > 4, "the window is in front again");
    }

    fn nothing_in_the_settings_is_cut_off(bench: &mut Bench) {
        for page in [
            "general",
            "browsers",
            "picker",
            "links",
            "shortcuts",
            "diagnostics",
            "advanced",
        ] {
            bench.settings(page, |_| {});
            let Content::Form(form) = &bench.screen.as_ref().unwrap().frame().content else {
                unreachable!("the window has a form");
            };
            let page = form.pages.iter().find(|other| other.key.as_str() == page);
            let rows = page
                .unwrap()
                .sections
                .iter()
                .flat_map(|section| &section.rows);
            let keys: Vec<&str> = rows
                .filter(|row| !matches!(row.control, Control::Buttons(_) | Control::Note { .. }))
                .map(|row| row.key.as_str())
                .collect();
            // A page that is higher than the screen scrolls.
            let mut hidden = keys.clone();
            for down in [0.0, 10_000.0] {
                bench.probe.scroll(SETTINGS, down);
                let (areas, [width, height]) = bench.probe.areas(SETTINGS, &keys);
                assert_eq!(areas.len(), keys.len(), "{keys:?}");
                for (key, [x, y, w, h]) in keys.iter().zip(&areas) {
                    assert!(*x >= 20.0 && x + w <= width - 20.0, "{key}: {areas:?}");
                    assert!(*w > 10.0 && *h > 10.0, "{key}: {areas:?}");
                    if *y >= 10.0 && y + h <= height - 10.0 {
                        hidden.retain(|other| other != key);
                    }
                }
            }
            assert!(hidden.is_empty(), "{hidden:?}");
        }
    }

    /// The number of the key that types an O on most keyboards.
    const O: u16 = 31;
    const BACKSPACE: u16 = 51;
    const CONTROL_ALT: [Modifier; 2] = [Modifier::Control, Modifier::Alt];

    fn combination(held: &[Modifier], place: &'static str) -> Shortcut {
        Shortcut::new(held, KeyName::Place(place))
    }

    fn a_shortcut_is_recorded(bench: &mut Bench) {
        const MENU: &str = "key-menu";
        let has = |bench: &Bench, line: &str| bench.lines().contains(&line.to_owned());
        let press = |bench: &Bench, code, held: &[Modifier]| {
            bench.probe.key_in_app(SETTINGS, code, held, true, false);
        };
        let release = |bench: &Bench, code, held: &[Modifier]| {
            bench.probe.key_in_app(SETTINGS, code, held, false, false);
        };
        bench.settings("shortcuts", |_| {});
        for line in [
            "(Open the menu: None)",
            "(Open the copied link: ⌃⌥O)",
            "(Clear: Open the copied link)",
            "Another shortcut of Viareto uses these keys.",
        ] {
            assert!(has(bench, line), "{line}: {:#?}", bench.lines());
        }
        assert!(!has(bench, "(Clear: Open the menu)"));

        assert!(bench.probe.press(SETTINGS, MENU));
        assert!(has(bench, "(Open the menu: Press the keys)"));
        bench.probe.hold_in_app(SETTINGS, &[Modifier::Control]);
        assert!(has(bench, "(Open the menu: ⌃)"));
        bench.probe.hold_in_app(SETTINGS, &CONTROL_ALT);
        press(bench, O, &CONTROL_ALT);
        bench
            .probe
            .key_in_app(SETTINGS, O, &CONTROL_ALT, true, true);
        assert!(has(bench, "(Open the menu: ⌃⌥O)"));
        // The keyboard still repeats the keys, and the system would take that
        // for a press of the new shortcut.
        assert_eq!(bench.changes(), []);
        release(bench, O, &CONTROL_ALT);
        let open = combination(&CONTROL_ALT, "KeyO");
        assert_eq!(
            bench.changes(),
            change(MENU, Change::Recorded(Some(open.clone())))
        );
        // The recording is over.
        press(bench, O, &CONTROL_ALT);
        release(bench, O, &CONTROL_ALT);
        assert_eq!(bench.changes(), []);

        // The Escape key gives the old one back, and so does another page.
        let recorded = |form: &mut Form| {
            if let Control::Shortcut(recorder) = &mut row(form, MENU).control {
                recorder.shortcut = Some(open.clone());
            }
        };
        bench.update(recorded, None);
        assert!(bench.probe.press(SETTINGS, MENU));
        press(bench, ESCAPE, &[]);
        assert!(has(bench, "(Open the menu: ⌃⌥O)"));
        assert!(bench.probe.press(SETTINGS, MENU));
        bench.update(|form| form.page = "general".into(), None);
        press(bench, O, &CONTROL_ALT);
        release(bench, O, &CONTROL_ALT);
        assert_eq!(bench.changes(), []);
        bench.update(|form| form.page = "shortcuts".into(), None);

        // Two ways to remove it.
        assert!(bench.probe.press(SETTINGS, MENU));
        press(bench, BACKSPACE, &[]);
        assert_eq!(bench.changes(), change(MENU, Change::Recorded(None)));
        assert!(has(bench, "(Open the menu: None)"));
        bench.update(
            |form| row(form, MENU).problem = Some("Not now.".into()),
            None,
        );
        assert!(bench.probe.press(SETTINGS, "remove:key-open-copied"));
        assert_eq!(
            bench.changes(),
            change("key-open-copied", Change::Recorded(None))
        );
        // A key without a place, such as the one for the volume, is no
        // shortcut.
        assert!(bench.probe.press(SETTINGS, MENU));
        press(bench, 72, &CONTROL_ALT);
        release(bench, 72, &CONTROL_ALT);
        assert!(has(bench, "(Open the menu: Press the keys)"));
        MacShell.hide(SETTINGS);
        bench.wait();
    }

    fn pressed_keys(key: &str) -> Signal {
        Signal::Shortcut {
            key: key.into(),
            closed_menu: false,
        }
    }

    /// What the shell has told about shortcuts since the last call.
    fn heard(bench: &Bench) -> Vec<Signal> {
        bench.wait();
        let mut signals = std::mem::take(&mut *bench.signals.borrow_mut());
        signals.retain(|signal| matches!(signal, Signal::Listening(_) | Signal::Shortcut { .. }));
        signals
    }

    fn listening(entries: &[(&str, &Shortcut, Result<(), Taken>)]) -> Vec<Signal> {
        let listened = entries.iter().map(|(key, shortcut, result)| Listened {
            key: (*key).into(),
            shortcut: (*shortcut).clone(),
            result: result.clone(),
        });
        vec![Signal::Listening(listened.collect())]
    }

    fn shortcuts_work_until_they_are_changed(bench: &mut Bench) {
        let menu = combination(&CONTROL_ALT, "KeyM");
        let open = combination(&CONTROL_ALT, "KeyO");
        let taken = vec![(open.clone(), Taken::ByApp)];
        bench.probe.pretend_hot_keys(Some(taken));
        // The recorder of the last test has answered as well.
        heard(bench);
        MacShell.listen(&[("menu".into(), menu.clone()), ("open".into(), open.clone())]);
        assert_eq!(
            heard(bench),
            listening(&[("menu", &menu, Ok(())), ("open", &open, Err(Taken::ByApp))])
        );
        assert!(bench.probe.press_hot_key(&menu));
        assert_eq!(heard(bench), [pressed_keys("menu")]);
        assert!(!bench.probe.press_hot_key(&open));

        // The other app is gone, and the two commands change their keys.
        bench.probe.pretend_hot_keys(Some(Vec::new()));
        MacShell.listen(&[("menu".into(), open.clone()), ("open".into(), menu.clone())]);
        assert_eq!(
            heard(bench),
            listening(&[("menu", &open, Ok(())), ("open", &menu, Ok(()))])
        );
        assert!(bench.probe.press_hot_key(&menu));
        assert_eq!(heard(bench), [pressed_keys("open")]);

        // While the user records, the keys go to the window.
        bench.settings("shortcuts", |_| {});
        assert!(bench.probe.press(SETTINGS, "key-menu"));
        assert!(!bench.probe.press_hot_key(&menu));
        bench.probe.key_in_app(SETTINGS, ESCAPE, &[], true, false);
        assert!(bench.probe.press_hot_key(&menu));
        MacShell.hide(SETTINGS);

        MacShell.listen(&[]);
        assert_eq!(heard(bench).pop(), listening(&[]).pop());
        assert!(!bench.probe.press_hot_key(&menu));
    }

    fn a_service_hands_over_the_links_of_a_selection(bench: &mut Bench) {
        let chosen = |bench: &Bench, selection: &[Handed<'_>], asks: bool| -> Vec<Piece> {
            bench.signals.borrow_mut().clear();
            bench.probe.choose_service(selection, asks);
            let mut signals = std::mem::take(&mut *bench.signals.borrow_mut());
            let Some(Signal::Selected(selected)) = signals.pop() else {
                panic!("the shell tells of the selection: {signals:?}");
            };
            assert_eq!(signals, []);
            assert_eq!(selected.ask, asks);
            selected.pieces
        };
        let words = |text: &str| Piece::Text(text.to_owned());
        let link = |link: &str| Piece::Link(link.to_owned());

        let plain = "See https://a.example/.";
        for asks in [false, true] {
            assert_eq!(chosen(bench, &[Handed::Text(plain)], asks), [words(plain)]);
        }
        // The words hide the address, and a part of them is bold.
        let rtf = r#"{\rtf1\ansi See {\field{\*\fldinst{HYPERLINK "https://b.example/x"}}{\fldrslt the {\b page}}} or https://a.example/.}"#;
        let formatted = [
            Handed::Rtf(rtf),
            Handed::Text("See the page or https://a.example/."),
        ];
        assert_eq!(
            chosen(bench, &formatted, false),
            [
                words("See "),
                link("https://b.example/x"),
                words(" or https://a.example/.")
            ]
        );
        // A click with the right button on a link in a browser.
        let alone = [
            Handed::Link("https://c.example/?a=1"),
            Handed::Text("the page"),
        ];
        assert_eq!(
            chosen(bench, &alone, false),
            [link("https://c.example/?a=1"), words("the page")]
        );
        assert_eq!(chosen(bench, &[], false), []);
        // A format that nobody can read leaves the words.
        let broken = [Handed::Rtf("not RTF"), Handed::Text(plain)];
        assert_eq!(chosen(bench, &broken, false), [words(plain)]);
    }

    fn a_page_comes_from_another_device(bench: &mut Bench) {
        const PAGE: &str = "NSUserActivityTypeBrowsingWeb";
        bench.signals.borrow_mut().clear();
        let link = "https://a.example/b?c=1";
        assert!(bench.probe.hand_over(PAGE, Some(link)));
        let signals = std::mem::take(&mut *bench.signals.borrow_mut());
        let [Signal::Arrived(arrived)] = &signals[..] else {
            panic!("one page arrives: {signals:?}");
        };
        assert_eq!(arrived.links, [link]);
        assert_eq!(arrived.origin, Origin::Handoff);
        assert_eq!(arrived.sender, Sender::OtherDevice);

        assert!(!bench.probe.hand_over(PAGE, None));
        assert!(!bench.probe.hand_over("com.example.writing", Some(link)));
        assert_eq!(*bench.signals.borrow(), []);
    }

    /// The only test that takes keys of the real keyboard, for a moment, and
    /// they are ones that nobody uses.
    fn the_system_listens_for_the_keys(bench: &mut Bench) {
        let all = [
            Modifier::Control,
            Modifier::Alt,
            Modifier::Shift,
            Modifier::Command,
        ];
        let free = combination(&all, "F20");
        // Command+Option+Escape is always on.
        let quit = combination(&[Modifier::Command, Modifier::Alt], "Escape");
        let missing = combination(&all, "F24");
        bench.probe.pretend_hot_keys(None);
        MacShell.listen(&[
            ("free".into(), free.clone()),
            ("quit".into(), quit.clone()),
            ("twice".into(), free.clone()),
            ("missing".into(), missing.clone()),
        ]);
        let why = Taken::NoKeyCode;
        assert_eq!(
            heard(bench),
            listening(&[
                ("free", &free, Ok(())),
                ("quit", &quit, Err(Taken::BySystem)),
                ("twice", &free, Err(Taken::ByApp)),
                ("missing", &missing, Err(why)),
            ])
        );
        assert!(bench.probe.press_hot_key(&free));
        assert_eq!(heard(bench), [pressed_keys("free")]);
        // The keys are free again at once.
        MacShell.listen(&[]);
        MacShell.listen(&[("other".into(), free.clone())]);
        let mut signals = heard(bench);
        assert_eq!(signals.pop(), listening(&[("other", &free, Ok(()))]).pop());
        MacShell.listen(&[]);
        bench.wait();
        bench.probe.pretend_hot_keys(Some(Vec::new()));
    }

    /// The command that opens the menu in the tests with real keys.
    const REAL_MENU: &str = "real menu";

    /// What the user does while the program works.
    fn while_it_works(bench: &Bench, does: impl FnOnce() + Send + 'static) {
        let user = std::thread::spawn(move || {
            does();
            pause();
        });
        while !user.is_finished() {
            bench.probe.work(Duration::from_millis(50));
        }
        user.join().expect("the user is done");
    }

    fn pause() {
        std::thread::sleep(Duration::from_millis(600));
    }

    fn short_drags_reorder_visible_browsers(bench: &mut Bench) {
        bench.settings("browsers", many_browsers);
        bench.probe.work(Duration::from_millis(400));
        // On a short display the page itself clips most of the table.
        let page_top = bench.probe.scroll(SETTINGS, 290.0);
        let [first, end, _] = bench.probe.in_view(SETTINGS, "shown", Some(21));
        assert!(first > 0 && end >= first + 4, "visible rows {first}..{end}");
        let middle = first.midpoint(end);
        let top = bench.probe.list_top(SETTINGS, "shown");
        let key = |number| viareto_ui_model::Key::new(format!("shown/{number}"));
        let upper = middle - 1;
        bench.changes();
        for (from, to, before) in [(middle, upper, upper), (upper, middle, middle + 1)] {
            let points = bench.probe.drag_points(SETTINGS, "shown", [from, to]);
            while_it_works(bench, move || drag_for_real(points));
            let mut changes = bench.changes();
            changes.retain(|(_, change)| !matches!(change, Change::Selected(_)));
            assert_eq!(
                changes,
                change(
                    "shown",
                    Change::Moved {
                        item: key(middle),
                        before: Some(key(before)),
                    }
                ),
                "drag {from} to {to} at {points:?}"
            );
            bench.update(
                |form| {
                    let list = items(form, "shown");
                    list.items.swap(from, to);
                    list.selected = vec![key(middle)];
                },
                None,
            );
            assert!((top - bench.probe.list_top(SETTINGS, "shown")).abs() < 1.0);
            assert!((page_top - bench.probe.scroll(SETTINGS, 0.0)).abs() < 1.0);
        }
        MacShell.hide(SETTINGS);
        bench.wait();
    }

    fn clicks_close_the_status_menu_without_a_command(bench: &mut Bench) {
        let surface = Surface::TrayMenu;
        MacShell.listen(&[]);
        MacShell.hide(surface);
        let Content::Tray(mut tray) = samples::content(surface) else {
            unreachable!()
        };
        tray.visible = true;
        bench.show(surface, Content::Tray(tray.clone()));
        // Give the menu bar host time to position the new item.
        bench.probe.work(Duration::from_millis(500));
        let [icon, outside] = bench.probe.status_points();
        for (index, target) in [outside, icon].into_iter().enumerate() {
            tray.entries.push(Entry::Heading(format!("Update {index}")));
            let frame = Screen::new(surface, Content::Tray(tray.clone()))
                .unwrap()
                .frame()
                .clone();
            while_it_works(bench, move || {
                click_status(icon, true);
                // Simulate the refresh triggered by opening the menu.
                MacShell.show(&frame);
                click_status(target, false);
            });
            assert!(bench.probe.menu().contains(&format!("Update {index}")));
            assert!(bench.used().is_empty());
        }
    }

    /// Needs a computer that nobody uses: it presses real keys, and the menu
    /// is on the screen.
    fn real_keys_open_and_close_the_menu(bench: &mut Bench) {
        const F19: u16 = 80;
        const F20: u16 = 90;
        const ALL: [Modifier; 4] = [
            Modifier::Control,
            Modifier::Alt,
            Modifier::Shift,
            Modifier::Command,
        ];
        let used = |bench: &Bench| {
            let mut signals = std::mem::take(&mut *bench.signals.borrow_mut());
            signals.retain(|signal| !matches!(signal, Signal::Listening(_)));
            signals
        };
        let closes = |key: &str| Signal::Shortcut {
            key: key.into(),
            closed_menu: true,
        };
        let opens = Signal::Opening(Surface::TrayMenu);
        for visible in [true, false] {
            let mut content = samples::content(Surface::TrayMenu);
            if let Content::Tray(tray) = &mut content {
                tray.visible = visible;
            }
            bench.show(Surface::TrayMenu, content);
            MacShell.listen(&[
                (REAL_MENU.into(), combination(&ALL, "F20")),
                ("open".into(), combination(&ALL, "F19")),
                ("letter".into(), combination(&CONTROL_ALT, "KeyO")),
            ]);
            bench.probe.work(Duration::from_secs(1));
            used(bench);
            // Both kinds of keys work without the menu.
            while_it_works(bench, || {
                press_for_real(F19, &ALL, 0);
                press_for_real(O, &CONTROL_ALT, 0);
            });
            assert_eq!(used(bench), [pressed_keys("open"), pressed_keys("letter")]);
            while_it_works(bench, || {
                // The menu opens once, however long the keys are down.
                press_for_real(F20, &ALL, 25);
                pause();
                press_for_real(F20, &ALL, 0);
                pause();
                press_for_real(F20, &ALL, 0);
                pause();
                press_for_real(F19, &ALL, 0);
                pause();
                press_for_real(F20, &ALL, 0);
                pause();
                press_for_real(ESCAPE, &[], 0);
            });
            assert_eq!(
                used(bench),
                [
                    pressed_keys(REAL_MENU),
                    opens.clone(),
                    closes(REAL_MENU),
                    pressed_keys(REAL_MENU),
                    opens.clone(),
                    closes("open"),
                    pressed_keys(REAL_MENU),
                    opens.clone(),
                ]
            );
        }
        // The arrow keys choose in the menu. Where they begin depends on the
        // place of the pointer.
        while_it_works(bench, || {
            press_for_real(F20, &ALL, 0);
            pause();
            for code in [DOWN, DOWN, RETURN] {
                press_for_real(code, &[], 0);
            }
        });
        let used = used(bench);
        let serial = bench.screen.as_ref().unwrap().frame().serial;
        let chosen = used.iter().filter(|signal| {
            matches!(
                signal,
                Signal::Used(Event {
                    surface: Surface::TrayMenu,
                    serial: seen,
                    action: Action::Used(_, Change::Pressed(_)),
                }) if *seen == serial
            )
        });
        assert_eq!(chosen.count(), 1, "one entry of the menu: {used:?}");
    }

    fn escape_reaches_the_visible_panel(bench: &mut Bench) {
        bench.picker(|_| {});
        while_it_works(bench, || press_for_real(ESCAPE, &[], 0));
        assert_eq!(bench.used(), pressed("dismissed", &[]));
        MacShell.hide(Surface::Picker);
        bench.wait();
        assert!(!bench.probe.is_open());
        assert!(!bench.probe.picker_has_keyboard());
    }

    fn leaving_the_visible_panel_removes_the_highlight(bench: &mut Bench) {
        for quiet in [false, true] {
            bench.probe.position_before_picker();
            bench.picker(|picker| picker.quiet = quiet.then(|| "Click for keys".into()));
            let [x, y] = bench.probe.picker_clearance();
            for gap in [x, y] {
                assert!(
                    (-6.5..=-5.5).contains(&gap),
                    "expected an empty corner: {x}, {y}"
                );
            }
            bench.probe.work(Duration::from_millis(300));
            assert_eq!(bench.probe.marked(), None);
            assert!(bench.probe.ignores_click(0.0));
            let name = "Chrome, profile Work";
            bench.probe.move_over_picker(Some(name));
            assert_eq!(bench.probe.marked().as_deref(), Some(name));
            bench.probe.move_over_picker(None);
            assert_eq!(bench.probe.marked(), None);
            assert!(bench.used().is_empty());
        }
        MacShell.hide(Surface::Picker);
        bench.wait();
    }

    // Have AppKit transfer the keyboard between two real windows. The old
    // panel tried to take it back during the first two seconds.
    fn a_visible_picker_yields_the_keyboard(bench: &mut Bench) {
        let settings = Screen::new(SETTINGS, samples::content(SETTINGS)).unwrap();
        MacShell.show(settings.frame());
        bench.wait();
        assert!(bench.probe.window_visible(SETTINGS));
        bench.picker(|picker| picker.quiet = Some("Click for keys".into()));
        assert!(!bench.probe.window_visible(SETTINGS));
        assert!(!bench.probe.picker_has_keyboard());
        bench.probe.point_at("Chrome, profile Work");
        assert_eq!(
            bench.probe.marked().as_deref(),
            Some("Chrome, profile Work")
        );
        bench.probe.point_at("copy");
        assert!(bench.probe.highlighted_action("copy"));
        assert_eq!(bench.probe.marked(), None);
        assert!(!bench.probe.picker_has_keyboard());
        assert!(bench.used().is_empty());
        MacShell.hide(Surface::Picker);
        MacShell.show(settings.frame());
        bench.wait();
        assert!(bench.probe.window_visible(SETTINGS));
        bench.picker(|_| {});
        assert!(!bench.probe.window_visible(SETTINGS));
        assert!(bench.probe.is_open());
        MacShell.show(settings.frame());
        bench.probe.work(Duration::from_millis(300));
        assert_eq!(bench.used(), pressed("focus-lost", &[]));
        assert!(bench.probe.window_visible(SETTINGS));
        MacShell.hide(Surface::Picker);
        MacShell.hide(SETTINGS);
        bench.wait();
        assert!(!bench.probe.is_open());
        assert!(bench.used().is_empty());
    }

    fn real_keys_are_recorded(bench: &mut Bench) {
        bench.settings("shortcuts", |_| {});
        bench.probe.work(Duration::from_secs(1));
        for (code, held, place) in [
            (O, &CONTROL_ALT[..], "KeyO"),
            (O, &[Modifier::Command, Modifier::Alt], "KeyO"),
            (F5, &CONTROL_ALT, "F5"),
        ] {
            bench.changes();
            assert!(bench.probe.press(SETTINGS, "key-menu"));
            while_it_works(bench, move || press_for_real(code, held, 5));
            assert_eq!(
                bench.changes(),
                change("key-menu", Change::Recorded(Some(combination(held, place))))
            );
        }
        MacShell.listen(&[]);
        MacShell.hide(SETTINGS);
        bench.wait();
    }

    fn a_window_has_the_shortcuts_of_the_system(bench: &mut Bench) {
        bench.show(Surface::TrayMenu, samples::content(Surface::TrayMenu));
        let shortcuts = bench.probe.shortcuts();
        let has = |key: &str, title: &str| shortcuts.contains(&(key.to_owned(), title.to_owned()));
        assert!(
            has(",", "Settings…") && has("q", "Quit Viareto"),
            "{shortcuts:?}"
        );
        assert!(has("v", "Paste") && has("w", "Close") && has("a", "Select All"));
        assert!(!has("v", "Open Copied Link"));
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
        for topic in ["menu", "picker"] {
            std::fs::create_dir_all(folder.join(topic)).expect("the folder is there");
        }
        for name in ["tray-outline", "tray-filled"] {
            let icon = viareto_ui_model::Icon::Viareto(name.into());
            let file = folder.join(format!("menu/macos-{name}.png"));
            bench
                .probe
                .icon(&icon, 96.0, &file)
                .expect("the sign is written");
            println!("{}", file.display());
        }
        let app = viareto_ui_model::Icon::App {
            id: "Safari".into(),
            path: "/Applications/Safari.app".into(),
        };
        let mut content = samples::content(Surface::TrayMenu);
        if let Content::Tray(tray) = &mut content {
            for entry in &mut tray.entries {
                if let Entry::Command(command) = entry
                    && let Some(viareto_ui_model::Icon::App { .. }) = &command.icon
                {
                    command.icon = Some(app.clone());
                }
            }
        }
        bench.show(Surface::TrayMenu, content);
        for (title, name) in [
            ("Firefox", "browser"),
            ("Chrome, Work", "profile"),
            ("Ask Every Time", "ask"),
        ] {
            for (look, dark) in [("light", false), ("dark", true)] {
                let file = folder.join(format!("menu/macos-{name}-{look}.png"));
                bench
                    .probe
                    .draw_menu_icon(title, &file, dark)
                    .expect("the picture is written");
                println!("{}", file.display());
            }
        }
        for part in [
            "",
            "long-",
            "quiet-",
            "quiet-hover-",
            "quiet-copy-",
            "hover-",
            "exit-",
            "names-",
            "found-",
            "edit-",
            "no-link-",
        ] {
            bench.picker(|picker| match part {
                "edit-" | "no-link-" => {
                    let problem = (part == "no-link-").then_some("Begin with https://");
                    *picker = samples::editing_with_buttons(problem);
                    six(picker);
                }
                "names-" | "found-" => {
                    let list = if part == "names-" {
                        samples::list()
                    } else {
                        samples::filtered()
                    };
                    *picker = list;
                    for entry in &mut picker.entries {
                        entry.icon = app.clone();
                    }
                }
                _ => {
                    six(picker);
                    if part == "long-" {
                        picker.link = Some(format!(
                            "https://links.example/guide/getting-started?search={}#last-chapter",
                            "abcd".repeat(1024)
                        ));
                    }
                    if part.starts_with("quiet-") {
                        picker.quiet = Some("Click here to use the keys".into());
                    }
                }
            });
            match part {
                "quiet-hover-" | "hover-" => bench.probe.point_at("Preview"),
                "exit-" => {
                    bench.probe.point_at("Preview");
                    bench.probe.leave_picker();
                }
                "quiet-copy-" => bench.probe.point_at("copy"),
                _ => {}
            }
            for (look, dark) in [("light", false), ("dark", true)] {
                let file = folder.join(format!("picker/macos-{part}{look}.png"));
                bench
                    .probe
                    .picture(&file, dark)
                    .expect("the picture is written");
                println!("{}", file.display());
            }
        }
    }

    /// The code is a window of its own.
    fn picture_of_code(bench: &mut Bench, folder: &Path) {
        bench.picker(|picker| *picker = samples::with_code(1));
        for (look, dark) in [("light", false), ("dark", true)] {
            let file = folder.join(format!("picker/macos-code-{look}.png"));
            let taken = bench.probe.picture_of_code(&file, dark);
            taken.expect("the picture is written");
            println!("{}", file.display());
        }
    }

    fn time(bench: &mut Bench, started: Instant) {
        let surface = Surface::TrayMenu;
        let menu = Screen::new(surface, samples::content(surface)).unwrap();
        MacShell.show(menu.frame());
        while bench.probe.menu().is_empty() {
            assert!(started.elapsed() < Duration::from_secs(10));
            bench.probe.wait(Duration::from_millis(1));
        }
        println!("shell and first menu: {:?}", started.elapsed());
        if let Content::Picker(mut picker) = samples::content(Surface::Picker) {
            six(&mut picker);
            let start = Instant::now();
            MacShell.prepare(&picker);
            while bench.probe.picker_buttons("Calendar", "copy").is_none() {
                assert!(start.elapsed() < Duration::from_secs(10));
                bench.probe.wait(Duration::from_millis(1));
            }
            println!("got ready in: {:?}", start.elapsed());
        }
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
                    assert!(start.elapsed() < Duration::from_secs(10));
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

    /// Show one sample destination without taking the keyboard or sending
    /// input. Report only the offsets and opacity, never screen coordinates.
    fn motion(bench: &mut Bench) {
        bench.probe.appear();
        bench.picker(|picker| {
            picker.entries.truncate(1);
            picker.quiet = Some("Preview".into());
        });
        let [x, y] = bench.probe.picker_clearance();
        println!("distance to panel edges in points: {x}, {y}");
        for showing in [true, false] {
            if !showing {
                MacShell.hide(Surface::Picker);
            }
            let start = Instant::now();
            loop {
                bench.probe.wait(Duration::from_millis(8));
                let (visible, passive, alpha) = bench.probe.picker_appearance();
                println!(
                    "{:?} visible={visible} passive={passive} alpha={alpha:.2}",
                    start.elapsed()
                );
                assert!(!bench.probe.picker_has_keyboard());
                if showing && visible && alpha == 1.0 {
                    assert!(!passive);
                    break;
                }
                if !showing && !visible {
                    return;
                }
                if !showing && !bench.probe.is_open() {
                    assert!(passive);
                }
                assert!(start.elapsed() < Duration::from_secs(3));
            }
        }
    }

    pub fn main() {
        let signals = Rc::new(RefCell::new(Vec::new()));
        let seen = Rc::clone(&signals);
        let hear = move |signal| {
            // The application answers these keys with the menu.
            if signal == pressed_keys(REAL_MENU) {
                MacShell.open_menu();
            }
            seen.borrow_mut().push(signal);
        };
        let started = Instant::now();
        let Some(probe) = Probe::start(hear) else {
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
                let folder = Path::new(arguments.get(1).expect("a folder"));
                pictures(&mut bench, folder);
                return picture_of_code(&mut bench, folder);
            }
            Some("time") => return time(&mut bench, started),
            Some("time-order") => return time_order(&mut bench),
            Some("motion") => return motion(&mut bench),
            _ => {}
        }
        for (name, test) in [
            (
                "the_menu_does_not_wait_for_the_picker",
                the_menu_does_not_wait_for_the_picker as fn(&mut Bench),
            ),
            ("the_keyboard_chooses", the_keyboard_chooses),
            (
                "cancel_and_focus_loss_are_different",
                cancel_and_focus_loss_are_different,
            ),
            ("held_keys_explain_themselves", held_keys_explain_themselves),
            (
                "the_entries_stand_side_by_side",
                the_entries_stand_side_by_side,
            ),
            (
                "all_nine_browsers_stay_visible_after_a_long_link",
                all_nine_browsers_stay_visible_after_a_long_link,
            ),
            (
                "long_links_keep_the_same_compact_row",
                long_links_keep_the_same_compact_row,
            ),
            (
                "long_links_fit_in_their_own_line_and_in_the_editor",
                long_links_fit_in_their_own_line_and_in_the_editor,
            ),
            (
                "the_prepared_buttons_serve_the_first_and_later_links",
                the_prepared_buttons_serve_the_first_and_later_links,
            ),
            (
                "the_mouse_and_the_context_menu_choose",
                the_mouse_and_the_context_menu_choose,
            ),
            (
                "the_picker_closes_and_an_update_keeps_the_focus",
                the_picker_closes_and_an_update_keeps_the_focus,
            ),
            ("waiting_links_are_a_list", waiting_links_are_a_list),
            ("a_quiet_picker_says_so", a_quiet_picker_says_so),
            (
                "a_background_link_puts_settings_away",
                a_background_link_puts_settings_away,
            ),
            (
                "a_quiet_picker_follows_only_the_pointer",
                a_quiet_picker_follows_only_the_pointer,
            ),
            (
                "pointing_at_an_action_does_not_press_it",
                pointing_at_an_action_does_not_press_it,
            ),
            ("the_pointer_marks_an_entry", the_pointer_marks_an_entry),
            (
                "the_picker_opens_unmarked_and_waits_for_a_choice",
                the_picker_opens_unmarked_and_waits_for_a_choice,
            ),
            (
                "leaving_the_picker_clears_the_mark_until_the_next_choice",
                leaving_the_picker_clears_the_mark_until_the_next_choice,
            ),
            (
                "a_late_tick_finishes_the_picker_fade",
                a_late_tick_finishes_the_picker_fade,
            ),
            (
                "a_fading_picker_releases_input_and_cannot_hide_a_new_link",
                a_fading_picker_releases_input_and_cannot_hide_a_new_link,
            ),
            (
                "a_double_click_on_a_link_chooses_nothing",
                a_double_click_on_a_link_chooses_nothing,
            ),
            (
                "escape_stops_a_pending_choice",
                escape_stops_a_pending_choice,
            ),
            ("a_browser_is_found_by_typing", a_browser_is_found_by_typing),
            (
                "the_link_is_changed_in_a_field",
                the_link_is_changed_in_a_field,
            ),
            ("the_link_is_shown_as_a_code", the_link_is_shown_as_a_code),
            (
                "the_check_box_makes_a_rule_of_the_choice",
                the_check_box_makes_a_rule_of_the_choice,
            ),
            (
                "a_long_list_of_browsers_scrolls",
                a_long_list_of_browsers_scrolls,
            ),
            (
                "a_further_link_replaces_no_control",
                a_further_link_replaces_no_control,
            ),
            (
                "a_further_link_moves_no_entry",
                a_further_link_moves_no_entry,
            ),
            (
                "a_picker_gets_ready_out_of_sight",
                a_picker_gets_ready_out_of_sight,
            ),
            (
                "an_open_menu_keeps_its_items_until_the_user_clicks_away",
                an_open_menu_keeps_its_items_until_the_user_clicks_away,
            ),
            (
                "a_click_in_the_front_app_closes_the_menu_without_switching_apps",
                a_click_in_the_front_app_closes_the_menu_without_switching_apps,
            ),
            (
                "the_menu_is_the_one_of_the_system",
                the_menu_is_the_one_of_the_system,
            ),
            (
                "a_service_hands_over_the_links_of_a_selection",
                a_service_hands_over_the_links_of_a_selection,
            ),
            (
                "a_page_comes_from_another_device",
                a_page_comes_from_another_device,
            ),
            ("a_shortcut_is_recorded", a_shortcut_is_recorded),
            (
                "shortcuts_work_until_they_are_changed",
                shortcuts_work_until_they_are_changed,
            ),
            (
                "the_system_listens_for_the_keys",
                the_system_listens_for_the_keys,
            ),
            (
                "the_settings_are_a_window_with_panes",
                the_settings_are_a_window_with_panes,
            ),
            (
                "an_update_puts_the_controls_back",
                an_update_puts_the_controls_back,
            ),
            ("a_time_is_changed", a_time_is_changed),
            (
                "a_field_keeps_what_the_user_types",
                a_field_keeps_what_the_user_types,
            ),
            (
                "browser_arrows_line_up_with_launch_arguments",
                browser_arrows_line_up_with_launch_arguments,
            ),
            (
                "moving_a_browser_keeps_the_list_in_place",
                moving_a_browser_keeps_the_list_in_place,
            ),
            (
                "a_list_is_ordered_by_mouse_and_keyboard",
                a_list_is_ordered_by_mouse_and_keyboard,
            ),
            (
                "lines_are_removed_from_a_list",
                lines_are_removed_from_a_list,
            ),
            (
                "dialogs_are_sheets_and_alerts",
                dialogs_are_sheets_and_alerts,
            ),
            (
                "nothing_in_the_settings_is_cut_off",
                nothing_in_the_settings_is_cut_off,
            ),
            (
                "a_window_has_the_shortcuts_of_the_system",
                a_window_has_the_shortcuts_of_the_system,
            ),
        ] {
            test(&mut bench);
            println!("test {name} ... ok");
        }
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none() {
            println!("skipped: the mouse and keyboard tests need a dedicated desktop");
            return;
        }
        assert!(may_press(), "the system lets this program press keys");
        // Close offscreen fixtures before switching to a real desktop.
        // Otherwise a click in the menu can also resign an old picker.
        for surface in Surface::ALL {
            MacShell.hide(surface);
        }
        bench.wait();
        bench.probe.appear();
        for (name, test) in [
            (
                "clicks_close_the_status_menu_without_a_command",
                clicks_close_the_status_menu_without_a_command as fn(&mut Bench),
            ),
            (
                "short_drags_reorder_visible_browsers",
                short_drags_reorder_visible_browsers,
            ),
            (
                "real_keys_open_and_close_the_menu",
                real_keys_open_and_close_the_menu,
            ),
            (
                "another_page_takes_the_keyboard",
                another_page_takes_the_keyboard,
            ),
            ("real_keys_are_recorded", real_keys_are_recorded),
            (
                "escape_reaches_the_visible_panel",
                escape_reaches_the_visible_panel,
            ),
            (
                "leaving_the_visible_panel_removes_the_highlight",
                leaving_the_visible_panel_removes_the_highlight,
            ),
            (
                "a_visible_picker_yields_the_keyboard",
                a_visible_picker_yields_the_keyboard,
            ),
        ] {
            test(&mut bench);
            // The next program would start with them.
            assert!(!holds_modifiers(), "the keys are released");
            println!("test {name} ... ok");
        }
    }
}
