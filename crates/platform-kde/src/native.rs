//! The only boundary with C++. The application, engine and bridge live on
//! the main thread. Other threads can only post work to the bridge. No Qt
//! pointer or borrowed string crosses a thread or outlives the call.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::pin::Pin;
use std::sync::Mutex;

use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::QString;
use viareto_ui_model::{
    Content, Extent, Frame, Key, Modifier, Notice, Shell, Shortcut, Signal, Surface,
};

use crate::panel::{Message, Panel};
use crate::shell::{self, report};
use crate::views::Views;
use crate::{notices, shortcuts};

#[cxx_qt::bridge(namespace = "viareto")]
mod ffi {
    // SAFETY: Only the main thread enters the loop and touches Qt windows.
    // The string arguments are borrowed for a call. The results are owned
    // values, with no pointer into the engine or the caller.
    unsafe extern "C++" {
        include!("cxx-qt-lib/qbytearray.h");
        #[namespace = ""]
        type QByteArray = cxx_qt_lib::QByteArray;
        include!("cxx-qt-lib/qstring.h");
        #[namespace = ""]
        type QString = cxx_qt_lib::QString;
        include!("viareto-platform-kde/src/desktop.h");
        fn runDesktop(check: bool) -> i32;
        fn endDesktop();
        fn localPath(url: &QString) -> QString;
        fn keyboardModifiers() -> i32;
        fn isX11() -> bool;
        fn xPointer() -> QString;
        fn closeMenu() -> bool;
        fn panelModifiers() -> u8;
        fn profileIcon(description: &QString) -> QString;
        fn trayPicture(description: &QString, side: i32, png: bool) -> QByteArray;
        #[cfg(feature = "probe")]
        include!("viareto-platform-kde/src/probe.h");
        #[cfg(feature = "probe")]
        fn tryControl(surface: &QString, key: &QString, operation: i32) -> bool;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type Controller = super::ControllerRust;

        #[qinvokable]
        fn ready(self: Pin<&mut Controller>);

        #[qinvokable]
        fn opening(self: &Controller);

        #[qsignal]
        #[cxx_name = "trayAvailable"]
        fn tray_available(self: Pin<&mut Controller>, present: bool);

        #[qsignal]
        #[cxx_name = "showMenu"]
        fn show_menu(self: Pin<&mut Controller>, token: &QString);

        #[qsignal]
        fn announce(self: Pin<&mut Controller>, surface: &QString, words: &QString);

        #[qinvokable]
        fn resized(self: &Controller, ticket: &QString, width: i32, height: i32);

        #[qinvokable]
        fn respond(self: &Controller, answer: &QString);

        #[qinvokable]
        fn find(self: &Controller, ticket: &QString, term: &QString) -> QString;

        #[qinvokable]
        fn navigate(self: &Controller, ticket: &QString, input: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "localFile"]
        fn local_file(self: &Controller, url: &QString) -> QString;

        #[qinvokable]
        fn modifiers(self: &Controller) -> i32;

        #[qinvokable]
        fn recording(self: &Controller, active: bool);

        #[qinvokable]
        fn layers(self: &Controller) -> bool;

        #[qinvokable]
        #[cxx_name = "xPosition"]
        fn x_position(self: &Controller) -> QString;

        #[qinvokable]
        #[cxx_name = "profileIcon"]
        fn profile_icon(self: &Controller, description: &QString) -> QString;

        #[qsignal]
        fn draw(self: Pin<&mut Controller>, page: &QString, token: &QString);

        #[qsignal]
        fn dismiss(self: Pin<&mut Controller>, surface: &QString);
    }

    impl cxx_qt::Threading for Controller {}
}

#[derive(Default)]
pub struct ControllerRust;

thread_local! {
    static VIEWS: RefCell<Views> = RefCell::new(Views::default());
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
}
type Command = Box<dyn FnOnce(Pin<&mut ffi::Controller>) + Send>;

// The resident can take a click before the window engine exists. A
// command accepted here must precede anything sent after Started.
enum Desktop {
    Starting(Vec<Command>),
    Running(CxxQtThread<ffi::Controller>),
    Ended,
}

static DESKTOP: Mutex<Desktop> = Mutex::new(Desktop::Starting(Vec::new()));

pub(crate) fn picture(details: &str, side: i32, png: bool) -> Vec<u8> {
    ffi::trayPicture(&QString::from(details), side, png)
        .as_slice()
        .to_vec()
}

impl ffi::Controller {
    fn ready(self: Pin<&mut Self>) {
        {
            let mut desktop = DESKTOP.lock().unwrap();
            let thread = self.qt_thread();
            if let Desktop::Starting(commands) = &mut *desktop {
                for command in commands.drain(..) {
                    let _ = thread.queue(command);
                }
            }
            *desktop = Desktop::Running(thread);
        }
        shell::ready();
    }

    fn opening(&self) {
        report(Signal::Opening(Surface::TrayMenu));
    }

    fn profile_icon(&self, description: &QString) -> QString {
        ffi::profileIcon(description)
    }

    fn x_position(&self) -> QString {
        ffi::xPointer()
    }

    fn layers(&self) -> bool {
        crate::layers::has_layers() == Some(true)
    }

    fn recording(&self, active: bool) {
        if active {
            shortcuts::pause();
        } else {
            shortcuts::resume();
        }
    }

    fn modifiers(&self) -> i32 {
        ffi::keyboardModifiers()
    }

    fn local_file(&self, url: &QString) -> QString {
        ffi::localPath(url)
    }

    fn find(&self, ticket: &QString, term: &QString) -> QString {
        let found = VIEWS.with_borrow(|views| views.find(&ticket.to_string(), &term.to_string()));
        QString::from(&serde_json::Value::Array(found).to_string())
    }

    fn navigate(&self, ticket: &QString, input: &QString) -> QString {
        let reply =
            VIEWS.with_borrow_mut(|views| views.navigate(&ticket.to_string(), &input.to_string()));
        QString::from(&reply.unwrap_or_default().to_string())
    }

    fn resized(&self, ticket: &QString, width: i32, height: i32) {
        let signal =
            VIEWS.with_borrow_mut(|views| views.resized(&ticket.to_string(), width, height));
        if let Some(signal) = signal {
            report(signal);
        }
    }

    fn respond(&self, answer: &QString) {
        if let Some(event) = VIEWS.with_borrow(|views| views.event(&answer.to_string())) {
            report(Signal::Used(event));
        }
    }
}

fn on_main(show: impl FnOnce(Pin<&mut ffi::Controller>) + Send + 'static) {
    match &mut *DESKTOP.lock().unwrap() {
        Desktop::Starting(commands) => commands.push(Box::new(show)),
        Desktop::Running(thread) => {
            // Qt can have destroyed the controller on exit.
            let _ = thread.queue(show);
        }
        Desktop::Ended => {}
    }
}

/// Keep the session bus on the normal shutdown path, including any
/// clicks still in the application's queue.
pub(crate) fn session_ended() {
    on_main(|_| report(Signal::Ending));
}

pub(crate) fn x_display() -> Option<String> {
    ffi::isX11()
        .then(|| std::env::var("DISPLAY").ok())
        .flatten()
}

pub(crate) fn close_menu() -> bool {
    ffi::closeMenu()
}

/// The panel is another program. On X11 the server still knows the
/// state of the keyboard when the panel tells us about a choice.
fn panel_modifiers() -> Vec<Modifier> {
    let mask = ffi::panelModifiers();
    [
        Modifier::Control,
        Modifier::Alt,
        Modifier::Shift,
        Modifier::Command,
    ]
    .into_iter()
    .enumerate()
    .filter_map(|(bit, key)| (mask & (1 << bit) != 0).then_some(key))
    .collect()
}

/// The status notifier runs off the GUI thread. Ignore events after
/// the tray has gone and keep the Wayland token with its command.
pub(crate) fn post_panel(message: Message) {
    on_main(move |controller| {
        if PANEL.with_borrow(Option::is_none) {
            return;
        }
        match message {
            Message::Opening => report(Signal::Opening(Surface::TrayMenu)),
            Message::Chosen(key, token) => {
                if let Some(event) =
                    VIEWS.with_borrow(|views| views.tray_command(key, panel_modifiers()))
                {
                    let signal = Signal::Used(event);
                    report(match token {
                        Some(token) => Signal::WithToken(token, Box::new(signal)),
                        None => signal,
                    });
                }
            }
            Message::Shown(visible) => controller.tray_available(visible),
            Message::HasTray(has_tray) => {
                controller.tray_available(has_tray);
                report(Signal::HasTray(has_tray));
            }
        }
    });
}

fn take_token() -> QString {
    let token = shell::with(|state| std::mem::take(&mut state.token));
    QString::from(&token)
}

/// A handle to the windows from any thread.
#[derive(Clone, Copy, Default)]
pub struct PlasmaShell;

impl Shell for PlasmaShell {
    fn show(&self, frame: &Frame) {
        let frame = frame.clone();
        on_main(move |controller| {
            let token = take_token();
            if let Some(data) = VIEWS.with_borrow_mut(|views| views.draw(&frame)) {
                if let Content::Tray(tray) = &frame.content {
                    PANEL.with_borrow_mut(|panel| {
                        panel.get_or_insert_with(Panel::default).show(tray)
                    });
                }
                controller.draw(&QString::from(&data.to_string()), &token);
            } else {
                controller.dismiss(&QString::from(frame.surface.name()));
            }
        });
    }

    fn hide(&self, surface: Surface) {
        on_main(move |controller| {
            if surface == Surface::TrayMenu {
                PANEL.set(None);
            }
            // The window can still report its final size as it closes.
            controller.dismiss(&QString::from(surface.name()));
            VIEWS.with_borrow_mut(|views| views.hide(surface));
        });
    }

    fn pass(&self, token: &str) {
        let token = token.to_owned();
        on_main(move |_| shell::with(|state| state.token = token));
    }

    fn size(&self, sizes: &[(Surface, Extent)]) {
        let sizes = sizes.to_vec();
        on_main(move |_| VIEWS.with_borrow_mut(|views| views.sizes(&sizes)));
    }

    fn say(&self, surface: Surface, words: &str) {
        let words = words.to_owned();
        on_main(move |controller| {
            controller.announce(&QString::from(surface.name()), &QString::from(&words))
        });
    }

    fn listen(&self, shortcuts: &[(Key, Shortcut)]) {
        let wanted = shortcuts.to_vec();
        on_main(move |_| shortcuts::listen(wanted));
    }

    fn open_menu(&self) {
        on_main(|controller| controller.show_menu(&take_token()));
    }

    fn ask_for_notices(&self) {
        on_main(|_| notices::ask());
    }

    fn notify(&self, notice: &Notice) {
        let notice = notice.clone();
        on_main(move |_| notices::show(notice));
    }

    fn withdraw(&self, key: &Key) {
        let key = key.clone();
        on_main(move |_| notices::withdraw(key));
    }

    fn close(&self) {
        on_main(|_| shell::close());
    }

    fn quit(&self) {
        on_main(|_| end());
    }
}

pub(crate) fn end() {
    ffi::endDesktop();
}

pub(crate) fn desktop(check: bool) -> Result<(), &'static str> {
    let result = ffi::runDesktop(check);
    *DESKTOP.lock().unwrap() = Desktop::Ended;
    PANEL.set(None);
    VIEWS.set(Views::default());
    match result {
        0 => Ok(()),
        _ => Err("Qt could not start the Plasma interface"),
    }
}

/// Use real controls from the thread of the test. The loop stays on the main thread.
#[cfg(feature = "probe")]
pub mod probe {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    /// Keep these values in step with the switch in probe.cpp.
    #[derive(Clone, Copy, Debug)]
    #[repr(i32)]
    pub enum Operation {
        Visible = 0,
        Click = 1,
        LastChoice = 2,
        Checked = 3,
        Unchecked = 4,
        TypeZ = 5,
        HasCursor = 6,
        Up = 7,
        Record = 8,
        Find = 9,
        Focus = 10,
        Extend = 11,
        Open = 12,
        Delete = 13,
        DragToEnd = 14,
        SaveFile = 15,
        CancelFolder = 16,
        PanelVisible = 17,
        ChooseApp = 18,
        LeaveField = 19,
        NewName = 20,
        OriginalName = 34,
        HistoryLink = 21,
        Copy = 22,
        StartSearch = 23,
        FirstRow = 24,
        RightClick = 25,
        AtEnd = 26,
        AwayFromEnd = 27,
        Middle = 28,
        MiddleKept = 29,
        Gone = 30,
        StartTyping = 31,
        Widen = 32,
        Wider = 33,
        Keys = 35,
        Marked = 36,
        Unmarked = 37,
        HasText = 38,
        RepeatDigit = 39,
        PopupEscape = 40,
        HoldShift = 41,
        ReleaseShift = 42,
        Hover = 43,
        Hidden = 44,
        ValueOnRight = 45,
        ValueOnLeft = 46,
        UnderPointer = 47,
        BesidePointer = 48,
        WindowSize = 49,
        Resize = 50,
        Maximize = 51,
        Maximized = 52,
        Active = 53,
        PointAtRecorder = 54,
        Recording = 55,
        Sequence = 56,
        InitialSize = 57,
        FocusRecorder = 58,
        MenuAtPointer = 59,
        PointAtMenu = 60,
    }

    pub fn control(surface: Surface, key: &str, operation: Operation) -> bool {
        let key = key.to_owned();
        let (send, receive) = mpsc::channel();
        on_main(move |_| {
            let present = ffi::tryControl(
                &QString::from(surface.name()),
                &QString::from(&key),
                operation as i32,
            );
            let _ = send.send(present);
        });
        receive
            .recv_timeout(Duration::from_secs(3))
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_next_presentation_can_use_the_token() {
        shell::with(|state| state.token = "viareto-example".into());
        assert_eq!(take_token().to_string(), "viareto-example");
        assert!(take_token().to_string().is_empty());
    }

    #[test]
    fn only_a_local_file_can_answer_the_chooser() {
        let path = |url: &str| ffi::localPath(&QString::from(url)).to_string();
        assert_eq!(path("file:///tmp/one%20%23two"), "/tmp/one #two");
        for name in [
            "https://example.test/a",
            "file://example.test/a",
            "file:relative",
            "file:////example.test/a",
            "file:///tmp/a?query",
            "file:///tmp/a#field",
            "file:///tmp/a%00b",
            "file:///tmp/invalid%",
        ] {
            assert!(path(name).is_empty(), "{name}");
        }
    }
}
