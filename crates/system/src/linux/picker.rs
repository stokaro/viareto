//! Where the picker can appear on this desktop.
//!
//! This test needs no toolkit. The Plasma shell uses the same protocol
//! list, and GTK asks its layer-shell library.

use super::clipboard::{has_x11, is_wayland};
use viareto_core::ports::{Availability, PickerPlace};

#[path = "../../../../shared/linux/layers.rs"]
mod layers;

/// Asks the display of this session.
pub fn picker_place() -> Availability<PickerPlace> {
    if is_wayland() {
        match layers::has_layers() {
            Some(true) => Availability::Available(PickerPlace::AtPointer),
            Some(false) => Availability::Available(PickerPlace::ByDesktop),
            None => Availability::unavailable(viareto_core::word!("linux-no-compositor")),
        }
    } else if has_x11() {
        Availability::Available(PickerPlace::AtPointer)
    } else {
        Availability::unavailable(viareto_core::word!("linux-no-display"))
    }
}
