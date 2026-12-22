//! The picker: a window without a title bar and a row of flat buttons.

use adw::prelude::*;
use gtk::{Align, Orientation, gdk, glib, pango};
use viareto_ui_model::{Change, Icon, Picker, PickerEntry, Size, Symbol};

use crate::used;

pub fn window(app: &adw::Application) -> gtk::Window {
    let window = gtk::Window::builder()
        .application(app)
        .decorated(false)
        .resizable(false)
        .hide_on_close(true)
        .build();
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(glib::clone!(
        #[weak]
        window,
        #[upgrade_or]
        glib::Propagation::Proceed,
        move |_, key, _, _| {
            if key == gdk::Key::Escape {
                println!("Dismissed");
                window.set_visible(false);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
    ));
    window.add_controller(keys);
    window
}

/// The icon theme of the desktop has a name for each meaning.
pub fn symbol(symbol: Symbol) -> &'static str {
    match symbol {
        Symbol::Add => "list-add-symbolic",
        Symbol::Remove => "list-remove-symbolic",
        Symbol::Edit | Symbol::Script => "document-edit-symbolic",
        Symbol::Duplicate | Symbol::Copy => "edit-copy-symbolic",
        Symbol::Share | Symbol::Open => "send-to-symbolic",
        Symbol::Ask => "dialog-question-symbolic",
        Symbol::PrivateWindow => "view-conceal-symbolic",
        Symbol::NewWindow => "window-new-symbolic",
        Symbol::Browser => "web-browser-symbolic",
        Symbol::App => "view-app-grid-symbolic",
        Symbol::Rule => "view-list-symbolic",
        Symbol::Link => "insert-link-symbolic",
        Symbol::Keyboard => "input-keyboard-symbolic",
        Symbol::History | Symbol::Log => "document-open-recent-symbolic",
        Symbol::Settings => "preferences-system-symbolic",
        Symbol::Advanced => "applications-system-symbolic",
        Symbol::Info => "dialog-information-symbolic",
        Symbol::Success => "object-select-symbolic",
        Symbol::Warning => "dialog-warning-symbolic",
        Symbol::Error => "dialog-error-symbolic",
    }
}

/// The samples name apps that do not exist, so the prototype takes icons
/// that a theme has.
pub fn image(icon: &Icon) -> gtk::Image {
    match icon {
        Icon::App { id, .. } => gtk::Image::from_icon_name(match id.as_str() {
            "firefox" => "web-browser",
            "chrome" => "utilities-terminal",
            _ => "text-editor",
        }),
        Icon::File(file) => gtk::Image::from_file(file),
        Icon::Symbol(meaning) => gtk::Image::from_icon_name(symbol(*meaning)),
        Icon::Viareto(_) => gtk::Image::from_icon_name("insert-link-symbolic"),
    }
}

/// Puts new content into the window.
pub fn fill(window: &gtk::Window, picker: &Picker) {
    let content = gtk::Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .margin_top(16)
        .margin_bottom(12)
        .margin_start(16)
        .margin_end(16)
        .build();
    if let Some(link) = &picker.link {
        let label = gtk::Label::builder()
            .label(link)
            .ellipsize(pango::EllipsizeMode::Middle)
            .max_width_chars(60)
            .css_classes(["dim-label"])
            .build();
        content.append(&label);
    }
    let entries = gtk::Box::builder().spacing(6).halign(Align::Center).build();
    let shortcuts = gtk::ShortcutController::new();
    shortcuts.set_scope(gtk::ShortcutScope::Managed);
    let mut first = None;
    for entry in &picker.entries {
        let button = cell(entry, picker);
        for key in entry.digit.into_iter().chain(entry.letter) {
            let trigger = gtk::ShortcutTrigger::parse_string(&key.to_string());
            let action = gtk::CallbackAction::new({
                let button = button.clone();
                move |_, _| {
                    button.emit_clicked();
                    glib::Propagation::Stop
                }
            });
            shortcuts.add_shortcut(gtk::Shortcut::new(trigger, Some(action)));
        }
        entries.append(&button);
        if picker.focus.as_ref() == Some(&entry.key) {
            first = Some(button);
        }
    }
    content.append(&entries);
    let foot = gtk::Box::builder().spacing(6).halign(Align::Center).build();
    if let Some((_, note)) = &picker.note {
        foot.append(&gtk::Label::new(Some(note)));
    }
    for action in &picker.actions {
        let button = gtk::Button::builder()
            .tooltip_text(&action.button.label)
            .css_classes(["flat"])
            .build();
        if let Some(icon) = &action.button.icon {
            button.set_child(Some(&image(icon)));
        }
        button.update_property(&[gtk::accessible::Property::Label(&action.button.label)]);
        let key = action.button.key.clone();
        button.connect_clicked(move |_| used(&key, Change::Pressed(Vec::new())));
        foot.append(&button);
    }
    content.append(&foot);
    content.add_controller(shortcuts);
    window.update_property(&[gtk::accessible::Property::Label(&picker.label)]);
    window.set_title(Some(&picker.label));
    window.set_child(Some(&content));
    if let Some(first) = first {
        first.grab_focus();
    }
}

fn cell(entry: &PickerEntry, picker: &Picker) -> gtk::Button {
    let face = gtk::Box::new(Orientation::Vertical, 4);
    let icon = image(&entry.icon);
    icon.set_pixel_size(match picker.icon_size {
        Size::Small => 32,
        Size::Medium => 48,
        Size::Large => 64,
    });
    face.append(&icon);
    if picker.show_names {
        face.append(&gtk::Label::new(Some(&entry.name)));
    }
    let hint: Vec<String> = entry
        .digit
        .into_iter()
        .chain(entry.letter)
        .map(|key| key.to_uppercase().to_string())
        .collect();
    let hint = gtk::Label::new(Some(&hint.join("  ")));
    hint.set_css_classes(&["dim-label", "caption"]);
    face.append(&hint);
    let button = gtk::Button::builder()
        .child(&face)
        .css_classes(["flat"])
        .width_request(92)
        .tooltip_text(&entry.label)
        .build();
    button.update_property(&[gtk::accessible::Property::Label(&entry.label)]);
    let key = entry.key.clone();
    button.connect_clicked(move |_| used(&key, Change::Pressed(Vec::new())));
    button
}
