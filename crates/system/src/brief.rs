//! The clipboard for a program that ends when its links are open.

use viareto_core::ports::{Availability, Clipboard, PortError};

use crate::System;

/// Copies only where the copy outlives the program.
///
/// A Linux desktop keeps no copy: the program that has made it hands it out,
/// and with the program the copy is gone.
pub struct BriefClipboard;

impl Clipboard for BriefClipboard {
    fn text(&self) -> Result<Option<String>, PortError> {
        System::default().text()
    }

    fn set_text(&self, text: &str) -> Result<(), PortError> {
        if cfg!(target_os = "linux") {
            return Err(PortError::new(
                "the copy would be gone at once, because Viareto does not run",
            ));
        }
        System::default().set_text(text)
    }

    fn shows_copies(&self) -> Availability<()> {
        System::default().shows_copies()
    }
}
