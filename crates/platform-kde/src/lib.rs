//! Windows for the Plasma desktop, drawn with Kirigami and Qt Quick Controls.
//!
//! The crate is empty on the other platforms. Its test program draws the
//! picker, forms, tables and tray. The installed application still uses GTK.
#![cfg(target_os = "linux")]

#[cfg(feature = "qt")]
mod applications;
#[cfg(feature = "qt")]
mod images;
#[cfg(any(test, feature = "qt"))]
mod keys;
#[cfg(feature = "qt")]
mod native;
#[cfg(feature = "qt")]
#[path = "../../../shared/linux/panel.rs"]
mod panel;
#[cfg(any(test, feature = "qt"))]
mod picker;
#[cfg(feature = "qt")]
#[path = "../../../shared/linux/signs.rs"]
mod signs;
#[cfg(feature = "qt")]
use native::post_panel;
#[cfg(any(test, feature = "qt"))]
mod views;

#[cfg(feature = "qt")]
pub use native::{PlasmaShell, run};

#[cfg(all(feature = "qt", feature = "probe"))]
pub use native::probe;
