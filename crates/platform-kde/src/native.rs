//! The only boundary with C++. The application, engine and bridge live on
//! the main thread. Other threads can only post work to the bridge. No Qt
//! pointer or borrowed string crosses a thread or outlives the call.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Mutex;

use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::QString;
use viareto_ui_model::{Frame, Shell, Signal, Surface};

use crate::views::Views;

#[cxx_qt::bridge(namespace = "viareto")]
mod ffi {
    // SAFETY: Both functions take no pointers. Only the main thread enters
    // the loop, and the request to quit runs on that loop.
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        #[namespace = ""]
        type QString = cxx_qt_lib::QString;
        include!("viareto-platform-kde/src/desktop.h");
        fn runDesktop() -> i32;
        fn endDesktop();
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
        fn respond(self: &Controller, answer: &QString);

        #[qsignal]
        fn draw(self: Pin<&mut Controller>, page: &QString);

        #[qsignal]
        fn dismiss(self: Pin<&mut Controller>, surface: &QString);
    }

    impl cxx_qt::Threading for Controller {}
}

#[derive(Default)]
pub struct ControllerRust;

type Reporter = Rc<dyn Fn(Signal)>;

thread_local! {
    static REPORT: RefCell<Option<Reporter>> = const { RefCell::new(None) };
    static VIEWS: RefCell<Views> = RefCell::new(Views::default());
}
static DESKTOP: Mutex<Option<CxxQtThread<ffi::Controller>>> = Mutex::new(None);

fn report(signal: Signal) {
    if let Some(send) = REPORT.with_borrow(Clone::clone) {
        send(signal);
    }
}

impl ffi::Controller {
    fn ready(self: Pin<&mut Self>) {
        *DESKTOP.lock().unwrap() = Some(self.qt_thread());
        report(Signal::Started);
    }

    fn respond(&self, answer: &QString) {
        if let Some(event) = VIEWS.with_borrow(|views| views.event(&answer.to_string())) {
            report(Signal::Used(event));
        }
    }
}

fn on_main(show: impl FnOnce(Pin<&mut ffi::Controller>) + Send + 'static) {
    if let Some(thread) = DESKTOP.lock().unwrap().as_ref() {
        // Qt can have destroyed the controller on exit.
        let _ = thread.queue(show);
    }
}

/// A handle to the windows from any thread.
#[derive(Clone, Copy, Default)]
pub struct PlasmaShell;

impl Shell for PlasmaShell {
    fn show(&self, frame: &Frame) {
        let frame = frame.clone();
        on_main(move |controller| {
            if let Some(data) = VIEWS.with_borrow_mut(|views| views.draw(&frame)) {
                controller.draw(&QString::from(&data.to_string()));
            } else {
                controller.dismiss(&QString::from(frame.surface.name()));
            }
        });
    }

    fn hide(&self, surface: Surface) {
        on_main(move |controller| {
            VIEWS.with_borrow_mut(|views| views.hide(surface));
            controller.dismiss(&QString::from(surface.name()));
        });
    }

    fn quit(&self) {
        on_main(|_| ffi::endDesktop());
    }
}

/// Enter the event loop on the main thread, once, before showing any window.
pub fn run(report: impl Fn(Signal) + 'static) -> Result<(), &'static str> {
    if !["WAYLAND_DISPLAY", "DISPLAY"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|s| !s.is_empty()))
    {
        return Err("the windows need a desktop");
    }
    REPORT.set(Some(Rc::new(report)));
    let result = ffi::runDesktop();
    *DESKTOP.lock().unwrap() = None;
    REPORT.set(None);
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
    #[derive(Clone, Copy)]
    #[repr(i32)]
    pub enum Operation {
        Visible = 0,
        Click = 1,
        LastChoice = 2,
        Checked = 3,
        Unchecked = 4,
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
