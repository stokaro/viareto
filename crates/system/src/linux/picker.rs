//! Where the picker can appear on this desktop.
//!
//! The shell finds the same out for itself when it draws the picker. This is
//! for programs without a toolkit.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use viareto_core::ports::{Availability, PickerPlace};
use wayland_client::globals::{Global, GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{Event, WlRegistry};
use wayland_client::{Connection, Dispatch, QueueHandle};

use super::clipboard::{has_x11, is_wayland};

/// What lets a program put a surface above every window. GNOME does not have
/// it. <https://wayland.app/protocols/wlr-layer-shell-unstable-v1>
const LAYERS: &str = "zwlr_layer_shell_v1";
/// A compositor answers within a few milliseconds, or it hangs.
const PATIENCE: Duration = Duration::from_millis(500);

/// Asks the display of this session.
pub fn picker_place() -> Availability<PickerPlace> {
    if is_wayland() {
        match has_layers() {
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

fn has_layers() -> Option<bool> {
    let (sender, receiver) = mpsc::channel();
    // The library waits as long as the compositor does.
    thread::spawn(move || sender.send(is_offered(LAYERS)));
    receiver.recv_timeout(PATIENCE).ok()?
}

/// Whether the compositor offers this interface.
fn is_offered(interface: &str) -> Option<bool> {
    let connection = Connection::connect_to_env().ok()?;
    let (globals, _queue) = registry_queue_init::<Reader>(&connection).ok()?;
    let is_there = |list: &[Global]| list.iter().any(|global| global.interface == interface);
    Some(globals.contents().with_list(is_there))
}

/// Reads the list once.
struct Reader;

impl Dispatch<WlRegistry, GlobalListContents> for Reader {
    fn event(
        _: &mut Reader,
        _: &WlRegistry,
        _: Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Reader>,
    ) {
    }
}
