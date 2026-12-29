//! Actual application frames in the Plasma build of the desktop program.
//! The picture test owns the display and runs each appearance separately.

use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use viareto_platform_kde::probe::{self, Operation};
use viareto_platform_kde::{PlasmaShell, run};
use viareto_ui_model::{Shell, Signal, Surface};

fn wait(surface: Surface, key: &str, operation: Operation) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while !probe::control(surface, key, operation) {
        assert!(
            Instant::now() < deadline,
            "{operation:?} {key} in {surface:?}"
        );
        thread::sleep(Duration::from_millis(40));
    }
}

struct Stop;

impl Drop for Stop {
    fn drop(&mut self) {
        PlasmaShell.quit();
    }
}

pub fn take() {
    if env::args().nth(1).as_deref() != Some("pictures") {
        return;
    }
    assert!(env::var_os("VIARETO_TEST_SCREEN").is_some());
    let folder = PathBuf::from(env::args_os().nth(2).unwrap()).join("translation");
    let look = env::args().nth(3).unwrap();
    assert!(matches!(look.as_str(), "light" | "dark"));
    std::fs::create_dir_all(&folder).unwrap();
    let camera = env::var_os("VIARETO_TEST_CAMERA").unwrap();
    let (send, receive) = mpsc::channel();
    let tester = thread::spawn(move || {
        let _stop = Stop;
        assert_eq!(
            receive.recv_timeout(Duration::from_secs(10)),
            Ok(Signal::Started)
        );
        for (name, frame) in super::translated() {
            let surface = frame.surface;
            let key = match name {
                "profiles-en" | "profiles-ru" => "row/no-profiles",
                "slack-apps-en" | "slack-apps-ru" => "row/app/slack",
                "slack-diagnostics-en" | "slack-diagnostics-ru" => "row/check/workspaces",
                _ if surface == Surface::Settings => "language",
                _ => "name",
            };
            PlasmaShell.show(&frame);
            if name.starts_with("profiles-") {
                wait(surface, "row/shown", Operation::Visible);
                PlasmaShell.show(&super::show_profiles(&frame));
            }
            wait(surface, key, Operation::Visible);
            if key == "language" {
                let side = if frame.is_rtl {
                    Operation::ValueOnLeft
                } else {
                    Operation::ValueOnRight
                };
                wait(surface, key, side);
                wait(surface, "start-at-login", side);
            }
            let file = folder.join(format!("linux-kde-qt-{name}-{look}.png"));
            thread::sleep(Duration::from_secs(1));
            assert!(Command::new(&camera).arg(&file).status().unwrap().success());
            println!("{}", file.display());
            PlasmaShell.hide(surface);
            wait(surface, "", Operation::Hidden);
        }
    });
    let outcome = run(move |signal| {
        let _ = send.send(signal);
    });
    tester.join().unwrap();
    outcome.unwrap();
}
