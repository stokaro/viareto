//! Everything that talks to AppKit.
//!
//! # Safety
//!
//! This is the only module of the crate that may use unsafe code. It keeps to
//! these rules:
//!
//! - Every AppKit object lives in [`State`], in a variable of the main thread,
//!   and is touched there only. Other threads hand over a closure with
//!   [`on_main`] and share no object.
//! - The classes defined here have no `Drop`, override only methods that
//!   AppKit documents for overriding, and use the signatures of the headers.
//! - The object that controls report to lives as long as the program, because
//!   a control does not keep it alive.
//! - [`STATE`] is never borrowed while AppKit runs a menu, an alert or an
//!   event handler of ours, because each of them can call back.
//! - The extension for the share menu is a program of its own without the
//!   rules above. [`share`] has its own.
//! - Each paid package links one Swift adapter. [`store`] calls the class
//!   ViaretoStore on the main thread. Both `store/Store.swift` and
//!   `store/Paddle.swift` implement the same Objective-C selectors.
//! - The direct download links ViaretoUpdates as well, from
//!   `store/Updates.swift`. [`updates`] calls it on the main thread.
//! - The functions of HIToolbox that AppKit has no words for are declared in
//!   [`hot_keys`] and [`keyboard`], as the headers have them. They run on the
//!   main thread only.
#![allow(unsafe_code)]

mod alert;
mod choices;
mod commands;
mod controls;
mod events;
mod files;
mod form;
mod hot_keys;
mod images;
mod keyboard;
mod link;
mod list;
mod menu;
mod notices;
mod picker;
#[cfg(feature = "probe")]
pub mod probe;
mod recorder;
mod selection;
pub mod share;
#[cfg(feature = "billing")]
pub mod store;
mod table;
mod terminal;
#[cfg(feature = "updates")]
pub mod updates;
mod waiting;
mod window;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventModifierFlags};
use objc2_core_foundation::{CFRetained, CFRunLoop, CFRunLoopTimer, kCFRunLoopCommonModes};
use objc2_foundation::NSString;
use viareto_ui_model::{
    Action, Change, Content, Event, Frame, Key, Modifier, Notice, Picker, Serial, Shortcut, Signal,
    Surface,
};

use events::Delegate;

type Report = Rc<dyn Fn(Signal)>;

/// What the shell has on the screen.
#[derive(Default)]
struct State {
    report: Option<Report>,
    delegate: Option<Retained<Delegate>>,
    tray: Option<menu::Tray>,
    picker: Option<picker::Panel>,
    /// A share can arrive before AppKit has built the picker.
    share_host: Option<(i32, Instant)>,
    /// The open windows with a form or a list.
    windows: Vec<window::Window>,
    hot_keys: hot_keys::HotKeys,
    /// Looks for shortcuts while the menu is open.
    menu_looks: Option<CFRetained<CFRunLoopTimer>>,
    /// Hears what the user does with a notice.
    listener: Option<Retained<notices::Listener>>,
    /// The notices that the user may still see.
    notices: Vec<Notice>,
    /// The keyboard goes to a control that records a shortcut.
    recording: Option<recorder::Recording>,
    /// The application has finished and agrees to end.
    may_quit: bool,
    /// The system waits for an answer to its request to end.
    asked_to_quit: bool,
    /// Keeps everything off the screen.
    #[cfg(feature = "probe")]
    hidden: bool,
    /// Exercise window fades in a single offscreen test without changing
    /// the user's accessibility preferences.
    #[cfg(feature = "probe")]
    animate_offscreen: bool,
    /// Where the next test folder panel should start browsing.
    #[cfg(feature = "probe")]
    next_folder: Option<Retained<objc2_foundation::NSURL>>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn with<T>(work: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(work)
}

#[cfg(feature = "probe")]
fn is_hidden() -> bool {
    with(|state| state.hidden)
}

#[cfg(not(feature = "probe"))]
const fn is_hidden() -> bool {
    false
}

fn text(string: &str) -> Retained<NSString> {
    NSString::from_str(string)
}

/// Runs the closure on the main thread, also while a menu or an alert is
/// open. The main dispatch queue would not do: it stands still as long as one
/// of its own blocks shows an alert.
pub fn on_main(work: impl FnOnce(MainThreadMarker) + Send + 'static) {
    let Some(main) = CFRunLoop::main() else {
        return;
    };
    let work = std::sync::Mutex::new(Some(work));
    let block = RcBlock::new(move || {
        let work = work.lock().ok().and_then(|mut work| work.take());
        if let (Some(work), Some(mtm)) = (work, MainThreadMarker::new()) {
            work(mtm);
        }
    });
    // SAFETY: the mode is a constant of the system and a string, the block
    // takes nothing, and what it owns is `Send`. Core Foundation documents
    // this call for use from any thread, and copies the block.
    unsafe {
        main.perform_block(
            kCFRunLoopCommonModes.map(|mode| mode.as_ref()),
            Some(&block),
        )
    };
    main.wake_up();
}

/// Tells the application something.
fn report(signal: Signal) {
    let report = with(|state| state.report.clone());
    if let Some(report) = report {
        let arriving = matches!(signal, Signal::Arrived(_) | Signal::Selected(_));
        report(signal);
        // If a link started the app, let AppKit build the empty panel
        // while the routing thread looks for browsers.
        if arriving && with(|state| state.picker.is_none()) {
            on_main(picker::warm);
        }
    }
}

/// The number of the frame that the user sees.
fn serial(surface: Surface, action: &Action) -> Option<Serial> {
    with(|state| match surface {
        Surface::TrayMenu => state.tray.as_ref()?.serial_for(action),
        Surface::Picker => state
            .picker
            .as_ref()?
            .frame
            .as_ref()
            .map(|frame| frame.serial),
        _ => state
            .windows
            .iter()
            .find(|window| window.frame.surface == surface)
            .map(|window| window.frame.serial),
    })
}

fn act(surface: Surface, action: Action) {
    if let Some(serial) = serial(surface, &action) {
        report(Signal::Used(Event {
            surface,
            serial,
            action,
        }));
    }
}

fn press(surface: Surface, key: &str, held: Vec<Modifier>) {
    act(surface, Action::Used(Key::new(key), Change::Pressed(held)));
}

const MODIFIERS: [(NSEventModifierFlags, Modifier); 4] = [
    (NSEventModifierFlags::Control, Modifier::Control),
    (NSEventModifierFlags::Option, Modifier::Alt),
    (NSEventModifierFlags::Shift, Modifier::Shift),
    (NSEventModifierFlags::Command, Modifier::Command),
];

fn modifiers(flags: NSEventModifierFlags) -> Vec<Modifier> {
    MODIFIERS
        .into_iter()
        .filter(|(flag, _)| flags.contains(*flag))
        .map(|(_, modifier)| modifier)
        .collect()
}

fn flags(modifiers: &[Modifier]) -> NSEventModifierFlags {
    MODIFIERS
        .into_iter()
        .filter(|(_, modifier)| modifiers.contains(modifier))
        .fold(NSEventModifierFlags::empty(), |all, (flag, _)| all | flag)
}

/// The modifiers that are down now. A test has a keyboard of its own: the
/// person at this computer may be typing.
fn held() -> Vec<Modifier> {
    if is_hidden() {
        return Vec::new();
    }
    modifiers(NSEvent::modifierFlags_class())
}

pub fn show(frame: Frame, mtm: MainThreadMarker) {
    match &frame.content {
        Content::Tray(_) => menu::show(frame, mtm),
        Content::Picker(_) => picker::show(frame, mtm),
        Content::Form(_) | Content::Table(_) => window::show(frame, mtm),
    }
}

pub fn prepare(picker: &Picker, mtm: MainThreadMarker) {
    picker::prepare(picker, mtm);
}

pub fn hide(surface: Surface, mtm: MainThreadMarker) {
    match surface {
        Surface::Picker => picker::hide(mtm),
        Surface::TrayMenu => menu::hide(mtm),
        _ => window::hide(surface, mtm),
    }
}

pub fn listen(shortcuts: Vec<(Key, Shortcut)>, mtm: MainThreadMarker) {
    hot_keys::listen(shortcuts, mtm);
}

pub fn open_menu(mtm: MainThreadMarker) {
    menu::open(mtm);
}

pub fn say(words: &str, mtm: MainThreadMarker) {
    window::say(words, mtm);
}

pub fn quit(mtm: MainThreadMarker) {
    let was_asked = with(|state| {
        state.may_quit = true;
        std::mem::take(&mut state.asked_to_quit)
    });
    let app = NSApplication::sharedApplication(mtm);
    if was_asked {
        app.replyToApplicationShouldTerminate(true);
    } else {
        app.terminate(None);
    }
}

/// Prepares the application object. Nothing is on the screen after it.
fn start(report: impl Fn(Signal) + 'static, mtm: MainThreadMarker) -> Retained<NSApplication> {
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let delegate = Delegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    commands::install(mtm);
    with(|state| {
        state.report = Some(Rc::new(report));
        state.delegate = Some(delegate);
    });
    notices::listen(mtm);
    app
}

pub fn run(report: impl Fn(Signal) + 'static, mtm: MainThreadMarker) {
    start(report, mtm).run();
}

pub fn claim_links(mtm: MainThreadMarker) {
    events::claim_links(mtm);
}

pub fn give_links_to(app: &Path, mtm: MainThreadMarker) {
    events::give_links_to(app, mtm);
}

pub fn ask_for_notices(mtm: MainThreadMarker) {
    notices::ask(mtm);
}

pub fn notify(notice: Notice, mtm: MainThreadMarker) {
    notices::show(notice, mtm);
}

pub fn withdraw(notice: &Key, mtm: MainThreadMarker) {
    notices::withdraw(notice, mtm);
}
