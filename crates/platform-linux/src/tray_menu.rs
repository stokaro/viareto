//! The menu of the tray, opened with a shortcut.
//!
//! A panel opens the menu of an icon only for its own clicks, and there is no
//! way to ask it. So this is the same menu from GTK. A menu there belongs to
//! a window, and this one has a window that is empty and that nobody sees.
//! Under X11 it is at the pointer, and on Wayland the compositor chooses the
//! place.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use viareto_ui_model::{Content, Entry, Key, KeyName, Shortcut, Signal, Surface, Tray};

use crate::menu::Menu;
use crate::shell::{press, report, server, with};
use crate::x11::Place;
use crate::{front, keys, shortcuts};

const SURFACE: Surface = Surface::TrayMenu;

/// How long the window keeps the keyboard after a choice. GNOME takes a token
/// only from the window that has it.
const TOKEN_LASTS: Duration = Duration::from_millis(1500);
/// How long a desktop may need to give the window the keyboard.
const COMES: Duration = Duration::from_millis(500);

/// The menu while it is open.
#[derive(Clone)]
pub struct Opened {
    window: gtk::Window,
    popover: gtk::PopoverMenu,
    chosen: bool,
}

fn described() -> Option<Tray> {
    with(|state| match &state.tray.as_ref()?.frame.content {
        Content::Tray(tray) => Some(tray.clone()),
        _ => None,
    })
}

/// Opens the menu. A second time closes it.
pub fn open(token: Option<String>) {
    if close() {
        return;
    }
    let (Some(tray), Some(app)) = (described(), with(|state| state.app.clone())) else {
        return;
    };
    let window = gtk::Window::builder()
        .application(&app)
        .title(&tray.label)
        .decorated(false)
        .resizable(false)
        // Not quite nothing, or GTK draws no picture, and a compositor shows
        // neither the window nor its menu.
        .css_classes(["viareto-nothing"])
        .build();
    let place = gtk::Box::builder()
        .width_request(1)
        .height_request(1)
        .build();
    window.set_child(Some(&place));
    let popover = gtk::PopoverMenu::from_model(None::<&gtk::gio::MenuModel>);
    popover.set_parent(&place);
    popover.set_has_arrow(false);
    popover.set_halign(gtk::Align::Start);
    // Without a click in the window a compositor refuses a menu that takes
    // all input. This one closes when the window loses the keyboard.
    popover.set_autohide(server().is_some());
    let opened = Opened {
        window,
        popover,
        chosen: false,
    };
    opened.fill(&tray);
    opened.connect();
    with(|state| state.tray_menu = Some(opened.clone()));
    opened.present(token);
    // The application may have something new to say.
    report(Signal::Opening(SURFACE));
}

/// Returns whether the menu was open.
pub fn close() -> bool {
    let opened = with(|state| state.tray_menu.take());
    let Some(opened) = opened else { return false };
    opened.end();
    true
}

/// The application has described the menu again.
pub fn refresh() {
    let opened = with(|state| state.tray_menu.clone());
    if let (Some(opened), Some(tray)) = (opened, described()) {
        opened.fill(&tray);
    }
}

/// Notes that the user has chosen an entry of a menu of the tray.
pub fn note_choice() {
    with(|state| {
        if let Some(opened) = &mut state.tray_menu {
            opened.chosen = true;
        }
    });
}

/// The menu while the user can see it.
#[cfg(feature = "probe")]
pub fn shown() -> Option<gtk::gio::MenuModel> {
    let popover = with(|state| Some(state.tray_menu.as_ref()?.popover.clone()))?;
    popover.is_mapped().then(|| popover.menu_model()).flatten()
}

impl Opened {
    fn fill(&self, tray: &Tray) {
        let menu = Menu::new(SURFACE, &tray.entries, Vec::new());
        menu.attach(&self.popover);
        self.popover.set_menu_model(Some(&menu.model));
        // GTK only shows the keys of an entry.
        let accelerators = gtk::ShortcutController::new();
        accelerators.set_name(Some("entries"));
        for entry in &tray.entries {
            let Entry::Command(command) = entry else {
                continue;
            };
            let accelerator = command.shortcut.as_ref().and_then(keys::accelerator);
            let Some((typed, held)) = accelerator.filter(|_| command.enabled) else {
                continue;
            };
            let key = command.key.clone();
            let action = gtk::CallbackAction::new(move |popover, _| {
                press(SURFACE, &key);
                if let Some(popover) = popover.downcast_ref::<gtk::Popover>() {
                    popover.popdown();
                }
                glib::Propagation::Stop
            });
            let trigger = gtk::KeyvalTrigger::new(typed, held);
            accelerators.add_shortcut(gtk::Shortcut::new(Some(trigger), Some(action)));
        }
        let controllers = self.popover.observe_controllers();
        let old = (0..controllers.n_items())
            .filter_map(|at| {
                controllers
                    .item(at)
                    .and_downcast::<gtk::ShortcutController>()
            })
            .find(|controller| controller.name().as_deref() == Some("entries"));
        if let Some(old) = old {
            self.popover.remove_controller(&old);
        }
        self.popover.add_controller(accelerators);
    }

    /// Under X11 an open menu has the keyboard to itself, so the shortcuts of
    /// every app do not arrive in their own way.
    fn take_shortcuts(&self) {
        let typing = gtk::EventControllerKey::new();
        typing.set_propagation_phase(gtk::PropagationPhase::Capture);
        let pressed: Rc<RefCell<Option<(u32, Key)>>> = Rc::default();
        typing.connect_key_pressed({
            let pressed = pressed.clone();
            move |_, _, code, held| {
                let Some(place) = keys::place(code) else {
                    return glib::Propagation::Proceed;
                };
                let shortcut = Shortcut::new(&keys::modifiers(held), KeyName::Place(place));
                let grab = shortcuts::Grab::of(&shortcut);
                let Some(key) = grab.and_then(|grab| with(|state| state.shortcuts.find(grab)))
                else {
                    return glib::Propagation::Proceed;
                };
                pressed.replace(Some((code, key)));
                glib::Propagation::Stop
            }
        });
        // The keyboard repeats keys that stay down. After the menu that would
        // be a press.
        typing.connect_key_released(move |_, _, code, _| {
            let key = pressed.borrow_mut().take_if(|(of, _)| *of == code);
            if let Some((_, key)) = key {
                let closed_menu = close();
                report(Signal::Shortcut { key, closed_menu });
            }
        });
        self.popover.add_controller(typing);
    }

    fn connect(&self) {
        self.take_shortcuts();
        self.window.connect_is_active_notify(|window| {
            let opened = with(|state| state.tray_menu.clone());
            let Some(opened) = opened.filter(|opened| opened.window == *window) else {
                return;
            };
            if window.is_active() {
                opened.pop();
            } else if !opened.popover.is_autohide() {
                close();
            }
        });
        self.popover.connect_closed(|popover| {
            let popover = popover.clone();
            // The entry that the user has chosen runs after this.
            glib::idle_add_local_once(move || {
                let opened = with(|state| state.tray_menu.clone());
                let Some(opened) = opened.filter(|opened| opened.popover == popover) else {
                    return;
                };
                if !opened.chosen || server().is_some() {
                    close();
                    return;
                }
                glib::timeout_add_local_once(TOKEN_LASTS, move || {
                    let is_it = with(|state| {
                        let now = state.tray_menu.as_ref();
                        now.is_some_and(|now| now.popover == popover)
                    });
                    if is_it {
                        close();
                    }
                });
            });
        });
    }

    fn pop(&self) {
        if !self.popover.is_visible() {
            self.popover.popup();
            // GTK does this only for a menu that takes all input.
            if self.popover.focus_child().is_none() {
                self.popover.child_focus(gtk::DirectionType::TabForward);
            }
        }
    }

    fn present(&self, token: Option<String>) {
        let window = &self.window;
        WidgetExt::realize(window);
        if let Some(server) = server() {
            let spot = server.spot(&WidgetExt::display(window));
            if let (Some(spot), Some(surface)) = (spot, window.surface()) {
                let window = window.clone();
                surface.connect_layout(move |_, _, _| {
                    server.place(&window, &spot, Place::default());
                });
            }
        }
        if let Some(token) = front::now(window).or(token) {
            window.set_startup_id(&token);
        }
        window.present();
        // A desktop may keep the keyboard where it is. The pointer still
        // works in the menu then.
        let opened = self.clone();
        glib::timeout_add_local_once(COMES, move || {
            let is_open = with(|state| state.tray_menu.as_ref().is_some_and(|now| !now.chosen));
            if is_open && opened.window.is_visible() {
                opened.pop();
            }
        });
    }

    fn end(&self) {
        self.popover.popdown();
        self.popover.unparent();
        self.window.destroy();
    }
}
