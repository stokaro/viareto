//! What a program may do under X11 and not under Wayland: read the pointer
//! and the keyboard, and place a window. GTK 4 offers none of it, so this is
//! a connection of its own to the same server.

use gdk4_x11::{X11Display, X11Monitor, X11Surface};
use gtk::gdk;
use gtk::prelude::*;
use viareto_ui_model::{self as model, Opening, Point};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{
    ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, EventMask, InputFocus, KeyButMask,
    StackMode,
};
use x11rb::rust_connection::RustConnection;

/// A part of the screen, in the pixels of the server.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl From<Area> for model::Area {
    fn from(area: Area) -> model::Area {
        model::Area {
            left: f64::from(area.x),
            top: f64::from(area.y),
            width: f64::from(area.width),
            height: f64::from(area.height),
        }
    }
}

/// Where the user is.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    /// `None` where nobody knows the pointer.
    pointer: Option<Opening>,
    /// The part of the monitor with the pointer that windows may use.
    area: Area,
    /// The pixels of the server in one of GTK.
    scale: i32,
}

/// What decides where a window goes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Place {
    /// The point of the window that goes under the pointer, in the pixels of
    /// GTK. Without one the window opens beside it.
    pub under: Option<Point>,
    /// Where the window is already.
    pub old: Option<Area>,
}

impl Spot {
    /// A place on a monitor, counted from its corner. For Wayland, which
    /// knows no other place, and has the pixels of GTK.
    pub fn on(monitor: &gdk::Monitor, pointer: Option<(i32, i32)>) -> Spot {
        let area = monitor.geometry();
        let area = Area {
            x: 0,
            y: 0,
            width: area.width(),
            height: area.height(),
        };
        Spot::new(pointer, area, 1)
    }

    fn new(pointer: Option<(i32, i32)>, area: Area, scale: i32) -> Spot {
        let point = |(x, y)| (f64::from(x), f64::from(y));
        let opening = |pointer| Opening::new(point(pointer), area.into(), f64::from(scale));
        Spot {
            pointer: pointer.map(opening),
            area,
            scale,
        }
    }

    /// The upper left corner for a window of this size: at the pointer, or
    /// in the middle.
    pub fn corner(&self, size: (i32, i32), place: Place) -> (i32, i32) {
        if let Some(opening) = &self.pointer {
            let scale = f64::from(self.scale);
            let under = place.under.map(|(x, y)| (x * scale, y * scale));
            let old = place.old.map(Into::into);
            let size = (f64::from(size.0), f64::from(size.1));
            let (x, y) = opening.corner(size, under, old);
            return (x.round() as i32, y.round() as i32);
        }
        let (x, y) = middle(size, self.area);
        let last = self.area.y + self.area.height - size.1;
        let kept = place.old.map(|old| old.y.min(last).max(self.area.y));
        (x, kept.unwrap_or(y))
    }

    /// The pointer when the window opened.
    pub const fn opening(&self) -> Option<Opening> {
        self.pointer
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

    fn pointer(&self) -> Option<(i32, i32)> {
        let reply = self.connection.query_pointer(self.root).ok()?;
        let reply = reply.reply().ok()?;
        Some((i32::from(reply.root_x), i32::from(reply.root_y)))
    }

    /// Where the pointer is in the coordinates of [`Spot::opening`].
    pub fn point(&self) -> Option<Point> {
        self.pointer().map(|(x, y)| (f64::from(x), f64::from(y)))
    }

    /// The pointer with the monitor it is on.
    pub fn spot(&self, display: &gdk::Display) -> Option<Spot> {
        let pointer = self.pointer()?;
        let monitors = display.monitors();
        let found = (0..monitors.n_items())
            .filter_map(|at| monitors.item(at).and_downcast::<X11Monitor>())
            .map(|monitor| {
                let scale = monitor.scale_factor().max(1);
                (area(monitor.geometry(), scale), monitor, scale)
            })
            .find(|(area, _, _)| area.has(pointer));
        let (_, monitor, scale) = found?;
        Some(Spot::new(
            Some(pointer),
            area(monitor.workarea(), scale),
            scale,
        ))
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
    /// a window manager chooses the first place itself. Returns where it is
    /// now.
    pub fn place(&self, window: &impl IsA<gtk::Window>, spot: &Spot, place: Place) -> Option<Area> {
        let window = window.as_ref();
        let surface = window.surface().and_downcast::<X11Surface>()?;
        let id = u32::try_from(surface.xid()).ok()?;
        surface.set_skip_taskbar_hint(true);
        surface.set_skip_pager_hint(true);
        // The server has to know about the new window before this connection
        // says something about it.
        surface.display().sync();
        let size = (window.width() * spot.scale, window.height() * spot.scale);
        let (x, y) = spot.corner(size, place);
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
        Some(Area {
            x,
            y,
            width: size.0,
            height: size.1,
        })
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
    fn without_a_pointer_the_window_is_in_the_middle() {
        let spot = Spot::new(None, AREA, 1);
        let new = Place::default();
        assert_eq!(spot.corner((400, 200), new), (1760, 455));
        assert_eq!(spot.corner((3000, 2000), new), (1000, 30));
        // It grows downward, and moves up only when it has to.
        let old = Area {
            y: 455,
            ..Area::default()
        };
        let open = Place {
            under: None,
            old: Some(old),
        };
        assert_eq!(spot.corner((400, 500), open), (1760, 455));
        assert_eq!(spot.corner((400, 800), open), (1760, 280));
    }

    #[test]
    fn a_window_has_its_place_in_the_pixels_of_the_server() {
        let spot = Spot::new(Some((2000, 500)), AREA, 2);
        let place = Place {
            under: Some((60.0, 50.0)),
            old: None,
        };
        assert_eq!(spot.corner((400, 200), place), (1880, 400));
    }

    #[test]
    fn the_keys_are_read_from_their_bits() {
        let mut keys = [0; 32];
        keys[1] = 0b0000_0100;
        keys[31] = 0b1000_0000;
        assert_eq!(numbers(&keys), [10, 255]);
    }
}
