//! Windows for the Plasma desktop, drawn with Kirigami and Qt Quick Controls.
//!
//! The crate is empty on the other platforms. Its test program draws the
//! picker, forms and tables. The installed application still uses GTK.
#![cfg(target_os = "linux")]

#[cfg(feature = "qt")]
mod applications;
#[cfg(any(test, feature = "qt"))]
mod keys;
#[cfg(feature = "qt")]
mod native;
#[cfg(any(test, feature = "qt"))]
mod picker;
#[cfg(any(test, feature = "qt"))]
mod views;

#[cfg(feature = "qt")]
pub use native::{PlasmaShell, run};

#[cfg(all(feature = "qt", feature = "probe"))]
pub use native::probe;
