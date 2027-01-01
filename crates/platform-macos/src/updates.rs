//! The bridge to the updater of the direct download.
//!
//! Sparkle looks for a new version, checks its signature, shows what is new
//! and installs it. Only the packager of the download links the Swift adapter
//! for it. Without the adapter every wish is answered with a reason.

use std::time::SystemTime;

use crate::native;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// The user wants to know now, and sees the answer in a window.
    Check,
    /// Whether it looks by itself once a day.
    Automatic(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Whether it looks by itself, and when it has looked the last time.
    Checks {
        automatic: bool,
        last: Option<SystemTime>,
    },
    /// A check that nobody asked for has found this version.
    Available(String),
    /// The user has seen that version, or there is none any more.
    Settled,
    /// Why there are no checks.
    Failed(String),
}

/// Starts the updater and listens to it until the program ends. To be called
/// once on the main thread. It asks the network for nothing before the user
/// has agreed.
pub fn open(hear: impl Fn(Heard) + 'static) {
    native::updates::open(hear);
}

/// Can be called from any thread. The answer goes to the closure of [`open`].
pub fn ask(wish: Wish) {
    native::on_main(move |mtm| native::updates::ask(wish, mtm));
}
