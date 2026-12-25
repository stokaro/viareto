//! What a program may do under X11 and not under Wayland: read the pointer
//! and the keyboard, and place a window. GTK 4 offers none of it, so this is
//! a connection of its own to the same server.

use gdk4_x11::{X11Display, X11Monitor, X11Surface};
use gtk::gdk;
use gtk::prelude::*;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{
    ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, EventMask, InputFocus, KeyButMask,
    StackMode,
};
use x11rb::rust_connection::RustConnection;

/// The distance between the pointer and the window. Nothing of the window is
/// below the pointer, so the second half of a double click chooses nothing.
const GAP: i32 = 12;

/// A part of the screen, in the pixels of the server.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Where the user is.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    /// `None` where nobody knows it.
    pointer: Option<(i32, i32)>,
    /// The part of the monitor with the pointer that windows may use.
    area: Area,
    /// The pixels of the server in one of GTK.
    scale: i32,
}

impl Spot {
    /// A place on a monitor, counted from its corner. For Wayland, which
    /// knows no other place, and has the pixels of GTK.
    pub fn on(monitor: &gdk::Monitor, pointer: Option<(i32, i32)>) -> Spot {
        let area = monitor.geometry();
        Spot {
            pointer,
            area: Area {
                x: 0,
                y: 0,
                width: area.width(),
                height: area.height(),
            },
            scale: 1,
        }
    }

    /// The upper left corner for a window of this size: at the pointer, or
    /// in the middle. An open window keeps its upper edge, which is `top`.
    pub fn corner(&self, size: (i32, i32), top: Option<i32>) -> (i32, i32) {
        let (x, y) = match self.pointer {
            Some(pointer) => corner(pointer, size, self.area),
            None => middle(size, self.area),
        };
        let last = self.area.y + self.area.height - size.1;
        let kept = top.map(|top| top.min(last).max(self.area.y));
        (x, kept.unwrap_or(y))
    }

    /// The width of the monitor in the pixels of GTK.
    pub const fn width(&self) -> i32 {
        self.area.width / self.scale
    }

    /// How high a window can be whose upper edge is here, in the pixels of
    /// GTK.
    pub fn height(&self, top: Option<i32>) -> i32 {
        let above = top.map_or(0, |top| top - self.area.y);
        (self.area.height - above) / self.scale
    }
}

pub struct Server {
    connection: RustConnection,
    root: u32,
    state: u32,
    above: u32,
}

/// The name of the X server. `None` on Wayland.
pub fn name(display: &gdk::Display) -> Option<String> {
    let display = display.downcast_ref::<X11Display>()?;
    Some(display.name().into())
}

impl Server {
    /// `None` on Wayland.
    pub fn of(display: &gdk::Display) -> Option<Server> {
        let (connection, screen) = x11rb::connect(Some(&name(display)?)).ok()?;
        let root = connection.setup().roots.get(screen)?.root;
        let atom = |name: &str| {
            let cookie = connection.intern_atom(false, name.as_bytes()).ok()?;
            Some(cookie.reply().ok()?.atom)
        };
        let (state, above) = (atom("_NET_WM_STATE")?, atom("_NET_WM_STATE_ABOVE")?);
        Some(Server {
            connection,
            root,
            state,
            above,
        })
    }

    /// The pointer with the monitor it is on.
    pub fn spot(&self, display: &gdk::Display) -> Option<Spot> {
        let reply = self.connection.query_pointer(self.root).ok()?;
        let reply = reply.reply().ok()?;
        let pointer = (i32::from(reply.root_x), i32::from(reply.root_y));
        let monitors = display.monitors();
        let found = (0..monitors.n_items())
            .filter_map(|at| monitors.item(at).and_downcast::<X11Monitor>())
            .map(|monitor| {
                let scale = monitor.scale_factor().max(1);
                (area(monitor.geometry(), scale), monitor, scale)
            })
            .find(|(area, _, _)| area.has(pointer));
        let (_, monitor, scale) = found?;
        Some(Spot {
            pointer: Some(pointer),
            area: area(monitor.workarea(), scale),
            scale,
        })
    }

    /// The numbers of the keys that are down.
    pub fn down(&self) -> Vec<u32> {
        let keys = || Some(self.connection.query_keymap().ok()?.reply().ok()?.keys);
        numbers(&keys().unwrap_or_default())
    }

    /// The modifiers that are down.
    pub fn held(&self) -> gdk::ModifierType {
        let mask = || {
            let reply = self.connection.query_pointer(self.root).ok()?;
            Some(reply.reply().ok()?.mask)
        };
        held(mask().unwrap_or_default())
    }

    /// Asks the window manager to keep the window above the others, out of
    /// the task bar, and at the pointer. The window has to be mapped, because
    /// a window manager chooses the first place itself. An open window keeps
    /// its upper edge, which is `top`. Returns the edge.
    pub fn place(
        &self,
        window: &impl IsA<gtk::Window>,
        spot: &Spot,
        top: Option<i32>,
    ) -> Option<i32> {
        let window = window.as_ref();
        let surface = window.surface().and_downcast::<X11Surface>()?;
        let id = u32::try_from(surface.xid()).ok()?;
        surface.set_skip_taskbar_hint(true);
        surface.set_skip_pager_hint(true);
        // The server has to know about the new window before this connection
        // says something about it.
        surface.display().sync();
        let size = (window.width() * spot.scale, window.height() * spot.scale);
        let (x, y) = spot.corner(size, top);
        // The shadow around a window belongs to its surface.
        let (left, above) = window.surface_transform();
        let inside = |distance: f64| distance.round() as i32 * spot.scale;
        // Without a window manager a window that does not take the keyboard
        // stays below the others.
        let position = ConfigureWindowAux::new()
            .x(x - inside(left))
            .y(y - inside(above))
            .stack_mode(StackMode::ABOVE);
        const ADD: u32 = 1;
        const FROM_AN_APP: u32 = 1;
        let above =
            ClientMessageEvent::new(32, id, self.state, [ADD, self.above, 0, FROM_AN_APP, 0]);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        // Without an answer the window is where the window manager put it.
        let _ = self
            .connection
            .send_event(false, self.root, mask, above)
            .map(drop);
        let _ = self.connection.configure_window(id, &position).map(drop);
        let _ = self.connection.flush();
        Some(y)
    }

    /// Gives the keyboard to a window that the user has clicked, at the time
    /// of the click. GTK would take the time from its own notes, and they can
    /// be wrong.
    pub fn focus(&self, window: &impl IsA<gtk::Window>, time: u32) {
        let surface = window.as_ref().surface().and_downcast::<X11Surface>();
        let id = surface.and_then(|surface| u32::try_from(surface.xid()).ok());
        if let Some(id) = id {
            let parent = InputFocus::PARENT;
            let _ = self.connection.set_input_focus(parent, id, time).map(drop);
            let _ = self.connection.flush();
        }
    }
}

/// The corner and the size of a window without its shadow, as the server has
/// them.
#[cfg(feature = "probe")]
pub fn area_of(window: &gtk::Window) -> Option<[i32; 4]> {
    let server = Server::of(&WidgetExt::display(window))?;
    let surface = window.surface().and_downcast::<X11Surface>()?;
    let id = u32::try_from(surface.xid()).ok()?;
    let connection = &server.connection;
    let origin = connection
        .translate_coordinates(id, server.root, 0, 0)
        .ok()?;
    let origin = origin.reply().ok()?;
    let (left, top) = window.surface_transform();
    Some([
        i32::from(origin.dst_x) + left.round() as i32,
        i32::from(origin.dst_y) + top.round() as i32,
        window.width(),
        window.height(),
    ])
}

fn area(of: gdk::Rectangle, scale: i32) -> Area {
    Area {
        x: of.x() * scale,
        y: of.y() * scale,
        width: of.width() * scale,
        height: of.height() * scale,
    }
}

impl Area {
    const fn has(&self, (x, y): (i32, i32)) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

/// The server has one bit for each key.
fn numbers(keys: &[u8; 32]) -> Vec<u32> {
    (0..256)
        .filter(|key| keys[key / 8] >> (key % 8) & 1 == 1)
        .filter_map(|key| u32::try_from(key).ok())
        .collect()
}

/// `Mod1` is Alt and `Mod4` is Super in every common keyboard layout.
fn held(mask: KeyButMask) -> gdk::ModifierType {
    [
        (KeyButMask::SHIFT, gdk::ModifierType::SHIFT_MASK),
        (KeyButMask::CONTROL, gdk::ModifierType::CONTROL_MASK),
        (KeyButMask::MOD1, gdk::ModifierType::ALT_MASK),
        (KeyButMask::MOD4, gdk::ModifierType::SUPER_MASK),
    ]
    .into_iter()
    .filter(|(flag, _)| mask.contains(*flag))
    .fold(gdk::ModifierType::empty(), |all, (_, held)| all | held)
}

/// The upper left corner of a window: below the pointer, or above it where
/// there is no room, and inside the area.
fn corner(pointer: (i32, i32), size: (i32, i32), area: Area) -> (i32, i32) {
    let right = area.x + area.width - size.0;
    let bottom = area.y + area.height - size.1;
    let below = pointer.1 + GAP;
    let y = if below <= bottom {
        below
    } else {
        pointer.1 - GAP - size.1
    };
    (
        (pointer.0 - size.0 / 2).min(right).max(area.x),
        y.min(bottom).max(area.y),
    )
}

/// The upper left corner of a window in the middle of the area.
fn middle(size: (i32, i32), area: Area) -> (i32, i32) {
    (
        area.x + (area.width - size.0).max(0) / 2,
        area.y + (area.height - size.1).max(0) / 2,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area {
        x: 1000,
        y: 30,
        width: 1920,
        height: 1050,
    };

    #[test]
    fn the_window_is_next_to_the_pointer_and_on_its_monitor() {
        let size = (400, 200);
        for (pointer, wanted) in [
            // Below, in the middle.
            ((2000, 500), (1800, 512)),
            // No room at the sides.
            ((1010, 500), (1000, 512)),
            ((2910, 500), (2520, 512)),
            // No room below.
            ((2000, 1000), (1800, 788)),
            // In the bar at the top.
            ((2000, 5), (1800, 30)),
        ] {
            assert_eq!(corner(pointer, size, AREA), wanted, "{pointer:?}");
        }
        // A window that is larger than the area begins at its corner.
        assert_eq!(corner((2000, 500), (3000, 2000), AREA), (1000, 30));
    }

    #[test]
    fn without_a_pointer_the_window_is_in_the_middle() {
        let spot = Spot {
            pointer: None,
            area: AREA,
            scale: 1,
        };
        assert_eq!(spot.corner((400, 200), None), (1760, 455));
        assert_eq!(spot.corner((3000, 2000), None), (1000, 30));
        // It grows downward, and moves up only when it has to.
        assert_eq!(spot.corner((400, 500), Some(455)), (1760, 455));
        assert_eq!(spot.corner((400, 800), Some(455)), (1760, 280));
    }

    #[test]
    fn the_keys_are_read_from_their_bits() {
        let mut keys = [0; 32];
        keys[1] = 0b0000_0100;
        keys[31] = 0b1000_0000;
        assert_eq!(numbers(&keys), [10, 255]);
    }
}
