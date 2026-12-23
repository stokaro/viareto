//! What the shell has on the screen, and the way to it from other threads.
//!
//! Every object of WinUI lives in [`State`], in a variable of the thread that
//! runs the shell.

use std::cell::RefCell;
use std::rc::Rc;

use viareto_ui_model::Signal;

use crate::NoWindows;
use crate::native::application;

type Report = Rc<dyn Fn(Signal)>;

#[derive(Default)]
struct State {
    report: Option<Report>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// WinUI must not be called in the closure, because it can call back.
fn with<T>(work: impl FnOnce(&mut State) -> T) -> T {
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

pub fn quit() {
    application::exit();
}

pub fn run(signals: impl Fn(Signal) + 'static) -> Result<(), NoWindows> {
    with(|state| state.report = Some(Rc::new(signals)));
    application::run(|| {
        report(Signal::Started);
        Ok(())
    })
    .map_err(|error| NoWindows(application::explain(&error)))
}
