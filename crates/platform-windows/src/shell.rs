//! What the shell has on the screen, and the way to it from other threads.
//!
//! Every object of WinUI lives in [`State`], in a variable of the thread that
//! runs the shell. A window is out of the state while the shell changes it,
//! so that its controls report only what the user does.

use std::cell::RefCell;
use std::rc::Rc;

use viareto_ui_model::{Action, Change, Content, Event, Extent, Frame, Key, Signal, Surface};

use windows::UI::Notifications::ToastNotification;

use crate::NoWindows;
use crate::native::application;
use crate::picker::{self, Panel};
use crate::shortcuts::{self, Shortcuts};
use crate::table::Width;
use crate::tray::{self, Host, Item};
use crate::window::{self, Window};
use crate::{keys, notices, ui};

type Report = Rc<dyn Fn(Signal)>;

#[derive(Default)]
pub struct State {
    report: Option<Report>,
    pub windows: Vec<Window>,
    /// The window of the picker. It is hidden between two questions.
    pub picker: Option<Panel>,
    /// The icon beside the clock.
    pub tray: Option<Item>,
    /// The window behind the menu of the icon.
    pub host: Option<Host>,
    /// The keys that work in every app.
    pub shortcuts: Shortcuts,
    /// The size of the windows that were open before.
    pub sizes: Vec<(Surface, Extent)>,
    /// The widths of the columns in a window that was open before.
    pub widths: Vec<(Surface, Vec<Width>)>,
    /// The notices that the user may still see.
    pub notices: Vec<(Key, ToastNotification)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// WinUI must not be called in the closure, because it can call back.
pub fn with<T>(work: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(work)
}

/// Runs the closure on the thread of the shell, one after the other. What
/// comes before the shell runs waits for it.
pub fn on_main(work: impl FnOnce() + Send + 'static) {
    application::post(Box::new(work));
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
        let picker = state.picker.as_ref().and_then(|panel| panel.frame.as_ref());
        let windows = state.windows.iter().map(|window| &window.frame);
        let tray = state.tray.as_ref().map(|item| &item.frame);
        let mut frames = windows.chain(picker).chain(tray);
        let frame = frames.find(|frame| frame.surface == surface)?;
        Some(frame.serial)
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
    change(surface, key, Change::Pressed(keys::held()));
}

pub fn show(frame: Frame) {
    match &frame.content {
        Content::Form(_) | Content::Table(_) => window::show(frame),
        Content::Picker(_) => picker::show(frame),
        Content::Tray(_) => tray::show(frame),
    }
}

pub fn hide(surface: Surface) {
    match surface {
        Surface::Picker => picker::hide(),
        Surface::TrayMenu => tray::hide(),
        _ => {
            window::hide(surface);
            // A field for keys may have gone with it.
            shortcuts::resume();
        }
    }
}

pub fn quit() {
    tray::hide();
    notices::hide();
    shortcuts::pause();
    // The windows go while WinUI is still there.
    for window in with(|state| std::mem::take(&mut state.windows)) {
        ui::failed(window.close());
    }
    if let Some(panel) = with(|state| state.picker.take()) {
        ui::failed(panel.window.Close());
    }
    if let Some(host) = with(|state| state.host.take()) {
        ui::failed(host.window.Close());
    }
    application::exit();
}

pub fn look_for_display() -> Result<(), NoWindows> {
    application::look().map_err(|error| NoWindows(application::explain(&error)))
}

pub fn run(signals: impl Fn(Signal) + 'static) -> Result<(), NoWindows> {
    with(|state| state.report = Some(Rc::new(signals)));
    application::run(|| {
        // The first question comes as fast as the others.
        on_main(picker::prepare);
        report(Signal::Started);
        Ok(())
    })
    .map_err(|error| NoWindows(application::explain(&error)))
}
