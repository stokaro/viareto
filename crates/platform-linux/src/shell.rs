//! What the shell has on the screen, and the way to it from other threads.
//!
//! Every object of GTK lives in [`State`], in a variable of the thread that
//! runs the shell. A window is out of the state while the shell changes it,
//! so that its controls report only what the user does.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use viareto_ui_model::{
    Action, Change, Content, Event, Extent, Frame, Key, Modifier, Signal, Surface,
};

use crate::NoDisplay;
use crate::bus;
use crate::front;
use crate::native;
use crate::notices::{self, Notices};
use crate::picker::{self, Panel};
use crate::shortcuts::Shortcuts;
use crate::tray;
use crate::tray_menu;
use crate::window::{self, Window};
use crate::x11::Server;

/// The name under which the desktop knows the windows, which is that of the
/// desktop entry.
pub const ID: &str = "com.stokaro.viareto";

type Report = Rc<dyn Fn(Signal)>;

#[derive(Default)]
pub struct State {
    report: Option<Report>,
    pub app: Option<adw::Application>,
    /// Keeps the program running without a window.
    hold: Option<gio::ApplicationHoldGuard>,
    /// The name on the session bus.
    name: Option<bus::Name>,
    pub windows: Vec<Window>,
    pub picker: Option<Panel>,
    pub tray: Option<tray::Item>,
    /// The menu, while a shortcut has opened it.
    pub tray_menu: Option<tray_menu::Opened>,
    /// The token for the next frame.
    pub token: Option<String>,
    /// The X server, where there is one.
    server: Option<Rc<Server>>,
    /// The compositor lets a window be above all others, at any place.
    pub has_layers: bool,
    /// The size of the windows that were open before.
    pub sizes: Vec<(Surface, Extent)>,
    /// The widths of the columns in a window that was open before.
    pub widths: Vec<(Surface, Vec<i32>)>,
    pub shortcuts: Shortcuts,
    pub notices: Notices,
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

pub fn server() -> Option<Rc<Server>> {
    with(|state| state.server.clone())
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
    // A button can open a window or a browser.
    let is_press = matches!(action, Action::Used(_, Change::Pressed(_)));
    let token = is_press.then(front::token).flatten();
    act_with(surface, action, token);
}

/// The same with a token from elsewhere.
pub fn act_with(surface: Surface, action: Action, token: Option<String>) {
    let serial = with(|state| {
        let picker = state.picker.as_ref().and_then(|panel| panel.frame.as_ref());
        let tray = state.tray.as_ref().map(|item| &item.frame);
        let windows = state.windows.iter().map(|window| &window.frame);
        let mut frames = windows.chain(picker).chain(tray);
        let frame = frames.find(|frame| frame.surface == surface)?;
        Some(frame.serial)
    });
    let Some(serial) = serial else { return };
    let signal = Signal::Used(Event {
        surface,
        serial,
        action,
    });
    report(match token {
        Some(token) => Signal::WithToken(token, Box::new(signal)),
        None => signal,
    });
}

pub fn change(surface: Surface, key: &Key, change: Change) {
    act(surface, Action::Used(key.clone(), change));
}

pub fn press(surface: Surface, key: &Key) {
    press_with(surface, key, crate::keys::held());
}

pub fn press_with(surface: Surface, key: &Key, held: Vec<Modifier>) {
    if surface == Surface::Picker {
        picker::note_choice(key);
    }
    if surface == Surface::TrayMenu {
        tray_menu::note_choice();
    }
    change(surface, key, Change::Pressed(held));
}

pub fn pass(token: String) {
    with(|state| state.token = Some(token));
}

pub fn show(frame: Frame) {
    // The GTK default covers descendants too, including a popover created
    // after the window. An explicit direction on e.g. a URL wins.
    let direction = if frame.is_rtl {
        gtk::TextDirection::Rtl
    } else {
        gtk::TextDirection::Ltr
    };
    if gtk::Widget::default_direction() != direction {
        gtk::Widget::set_default_direction(direction);
    }
    let token = with(|state| state.token.take());
    match &frame.content {
        Content::Form(_) | Content::Table(_) => window::show(frame, token),
        Content::Picker(_) => picker::show(frame, token),
        Content::Tray(_) => tray::show(frame, token),
    }
}

pub fn hide(surface: Surface) {
    match surface {
        Surface::Picker => picker::hide(),
        Surface::TrayMenu => tray::hide(),
        _ => window::hide(surface),
    }
}

/// Passes on what comes over the session bus, without a window.
pub fn stand_in(report: impl Fn(Signal) + 'static) -> Result<(), glib::Error> {
    with(|state| state.report = Some(Rc::new(report)));
    bus::stand_in()
}

/// Lets the bus start another one for the next call.
pub fn close() {
    drop(with(|state| state.name.take()));
}

pub fn quit() {
    close();
    let app = with(|state| {
        state.hold = None;
        state.app.clone()
    });
    tray::hide();
    notices::hide();
    if let Some(app) = app {
        app.quit();
    }
}

pub fn look_for_display() -> Result<(), NoDisplay> {
    adw::init().map_err(|error| NoDisplay(error.to_string()))?;
    // Only the first call of GTK's function says that there is none.
    match gdk::Display::default() {
        Some(_) => Ok(()),
        None => Err(NoDisplay("there is no display".to_owned())),
    }
}

/// Prepares the application object. Nothing is on the screen after it.
pub fn prepare(report: impl Fn(Signal) + 'static) -> Result<adw::Application, NoDisplay> {
    look_for_display()?;
    // Viareto has its own way to stay single, which also works for the
    // command line.
    let app = adw::Application::builder()
        .application_id(ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.set_accels_for_action("window.close", &["<Control>w"]);
    crate::images::prepare();
    let display = gdk::Display::default();
    let has_layers = display.as_ref().is_some_and(native::has_layers);
    let server = display.and_then(|display| Server::of(&display));
    with(|state| {
        state.has_layers = has_layers;
        state.server = server.map(Rc::new);
        state.report = Some(Rc::new(report));
        state.app = Some(app.clone());
    });
    Ok(app)
}

pub fn run(signals: impl Fn(Signal) + 'static) -> Result<(), NoDisplay> {
    // Another thread takes links by now, and the signal must not end the program
    // before they are open. The main loop reads it.
    let ends = [SIGTERM, SIGINT].map(|signal| {
        glib_unix::unix_signal_add_local(signal, || {
            report(Signal::Ending);
            glib::ControlFlow::Continue
        })
    });
    let app = match prepare(signals) {
        Ok(app) => app,
        Err(error) => {
            // There will be no main loop.
            for end in ends {
                end.remove();
            }
            return Err(error);
        }
    };
    app.connect_activate(|app| {
        let hold = app.hold();
        let panel = Panel::new(app);
        with(|state| {
            state.hold = Some(hold);
            state.picker = Some(panel);
        });
        report(Signal::Started);
        // It reports a failure, so the state has to be free.
        let name = bus::offer();
        with(|state| state.name = name);
    });
    app.run_with_args::<&str>(&[]);
    // The windows go while GTK is still there.
    drop(with(|state| {
        (std::mem::take(&mut state.windows), state.picker.take())
    }));
    Ok(())
}

// The numbers of POSIX, the same on every Linux.
const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;
