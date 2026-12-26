//! The apps that have a window, and the one that is in front, as far as the
//! desktop tells about the windows of other programs. GNOME tells nothing
//! about them under Wayland.

use std::error::Error;
use std::thread;

use viareto_core::ports::{Availability, PortError};
use viareto_core::target::AppId;

use super::clipboard::{has_x11, is_wayland};
use super::{System, front, kwin, toplevels, window_classes};
use crate::desktop::Entry;
use crate::fronts::Fronts;

/// Whose window it is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Owner {
    /// Under X11.
    Class { instance: Vec<u8>, class: Vec<u8> },
    /// The identity that an app gives itself under Wayland. It should be the
    /// name of its desktop entry.
    App(String),
}

impl Owner {
    pub fn is_app(&self, id: &AppId, entry: &Entry) -> bool {
        let classes = window_classes(id, entry);
        match self {
            Owner::Class { instance, class } => front::is_one_of(instance, class, &classes),
            Owner::App(name) => {
                AppId::new(name.as_str()) == *id
                    || classes.iter().any(|class| class.eq_ignore_ascii_case(name))
            }
        }
    }
}

static FRONTS: Fronts<Owner> = Fronts::new();

impl System {
    /// The owners of all windows. `None` where the desktop does not name them.
    pub(super) fn open_windows(&self) -> Option<Vec<Owner>> {
        if !is_wayland() {
            return front::owners();
        }
        let apps = match self.is_plasma {
            true => kwin::apps(),
            false => toplevels::apps(),
        };
        Some(apps?.into_iter().map(Owner::App).collect())
    }

    pub(super) fn fronts(&self) -> Availability<Vec<Owner>> {
        FRONTS.get()
    }
}

/// Remembers from now on which app is in front, for as long as the desktop
/// tells it.
pub fn watch_front() {
    FRONTS.begin();
    thread::spawn(|| {
        let why = match watch() {
            Ok(()) => PortError::new("the desktop has ended"),
            Err(why) => {
                eprintln!("viareto: nobody tells which window is in front: {why}");
                PortError::new("this desktop does not tell a program which window is in front")
            }
        };
        FRONTS.end(&why);
    });
}

fn watch() -> Result<(), Box<dyn Error>> {
    let app = |name| FRONTS.note(Owner::App(name));
    if !is_wayland() {
        return match has_x11() {
            true => front::watch(&|owner| FRONTS.note(owner)),
            false => Err("this session has no display".into()),
        };
    }
    match System::default().is_plasma {
        true => kwin::watch(&app),
        false => toplevels::watch(&app),
    }
}

/// Leaves nothing of [`watch_front`] in the desktop.
pub fn end_watch() {
    if is_wayland() && System::default().is_plasma {
        kwin::end_watch();
    }
}
