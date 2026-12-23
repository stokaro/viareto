//! What the shell has on the screen, and the way to it from other threads.
//!
//! Every object of GTK lives in [`State`], in a variable of the thread that
//! runs the shell. A window is out of the state while the shell changes it,
//! so that its controls report only what the user does.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use viareto_ui_model::{Action, Change, Content, Event, Frame, Key, Signal, Surface};

use crate::NoDisplay;
use crate::window::{self, Window};

/// The name under which the desktop knows the windows, which is that of the
/// desktop entry.
const ID: &str = "com.stokaro.viareto";

type Report = Rc<dyn Fn(Signal)>;

#[derive(Default)]
pub struct State {
    report: Option<Report>,
    pub app: Option<adw::Application>,
    /// Keeps the program running without a window.
    hold: Option<gio::ApplicationHoldGuard>,
    pub windows: Vec<Window>,
    /// The size of the windows that were open before.
    pub sizes: Vec<(Surface, i32, i32)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// GTK must not be called in the closure, because it can call back.
pub fn with<T>(work: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(work)
}

/// Runs the closure on the thread of the shell, one after the other.
pub fn on_main(work: impl FnOnce() + Send + 'static) {
    let mut work = Some(work);
    glib::idle_add_full(glib::Priority::DEFAULT, move || {
        if let Some(work) = work.take() {
            work();
        }
        glib::ControlFlow::Break
    });
}

/// Tells the application something.
pub fn report(signal: Signal) {
    let report = with(|state| state.report.clone());
    if let Some(report) = report {
        report(signal);
    }
}

/// Reports an action with the number of the frame that the user sees. There is
/// none while the shell itself changes the window.
pub fn act(surface: Surface, action: Action) {
    let serial = with(|state| {
        let mut windows = state.windows.iter();
        windows
            .find(|window| window.frame.surface == surface)
            .map(|window| window.frame.serial)
    });
    if let Some(serial) = serial {
        report(Signal::Used(Event {
            surface,
            serial,
            action,
        }));
    }
}

pub fn change(surface: Surface, key: &Key, change: Change) {
    act(surface, Action::Used(key.clone(), change));
}

pub fn press(surface: Surface, key: &Key) {
    change(surface, key, Change::Pressed(crate::keys::held()));
}

pub fn show(frame: Frame) {
    match &frame.content {
        Content::Form(_) => window::show(frame),
        // These surfaces are not built yet, and `surfaces` says so.
        Content::Tray(_) | Content::Picker(_) | Content::Table(_) => {}
    }
}

pub fn hide(surface: Surface) {
    window::hide(surface);
}

pub fn quit() {
    let app = with(|state| {
        state.hold = None;
        state.app.clone()
    });
    if let Some(app) = app {
        app.quit();
    }
}

/// Prepares the application object. Nothing is on the screen after it.
pub fn prepare(report: impl Fn(Signal) + 'static) -> Result<adw::Application, NoDisplay> {
    adw::init().map_err(|error| NoDisplay(error.to_string()))?;
    // Viareto has its own way to stay single, which also works for the
    // command line.
    let app = adw::Application::builder()
        .application_id(ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    crate::images::prepare();
    with(|state| {
        state.report = Some(Rc::new(report));
        state.app = Some(app.clone());
    });
    Ok(app)
}

pub fn run(signals: impl Fn(Signal) + 'static) -> Result<(), NoDisplay> {
    let app = prepare(signals)?;
    app.connect_activate(|app| {
        let hold = app.hold();
        with(|state| state.hold = Some(hold));
        report(Signal::Started);
    });
    for signal in [SIGTERM, SIGINT] {
        glib_unix::unix_signal_add_local(signal, || {
            report(Signal::Ending);
            glib::ControlFlow::Continue
        });
    }
    app.run_with_args::<&str>(&[]);
    // The windows go while GTK is still there.
    let windows = with(|state| std::mem::take(&mut state.windows));
    drop(windows);
    Ok(())
}

// The numbers of POSIX, the same on every Linux.
const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;
