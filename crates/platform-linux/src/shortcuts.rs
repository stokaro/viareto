//! The shortcuts that work in every app, under X11.
//!
//! A program there asks the server for a key together with modifiers, and
//! gets the presses from then on, whatever window has the keyboard. Wayland
//! has nothing like it: the desktop assigns the keys, see the portal in
//! `viareto-system`.

use std::os::fd::AsRawFd as _;

use gtk::glib;
use viareto_ui_model::{Key, KeyName, Listened, Modifier, Shortcut, Signal, Taken};
use x11rb::connection::Connection as _;
use x11rb::errors::{ConnectionError, ReplyError};
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, ModMask};
use x11rb::protocol::{ErrorKind, Event};
use x11rb::rust_connection::RustConnection;

use crate::shell::{report, with};
use crate::{keys, tray_menu, x11};

const MODIFIERS: [(Modifier, ModMask); 4] = [
    (Modifier::Shift, ModMask::SHIFT),
    (Modifier::Control, ModMask::CONTROL),
    // Alt and Super in every common keyboard layout.
    (Modifier::Alt, ModMask::M1),
    (Modifier::Command, ModMask::M4),
];

/// Caps Lock and Num Lock are modifiers as well, and the server wants every
/// combination with them.
const LOCKS: [u16; 4] = [0, 1 << 1, 1 << 4, 1 << 1 | 1 << 4];

/// A key with its modifiers, as the server has them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Grab {
    code: u8,
    held: u16,
}

impl Grab {
    /// `None` when the server has no such key.
    fn of(shortcut: &Shortcut) -> Option<Grab> {
        let KeyName::Place(place) = shortcut.key else {
            return None;
        };
        let held = MODIFIERS
            .iter()
            .filter(|(modifier, _)| shortcut.modifiers.contains(modifier))
            .fold(0, |held, (_, mask)| held | u16::from(*mask));
        Some(Grab {
            code: keys::code(place)?.try_into().ok()?,
            held,
        })
    }
}

struct Entry {
    key: Key,
    shortcut: Shortcut,
    result: Result<Grab, Taken>,
}

#[derive(Default)]
pub struct Shortcuts {
    wanted: Vec<(Key, Shortcut)>,
    entries: Vec<Entry>,
    ear: Option<Ear>,
    last: Option<Press>,
    /// While the user records keys, they have to reach the window.
    is_paused: bool,
}

/// The last key that was pressed.
#[derive(Clone, Copy, Debug)]
struct Press {
    code: u8,
    released: Option<u32>,
}

/// The server repeats a key that stays down, with a release before each press.
/// Both have the same time then, in milliseconds, and no finger is that fast.
const REPEATS: u32 = 5;

/// A connection for the presses alone.
struct Ear {
    connection: RustConnection,
    root: u32,
}

impl Ear {
    fn new() -> Result<Ear, String> {
        let display = gtk::gdk::Display::default().and_then(|display| x11::name(&display));
        let display = display.ok_or("this is no X server")?;
        let (connection, screen) =
            x11rb::connect(Some(&display)).map_err(|error| error.to_string())?;
        let root = connection.setup().roots[screen].root;
        // The connection stays until the program ends.
        let socket = connection.stream().as_raw_fd();
        glib_unix::unix_fd_add_local(socket, glib::IOCondition::IN, |_, _| match hear() {
            Ok(()) => glib::ControlFlow::Continue,
            Err(_) => glib::ControlFlow::Break,
        });
        Ok(Ear { connection, root })
    }

    /// Returns whether the keys were free.
    fn take(&self, grab: Grab) -> Result<bool, ReplyError> {
        for lock in LOCKS {
            let held = ModMask::from(grab.held | lock);
            let answer = self
                .connection
                .grab_key(
                    false,
                    self.root,
                    held,
                    grab.code,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )?
                .check();
            match answer {
                Ok(()) => {}
                Err(error) => {
                    self.give_back(grab)?;
                    return match error {
                        ReplyError::X11Error(error) if error.error_kind == ErrorKind::Access => {
                            Ok(false)
                        }
                        error => Err(error),
                    };
                }
            }
        }
        Ok(true)
    }

    fn give_back(&self, grab: Grab) -> Result<(), ConnectionError> {
        for lock in LOCKS {
            let held = ModMask::from(grab.held | lock);
            self.connection.ungrab_key(grab.code, self.root, held)?;
        }
        self.connection.flush()
    }
}

pub fn listen(wanted: Vec<(Key, Shortcut)>) {
    let is_paused = with(|state| {
        state.shortcuts.wanted = wanted;
        state.shortcuts.is_paused
    });
    if !is_paused {
        update();
    }
}

/// The command that has these keys.
pub fn find(code: u32, held: &[Modifier]) -> Option<Key> {
    let pressed = Shortcut::new(held, KeyName::Place(keys::place(code)?));
    with(|state| {
        let mut entries = state.shortcuts.entries.iter();
        let entry = entries.find(|entry| entry.result.is_ok() && entry.shortcut == pressed)?;
        Some(entry.key.clone())
    })
}

/// Nothing of Viareto answers to its shortcuts from now on.
pub fn pause() {
    with(|state| {
        let shortcuts = &mut state.shortcuts;
        shortcuts.is_paused = true;
        for entry in std::mem::take(&mut shortcuts.entries) {
            shortcuts.give_back(&entry);
        }
    });
}

pub fn resume() {
    if with(|state| std::mem::take(&mut state.shortcuts.is_paused)) {
        update();
    }
}

impl Shortcuts {
    fn give_back(&self, entry: &Entry) {
        if let (Some(ear), Ok(grab)) = (&self.ear, &entry.result) {
            // Without the server nobody has the keys.
            let _ = ear.give_back(*grab);
        }
    }

    fn take(&mut self, shortcut: &Shortcut) -> Result<Grab, Taken> {
        let missing = "the keyboard does not have this key";
        let grab = Grab::of(shortcut).ok_or_else(|| Taken::Otherwise(missing.to_owned()))?;
        if self.ear.is_none() {
            self.ear = Some(Ear::new().map_err(Taken::Otherwise)?);
        }
        let ear = self.ear.as_ref().expect("it was made above");
        match ear.take(grab) {
            Ok(true) => Ok(grab),
            // A desktop takes its own keys in the same way.
            Ok(false) => Err(Taken::ByApp),
            Err(error) => Err(Taken::Otherwise(error.to_string())),
        }
    }

    fn released(&mut self, code: u8, time: u32) {
        if let Some(last) = self.last.as_mut().filter(|last| last.code == code) {
            last.released = Some(time);
        }
    }

    /// The command for a press, unless it is a repetition.
    fn pressed(&mut self, code: u8, state: u16, time: u32) -> Option<Key> {
        let press = Press {
            code,
            released: None,
        };
        let last = self.last.replace(press);
        if let Some(last) = last.filter(|last| last.code == code)
            && last
                .released
                .is_none_or(|released| time.wrapping_sub(released) <= REPEATS)
        {
            return None;
        }
        let all = MODIFIERS
            .iter()
            .fold(0, |all, (_, mask)| all | u16::from(*mask));
        let grab = Grab {
            code,
            held: state & all,
        };
        let mut entries = self.entries.iter();
        let entry = entries.find(|entry| entry.result.as_ref() == Ok(&grab))?;
        Some(entry.key.clone())
    }
}

/// Asks for what is wanted and tells the application what came of it.
fn update() {
    let listened = with(|state| {
        let shortcuts = &mut state.shortcuts;
        let wanted = shortcuts.wanted.clone();
        // The old ones go first, because two commands may have changed their
        // keys with each other.
        let (mut entries, old): (Vec<Entry>, Vec<Entry>) = std::mem::take(&mut shortcuts.entries)
            .into_iter()
            .partition(|entry| {
                let is_it = |(key, shortcut): &(Key, Shortcut)| {
                    *key == entry.key && *shortcut == entry.shortcut
                };
                entry.result.is_ok() && wanted.iter().any(is_it)
            });
        for entry in old {
            shortcuts.give_back(&entry);
        }
        for (key, shortcut) in wanted {
            if entries.iter().any(|entry| entry.key == key) {
                continue;
            }
            entries.push(Entry {
                result: shortcuts.take(&shortcut),
                key,
                shortcut,
            });
        }
        let listened = entries.iter().map(|entry| Listened {
            key: entry.key.clone(),
            shortcut: entry.shortcut.clone(),
            result: entry.result.as_ref().map(|_| ()).map_err(Clone::clone),
        });
        let listened = listened.collect();
        shortcuts.entries = entries;
        listened
    });
    report(Signal::Listening(listened));
    // An answer of the server can have a press with it.
    let _ = hear();
}

/// Takes what the server has sent.
fn hear() -> Result<(), ConnectionError> {
    loop {
        let key = with(|state| {
            let shortcuts = &mut state.shortcuts;
            let Some(ear) = &shortcuts.ear else {
                return Ok(None);
            };
            let Some(event) = ear.connection.poll_for_event()? else {
                return Ok(None);
            };
            let key = match event {
                Event::KeyPress(event) => {
                    shortcuts.pressed(event.detail, event.state.into(), event.time)
                }
                Event::KeyRelease(event) => {
                    shortcuts.released(event.detail, event.time);
                    None
                }
                _ => None,
            };
            Ok(Some(key))
        });
        match key {
            Ok(Some(Some(key))) => report(Signal::Shortcut {
                key,
                closed_menu: tray_menu::close(),
            }),
            Ok(Some(None)) => {}
            Ok(None) => return Ok(()),
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_counts_once_and_only_with_its_modifiers() {
        let shortcut = Shortcut::new(&[Modifier::Control, Modifier::Alt], KeyName::Place("KeyO"));
        let grab = Grab::of(&shortcut).unwrap();
        assert_eq!((grab.code, grab.held), (32, 0b1100));
        let mut shortcuts = Shortcuts {
            entries: vec![Entry {
                key: "open".into(),
                shortcut,
                result: Ok(grab),
            }],
            ..Shortcuts::default()
        };
        // With Caps Lock, Num Lock and the second layout.
        let state = 0b10_0000_0001_1110;
        let open = Some("open".into());
        assert_eq!(shortcuts.pressed(32, state, 100), open);
        assert_eq!(shortcuts.pressed(32, state, 700), None, "a repetition");
        shortcuts.released(32, 730);
        assert_eq!(shortcuts.pressed(32, state, 730), None, "a repetition");
        shortcuts.released(32, 800);
        assert_eq!(shortcuts.pressed(32, state, 900), open);
        shortcuts.released(32, 950);
        let with_shift = shortcuts.pressed(32, 0b1101, 1100);
        assert_eq!(with_shift, None, "Shift is held too");
    }

    #[test]
    fn a_key_without_a_place_is_no_shortcut() {
        let shortcut = Shortcut::new(&[Modifier::Control], KeyName::Character('o'));
        assert_eq!(Grab::of(&shortcut), None);
    }
}
