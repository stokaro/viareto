//! The windows of all apps under a compositor that tells about them, such as
//! Sway, labwc, Hyprland and niri. GNOME and Plasma do not have this protocol.
//! <https://wayland.app/protocols/wlr-foreign-toplevel-management-unstable-v1>

use std::collections::HashMap;
use std::error::Error;

use wayland_client::backend::ObjectId;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{Event as RegistryEvent, WlRegistry};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy as _, QueueHandle, event_created_child,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::{
    Event, State, ZwlrForeignToplevelHandleV1 as Toplevel,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::{
    EVT_TOPLEVEL_OPCODE, Event as ManagerEvent, ZwlrForeignToplevelManagerV1 as Manager,
};

#[derive(Default)]
struct Window {
    app: String,
    is_active: bool,
    /// What the application knows already.
    was_active: bool,
}

/// Keeps the windows up to date.
#[derive(Default)]
struct Windows {
    windows: HashMap<ObjectId, Window>,
    /// The apps that came to the front since the last look.
    came: Vec<String>,
    is_over: bool,
}

/// Connects, and waits until the compositor has named every window.
fn connect() -> Result<(EventQueue<Windows>, Windows), Box<dyn Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Windows>(&connection)?;
    let _manager: Manager = globals.bind(&queue.handle(), 1..=3, ())?;
    let mut windows = Windows::default();
    // The windows come with the first answer, and their names with the second.
    queue.roundtrip(&mut windows)?;
    queue.roundtrip(&mut windows)?;
    Ok((queue, windows))
}

/// The identities of the apps that have a window.
pub fn apps() -> Option<Vec<String>> {
    let (_queue, windows) = connect().ok()?;
    let apps = windows.windows.into_values().map(|window| window.app);
    Some(apps.collect())
}

/// Tells which app comes to the front, beginning with the one that is there.
/// It returns when the compositor is gone.
pub fn watch(note: &dyn Fn(String)) -> Result<(), Box<dyn Error>> {
    let (mut queue, mut windows) = connect()?;
    while !windows.is_over {
        windows.came.drain(..).for_each(note);
        queue.blocking_dispatch(&mut windows)?;
    }
    Ok(())
}

impl Dispatch<Toplevel, ()> for Windows {
    fn event(
        windows: &mut Windows,
        toplevel: &Toplevel,
        event: Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Windows>,
    ) {
        let window = windows.windows.entry(toplevel.id()).or_default();
        match event {
            Event::AppId { app_id } => window.app = app_id,
            Event::State { state } => window.is_active = is_active(&state),
            // Everything before belongs together.
            Event::Done => {
                if window.is_active && !window.was_active {
                    windows.came.push(window.app.clone());
                }
                window.was_active = window.is_active;
            }
            Event::Closed => {
                windows.windows.remove(&toplevel.id());
                toplevel.destroy();
            }
            _ => {}
        }
    }
}

/// The state is a list of numbers of 32 bits in the order of the machine.
fn is_active(state: &[u8]) -> bool {
    let (states, _) = state.as_chunks::<4>();
    let active = State::Activated as u32;
    states
        .iter()
        .any(|state| u32::from_ne_bytes(*state) == active)
}

impl Dispatch<Manager, ()> for Windows {
    fn event(
        windows: &mut Windows,
        _: &Manager,
        event: ManagerEvent,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Windows>,
    ) {
        if let ManagerEvent::Finished = event {
            windows.is_over = true;
        }
    }

    event_created_child!(Windows, Manager, [
        EVT_TOPLEVEL_OPCODE => (Toplevel, ()),
    ]);
}

impl Dispatch<WlRegistry, GlobalListContents> for Windows {
    fn event(
        _: &mut Windows,
        _: &WlRegistry,
        _: RegistryEvent,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Windows>,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_active_state_is_one_of_the_list() {
        let list = |states: &[State]| -> Vec<u8> {
            let numbers = states.iter().map(|state| (*state as u32).to_ne_bytes());
            numbers.flatten().collect()
        };
        assert!(!is_active(&[]));
        assert!(!is_active(&list(&[State::Maximized, State::Fullscreen])));
        assert!(is_active(&list(&[State::Maximized, State::Activated])));
    }
}
