//! Run on a test desktop with Qt 6, Kirigami and the KDE desktop style.
//! The thread which starts QApplication must run its event loop.

#[cfg(target_os = "linux")]
mod panel;
#[cfg(target_os = "linux")]
mod pointer;
#[cfg(target_os = "linux")]
mod session;

#[cfg(target_os = "linux")]
mod on {
    mod x11;

    use std::env;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::mpsc::{self, Receiver};
    use std::thread;
    use std::time::{Duration, Instant};

    use viareto_platform_kde::probe::{self, Operation};
    use viareto_platform_kde::{PlasmaShell, run};
    use viareto_ui_model::{
        Action, Change, Content, Control, Screen, Shell, Signal, Surface, samples,
    };

    const WAIT: Duration = Duration::from_secs(8);
    const SETTINGS: Surface = Surface::Settings;
    const WELCOME: Surface = Surface::Welcome;

    struct Stop;

    impl Drop for Stop {
        fn drop(&mut self) {
            PlasmaShell.quit();
        }
    }

    pub fn exercise() -> Result<(), &'static str> {
        let shots = match env::args().nth(1).as_deref() {
            Some("pictures") => Some((
                PathBuf::from(env::args_os().nth(2).unwrap()),
                env::args().nth(3).unwrap(),
            )),
            _ if env::var_os("VIARETO_TEST_PLASMA").is_some() => None,
            _ => {
                println!("Plasma window tests need VIARETO_TEST_PLASMA on a test desktop");
                return Ok(());
            }
        };
        assert!(
            env::var_os("VIARETO_TEST_SCREEN").is_some(),
            "use a test desktop"
        );
        let (send, receive) = mpsc::channel();
        // The socket already listens when the application starts the
        // engine. A question can thus precede the QML controller.
        let early = Screen::new(Surface::Picker, samples::content(Surface::Picker)).unwrap();
        PlasmaShell.show(early.frame());
        let tester = thread::spawn(move || {
            let _stop = Stop;
            if receive.recv_timeout(WAIT) != Ok(Signal::Started) {
                return Err("the desktop never became ready");
            }
            use_control(Surface::Picker, "firefox", Operation::Marked);
            use_control(Surface::Picker, "Return", Operation::Keys);
            expect(&receive, &early, "firefox", Change::Pressed(Vec::new()));
            PlasmaShell.hide(Surface::Picker);
            use_control(Surface::Picker, "", Operation::Hidden);
            test(&receive, shots);
            Ok(())
        });
        let result = run(move |signal| {
            let _ = send.send(signal);
        });
        let tested = tester.join().expect("the test thread");
        result?;
        tested?;
        println!("test plasma_windows_and_panel ... ok");
        Ok(())
    }

    fn test(receiver: &Receiver<Signal>, shots: Option<(PathBuf, String)>) {
        if env::var_os("VIARETO_TEST_KDE_X11").is_some() {
            x11::exercise(receiver, &shots);
            return;
        }
        if env::var_os("VIARETO_TEST_KDE_POINTER").is_some() {
            x11::no_xwayland_grab(receiver);
        }
        exercise_tray(receiver, &shots);
        exercise_picker(receiver, &shots);
        let mut settings = Screen::new(SETTINGS, samples::content(SETTINGS)).unwrap();
        PlasmaShell.show(settings.frame());
        use_control(SETTINGS, "start-at-login", Operation::Checked);
        if let Some((folder, look)) = &shots {
            picture(folder.join(samples::picture(SETTINGS, "linux-kde-qt", "general", look)));
        }
        use_control(SETTINGS, "start-at-login", Operation::Click);
        expect(
            receiver,
            &settings,
            "start-at-login",
            Change::Switched(false),
        );

        // Change another switch through the model. A local toggle alone
        // cannot make both of these assertions pass.
        let Content::Form(mut form) = settings.frame().content.clone() else {
            unreachable!()
        };
        for row in form.pages[0]
            .sections
            .iter_mut()
            .flat_map(|group| &mut group.rows)
        {
            if matches!(row.key.as_str(), "start-at-login" | "tray-visible") {
                row.control = Control::Switch(false);
            }
        }
        let next = settings.update(Content::Form(form), None).unwrap();
        PlasmaShell.show(next);
        use_control(SETTINGS, "tray-visible", Operation::Unchecked);
        use_control(SETTINGS, "start-at-login", Operation::Unchecked);
        use_control(SETTINGS, "language", Operation::LastChoice);
        expect(receiver, &settings, "language", Change::Chosen("ru".into()));
        use_control(SETTINGS, "become-default", Operation::Click);
        expect(
            receiver,
            &settings,
            "become-default",
            Change::Pressed(Vec::new()),
        );
        exercise_forms(receiver, &mut settings, &shots);
        exercise_tables(receiver, &shots);

        let welcome = Screen::new(WELCOME, samples::content(WELCOME)).unwrap();
        PlasmaShell.show(welcome.frame());
        use_control(WELCOME, "done", Operation::Visible);
        if let Some((folder, look)) = &shots {
            picture(folder.join(samples::picture(WELCOME, "linux-kde-qt", "", look)));
        }
        use_control(WELCOME, "done", Operation::Click);
        expect(receiver, &welcome, "done", Change::Pressed(Vec::new()));
        PlasmaShell.hide(WELCOME);
        exercise_windows(receiver, &shots);
        crate::session::exercise(receiver);
    }

    fn exercise_windows(receiver: &Receiver<Signal>, shots: &Pictures) {
        use viareto_ui_model::Extent;

        let mut settings = Screen::new(SETTINGS, samples::content(SETTINGS)).unwrap();
        let welcome = Screen::new(WELCOME, samples::content(WELCOME)).unwrap();
        let before = Extent {
            width: 850,
            height: 565,
        };
        let other = Extent {
            width: 706,
            height: 530,
        };
        PlasmaShell.size(&[(SETTINGS, before), (WELCOME, other)]);
        PlasmaShell.show(settings.frame());
        use_control(SETTINGS, "850x565", Operation::WindowSize);
        use_control(SETTINGS, "", Operation::Active);
        PlasmaShell.say(SETTINGS, "Settings updated");
        PlasmaShell.show(welcome.frame());
        use_control(WELCOME, "706x530", Operation::WindowSize);
        use_control(WELCOME, "", Operation::Active);

        // A redraw must not take focus from the other window.
        let mut form = form(&settings);
        form.title.push('!');
        PlasmaShell.pass("viareto-example-update");
        PlasmaShell.show(settings.update(Content::Form(form), None).unwrap());
        use_control(SETTINGS, "language", Operation::Visible);
        use_control(WELCOME, "", Operation::Active);
        // Only a compositor can grant activation. Exercise an opaque,
        // deliberately invalid token and check the normal request too.
        PlasmaShell.pass("viareto-example-window");
        PlasmaShell.show(settings.frame());
        use_control(SETTINGS, "language", Operation::Visible);
        PlasmaShell.show(settings.frame());
        use_control(SETTINGS, "", Operation::Active);
        PlasmaShell.hide(WELCOME);
        use_control(WELCOME, "", Operation::Hidden);
        use_control(SETTINGS, "612x504", Operation::Resize);
        use_control(SETTINGS, "612x504", Operation::WindowSize);
        PlasmaShell.hide(SETTINGS);
        let after = Extent {
            width: 612,
            height: 504,
        };
        assert_eq!(
            receiver.recv_timeout(WAIT),
            Ok(Signal::Sized(SETTINGS, after))
        );
        use_control(SETTINGS, "", Operation::Hidden);
        let settings = Screen::new(SETTINGS, samples::content(SETTINGS)).unwrap();
        PlasmaShell.show(settings.frame());
        use_control(SETTINGS, "612x504", Operation::WindowSize);
        use_control(SETTINGS, "", Operation::Maximize);
        use_control(SETTINGS, "", Operation::Maximized);
        PlasmaShell.hide(SETTINGS);
        use_control(SETTINGS, "", Operation::Hidden);
        PlasmaShell.show(settings.frame());
        use_control(SETTINGS, "612x504", Operation::WindowSize);
        use_control(SETTINGS, "language", Operation::Visible);
        take(shots, SETTINGS, "restored");
        PlasmaShell.hide(SETTINGS);
        use_control(SETTINGS, "", Operation::Hidden);
        assert!(receiver.try_recv().is_err());
    }

    type Pictures = Option<(PathBuf, String)>;

    fn take(shots: &Pictures, surface: Surface, part: &str) {
        if let Some((folder, look)) = shots {
            picture(folder.join(samples::picture(surface, "linux-kde-qt", part, look)));
        }
    }

    fn form(screen: &Screen) -> viareto_ui_model::Form {
        let Content::Form(form) = &screen.frame().content else {
            unreachable!()
        };
        form.clone()
    }

    fn exercise_forms(receiver: &Receiver<Signal>, settings: &mut Screen, shots: &Pictures) {
        for (page, key) in [
            ("browsers", "primary"),
            ("picker", "names"),
            ("links", "unwrap"),
            ("apps", "app/meetings"),
            ("rules", "rule/wiki/on"),
            ("modes", "mode"),
            ("shortcuts", "key-menu"),
            ("diagnostics", "check-again"),
            ("advanced", "keep-history"),
        ] {
            use_control(SETTINGS, page, Operation::Click);
            expect(receiver, settings, page, Change::Pressed(Vec::new()));
            let mut view = form(settings);
            view.page = page.into();
            PlasmaShell.show(settings.update(Content::Form(view), None).unwrap());
            use_control(SETTINGS, key, Operation::Visible);
            take(shots, SETTINGS, page);
            if page == "modes" {
                let mode = samples::dialogs().remove(6).1;
                PlasmaShell.show(
                    settings
                        .update(settings.frame().content.clone(), Some(mode))
                        .unwrap(),
                );
                let time = "mode-period/0/from";
                use_control(SETTINGS, time, Operation::Visible);
                take(shots, SETTINGS, "mode");
                use_control(SETTINGS, time, Operation::Up);
                expect(
                    receiver,
                    settings,
                    time,
                    Change::Timed(viareto_ui_model::Time { hour: 9, minute: 1 }),
                );
                use_control(SETTINGS, "mode-save", Operation::Click);
                expect(receiver, settings, "mode-save", Change::Pressed(Vec::new()));
                PlasmaShell.show(
                    settings
                        .update(settings.frame().content.clone(), None)
                        .unwrap(),
                );
            }
            if page == "shortcuts" {
                use_control(SETTINGS, "key-menu", Operation::Record);
                expect(
                    receiver,
                    settings,
                    "key-menu",
                    Change::Recorded(Some(viareto_ui_model::Shortcut::new(
                        &[
                            viareto_ui_model::Modifier::Control,
                            viareto_ui_model::Modifier::Alt,
                        ],
                        viareto_ui_model::KeyName::Place("KeyO"),
                    ))),
                );
            }
            if page == "rules" {
                use_control(SETTINGS, key, Operation::Click);
                expect(receiver, settings, key, Change::Switched(false));
                use_control(SETTINGS, "rule/wiki/menu", Operation::Click);
                use_control(SETTINGS, "rule/wiki/edit", Operation::Click);
                expect(
                    receiver,
                    settings,
                    "rule/wiki/edit",
                    Change::Pressed(Vec::new()),
                );
                use_control(SETTINGS, "rule-list", Operation::Extend);
                expect(
                    receiver,
                    settings,
                    "rule-list",
                    Change::Selected(vec!["rule/wiki".into(), "rule/later".into()]),
                );
                // Only a new frame can change the selection. The following
                // commands still refer to the first rule.
                use_control(SETTINGS, "rule-list", Operation::Open);
                expect(
                    receiver,
                    settings,
                    "rule-list",
                    Change::Opened("rule/wiki".into()),
                );
                use_control(SETTINGS, "rule-list", Operation::Delete);
                expect(
                    receiver,
                    settings,
                    "rule-list",
                    Change::Removed(vec!["rule/wiki".into()]),
                );
                // The menu button had the keyboard. Click the selected
                // row to take it back. Moving up at the start does nothing.
                use_control(SETTINGS, "rule/wiki", Operation::Click);
                use_control(SETTINGS, "rule/wiki", Operation::Focus);
                use_control(SETTINGS, "Alt+Up", Operation::Keys);
                use_control(SETTINGS, "Alt+Down", Operation::Keys);
                expect(
                    receiver,
                    settings,
                    "rule-list",
                    Change::Moved {
                        item: "rule/wiki".into(),
                        before: Some("rule/start".into()),
                    },
                );
                use_control(SETTINGS, "Space", Operation::Keys);
                expect(receiver, settings, "rule/wiki/on", Change::Switched(false));
                use_control(SETTINGS, "rule/wiki/handle", Operation::DragToEnd);
                expect(
                    receiver,
                    settings,
                    "rule-list",
                    Change::Moved {
                        item: "rule/wiki".into(),
                        before: None,
                    },
                );
                use_control(SETTINGS, "rule-list/down", Operation::Click);
                expect(
                    receiver,
                    settings,
                    "rule-list",
                    Change::Moved {
                        item: "rule/wiki".into(),
                        before: Some("rule/start".into()),
                    },
                );
            }
        }
        find(receiver, SETTINGS, "settingsSearch", Operation::Find);
        expect(receiver, settings, "browsers", Change::Pressed(Vec::new()));
        let mut next = form(settings);
        next.page = "browsers".into();
        PlasmaShell.show(settings.update(Content::Form(next), None).unwrap());
        use_control(SETTINGS, "primary", Operation::Focus);
        let dialog = samples::dialogs().remove(0).1;
        let next = settings
            .update(settings.frame().content.clone(), Some(dialog))
            .unwrap();
        PlasmaShell.show(next);
        use_control(SETTINGS, "confirm", Operation::Visible);
        take(shots, SETTINGS, "alert");
        use_control(SETTINGS, "cancel", Operation::Click);
        expect(receiver, settings, "cancel", Change::Pressed(Vec::new()));
        // A portal chooser lives in another process. Exercise the
        // in-process KDE chooser only on a desktop set up for it.
        if env::var_os("VIARETO_TEST_KDE_DIALOGS").is_some() {
            for (index, title, action) in [
                (2, "Export Rules", Operation::SaveFile),
                (7, "Choose a Folder", Operation::CancelFolder),
            ] {
                PlasmaShell.show(
                    settings
                        .update(settings.frame().content.clone(), None)
                        .unwrap(),
                );
                let dialog = samples::dialogs().remove(index).1;
                PlasmaShell.show(
                    settings
                        .update(settings.frame().content.clone(), Some(dialog))
                        .unwrap(),
                );
                use_control(SETTINGS, title, Operation::PanelVisible);
                take(shots, SETTINGS, if index == 2 { "save" } else { "folder" });
                use_control(SETTINGS, title, action);
                let Signal::Used(event) = receiver.recv_timeout(WAIT).unwrap() else {
                    panic!("no file dialog result")
                };
                assert_eq!(settings.check(&event), Ok(()));
                if index == 2 {
                    let Action::Used(key, Change::Files(paths)) = event.action else {
                        panic!("unexpected {:?}", event.action)
                    };
                    assert_eq!(key.as_str(), "rules-file");
                    assert_eq!(paths.len(), 1);
                    assert!(paths[0].is_absolute() && paths[0].ends_with("Rules.viareto-rules"));
                } else {
                    assert_eq!(event.action, Action::Dismissed);
                }
            }
        }
        PlasmaShell.hide(SETTINGS);

        let editor = Surface::RuleEditor;
        let mut screen = Screen::new(editor, samples::content(editor)).unwrap();
        PlasmaShell.show(screen.frame());
        use_control(editor, "name", Operation::Visible);
        take(shots, editor, "");
        // Keyboard focus alone must never re-submit the old name.
        let original = form(&screen);
        let mut renamed = original.clone();
        let Control::Text(name) = &mut renamed.pages[0].sections[0].rows[0].control else {
            unreachable!()
        };
        name.text = "Research wiki".into();
        use_control(editor, "name", Operation::Click);
        use_control(editor, "name", Operation::Focus);
        PlasmaShell.show(screen.update(Content::Form(renamed), None).unwrap());
        use_control(editor, "name", Operation::NewName);
        assert!(receiver.try_recv().is_err());
        PlasmaShell.show(
            screen
                .update(Content::Form(original.clone()), None)
                .unwrap(),
        );
        use_control(editor, "name", Operation::TypeZ);
        expect(
            receiver,
            &screen,
            "name",
            Change::Typed("Work wikiz".into()),
        );

        // An older answer must not take back the last character or move
        // the cursor. The application receives it on the new frame too.
        let mut old = form(&screen);
        old.pages[0].sections[0].rows[0].help = Some("Name of this rule".into());
        PlasmaShell.show(screen.update(Content::Form(old), None).unwrap());
        expect(
            receiver,
            &screen,
            "name",
            Change::Typed("Work wikiz".into()),
        );
        use_control(editor, "name", Operation::HasCursor);

        let mut answer = form(&screen);
        let Control::Text(name) = &mut answer.pages[0].sections[0].rows[0].control else {
            unreachable!()
        };
        // Acknowledgment and a later replacement are independent of focus.
        name.text = "Work wikiz".into();
        PlasmaShell.show(screen.update(Content::Form(answer.clone()), None).unwrap());
        use_control(editor, "name", Operation::HasCursor);
        PlasmaShell.show(screen.update(Content::Form(original), None).unwrap());
        use_control(editor, "name", Operation::OriginalName);
        assert!(receiver.try_recv().is_err());

        // A replay must not detach the edited field from later frames.
        use_control(editor, "name", Operation::LeaveField);
        let Control::Text(name) = &mut answer.pages[0].sections[0].rows[0].control else {
            unreachable!()
        };
        name.text = "Research wiki".into();
        PlasmaShell.show(screen.update(Content::Form(answer.clone()), None).unwrap());
        use_control(editor, "name", Operation::NewName);
        answer.reveal = Some(viareto_ui_model::Reveal {
            rows: vec!["matchers".into()],
            turn: 1,
        });
        PlasmaShell.show(screen.update(Content::Form(answer), None).unwrap());
        use_control(editor, "matcher/0/value", Operation::Visible);
        take(shots, editor, "conditions");
        use_control(editor, "matcher/0/value", Operation::TypeZ);
        expect(
            receiver,
            &screen,
            "matcher/0/value",
            Change::Typed("wiki.example, docs.examplez".into()),
        );

        let dialog = samples::dialogs().remove(4).1;
        PlasmaShell.show(
            screen
                .update(screen.frame().content.clone(), Some(dialog))
                .unwrap(),
        );
        use_control(editor, "identity", Operation::Visible);
        take(shots, editor, "identity");
        use_control(editor, "identity", Operation::TypeZ);
        expect(receiver, &screen, "identity", Change::Typed("z".into()));
        use_control(editor, "identity-cancel", Operation::Click);
        expect(
            receiver,
            &screen,
            "identity-cancel",
            Change::Pressed(Vec::new()),
        );
        if env::var_os("VIARETO_TEST_KDE_DIALOGS").is_some() {
            PlasmaShell.show(screen.update(screen.frame().content.clone(), None).unwrap());
            let dialog = samples::dialogs().remove(3).1;
            PlasmaShell.show(
                screen
                    .update(screen.frame().content.clone(), Some(dialog))
                    .unwrap(),
            );
            use_control(editor, "appSearch", Operation::Visible);
            take(shots, editor, "apps");
            find(receiver, editor, "appSearch", Operation::ChooseApp);
            let Signal::Used(event) = receiver.recv_timeout(WAIT).unwrap() else {
                panic!("no app result")
            };
            assert_eq!(screen.check(&event), Ok(()));
            let Action::Used(key, Change::Files(paths)) = event.action else {
                panic!("unexpected {:?}", event.action)
            };
            assert_eq!(key.as_str(), "app-file");
            assert_eq!(paths.len(), 1);
            assert!(
                paths[0].is_absolute() && paths[0].ends_with("viareto-example.desktop"),
                "{paths:?}"
            );
        }
        PlasmaShell.hide(editor);

        let script = Surface::ScriptEditor;
        let screen = Screen::new(script, samples::content(script)).unwrap();
        PlasmaShell.show(screen.frame());
        use_control(script, "code", Operation::Visible);
        take(shots, script, "");
        use_control(script, "code", Operation::TypeZ);
        expect(
            receiver,
            &screen,
            "code",
            Change::Typed("url.host = 'mirror.example';\nconsole.log(url.href);z".into()),
        );
        PlasmaShell.hide(script);

        let each = Surface::Waiting;
        let screen = Screen::new(each, samples::content(each)).unwrap();
        PlasmaShell.show(screen.frame());
        use_control(each, "link/2", Operation::Visible);
        take(shots, each, "");
        use_control(each, "link/2", Operation::LastChoice);
        expect(
            receiver,
            &screen,
            "link/2",
            Change::Chosen("discard".into()),
        );
        PlasmaShell.hide(each);
    }

    fn exercise_tray(receiver: &Receiver<Signal>, shots: &Pictures) {
        use viareto_ui_model::{Alert, Button, ButtonRole, Dialog, Tone, Tray};
        const TRAY: Surface = Surface::TrayMenu;
        let sample = || {
            let Content::Tray(tray) = samples::content(TRAY) else {
                unreachable!()
            };
            tray
        };
        let open = || {
            PlasmaShell.open_menu();
            assert_eq!(receiver.recv_timeout(WAIT), Ok(Signal::Opening(TRAY)));
            use_control(TRAY, "history", Operation::Visible);
        };
        let choose = |screen: &Screen, key: &str| {
            use_control(TRAY, key, Operation::Click);
            expect(receiver, screen, key, Change::Pressed(Vec::new()));
        };
        let change = |screen: &mut Screen, tray: Tray, question: Option<Dialog>| {
            PlasmaShell.show(screen.update(Content::Tray(tray), question).unwrap());
        };

        let mut screen = Screen::new(TRAY, Content::Tray(sample())).unwrap();
        PlasmaShell.show(screen.frame());
        let panel = crate::panel::Panel::new();
        panel.visible(true);
        panel.icon("com.stokaro.viareto.outline-symbolic");
        panel.inspect_and_choose();
        assert_eq!(receiver.recv_timeout(WAIT), Ok(Signal::Opening(TRAY)));
        let Ok(Signal::WithToken(token, action)) = receiver.recv_timeout(WAIT) else {
            panic!("the panel did not deliver the command and its token")
        };
        assert_eq!(token, "viareto-example");
        let Signal::Used(event) = *action else {
            panic!("no command")
        };
        assert_eq!(screen.check(&event), Ok(()));
        assert_eq!(
            event.action,
            Action::Used("history".into(), Change::Pressed(Vec::new()))
        );
        open();
        take(shots, TRAY, "");
        choose(&screen, "history");
        open();
        use_control(TRAY, "submenu/Mode: Work", Operation::Click);
        use_control(TRAY, "mode/default", Operation::Visible);
        take(shots, TRAY, "mode");
        choose(&screen, "mode/default");
        open();
        let mut marked = sample();
        marked.is_marked = true;
        marked.label = "Viareto, one message".into();
        change(&mut screen, marked.clone(), None);
        panel.icon("com.stokaro.viareto.outline.marked-symbolic");
        // Reopen while the exit animation is still running. Hiding
        // the host here can send focus loss to the new opening.
        for round in 0..3 {
            if round > 0 {
                open();
            }
            choose(&screen, "settings");
            open();
            use_control(TRAY, "Esc", Operation::Keys);
            use_control(TRAY, "", Operation::Hidden);
        }
        open();
        use_control(TRAY, "submenu/Mode: Work", Operation::Click);
        use_control(TRAY, "mode/default", Operation::Visible);
        use_control(TRAY, "Esc", Operation::Keys);
        use_control(TRAY, "mode/default", Operation::Gone);
        use_control(TRAY, "history", Operation::Visible);
        use_control(TRAY, "Esc", Operation::Keys);
        use_control(TRAY, "", Operation::Hidden);
        open();
        use_control(TRAY, "Esc", Operation::Keys);
        use_control(TRAY, "", Operation::Hidden);
        open();
        PlasmaShell.open_menu();
        use_control(TRAY, "", Operation::Hidden);
        open();
        use_control(TRAY, "Meta+1", Operation::Keys);
        let Ok(Signal::Used(command)) = receiver.recv_timeout(WAIT) else {
            panic!("the shortcut did not choose a browser")
        };
        assert_eq!(screen.check(&command), Ok(()));
        assert!(
            matches!(command.action,Action::Used(key,Change::Pressed(_)) if key.as_str()=="primary/firefox")
        );
        let question = Dialog::Alert(Alert {
            title: "Viareto".into(),
            text: "The browser for the link is no longer installed.".into(),
            tone: Tone::Warning,
            buttons: vec![Button::new("close", "OK").role(ButtonRole::Default)],
        });
        change(&mut screen, marked.clone(), Some(question));
        use_control(TRAY, "close", Operation::Visible);
        // A menu shortcut must not steal the keyboard from its question.
        PlasmaShell.open_menu();
        take(shots, TRAY, "message");
        choose(&screen, "close");
        marked.visible = false;
        change(&mut screen, marked, None);
        panel.visible(false);
        let settings = Screen::new(SETTINGS, samples::content(SETTINGS)).unwrap();
        PlasmaShell.show(settings.frame());
        use_control(SETTINGS, "trayMenu", Operation::Visible);
        take(shots, SETTINGS, "no-tray");
        use_control(SETTINGS, "trayMenu", Operation::Click);
        assert_eq!(receiver.recv_timeout(WAIT), Ok(Signal::Opening(TRAY)));
        choose(&screen, "history");
        PlasmaShell.hide(SETTINGS);
        PlasmaShell.hide(TRAY);
    }

    fn exercise_picker(receiver: &Receiver<Signal>, shots: &Pictures) {
        use viareto_ui_model::{Modifier, Picker};
        const PICKER: Surface = Surface::Picker;
        let key = |sequence: &str| use_control(PICKER, sequence, Operation::Keys);
        let same = |name: &str| use_control(PICKER, name, Operation::Marked);
        let typed = |screen: &Screen, key: &str, text: &str| {
            expect(receiver, screen, key, Change::Typed(text.into()))
        };
        let chosen = |screen: &Screen, name: &str| {
            expect(receiver, screen, name, Change::Pressed(Vec::new()))
        };
        let visible = |name: &str| use_control(PICKER, name, Operation::Visible);
        let quiet = || {
            assert_eq!(
                receiver.recv_timeout(Duration::from_millis(170)),
                Err(mpsc::RecvTimeoutError::Timeout)
            )
        };
        let sample = || {
            let Content::Picker(picker) = samples::content(PICKER) else {
                unreachable!()
            };
            picker
        };
        let open = |picker: Picker| {
            let screen = Screen::new(PICKER, Content::Picker(picker)).unwrap();
            PlasmaShell.show(screen.frame());
            screen
        };
        let change = |screen: &mut Screen, picker: Picker| {
            PlasmaShell.show(screen.update(Content::Picker(picker), None).unwrap());
        };

        if env::var_os("VIARETO_TEST_KDE_POINTER").is_some() {
            let _mouse = crate::pointer::Mouse::start();
            let screen = open(sample());
            use_control(PICKER, "firefox", Operation::UnderPointer);
            use_control(PICKER, "firefox", Operation::Click);
            quiet();
            take(shots, PICKER, "at-pointer");
            use_control(PICKER, "chrome:work", Operation::Click);
            chosen(&screen, "chrome:work");
            PlasmaShell.hide(PICKER);
            use_control(PICKER, "", Operation::Hidden);

            let mut background = sample();
            background.quiet = Some("Click here to use the keys".into());
            PlasmaShell.pass("viareto-example-quiet");
            let _screen = open(background);
            use_control(PICKER, "firefox", Operation::BesidePointer);
            take(shots, PICKER, "beside-pointer");
            PlasmaShell.hide(PICKER);
            use_control(PICKER, "", Operation::Hidden);
        }

        let mut screen = open(sample());
        same("firefox");
        take(shots, PICKER, "row");
        key("Right");
        same("chrome:work");
        key("Left");
        same("firefox");
        use_control(PICKER, "chrome:work", Operation::Click);
        chosen(&screen, "chrome:work");
        key("Return");
        quiet();
        change(&mut screen, samples::list());
        visible("firefox");
        take(shots, PICKER, "choices");
        // Type ahead of the application, including an early Return.
        key("C");
        typed(&screen, "filter", "c");
        key("L");
        typed(&screen, "filter", "cl");
        key("I");
        typed(&screen, "filter", "cli");
        key("Return");
        quiet();
        let mut older = samples::list();
        older.filter.as_mut().unwrap().text = "c".into();
        change(&mut screen, older);
        typed(&screen, "filter", "cli");
        use_control(PICKER, "filter", Operation::HasCursor);
        quiet();
        change(&mut screen, samples::filtered());
        chosen(&screen, "chrome:1");
        quiet();
        same("chrome:1");
        take(shots, PICKER, "found");
        change(&mut screen, samples::editing(None));
        use_control(PICKER, "link", Operation::HasCursor);
        take(shots, PICKER, "edit");
        // The user did not type. Keep the error and the new text together.
        change(&mut screen, samples::editing(Some("This is not a link.")));
        use_control(PICKER, "link=links example", Operation::HasText);
        key("Return");
        quiet();
        take(shots, PICKER, "blocked");
        key("Esc");
        chosen(&screen, "edit-link");

        change(&mut screen, samples::waiting());
        visible("waiting/1");
        take(shots, PICKER, "waiting");
        key("Down");
        use_control(PICKER, "waiting", Operation::Focus);
        key("Space");
        expect(receiver, &screen, "waiting", Change::Switched(true));
        key("Down");
        use_control(PICKER, "waiting/0", Operation::Focus);
        key("Space");
        expect(receiver, &screen, "waiting/0", Change::Switched(false));
        key("Ctrl+A");
        expect(receiver, &screen, "waiting", Change::Switched(true));
        key("Tab");
        use_control(PICKER, "each", Operation::Focus);
        key("Return");
        chosen(&screen, "each");
        use_control(PICKER, "waiting", Operation::Click);
        expect(receiver, &screen, "waiting", Change::Switched(true));
        use_control(PICKER, "waiting/0", Operation::Click);
        expect(receiver, &screen, "waiting/0", Change::Switched(false));

        change(&mut screen, samples::with_code(1));
        visible("linkCode");
        take(shots, PICKER, "code");
        use_control(PICKER, "linkCode", Operation::PopupEscape);
        use_control(PICKER, "linkCode", Operation::Gone);
        visible("firefox");
        quiet();
        let mut code = samples::with_code(1);
        code.show_names = false;
        change(&mut screen, code);
        use_control(PICKER, "linkCode", Operation::Gone);
        change(&mut screen, samples::with_code(2));
        visible("linkCode");
        use_control(PICKER, "linkCode", Operation::PopupEscape);
        use_control(PICKER, "linkCode", Operation::Gone);
        PlasmaShell.hide(PICKER);

        let mut background = sample();
        background.quiet = Some("Click here to use the keys".into());
        let mut screen = open(background);
        use_control(PICKER, "firefox", Operation::Unmarked);
        take(shots, PICKER, "quiet");
        key("1");
        quiet();
        change(&mut screen, sample());
        same("firefox");
        use_control(PICKER, "1", Operation::RepeatDigit);
        quiet();
        key("Ctrl+2");
        expect(
            receiver,
            &screen,
            "chrome:work",
            Change::Pressed(vec![Modifier::Control]),
        );
        PlasmaShell.hide(PICKER);

        let mut profiles = sample();
        let cart = samples::list()
            .entries
            .into_iter()
            .find(|e| e.name == "Shopping")
            .unwrap();
        profiles.entries.push(cart);
        let mut initials = profiles.entries[1].clone();
        initials.key = "profile".into();
        initials.name = "Team Space".into();
        initials.label = "Chrome, profile Team Space".into();
        initials.badge = Some(viareto_ui_model::Badge::Initials("TS".into()));
        initials.digit = Some('4');
        initials.menu.clear();
        profiles.entries.push(initials);
        profiles.entries[2].digit = Some('3');
        profiles.filter.as_mut().unwrap().all = 4;
        let mut screen = open(profiles);
        same("firefox");
        visible("profile");
        take(shots, PICKER, "profiles");
        use_control(PICKER, "firefox", Operation::HoldShift);
        use_control(
            PICKER,
            "pickerMessage=Also creates a rule for links.example",
            Operation::HasText,
        );
        take(shots, PICKER, "shift");
        use_control(PICKER, "firefox", Operation::ReleaseShift);
        use_control(
            PICKER,
            "pickerMessage=links.example/page?id=1",
            Operation::HasText,
        );
        use_control(PICKER, "firefox", Operation::RightClick);
        visible("firefox/private");
        take(shots, PICKER, "menu");
        use_control(PICKER, "firefox/private", Operation::Click);
        chosen(&screen, "firefox/private");
        use_control(PICKER, "firefox/private", Operation::Gone);
        quiet();
        key("Return");
        quiet();
        change(&mut screen, sample());
        same("firefox");
        key("Shift+Return");
        expect(
            receiver,
            &screen,
            "firefox",
            Change::Pressed(vec![Modifier::Shift]),
        );
        let mut unnamed = sample();
        unnamed.show_names = false;
        change(&mut screen, unnamed);
        use_control(PICKER, "always", Operation::Click);
        expect(receiver, &screen, "always", Change::Switched(true));
        let mut checked = sample();
        checked.always.as_mut().unwrap().check.on = Some(true);
        change(&mut screen, checked);
        key("Ctrl+F");
        use_control(PICKER, "filter", Operation::Focus);
        key("X");
        typed(&screen, "filter", "x");
        key("Esc");
        typed(&screen, "filter", "");
        same("firefox");
        key("Ctrl+F");
        use_control(PICKER, "filter", Operation::Focus);
        use_control(PICKER, "chrome:work", Operation::Hover);
        same("chrome:work");
        use_control(PICKER, "filter", Operation::Focus);
        use_control(PICKER, "firefox", Operation::Hover);
        same("firefox");
        key("Z");
        typed(&screen, "filter", "z");
        key("Esc");
        typed(&screen, "filter", "");
        change(&mut screen, sample());
        same("firefox");
        key("F");
        chosen(&screen, "firefox");
        change(&mut screen, samples::editing(None));
        use_control(PICKER, "link", Operation::HasCursor);
        key("1");
        let text = "http://links.example/page?id=21";
        typed(&screen, "link", text);
        key("Return");
        quiet();
        let mut link = samples::editing(None);
        link.edit.as_mut().unwrap().text = text.into();
        change(&mut screen, link);
        chosen(&screen, "firefox");
        // Request a code before the application has seen the final digit.
        change(&mut screen, samples::editing(None));
        use_control(PICKER, "link", Operation::HasCursor);
        key("1");
        typed(&screen, "link", text);
        use_control(PICKER, "code", Operation::Click);
        quiet();
        let mut link = samples::editing(None);
        link.edit.as_mut().unwrap().text = text.into();
        change(&mut screen, link);
        chosen(&screen, "code");
        change(&mut screen, samples::editing(None));
        use_control(PICKER, "link", Operation::HasCursor);
        key("1");
        typed(&screen, "link", text);
        use_control(PICKER, "copy", Operation::Click);
        quiet();
        key("2");
        let later = format!("{text}2");
        typed(&screen, "link", &later);
        let mut link = samples::editing(None);
        link.edit.as_mut().unwrap().text = later;
        change(&mut screen, link);
        quiet();
        key("3");
        typed(&screen, "link", &format!("{text}23"));
        use_control(PICKER, "code", Operation::Click);
        quiet();
        let mut invalid = samples::editing(Some("Invalid after update"));
        invalid.edit.as_mut().unwrap().text = format!("{text}23");
        invalid.actions[1].button.enabled = false;
        change(&mut screen, invalid);
        quiet();
        // Canceling the edit must not wait for a reply.
        key("4");
        typed(&screen, "link", &format!("{text}234"));
        key("Esc");
        chosen(&screen, "edit-link");
        PlasmaShell.hide(PICKER);
    }

    fn exercise_tables(receiver: &Receiver<Signal>, shots: &Pictures) {
        use viareto_ui_model::Table;

        fn table(screen: &Screen) -> Table {
            let Content::Table(list) = &screen.frame().content else {
                unreachable!()
            };
            list.clone()
        }

        let history = Surface::History;
        let mut screen = Screen::new(history, samples::content(history)).unwrap();
        PlasmaShell.show(screen.frame());
        use_control(history, "opened/0/1", Operation::HistoryLink);
        take(shots, history, "");
        use_control(history, "opened/0/0", Operation::Widen);
        use_control(history, "opened/0/0", Operation::Wider);
        use_control(history, "opened", Operation::Extend);
        let both = vec!["opened/0".into(), "opened/1".into()];
        expect(receiver, &screen, "opened", Change::Selected(both.clone()));
        let mut list = table(&screen);
        list.selected = both.clone();
        PlasmaShell.show(screen.update(Content::Table(list), None).unwrap());
        use_control(history, "opened/0/0", Operation::Wider);
        use_control(history, "opened", Operation::Copy);
        expect(receiver, &screen, "opened", Change::Copied(both.clone()));
        use_control(history, "opened", Operation::Delete);
        expect(receiver, &screen, "opened", Change::Removed(both));
        use_control(history, "opened", Operation::Open);
        expect(
            receiver,
            &screen,
            "opened",
            Change::Opened("opened/1".into()),
        );
        use_control(history, "opened", Operation::StartSearch);
        use_control(history, "search", Operation::Focus);
        use_control(history, "opened/0/1", Operation::RightClick);
        expect(
            receiver,
            &screen,
            "opened",
            Change::Selected(vec!["opened/0".into()]),
        );
        // A right click first selects its target. The application may
        // reply before the user has time to choose a menu entry.
        let mut list = table(&screen);
        list.selected = vec!["opened/0".into()];
        PlasmaShell.show(screen.update(Content::Table(list), None).unwrap());
        use_control(history, "opened/0/copy", Operation::Click);
        expect(
            receiver,
            &screen,
            "opened/0/copy",
            Change::Pressed(Vec::new()),
        );
        // The action arrives before the exit animation finishes. The
        // overlay can still receive a click meant for the row below.
        use_control(history, "opened/0/copy", Operation::Gone);
        // A refresh can also replace a row under the same key. An
        // old command must not operate on a different link.
        use_control(history, "opened/0/1", Operation::RightClick);
        use_control(history, "opened/0/copy", Operation::Visible);
        let mut list = table(&screen);
        list.groups[0].records[0].cells[1].text = "https://example.test/other".into();
        PlasmaShell.show(screen.update(Content::Table(list), None).unwrap());
        use_control(history, "opened/0/copy", Operation::Gone);
        use_control(history, "opened", Operation::StartTyping);
        expect(receiver, &screen, "search", Change::Typed("z".into()));
        let mut list = table(&screen);
        let Control::Text(query) = &mut list.tools[0].control else {
            unreachable!()
        };
        query.text = "z".into();
        list.groups.clear();
        list.selected.clear();
        PlasmaShell.show(screen.update(Content::Table(list), None).unwrap());
        use_control(history, "search", Operation::HasCursor);
        use_control(history, "emptyTable", Operation::Visible);
        take(shots, history, "empty");
        // Once the search has caught up, a focused field takes the next
        // text the application supplies without echoing the previous one.
        let mut list = table(&screen);
        let Control::Text(query) = &mut list.tools[0].control else {
            unreachable!()
        };
        query.text = "Research wiki".into();
        PlasmaShell.show(screen.update(Content::Table(list), None).unwrap());
        use_control(history, "search", Operation::NewName);
        assert!(receiver.try_recv().is_err());
        PlasmaShell.hide(history);

        let log = Surface::Log;
        let mut screen = Screen::new(log, samples::content(log)).unwrap();
        PlasmaShell.show(screen.frame());
        use_control(log, "event/6/0", Operation::Visible);
        use_control(log, "events", Operation::AtEnd);
        take(shots, log, "");
        use_control(log, "filter", Operation::LastChoice);
        expect(receiver, &screen, "filter", Change::Chosen("errors".into()));
        use_control(log, "log-note-close", Operation::Click);
        expect(
            receiver,
            &screen,
            "log-note-close",
            Change::Pressed(Vec::new()),
        );

        let mut list = table(&screen);
        list.notes.clear();
        let prototype = list.groups[0].records[0].clone();
        let add = |list: &mut Table, n: usize| {
            let mut line = prototype.clone();
            line.key = viareto_ui_model::Key::new(format!("event/{n}"));
            line.cells[1].text = format!("https://example.test/{n}");
            list.groups[0].records.push(line);
        };
        for index in 7..100 {
            add(&mut list, index);
        }
        PlasmaShell.show(screen.update(Content::Table(list.clone()), None).unwrap());
        use_control(log, "event/99/0", Operation::Visible);
        use_control(log, "events", Operation::AtEnd);
        add(&mut list, 100);
        PlasmaShell.show(screen.update(Content::Table(list.clone()), None).unwrap());
        use_control(log, "event/100/0", Operation::Visible);
        use_control(log, "events", Operation::AtEnd);
        use_control(log, "events", Operation::FirstRow);
        expect(
            receiver,
            &screen,
            "events",
            Change::Selected(vec!["event/0".into()]),
        );
        use_control(log, "event/0/0", Operation::Visible);
        list.selected = vec!["event/0".into()];
        add(&mut list, 101);
        PlasmaShell.show(screen.update(Content::Table(list.clone()), None).unwrap());
        use_control(log, "events", Operation::AwayFromEnd);
        use_control(log, "event/0/0", Operation::Visible);
        use_control(log, "events", Operation::Delete);
        use_control(log, "events", Operation::Copy);
        expect(
            receiver,
            &screen,
            "events",
            Change::Copied(vec!["event/0".into()]),
        );
        // The middle of 103 rows starts with row 51. After two older
        // lines expire, the same record now occupies row 49.
        use_control(log, "events", Operation::Middle);
        use_control(log, "event/50/0", Operation::Visible);
        list.groups[0].records.drain(0..2);
        list.selected.clear();
        add(&mut list, 102);
        add(&mut list, 103);
        PlasmaShell.show(screen.update(Content::Table(list), None).unwrap());
        use_control(log, "events", Operation::MiddleKept);
        use_control(log, "event/50/0", Operation::Visible);
        PlasmaShell.hide(log);
    }

    // Typing narrows the list. Only Return or a click chooses the result.
    fn find(receiver: &Receiver<Signal>, surface: Surface, key: &str, operation: Operation) {
        use_control(surface, key, operation);
        use_control(surface, key, Operation::HasCursor);
        assert!(
            matches!(
                receiver.recv_timeout(Duration::from_millis(850)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ),
            "{key} accepted a result while the user was still typing"
        );
        use_control(surface, key, Operation::Open);
    }

    fn expect(receiver: &Receiver<Signal>, screen: &Screen, key: &str, change: Change) {
        let signal = receiver.recv_timeout(WAIT).unwrap_or_else(|error| {
            panic!(
                "no event from {key} on {:?}: {error}",
                screen.frame().surface
            )
        });
        let Signal::Used(event) = signal else {
            panic!("unexpected signal {signal:?}")
        };
        assert_eq!(
            screen.check(&event),
            Ok(()),
            "{event:?} while expecting {key}"
        );
        assert_eq!(event.action, Action::Used(key.into(), change));
    }

    #[track_caller]
    fn use_control(surface: Surface, key: &str, operation: Operation) {
        let deadline = Instant::now() + WAIT;
        while !probe::control(surface, key, operation) {
            assert!(
                Instant::now() < deadline,
                "could not use {key} in {surface:?} for {operation:?}"
            );
            thread::sleep(Duration::from_millis(40));
        }
    }

    fn picture(file: PathBuf) {
        // Wait for the animation of KWin, on the test thread.
        thread::sleep(Duration::from_secs(1));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let status = Command::new(env::var_os("VIARETO_TEST_CAMERA").unwrap())
            .arg(&file)
            .status()
            .unwrap();
        assert!(status.success());
        println!("{}", file.display());
    }
}

fn main() -> Result<(), &'static str> {
    #[cfg(target_os = "linux")]
    on::exercise()?;
    Ok(())
}
