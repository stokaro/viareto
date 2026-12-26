//! The windows of other programs under X11, as window managers describe them:
//! <https://specifications.freedesktop.org/wm-spec/latest/>. Wayland shows a
//! program no windows but its own.

use std::error::Error;

use x11rb::CURRENT_TIME;
use x11rb::connection::Connection as _;
use x11rb::properties::WmClass;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConnectionExt as _, EventMask,
    Window,
};
use x11rb::rust_connection::RustConnection;

use super::windows::Owner;

x11rb::atom_manager! {
    Names: NamesCookie {
        _NET_SUPPORTED,
        _NET_CLIENT_LIST_STACKING,
        _NET_ACTIVE_WINDOW,
        _NET_WM_PID,
        _NET_WM_NAME,
    }
}

/// The request comes from the user and not from the window itself, so the
/// window manager grants it.
const BY_USER: u32 = 2;

/// The instance of a window that a Chromium browser made for a web app. Its
/// class is the one of the browser.
const WEB_APP: &[u8] = b"crx_";

/// Asks the window manager for the window with one of these classes that was
/// in front last. `false` when there is none, or nobody to ask.
pub fn bring_forward(classes: &[String]) -> bool {
    ask(classes).unwrap_or(false)
}

/// A window of another program.
#[derive(Debug, Eq, PartialEq)]
pub struct Active {
    window: Window,
    instance: Vec<u8>,
    class: Vec<u8>,
    /// The number of its process, if the program says it.
    pub process: Option<u32>,
}

impl Active {
    pub fn is_one_of(&self, classes: &[String]) -> bool {
        is_one_of(&self.instance, &self.class, classes)
    }

    /// What stands in its title bar.
    pub fn title(&self) -> Option<String> {
        title(self.window).ok().filter(|title| !title.is_empty())
    }
}

fn title(window: Window) -> Result<String, Box<dyn Error>> {
    /// In units of four bytes. A title is a line.
    const MOST: u32 = 4096;
    let (connection, _) = x11rb::connect(None)?;
    let names = Names::new(&connection)?.reply()?;
    let read = |name: Atom| {
        let kind = AtomEnum::ANY;
        connection.get_property(false, window, name, kind, 0, MOST)
    };
    let title = read(names._NET_WM_NAME)?.reply()?.value;
    if !title.is_empty() {
        return Ok(String::from_utf8_lossy(&title).into_owned());
    }
    // Old programs have only this one. The type `STRING` is Latin-1.
    let title = read(AtomEnum::WM_NAME.into())?.reply()?;
    if title.type_ == Atom::from(AtomEnum::STRING) {
        return Ok(title.value.into_iter().map(char::from).collect());
    }
    Ok(String::from_utf8_lossy(&title.value).into_owned())
}

/// The window that has the focus, as the window manager says.
pub fn active() -> Option<Active> {
    let (connection, screen) = x11rb::connect(None).ok()?;
    let root = connection.setup().roots[screen].root;
    let names = Names::new(&connection).ok()?.reply().ok()?;
    active_window(&connection, root, names).ok().flatten()
}

fn active_window(
    connection: &RustConnection,
    root: Window,
    names: Names,
) -> Result<Option<Active>, Box<dyn Error>> {
    let what = names._NET_ACTIVE_WINDOW;
    let window = list(connection, root, what, AtomEnum::WINDOW)?;
    let Some(window) = window.first().copied().filter(|window| *window != 0) else {
        return Ok(None);
    };
    let Some(class) = WmClass::get(connection, window)?.reply_unchecked()? else {
        return Ok(None);
    };
    let process = list(connection, window, names._NET_WM_PID, AtomEnum::CARDINAL)?;
    Ok(Some(Active {
        window,
        instance: class.instance().to_owned(),
        class: class.class().to_owned(),
        process: process.first().copied(),
    }))
}

/// The owners of all windows that the window manager has, on every desktop.
/// `None` when there is no window manager to ask.
pub fn owners() -> Option<Vec<Owner>> {
    all_owners().ok().flatten()
}

fn all_owners() -> Result<Option<Vec<Owner>>, Box<dyn Error>> {
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let names = Names::new(&connection)?.reply()?;
    let can = list(&connection, root, names._NET_SUPPORTED, AtomEnum::ATOM)?;
    if !can.contains(&names._NET_CLIENT_LIST_STACKING) {
        return Ok(None);
    }
    let order = names._NET_CLIENT_LIST_STACKING;
    let windows = list(&connection, root, order, AtomEnum::WINDOW)?;
    let owner = |window: Window| {
        // A window can close at any time.
        let class = WmClass::get(&connection, window).ok()?;
        let class = class.reply_unchecked().ok()??;
        Some(Owner::Class {
            instance: class.instance().to_owned(),
            class: class.class().to_owned(),
        })
    };
    Ok(Some(windows.into_iter().filter_map(owner).collect()))
}

/// Tells whose window comes to the front, beginning with the one that is
/// there. It returns when the X server is gone.
pub fn watch(note: &dyn Fn(Owner)) -> Result<(), Box<dyn Error>> {
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let names = Names::new(&connection)?.reply()?;
    let changes = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    connection
        .change_window_attributes(root, &changes)?
        .check()?;
    loop {
        // The window can be gone by now.
        if let Ok(Some(active)) = active_window(&connection, root, names) {
            note(Owner::Class {
                instance: active.instance,
                class: active.class,
            });
        }
        loop {
            if let Event::PropertyNotify(event) = connection.wait_for_event()?
                && event.atom == names._NET_ACTIVE_WINDOW
            {
                break;
            }
        }
    }
}

fn ask(classes: &[String]) -> Result<bool, Box<dyn Error>> {
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let names = Names::new(&connection)?.reply()?;
    let can = list(&connection, root, names._NET_SUPPORTED, AtomEnum::ATOM)?;
    if !can.contains(&names._NET_ACTIVE_WINDOW) {
        return Ok(false);
    }
    let order = names._NET_CLIENT_LIST_STACKING;
    let windows = list(&connection, root, order, AtomEnum::WINDOW)?;
    // They come from the back to the front.
    let window = windows.into_iter().rev().find(|window| {
        // A window can close at any time.
        let class = WmClass::get(&connection, *window).map(|class| class.reply_unchecked());
        class.is_ok_and(|class| {
            class.is_ok_and(|class| {
                class.is_some_and(|class| is_one_of(class.instance(), class.class(), classes))
            })
        })
    });
    let Some(window) = window else {
        return Ok(false);
    };
    let what = names._NET_ACTIVE_WINDOW;
    let event = ClientMessageEvent::new(32, window, what, [BY_USER, CURRENT_TIME, 0, 0, 0]);
    let to = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    connection.send_event(false, root, to, event)?.check()?;
    Ok(true)
}

fn list(
    connection: &RustConnection,
    of: Window,
    name: Atom,
    kind: AtomEnum,
) -> Result<Vec<u32>, Box<dyn Error>> {
    let reply = connection
        .get_property(false, of, name, kind, 0, u32::MAX)?
        .reply()?;
    Ok(reply.value32().into_iter().flatten().collect())
}

pub fn is_one_of(instance: &[u8], class: &[u8], classes: &[String]) -> bool {
    let is = |own: &[u8]| {
        classes
            .iter()
            .any(|class| own.eq_ignore_ascii_case(class.as_bytes()))
    };
    is(instance) || (is(class) && !instance.starts_with(WEB_APP))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use x11rb::COPY_DEPTH_FROM_PARENT;
    use x11rb::protocol::Event;
    use x11rb::protocol::xproto::{
        ChangeWindowAttributesAux, CreateWindowAux, PropMode, WindowClass,
    };
    use x11rb::wrapper::ConnectionExt as _;

    fn classes(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_window_belongs_to_a_browser_by_its_class() {
        let chromium = classes(&["chromium"]);
        assert!(is_one_of(b"chromium", b"Chromium", &chromium));
        assert!(is_one_of(
            b"Navigator",
            b"firefox-esr",
            &classes(&["firefox-esr"])
        ));
        assert!(!is_one_of(b"Navigator", b"firefox", &chromium));
        // A web app is no window of the browser, and has a class to find it by.
        assert!(!is_one_of(b"crx_abc", b"Chromium", &chromium));
        assert!(is_one_of(b"crx_abc", b"Chromium", &classes(&["crx_abc"])));
    }

    /// Stands in for the window manager, so it runs only on a screen without
    /// one.
    #[test]
    fn the_window_in_front_is_asked_for() {
        if std::env::var_os("VIARETO_TEST_SCREEN").is_none()
            || std::env::var_os("DISPLAY").is_none()
            || std::env::var_os("WAYLAND_DISPLAY").is_some()
        {
            return;
        }
        let (connection, screen) = x11rb::connect(None).unwrap();
        let root = connection.setup().roots[screen].root;
        let names = Names::new(&connection).unwrap().reply().unwrap();
        if !list(&connection, root, names._NET_SUPPORTED, AtomEnum::ATOM)
            .unwrap()
            .is_empty()
        {
            return;
        }
        let browser = classes(&["test-browser"]);
        assert!(!bring_forward(&browser), "nobody manages the windows");

        let window = |class: &[u8]| {
            let window = connection.generate_id().unwrap();
            let (depth, visual) = (COPY_DEPTH_FROM_PARENT, 0);
            let kind = WindowClass::INPUT_OUTPUT;
            let more = CreateWindowAux::new();
            connection
                .create_window(depth, window, root, 0, 0, 9, 9, 0, kind, visual, &more)
                .unwrap();
            let (name, text) = (AtomEnum::WM_CLASS, AtomEnum::STRING);
            connection
                .change_property8(PropMode::REPLACE, window, name, text, class)
                .unwrap();
            window
        };
        let entitle = |window: Window, name: Atom, kind: Atom, title: &[u8]| {
            connection
                .change_property8(PropMode::REPLACE, window, name, kind, title)
                .unwrap()
                .check()
                .unwrap();
        };
        let back = window(b"test-browser\0Test-Browser\0");
        let front = window(b"test-browser\0Test-Browser\0");
        let other = window(b"editor\0Editor\0");
        let tell = |name: Atom, kind: AtomEnum, values: &[u32]| {
            connection
                .change_property32(PropMode::REPLACE, root, name, kind, values)
                .unwrap()
                .check()
                .unwrap();
        };
        tell(
            names._NET_SUPPORTED,
            AtomEnum::ATOM,
            &[names._NET_ACTIVE_WINDOW],
        );
        let order = names._NET_CLIENT_LIST_STACKING;
        // One of them is gone already.
        let gone = connection.generate_id().unwrap();
        tell(order, AtomEnum::WINDOW, &[back, front, other, gone]);
        let events = ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY);
        connection
            .change_window_attributes(root, &events)
            .unwrap()
            .check()
            .unwrap();

        assert!(!bring_forward(&classes(&["another"])));
        assert!(bring_forward(&browser));
        let start = Instant::now();
        let asked = loop {
            match connection.poll_for_event().unwrap() {
                Some(Event::ClientMessage(event)) => break event,
                _ => assert!(start.elapsed() < Duration::from_secs(10)),
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        assert_eq!(
            (asked.window, asked.type_),
            (front, names._NET_ACTIVE_WINDOW)
        );
        assert_eq!(asked.data.as_data32()[0], BY_USER);

        let active_name = names._NET_ACTIVE_WINDOW;
        tell(active_name, AtomEnum::WINDOW, &[other]);
        let named = active().unwrap();
        assert_eq!(named.title(), None, "it has none");
        // An old program writes Latin-1 and nothing else.
        let old = AtomEnum::WM_NAME.into();
        entitle(other, old, AtomEnum::STRING.into(), b"Caf\xe9");
        assert_eq!(named.title().as_deref(), Some("Café"));
        let utf8 = connection.intern_atom(false, b"UTF8_STRING").unwrap();
        let utf8 = utf8.reply().unwrap().atom;
        entitle(other, names._NET_WM_NAME, utf8, "Команда Acme".as_bytes());
        assert_eq!(named.title().as_deref(), Some("Команда Acme"));

        for name in [names._NET_SUPPORTED, order, active_name] {
            connection.delete_property(root, name).unwrap();
        }
        connection.flush().unwrap();
    }
}
