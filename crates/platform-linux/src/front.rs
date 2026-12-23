//! The right to bring a window to the front.
//!
//! A desktop keeps a window that nobody asked for behind the others. A program
//! that the user just clicked in can pass its right on as a token: to a window
//! of its own, or to a browser that it starts.

use std::cell::Cell;

use gdk4_x11::{X11Display, X11Surface};
use gtk::prelude::*;
use gtk::{gdk, gio};

thread_local! {
    static COUNT: Cell<u32> = const { Cell::new(0) };
}

/// A token for this moment, under X11. The user has done nothing in the window
/// just now, so this is only for a window that they still have to answer.
pub fn now(window: &impl IsA<gtk::Native>) -> Option<String> {
    let surface = window.surface().and_downcast::<X11Surface>()?;
    // GTK takes a name that begins with the time for the time alone.
    Some(format!("_TIME{}", gdk4_x11::x11_get_server_time(&surface)))
}

/// A token for what the user does in a window of this program now.
pub fn token() -> Option<String> {
    let display = gdk::Display::default()?;
    if let Some(display) = display.downcast_ref::<X11Display>() {
        // The time in the name is all that a window manager needs. Announcing
        // it would show a program that starts, and often there is none.
        // https://specifications.freedesktop.org/startup-notification-spec/0.1/
        let time = display.user_time();
        let count = COUNT.replace(COUNT.get().wrapping_add(1));
        let process = std::process::id();
        return (time > 0).then(|| format!("viareto-{process}-{count}_TIME{time}"));
    }
    let context = display.app_launch_context();
    let token = context.startup_notify_id(gio::AppInfo::NONE, &[])?;
    Some(token.into())
}
