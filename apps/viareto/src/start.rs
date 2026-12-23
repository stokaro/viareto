//! The ways in which the application starts. One of them runs for each user,
//! and every other start is a message to it.

use std::fmt::Display;
use std::process::ExitCode;

use viareto_system::handover::{self, Resident};
use viareto_system::store::FileStore;
use viareto_ui_model::Signal;

use crate::desktop::{self, Inbox};
use crate::report;

#[cfg(target_os = "linux")]
use viareto_platform_linux::{self as shell, LinuxShell as DesktopShell};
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
    let inbox = desktop::start(store, DesktopShell);
    inbox.listen(resident);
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

/// Another Viareto runs. macOS can still start this copy for a link, when
/// the two are in different places. It passes its links on and ends.
#[cfg(target_os = "macos")]
fn beside() -> ExitCode {
    use std::thread;
    use std::time::Duration;
    use viareto_ui_model::Shell as _;

    use crate::click;

    report(&["another Viareto is running, so this one ends".to_owned()]);
    let result = shell::run(|signal| match signal {
        Signal::Started => {
            // The link comes within this time, if there is one.
            thread::spawn(|| {
                thread::sleep(Duration::from_secs(2));
                DesktopShell.quit();
            });
        }
        Signal::Arrived(arrived) => {
            let files = arrived
                .files
                .iter()
                .map(|file| file.to_string_lossy().into_owned());
            let links: Vec<String> = arrived.links.iter().cloned().chain(files).collect();
            let click = click::seen(&links);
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
    fn hand_over_soon(click: &Click) -> Sent {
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
            Sent::NoResident => failed(&"the running Viareto does not answer"),
            Sent::Refused(why) => failed(&format!("the running Viareto shows no window: {why}")),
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
            Ok(None) => failed(&"another Viareto is running"),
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
