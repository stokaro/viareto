//! Windows for the Plasma desktop, drawn with Kirigami and Qt Quick Controls.
//!
//! The Linux desktop program can use this shell with the plasma feature
//! alone. Its session bus, notices, dates and panel use the Linux adapters.
//! The crate is empty on the other platforms.
#![cfg(target_os = "linux")]

#[cfg(feature = "qt")]
mod applications;
#[cfg(feature = "qt")]
use gio as desktop_io;
#[cfg(feature = "qt")]
#[path = "../../../shared/linux/bus.rs"]
mod bus;
#[cfg(feature = "qt")]
#[path = "../../../shared/linux/calendar.rs"]
mod calendar;
#[cfg(feature = "qt")]
#[path = "../../../shared/linux/notices.rs"]
mod notices;
#[cfg(feature = "qt")]
mod shell;
#[cfg(feature = "qt")]
pub use calendar::{day, time};
#[cfg(feature = "qt")]
mod images;
#[cfg(any(test, feature = "qt"))]
mod keys;
#[cfg(feature = "qt")]
#[path = "../../../shared/linux/layers.rs"]
mod layers;
#[cfg(feature = "qt")]
mod native;
#[cfg(feature = "qt")]
#[path = "../../../shared/linux/panel.rs"]
mod panel;
#[cfg(any(test, feature = "qt"))]
mod picker;
#[cfg(any(test, feature = "qt"))]
mod place;
#[cfg(feature = "qt")]
#[path = "../../../shared/linux/signs.rs"]
mod signs;
#[cfg(feature = "qt")]
use native::{close_menu, post_panel, x_display};
#[cfg(feature = "qt")]
#[path = "../../../shared/linux/shortcuts.rs"]
mod shortcuts;
#[cfg(any(test, feature = "qt"))]
mod views;

#[cfg(feature = "qt")]
pub use native::PlasmaShell;
#[cfg(feature = "qt")]
pub use shell::{CHECK_DISPLAY, check_display, look_for_display, run, stand_in};

#[cfg(all(feature = "qt", feature = "probe"))]
pub use native::probe;
