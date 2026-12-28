//! Windows for the Plasma desktop, drawn with Kirigami and Qt Quick Controls.
//!
//! The crate is empty on the other platforms. At present it draws Welcome
//! and the General page of Settings for the tests. The desktop program keeps
//! using the existing Linux shell until the remaining surfaces are ready.
#![cfg(target_os = "linux")]

#[cfg(feature = "qt")]
mod native;
#[cfg(any(test, feature = "qt"))]
mod views;

#[cfg(feature = "qt")]
pub use native::{PlasmaShell, run};

#[cfg(all(feature = "qt", feature = "probe"))]
pub use native::probe;
