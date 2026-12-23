//! Context menus, and the menu at the end of a line.

use adw::prelude::*;
use gtk::{gio, glib};
use viareto_ui_model::{Entry, Surface};

use crate::{keys, shell};

/// The name of the group with the actions of a menu.
const GROUP: &str = "entries";

/// An entry that the shell itself has something to do for.
pub struct Extra {
    pub label: String,
    pub enabled: bool,
    pub run: Box<dyn Fn()>,
}

/// A menu with its actions. The actions belong to the widget that has the
/// menu.
pub struct Menu {
    pub model: gio::Menu,
    actions: gio::SimpleActionGroup,
}

impl Menu {
    pub fn new(surface: Surface, entries: &[Entry], extras: Vec<Extra>) -> Menu {
        let menu = Menu {
            model: gio::Menu::new(),
            actions: gio::SimpleActionGroup::new(),
        };
        menu.fill(surface, &menu.model, entries);
        if !extras.is_empty() {
            let section = gio::Menu::new();
            for extra in extras {
                let run = extra.run;
                let name = menu.add(extra.enabled, None, run);
                section.append(Some(&extra.label), Some(&name));
            }
            menu.model.append_section(None, &section);
        }
        menu
    }

    /// Gives the actions to the widget that has the menu or its button.
    pub fn attach(&self, widget: &impl IsA<gtk::Widget>) {
        widget.insert_action_group(GROUP, Some(&self.actions));
    }

    /// Takes the entries of another menu. Whatever shows this one shows them.
    pub fn replace(&self, other: &gio::Menu) {
        self.model.remove_all();
        for index in 0..other.n_items() {
            self.model
                .append_item(&gio::MenuItem::from_model(other, index));
        }
    }

    fn add(&self, enabled: bool, checked: Option<bool>, run: impl Fn() + 'static) -> String {
        let name = format!("e{}", self.actions.list_actions().len());
        let action = match checked {
            Some(on) => gio::SimpleAction::new_stateful(&name, None, &on.to_variant()),
            None => gio::SimpleAction::new(&name, None),
        };
        action.set_enabled(enabled);
        action.connect_activate(move |_, _| run());
        self.actions.add_action(&action);
        format!("{GROUP}.{name}")
    }

    fn fill(&self, surface: Surface, into: &gio::Menu, entries: &[Entry]) {
        let mut section = gio::Menu::new();
        let mut title: Option<&str> = None;
        let close = |section: &gio::Menu, title: Option<&str>| {
            if section.n_items() > 0 {
                into.append_section(title, section);
            }
        };
        for entry in entries {
            match entry {
                Entry::Command(command) => {
                    let key = command.key.clone();
                    let run = move || shell::press(surface, &key);
                    let name = self.add(command.enabled, command.checked, run);
                    let item = gio::MenuItem::new(Some(&command.label), Some(&name));
                    if let Some((key, held)) = command.shortcut.as_ref().and_then(keys::accelerator)
                    {
                        let text = gtk::accelerator_name(key, held);
                        item.set_attribute_value("accel", Some(&text.to_variant()));
                    }
                    section.append_item(&item);
                }
                Entry::Submenu(submenu) => {
                    let inner = gio::Menu::new();
                    if submenu.enabled {
                        self.fill(surface, &inner, &submenu.entries);
                    }
                    section.append_submenu(Some(&submenu.label), &inner);
                }
                Entry::Heading(text) => {
                    close(&section, title);
                    section = gio::Menu::new();
                    title = Some(text);
                }
                Entry::Separator => {
                    close(&section, title);
                    section = gio::Menu::new();
                    title = None;
                }
            }
        }
        close(&section, title);
    }
}

/// Opens a menu in a widget, at a place of it.
pub fn popup(
    widget: &impl IsA<gtk::Widget>,
    model: &gio::Menu,
    place: Option<gtk::gdk::Rectangle>,
) {
    let popover = gtk::PopoverMenu::from_model(Some(model));
    popover.set_parent(widget);
    popover.set_has_arrow(false);
    popover.set_halign(gtk::Align::Start);
    popover.set_pointing_to(place.as_ref());
    let focus = widget.as_ref().root().and_then(|root| root.focus());
    // The action runs after the popover has closed.
    popover.connect_closed(move |popover| {
        // GTK would give the focus to the first control of the widget.
        if let Some(focus) = focus.as_ref().filter(|focus| focus.is_mapped()) {
            focus.grab_focus();
        }
        let popover = popover.clone();
        glib::idle_add_local_once(move || popover.unparent());
    });
    popover.popup();
}

/// Opens the menu at the pointer or at the widget that has the focus.
pub fn on_right_click(widget: &impl IsA<gtk::Widget>, model: &gio::Menu) {
    let model = model.clone();
    on_request(widget, move |widget, pointer| {
        let point = pointer.map(|(x, y)| gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1));
        popup(widget, &model, point);
    });
}

/// Calls back when the user asks for a menu: with the pointer, a finger or
/// the keyboard. The pointer comes in the coordinates of the widget.
pub fn on_request(
    widget: &impl IsA<gtk::Widget>,
    open: impl Fn(&gtk::Widget, Option<(f64, f64)>) + Clone + 'static,
) {
    let widget = widget.as_ref();
    let click = gtk::GestureClick::builder()
        .button(gtk::gdk::BUTTON_SECONDARY)
        .build();
    click.connect_pressed({
        let open = open.clone();
        move |gesture, _, x, y| {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            if let Some(widget) = gesture.widget() {
                open(&widget, Some((x, y)));
            }
        }
    });
    widget.add_controller(click);
    let press = gtk::GestureLongPress::builder().touch_only(true).build();
    press.connect_pressed({
        let open = open.clone();
        move |gesture, x, y| {
            if let Some(widget) = gesture.widget() {
                open(&widget, Some((x, y)));
            }
        }
    });
    widget.add_controller(press);
    let keys = gtk::ShortcutController::new();
    for trigger in ["Menu", "<Shift>F10"] {
        let open = open.clone();
        let action = gtk::CallbackAction::new(move |widget, _| {
            open(widget, None);
            glib::Propagation::Stop
        });
        let trigger = gtk::ShortcutTrigger::parse_string(trigger);
        keys.add_shortcut(gtk::Shortcut::new(trigger, Some(action)));
    }
    widget.add_controller(keys);
}
