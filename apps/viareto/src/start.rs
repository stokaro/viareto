//! The ways in which the application starts. One of them runs for each user,
//! and every other start is a message to it.

use std::fmt::Display;
use std::process::ExitCode;

use viareto_core::say;
use viareto_system::handover::{self, Resident};
use viareto_system::store::FileStore;
use viareto_ui_model::Signal;

use crate::desktop::{self, Inbox};
use crate::report;

#[cfg(all(target_os = "linux", not(any(feature = "gtk", feature = "plasma"))))]
compile_error!("choose a Linux shell with --features gtk or --features plasma");
#[cfg(all(target_os = "linux", feature = "plasma", not(feature = "gtk")))]
pub(crate) use viareto_platform_kde::{self as shell, PlasmaShell as DesktopShell};
#[cfg(all(target_os = "linux", feature = "gtk"))]
pub(crate) use viareto_platform_linux::{self as shell, LinuxShell as DesktopShell};
#[cfg(target_os = "macos")]
use viareto_platform_macos::{self as shell, MacShell as DesktopShell};
#[cfg(windows)]
use viareto_platform_windows::{self as shell, WindowsShell as DesktopShell};

fn failed(error: &dyn Display) -> ExitCode {
    report(&[error.to_string()]);
    ExitCode::FAILURE
}

/// `None` when another Viareto runs.
fn resident() -> Result<Option<Resident>, ExitCode> {
    handover::folder()
        .and_then(|folder| Resident::start(&folder))
        .map_err(|error| failed(&error))
}

/// Runs the application until the user quits. `pass` gets the signals of the
/// shell.
fn run(resident: Resident, pass: impl Fn(&Inbox, Signal) + 'static) -> ExitCode {
    let store = match FileStore::standard() {
        Ok(store) => store,
        Err(error) => return failed(&error),
    };
    #[cfg(windows)]
    shell::come_back_after_update(viareto_core::ports::STAY_SWITCH);
    let inbox = desktop::start(store, DesktopShell, resident);
    match shell::run(move |signal| pass(&inbox, signal)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => failed(&error),
    }
}

#[cfg(target_os = "macos")]
pub fn by_user() -> ExitCode {
    match resident() {
        Ok(Some(resident)) => run(resident, Inbox::signal),
        Ok(None) => beside(),
        Err(code) => code,
    }
}

/// Another Viareto runs. macOS can still start this copy, when the two are in
/// different places. It passes its links on and ends. Without a link the user
/// started it, and the other one shows its settings.
#[cfg(target_os = "macos")]
fn beside() -> ExitCode {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::Duration;
    use viareto_system::handover::Click;
    use viareto_ui_model::Shell as _;

    use crate::app::source;
    use crate::click;

    /// A link that started the program is here before that, nearly always.
    const SOON: Duration = Duration::from_millis(500);
    /// Another link can still come within this time.
    const LATE: Duration = Duration::from_millis(1500);

    report(&[say!("start-beside")]);
    let has_link = Arc::new(AtomicBool::new(false));
    let result = shell::run(move |signal| match signal {
        Signal::Started => {
            let has_link = Arc::clone(&has_link);
            thread::spawn(move || {
                thread::sleep(SOON);
                if !has_link.load(Ordering::Relaxed) {
                    click::hand_over(&Click::from_start(None));
                }
                thread::sleep(LATE);
                DesktopShell.quit();
            });
        }
        Signal::Arrived(arrived) => {
            has_link.store(true, Ordering::Relaxed);
            let files = arrived
                .files
                .iter()
                .map(|file| file.to_string_lossy().into_owned());
            let links: Vec<String> = arrived.links.iter().cloned().chain(files).collect();
            let mut click = click::seen(&links);
            click.source = source(arrived.sender);
            let sent = click::hand_over(&click);
            report(&click::settle(&click, sent).messages);
        }
        Signal::Ending => DesktopShell.quit(),
        _ => {}
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => failed(&error),
    }
}

#[cfg(not(target_os = "macos"))]
pub use each::{by_user, for_click, has_display, with_session};
#[cfg(target_os = "linux")]
pub use {each::hand_over_soon, service::by_bus};

/// Windows and the Linux desktops start a program for each link.
#[cfg(not(target_os = "macos"))]
mod each {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::thread;
    use std::time::{Duration, Instant};

    use viareto_system::handover::{Click, Sent};

    use super::*;
    use crate::{click, finish};

    /// How long an application that has just started may take to listen.
    const SOON: Duration = Duration::from_secs(2);

    pub fn has_display() -> bool {
        shell::look_for_display().is_ok()
    }

    /// Offers a click to an application that is there, or is starting.
    pub fn hand_over_soon(click: &Click) -> Sent {
        let start = Instant::now();
        loop {
            let sent = click::hand_over(click);
            if sent != Sent::NoResident || start.elapsed() > SOON {
                return sent;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Starts the application, or shows the settings of the one that runs. A
    /// desktop may have no tray, and Windows puts a new icon among the hidden
    /// ones, so nothing would show that it started.
    pub fn by_user() -> ExitCode {
        let start = Click::from_start(viareto_system::activation_token());
        let answered = |sent| match sent {
            Sent::Taken => ExitCode::SUCCESS,
            Sent::NoResident => failed(&say!("start-silent")),
            Sent::Refused(why) => failed(&say!("start-no-window", why = why)),
        };
        // The windows take a moment to load, and often they are there.
        let sent = click::hand_over(&start);
        if sent != Sent::NoResident {
            return answered(sent);
        }
        if let Err(error) = shell::look_for_display() {
            return failed(&error);
        }
        let resident = match resident() {
            Ok(Some(resident)) => resident,
            Ok(None) => return answered(hand_over_soon(&start)),
            Err(code) => return code,
        };
        run(resident, |inbox, signal| {
            let has_started = signal == Signal::Started;
            inbox.signal(signal);
            if has_started {
                inbox.signal(Signal::Reopened);
            }
        })
    }

    pub fn with_session() -> ExitCode {
        match resident() {
            Ok(Some(resident)) => run(resident, Inbox::signal),
            Ok(None) => failed(&say!("start-another")),
            Err(code) => code,
        }
    }

    /// Runs the application and gives it a click. The click waits until there
    /// is a shell, so it opens here when that does not start.
    fn open_in(resident: Resident, click: &Click) -> ExitCode {
        let waiting = Rc::new(Cell::new(Some(click.clone())));
        let given = Rc::clone(&waiting);
        let code = run(resident, move |inbox, signal| {
            let has_started = signal == Signal::Started;
            inbox.signal(signal);
            if has_started && let Some(click) = given.take() {
                inbox.take(&click);
            }
        });
        match waiting.take() {
            Some(click) => finish(&click::settle(&click, Sent::NoResident)),
            None => code,
        }
    }

    /// Becomes the application because of a click, and opens its links.
    pub fn for_click(click: &Click) -> ExitCode {
        match handover::folder().and_then(|folder| Resident::start(&folder)) {
            Ok(Some(resident)) => open_in(resident, click),
            // Two clicks at once, and the other one was faster.
            Ok(None) => finish(&click::settle(click, hand_over_soon(click))),
            Err(error) => {
                report(&[error.to_string()]);
                finish(&click::settle(click, Sent::NoResident))
            }
        }
    }
}

/// The start by the session bus, when a desktop calls Viareto and it does not
/// run. The bus keeps the calls until a program takes the name.
#[cfg(target_os = "linux")]
mod service {
    use std::cell::RefCell;
    use std::env;
    use std::os::unix::process::CommandExt as _;
    use std::process::Command;
    use std::rc::Rc;
    use std::thread::{self, JoinHandle};

    use viareto_core::ports::HeldKeys as _;
    use viareto_system::System;
    use viareto_system::handover::{About, Click, Sent};

    use super::each::hand_over_soon;
    use super::*;
    use crate::app::source;
    use crate::click;
    use crate::desktop::with_sender;

    /// Becomes the application, which takes the calls itself. Where it cannot,
    /// this program takes them, so that no link gets lost.
    pub fn by_bus() -> ExitCode {
        // Wayland's library tries `wayland-0` without a variable, so windows
        // can work here although a browser finds no display.
        let is_named = ["WAYLAND_DISPLAY", "DISPLAY"]
            .iter()
            .any(|name| env::var_os(name).is_some_and(|value| !value.is_empty()));
        // A successful check already loaded the desktop in the Qt child.
        // On failure keep the second chance after looking for a display.
        let ready = is_named && has_display();
        if !ready {
            // This comes back only if the program does not start again.
            start_again(&viareto_system::only_display());
        }
        let is_running = match resident() {
            Ok(Some(resident)) if ready || has_display() => {
                let code = run(resident, Inbox::signal);
                if code == ExitCode::SUCCESS {
                    return code;
                }
                false
            }
            Ok(resident) => resident.is_none(),
            Err(_) => false,
        };
        let calls: Rc<RefCell<Vec<JoinHandle<()>>>> = Rc::default();
        let result = shell::stand_in({
            let calls = Rc::clone(&calls);
            move |signal| {
                let signal = with_sender(signal);
                let call = thread::spawn(move || answer(signal, is_running));
                calls.borrow_mut().push(call);
            }
        });
        for call in calls.take() {
            let _ = call.join();
        }
        match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => failed(&error),
        }
    }

    /// Starts this program again in the same process, with a display.
    fn start_again(display: &[(&str, String)]) {
        if display.is_empty() {
            return;
        }
        let Ok(program) = env::current_exe() else {
            return;
        };
        let error = Command::new(program)
            .args(env::args_os().skip(1))
            .envs(display.iter().map(|(name, value)| (name, value)))
            .exec();
        report(&[say!("start-display", error = error.to_string())]);
    }

    /// Does what a start of the program with the same link would do.
    fn answer(signal: Signal, is_running: bool) {
        let (token, signal) = match signal {
            Signal::WithToken(token, signal) => (Some(token), *signal),
            signal => (None, signal),
        };
        let click = match signal {
            Signal::Arrived(arrived) => {
                let keys = System::default().held();
                let click = Click::new(arrived.links, &keys, source(arrived.sender), token);
                click.awaited(arrived.clicked)
            }
            Signal::Reopened => Click::from_start(token),
            _ => return,
        };
        let sent = if is_running {
            hand_over_soon(&click)
        } else {
            click::hand_over(&click)
        };
        if click.about == About::Links {
            report(&click::settle(&click, sent).messages);
        } else if sent != Sent::Taken {
            report(&[say!("start-no-display")]);
        }
    }
}
