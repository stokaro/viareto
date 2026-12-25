//! The picker on Wayland, where the compositor has layers.
//!
//! A window of Wayland cannot choose its place, say that it leaves the
//! keyboard alone, or come above one that fills the screen. A surface of a
//! layer can. KWin and most compositors other than Mutter have them, see
//! `docs/decisions/layer-shell.md`.
//!
//! No program may ask where the pointer is. A surface gets to know it when
//! the pointer is on it, so an empty one covers every output for a moment.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use crate::native::{Edge, Layer};
use crate::x11::Spot;

/// How long the compositor may need to tell where the pointer is, after the
/// surfaces are drawn. Sway and COSMIC tell it only when the pointer moves,
/// and then nobody waits longer.
const LOOKS: Duration = Duration::from_millis(40);

/// How long all of it may take. A computer without a graphics card needs up
/// to a tenth of a second for the first picture of two large surfaces.
const LONGEST: Duration = Duration::from_millis(250);

/// Where the user is, and the output of that.
pub type Found = Option<(gdk::Monitor, Spot)>;

/// Looks for the pointer. It ends when this is dropped.
pub struct Search(Rc<Covers>);

type Tell = Box<dyn FnOnce(Found)>;

struct Covers {
    windows: RefCell<Vec<gtk::Window>>,
    /// How many of them are not drawn yet.
    blank: Cell<usize>,
    ends: Cell<Option<glib::SourceId>>,
    /// Waits for an output, when there is none at all.
    waits: Cell<Option<(gio::ListModel, glib::SignalHandlerId)>>,
    tell: RefCell<Option<Tell>>,
}

impl Search {
    /// Calls the function once, but not before this returns.
    pub fn start(display: &gdk::Display, tell: impl FnOnce(Found) + 'static) -> Search {
        let covers = Rc::new(Covers {
            windows: RefCell::default(),
            blank: Cell::default(),
            ends: Cell::default(),
            waits: Cell::default(),
            tell: RefCell::new(Some(Box::new(tell))),
        });
        covers.look(display);
        Search(covers)
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        self.0.tell.take();
        self.0.close();
    }
}

impl Covers {
    fn look(self: &Rc<Self>, display: &gdk::Display) {
        let monitors = display.monitors();
        let monitors = monitors.iter::<gdk::Monitor>().filter_map(Result::ok);
        let windows = monitors.map(|monitor| cover(display, monitor, self));
        let windows: Vec<_> = windows.collect();
        if windows.is_empty() {
            // A compositor closes a surface that has no place to be.
            self.wait(display);
            return;
        }
        self.blank.set(windows.len());
        for window in &windows {
            window.set_visible(true);
            self.watch(window);
        }
        self.windows.replace(windows);
        self.end_after(LONGEST);
    }

    fn wait(self: &Rc<Self>, display: &gdk::Display) {
        let (covers, monitors) = (Rc::downgrade(self), display.monitors());
        let display = display.downgrade();
        let waits = monitors.connect_items_changed(move |monitors, _, _, _| {
            let found = covers.upgrade().zip(display.upgrade());
            if let Some((covers, display)) = found.filter(|_| monitors.n_items() > 0) {
                covers.end_waiting();
                covers.look(&display);
            }
        });
        self.waits.set(Some((monitors, waits)));
    }

    fn end_waiting(&self) {
        if let Some((monitors, waits)) = self.waits.take() {
            monitors.disconnect(waits);
        }
    }

    fn end_after(self: &Rc<Self>, time: Duration) {
        let late = Rc::downgrade(self);
        let ends = glib::timeout_add_local_once(time, move || {
            if let Some(late) = late.upgrade() {
                late.ends.take();
                late.end(None);
            }
        });
        if let Some(before) = self.ends.replace(Some(ends)) {
            before.remove();
        }
    }

    /// Waits for the first picture of the window.
    fn watch(self: &Rc<Self>, window: &gtk::Window) {
        let Some(clock) = window.frame_clock() else {
            return;
        };
        let covers = Rc::downgrade(self);
        let is_drawn = Cell::new(false);
        clock.connect_after_paint(move |_| {
            if let Some(covers) = covers.upgrade()
                && !is_drawn.replace(true)
            {
                covers.blank.set(covers.blank.get() - 1);
                if covers.blank.get() == 0 && covers.ends.take().map(|ends| ends.remove()).is_some()
                {
                    covers.end_after(LOOKS);
                }
            }
        });
    }

    fn close(&self) {
        self.end_waiting();
        if let Some(ends) = self.ends.take() {
            ends.remove();
        }
        for window in self.windows.take() {
            window.destroy();
        }
    }

    fn end(&self, found: Found) {
        let tell = self.tell.take();
        self.close();
        if let Some(tell) = tell {
            tell(found);
        }
    }
}

/// A surface on the whole output that nobody sees. GTK does not show a window
/// without any color, so it has the least there is.
fn cover(display: &gdk::Display, monitor: gdk::Monitor, covers: &Rc<Covers>) -> gtk::Window {
    let window = gtk::Window::builder()
        .display(display)
        .css_classes(["viareto-cover"])
        .build();
    let layer = Layer::new(&window, c"viareto-pointer");
    layer.put_on(Some(&monitor));
    for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
        layer.tie(edge, Some(0));
    }
    let motion = gtk::EventControllerMotion::new();
    let covers = Rc::downgrade(covers);
    motion.connect_enter(move |_, x, y| {
        let found = (
            monitor.clone(),
            Spot::on(&monitor, Some((x as i32, y as i32))),
        );
        let covers = covers.clone();
        // The window is in the middle of an event.
        glib::idle_add_local_full(glib::Priority::DEFAULT, move || {
            if let Some(covers) = covers.upgrade() {
                covers.end(Some(found.clone()));
            }
            glib::ControlFlow::Break
        });
    });
    window.add_controller(motion);
    window
}

/// Puts the upper left corner of the surface there, or the surface into the
/// middle of the output.
pub fn place(layer: &Layer, corner: Option<(i32, i32)>) {
    layer.tie(Edge::Left, corner.map(|(x, _)| x));
    layer.tie(Edge::Top, corner.map(|(_, y)| y));
}
