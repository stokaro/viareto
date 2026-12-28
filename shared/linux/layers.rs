//! Ask the compositor about layer-shell without depending on a toolkit.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use wayland_client::globals::{Global, GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{Event, WlRegistry};
use wayland_client::{Connection, Dispatch, QueueHandle};

/// What lets a program put a surface above every window. GNOME does not have
/// it. <https://wayland.app/protocols/wlr-layer-shell-unstable-v1>
const LAYERS: &str = "zwlr_layer_shell_v1";
/// A compositor answers within a few milliseconds, or it hangs.
const PATIENCE: Duration = Duration::from_millis(500);

pub(crate) fn has_layers() -> Option<bool> {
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
