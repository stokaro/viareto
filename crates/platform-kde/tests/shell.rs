//! Run on a test desktop with Qt 6, Kirigami and the KDE desktop style.
//! The thread which starts QApplication must run its event loop.

#[cfg(target_os = "linux")]
mod on {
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
        let tester = thread::spawn(move || {
            let _stop = Stop;
            if receive.recv_timeout(WAIT) != Ok(Signal::Started) {
                return Err("the desktop never became ready");
            }
            test(&receive, shots);
            Ok(())
        });
        let result = run(move |signal| {
            let _ = send.send(signal);
        });
        let tested = tester.join().expect("the test thread");
        result?;
        tested?;
        println!("test controls_in_general_and_welcome ... ok");
        Ok(())
    }

    fn test(receiver: &Receiver<Signal>, shots: Option<(PathBuf, String)>) {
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
        PlasmaShell.hide(SETTINGS);

        let welcome = Screen::new(WELCOME, samples::content(WELCOME)).unwrap();
        PlasmaShell.show(welcome.frame());
        use_control(WELCOME, "done", Operation::Visible);
        if let Some((folder, look)) = shots {
            picture(folder.join(samples::picture(WELCOME, "linux-kde-qt", "", &look)));
        }
        use_control(WELCOME, "done", Operation::Click);
        expect(receiver, &welcome, "done", Change::Pressed(Vec::new()));
        PlasmaShell.hide(WELCOME);
    }

    fn expect(receiver: &Receiver<Signal>, screen: &Screen, key: &str, change: Change) {
        let signal = receiver
            .recv_timeout(WAIT)
            .expect("a control sent no event");
        let Signal::Used(event) = signal else {
            panic!("unexpected signal {signal:?}")
        };
        assert_eq!(screen.check(&event), Ok(()));
        assert_eq!(event.action, Action::Used(key.into(), change));
    }

    fn use_control(surface: Surface, key: &str, operation: Operation) {
        let deadline = Instant::now() + WAIT;
        while !probe::control(surface, key, operation) {
            assert!(Instant::now() < deadline, "no {key} in {surface:?}");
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
