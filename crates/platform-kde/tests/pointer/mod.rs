//! A pointer for the outer Sway of the private Plasma picture session.
//! The application only sees KWin's ordinary seat. The test moves this
//! pointer once, never presses a button and then removes the device.

use std::env;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{Event, WlRegistry};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1 as Manager,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1 as Pointer,
};

struct Seat;
delegate_noop!(Seat: ignore Manager);
delegate_noop!(Seat: ignore Pointer);

impl Dispatch<WlRegistry, GlobalListContents> for Seat {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

pub struct Mouse {
    connection: Connection,
    pointer: Pointer,
}

impl Mouse {
    pub fn start() -> Self {
        assert_eq!(env::var("AROUND").as_deref(), Ok("wayland-1"));
        assert_eq!(env::var("WAYLAND_DISPLAY").as_deref(), Ok("wayland-9"));
        let runtime = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").unwrap());
        assert_eq!(
            runtime,
            PathBuf::from(env::var_os("HOME").unwrap()).join("run")
        );
        let socket = UnixStream::connect(runtime.join("wayland-1")).unwrap();
        let connection = Connection::from_socket(socket).unwrap();
        let (globals, queue) = registry_queue_init::<Seat>(&connection).unwrap();
        let handle = queue.handle();
        let manager: Manager = globals.bind(&handle, 1..=1, ()).unwrap();
        let pointer = manager.create_virtual_pointer(None, &handle, ());
        connection.roundtrip().unwrap();
        // Let the nested compositor add the new device first.
        thread::sleep(Duration::from_millis(150));
        pointer.motion_absolute(100, 570, 430, 1400, 1000);
        pointer.frame();
        connection.roundtrip().unwrap();
        thread::sleep(Duration::from_millis(150));
        Self {
            connection,
            pointer,
        }
    }
}

impl Drop for Mouse {
    fn drop(&mut self) {
        self.pointer.destroy();
        let _ = self.connection.flush();
    }
}
