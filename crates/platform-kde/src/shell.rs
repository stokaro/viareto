//! Desktop services for the Qt event loop. Linux builds of Qt dispatch
//! the default GLib context on this same thread. Check that before taking
//! responsibility for any links.

use std::cell::RefCell;
use std::env;
use std::process::{Command, ExitCode};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gio::glib;
use viareto_ui_model::Signal;

use crate::notices::{self, Notices};
use crate::{bus, native};

pub(crate) const ID: &str = "com.stokaro.viareto";

#[derive(Default)]
pub(crate) struct State {
    report: Option<Rc<dyn Fn(Signal)>>,
    name: Option<bus::Name>,
    pub notices: Notices,
    pub token: String,
    pub shortcuts: crate::shortcuts::Shortcuts,
    ending: Vec<glib::SourceId>,
}

thread_local! {
    static SESSION: RefCell<State> = RefCell::default();
}

pub(crate) fn with<T>(use_state: impl FnOnce(&mut State) -> T) -> T {
    SESSION.with_borrow_mut(use_state)
}

pub(crate) fn report(signal: Signal) {
    if let Some(send) = with(|state| state.report.clone()) {
        send(signal);
    }
}

/// Internal argument used only by the desktop program with no other arguments.
pub const CHECK_DISPLAY: &str = "--check-plasma-display";

fn display_named() -> bool {
    ["WAYLAND_DISPLAY", "DISPLAY"]
        .iter()
        .any(|name| env::var_os(name).is_some_and(|s| !s.is_empty()))
}

/// Qt exits the process if it cannot load its display plugin. Try the
/// same program with no links, no bus name and no resident first. A
/// failure leaves the parent free to route the click without a window.
pub fn look_for_display() -> Result<(), &'static str> {
    if !display_named() {
        return Err("the windows need a desktop");
    }
    let program = env::current_exe().map_err(|_| "cannot find the desktop program")?;
    let mut child = Command::new(program)
        .arg(CHECK_DISPLAY)
        .env_remove("XDG_ACTIVATION_TOKEN")
        .env_remove("DESKTOP_STARTUP_ID")
        .spawn()
        .map_err(|_| "cannot check the Plasma desktop")?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => return Err("Qt could not start the Plasma interface"),
            Ok(None) if start.elapsed() < Duration::from_secs(8) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("the Plasma desktop did not answer");
            }
        }
    }
}

/// Run the display check on the main thread in the child process.
pub fn check_display() -> ExitCode {
    if display_named() && native::desktop(true).is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Called once when the local QML has loaded. Only the check process
/// has no listener. Its success also confirms that Qt dispatches GIO.
pub(crate) fn ready() {
    if with(|state| state.report.is_none()) {
        glib::idle_add_local_once(native::end);
        return;
    }
    crate::images::prepare();
    report(Signal::Started);
    if let Some(name) = bus::offer() {
        name.on_close(native::session_ended);
        with(|state| state.name = Some(name));
    }
}

/// Release the name first so the next call can start another instance.
pub(crate) fn close() {
    drop(with(|state| state.name.take()));
}

/// Enter the event loop on the main thread, once, before showing any window.
pub fn run(send: impl Fn(Signal) + 'static) -> Result<(), &'static str> {
    if !display_named() {
        return Err("the windows need a desktop");
    }
    // SIGTERM and SIGINT on Linux. Let the application finish its links.
    with(|state| {
        state.report = Some(Rc::new(send));
        for number in [15, 2] {
            state
                .ending
                .push(glib_unix::unix_signal_add_local(number, || {
                    report(Signal::Ending);
                    glib::ControlFlow::Continue
                }));
        }
    });
    let result = native::desktop(false);
    close();
    notices::hide();
    let state = SESSION.take();
    for signal in state.ending {
        signal.remove();
    }
    result
}

/// Answer the same bus calls without starting Qt when no display is available.
pub fn stand_in(send: impl Fn(Signal) + 'static) -> Result<(), glib::Error> {
    with(|state| state.report = Some(Rc::new(send)));
    let result = bus::stand_in();
    SESSION.set(State::default());
    result
}
