//! Settings as preference pages of libadwaita, and the editors as one page
//! with buttons in the header bar.

use adw::prelude::*;
use gtk::{Align, gdk, glib};
use viareto_ui_model::{
    Button, ButtonLook, ButtonRole, Change, Choice, Control, Form, Icon, Item, Items, Key, KeyName,
    Modifier, Page, Row, Section, Shortcut, Symbol, TextKind, Tone,
};

use crate::picker::{image, symbol};
use crate::used;

pub fn window(app: &adw::Application, form: &Form) -> gtk::Window {
    if form.pages.len() > 1 {
        #[allow(deprecated)]
        let window = adw::PreferencesWindow::builder()
            .application(app)
            .title(&form.title)
            .search_enabled(true)
            .default_width(720)
            .default_height(760)
            .build();
        for description in &form.pages {
            let page = page(description);
            #[allow(deprecated)]
            window.add(&page);
            if description.key == form.page {
                #[allow(deprecated)]
                window.set_visible_page(&page);
            }
        }
        #[allow(deprecated)]
        return window.upcast();
    }
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .build();
    for description in &form.buttons {
        let button = button(description);
        if description.role == ButtonRole::Cancel {
            header.pack_start(&button);
        } else {
            header.pack_end(&button);
        }
    }
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(form.pages.first().map(page).as_ref());
    adw::Window::builder()
        .application(app)
        .title(&form.title)
        .default_width(640)
        .default_height(900)
        .content(&view)
        .build()
        .upcast()
}

fn page(description: &Page) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title(&description.label)
        .build();
    if let Some(Icon::Symbol(meaning)) = &description.icon {
        page.set_icon_name(Some(symbol(*meaning)));
    }
    for section in &description.sections {
        groups(section, &page);
    }
    page
}

/// A list becomes a group of its own, because a row holds no list.
fn groups(section: &Section, page: &adw::PreferencesPage) {
    let new = |title: Option<&String>, note: Option<&String>| {
        let group = adw::PreferencesGroup::new();
        if let Some(title) = title {
            group.set_title(&glib::markup_escape_text(title));
        }
        group.set_description(note.map(|note| glib::markup_escape_text(note)).as_deref());
        page.add(&group);
        group
    };
    let mut open: Option<adw::PreferencesGroup> = None;
    let mut title = section.title.as_ref();
    let mut note = section.note.as_ref();
    for description in &section.rows {
        if let Control::Items(items) = &description.control {
            let group = new(title.take().or(Some(&description.label)), note.take());
            list(&description.key, items, &group);
            open = None;
        } else {
            let group = open.get_or_insert_with(|| new(title.take(), note.take()));
            group.add(&row(description));
        }
    }
}

fn button(description: &Button) -> gtk::Button {
    let button = match (&description.icon, description.look) {
        (Some(icon), ButtonLook::Icon) => gtk::Button::builder().child(&image(icon)).build(),
        _ => gtk::Button::with_label(&description.label),
    };
    button.set_sensitive(description.enabled);
    button.set_valign(Align::Center);
    match (description.role, description.look) {
        (ButtonRole::Default, _) => button.add_css_class("suggested-action"),
        (ButtonRole::Destructive, _) => button.add_css_class("destructive-action"),
        (_, ButtonLook::Link) => button.add_css_class("flat"),
        _ => {}
    }
    let key = description.key.clone();
    button.connect_clicked(move |_| used(&key, Change::Pressed(Vec::new())));
    button
}

/// The second line of a row: what is wrong, or else the help.
fn subtitle(row: &Row) -> String {
    let text = row.problem.as_ref().or(row.help.as_ref());
    text.map(|text| glib::markup_escape_text(text).to_string())
        .unwrap_or_default()
}

fn combo(key: &Key, options: &[Choice], chosen: Option<&Key>) -> adw::ComboRow {
    let names: Vec<&str> = options.iter().map(|option| option.label.as_str()).collect();
    let combo = adw::ComboRow::builder()
        .model(&gtk::StringList::new(&names))
        .build();
    let at = options
        .iter()
        .position(|option| Some(&option.key) == chosen);
    combo.set_selected(at.map_or(gtk::INVALID_LIST_POSITION, |at| at as u32));
    let keys: Vec<Key> = options.iter().map(|option| option.key.clone()).collect();
    let key = key.clone();
    combo.connect_selected_notify(move |combo| {
        if let Some(chosen) = keys.get(combo.selected() as usize) {
            used(&key, Change::Chosen(chosen.clone()));
        }
    });
    combo
}

fn row(description: &Row) -> gtk::Widget {
    let title = glib::markup_escape_text(&description.label).to_string();
    let plain = || {
        let row = adw::ActionRow::builder()
            .title(&title)
            .subtitle(subtitle(description))
            .build();
        row.set_subtitle_lines(0);
        row
    };
    let widget: gtk::Widget = match &description.control {
        Control::Switch(on) => {
            let row = adw::SwitchRow::builder()
                .title(&title)
                .subtitle(subtitle(description))
                .active(*on)
                .build();
            let key = description.key.clone();
            row.connect_active_notify(move |row| used(&key, Change::Switched(row.is_active())));
            row.upcast()
        }
        Control::Choice { options, chosen } => {
            let row = combo(&description.key, options, chosen.as_ref());
            row.set_title(&title);
            row.set_subtitle(&subtitle(description));
            row.upcast()
        }
        Control::App { apps, chosen, .. } => {
            let row = combo(&description.key, apps, chosen.as_ref());
            row.set_title(&title);
            row.set_subtitle(&subtitle(description));
            row.upcast()
        }
        Control::Text(field) => match field.kind {
            TextKind::Lines(_) | TextKind::Code(_) => {
                let view = gtk::TextView::builder()
                    .monospace(matches!(field.kind, TextKind::Code(_)))
                    .top_margin(8)
                    .bottom_margin(8)
                    .left_margin(8)
                    .right_margin(8)
                    .height_request(160)
                    .build();
                view.buffer().set_text(&field.text);
                view.update_property(&[gtk::accessible::Property::Label(&description.label)]);
                let key = description.key.clone();
                view.buffer().connect_changed(move |buffer| {
                    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
                    used(&key, Change::Typed(text.into()));
                });
                let frame = gtk::Frame::builder().child(&view).build();
                frame.upcast()
            }
            _ => {
                let row = adw::EntryRow::builder()
                    .title(&title)
                    .text(&field.text)
                    .build();
                if description.problem.is_some() {
                    row.add_css_class("error");
                }
                let key = description.key.clone();
                row.connect_changed(move |row| used(&key, Change::Typed(row.text().into())));
                row.upcast()
            }
        },
        Control::Value { text, .. } => {
            let row = plain();
            row.add_css_class("property");
            row.set_subtitle(&glib::markup_escape_text(text));
            row.set_subtitle_selectable(true);
            row.upcast()
        }
        Control::Buttons(buttons) => {
            let row = plain();
            for description in buttons {
                row.add_suffix(&button(description));
            }
            row.upcast()
        }
        Control::Shortcut(recorder) => {
            let row = plain();
            match &recorder.shortcut {
                Some(shortcut) => row.add_suffix(&shown(shortcut)),
                None => row.add_suffix(&gtk::Label::new(Some(&recorder.empty))),
            }
            row.upcast()
        }
        Control::Note {
            tone,
            text,
            buttons,
        } => {
            let row = plain();
            row.set_subtitle(&glib::markup_escape_text(text));
            let (sign, class) = match tone {
                Tone::Success => (Symbol::Success, "success"),
                Tone::Warning => (Symbol::Warning, "warning"),
                Tone::Error => (Symbol::Error, "error"),
                _ => (Symbol::Info, "dim-label"),
            };
            let sign = gtk::Image::from_icon_name(symbol(sign));
            sign.add_css_class(class);
            row.add_prefix(&sign);
            for description in buttons {
                row.add_suffix(&button(description));
            }
            row.upcast()
        }
        Control::Items(_) => unreachable!("a list has a group of its own"),
    };
    widget.set_sensitive(description.enabled);
    widget
}

/// A combination of keys as the desktop writes it.
#[allow(deprecated)]
fn shown(shortcut: &Shortcut) -> gtk::ShortcutLabel {
    let mut accelerator = String::new();
    for modifier in &shortcut.modifiers {
        accelerator.push_str(match modifier {
            Modifier::Control => "<Control>",
            Modifier::Alt => "<Alt>",
            Modifier::Shift => "<Shift>",
            Modifier::Command | Modifier::Fn => "<Super>",
        });
    }
    if let KeyName::Character(key) = shortcut.key {
        accelerator.push(key);
    }
    let label = gtk::ShortcutLabel::new(&accelerator);
    label.set_valign(Align::Center);
    label
}

fn list(key: &Key, items: &Items, group: &adw::PreferencesGroup) {
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    for description in &items.buttons {
        bar.append(&button(description));
    }
    if !items.buttons.is_empty() {
        bar.set_margin_top(12);
    }
    if items.items.is_empty() {
        group.add(&adw::ActionRow::builder().title(&items.empty).build());
    }
    for description in &items.items {
        group.add(&item(key, items, description));
    }
    group.add(&bar);
}

fn item(list: &Key, items: &Items, description: &Item) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&description.label))
        .subtitle_lines(0)
        .build();
    let detail = description.problem.as_ref().or(description.detail.as_ref());
    if let Some(detail) = detail {
        row.set_subtitle(&glib::markup_escape_text(detail));
    }
    if let Some(icon) = &description.icon {
        let icon = image(icon);
        icon.set_pixel_size(32);
        row.add_prefix(&icon);
    }
    for part in &description.rows {
        row.add_suffix(&small(part));
    }
    if let Some(reorder) = &items.reorder {
        let handle = gtk::Image::from_icon_name("list-drag-handle-symbolic");
        handle.add_css_class("dim-label");
        row.add_prefix(&handle);
        drag(list, &description.key, &row);
        let at = items
            .items
            .iter()
            .position(|item| item.key == description.key)
            .unwrap_or(0);
        // The same by keyboard.
        for (name, to, label) in [
            ("<Alt>Up", at.checked_sub(1), &reorder.up),
            ("<Alt>Down", at.checked_add(2), &reorder.down),
        ] {
            let Some(to) = to.filter(|to| *to <= items.items.len()) else {
                continue;
            };
            let before = items.items.get(to).map(|item| item.key.clone());
            let (list, moved) = (list.clone(), description.key.clone());
            let keys = gtk::ShortcutController::new();
            let action = gtk::CallbackAction::new(move |_, _| {
                let change = Change::Moved {
                    item: moved.clone(),
                    before: before.clone(),
                };
                used(&list, change);
                glib::Propagation::Stop
            });
            keys.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(name),
                Some(action),
            ));
            row.add_controller(keys);
            row.set_tooltip_text(Some(&format!("{label}: {name}")));
        }
    }
    if let Some(remove) = &items.remove {
        let button = gtk::Button::builder()
            .icon_name("user-trash-symbolic")
            .tooltip_text(remove)
            .valign(Align::Center)
            .css_classes(["flat"])
            .build();
        let (list, removed) = (list.clone(), description.key.clone());
        button.connect_clicked(move |_| used(&list, Change::Removed(vec![removed.clone()])));
        row.add_suffix(&button);
    }
    row
}

/// A small control in the line of an item.
fn small(description: &Row) -> gtk::Widget {
    let widget: gtk::Widget = match &description.control {
        Control::Switch(on) => {
            let switch = gtk::Switch::builder().active(*on).build();
            let key = description.key.clone();
            switch.connect_active_notify(move |switch| {
                used(&key, Change::Switched(switch.is_active()))
            });
            switch.upcast()
        }
        Control::Text(field) => {
            let entry = gtk::Entry::builder()
                .text(&field.text)
                .placeholder_text(&field.example)
                .build();
            if field.kind == TextKind::Letter {
                entry.set_max_length(1);
                entry.set_width_chars(2);
                entry.set_max_width_chars(2);
            }
            if let Some(problem) = &description.problem {
                entry.add_css_class("error");
                entry.set_tooltip_text(Some(problem));
            }
            let key = description.key.clone();
            entry.connect_changed(move |entry| used(&key, Change::Typed(entry.text().into())));
            entry.upcast()
        }
        Control::Choice { options, chosen } => {
            let names: Vec<&str> = options.iter().map(|option| option.label.as_str()).collect();
            let list = gtk::DropDown::from_strings(&names);
            if let Some(at) = options
                .iter()
                .position(|option| Some(&option.key) == chosen.as_ref())
            {
                list.set_selected(at as u32);
            }
            list.upcast()
        }
        _ => gtk::Label::new(Some(&description.label)).upcast(),
    };
    widget.set_valign(Align::Center);
    widget.set_sensitive(description.enabled);
    widget.update_property(&[gtk::accessible::Property::Label(&description.label)]);
    widget
}

fn drag(list: &Key, own: &Key, row: &adw::ActionRow) {
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::MOVE)
        .build();
    let lifted = own.to_string();
    source
        .connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&lifted.to_value())));
    row.add_controller(source);
    let target = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
    let (list, before) = (list.clone(), own.clone());
    target.connect_drop(move |_, value, _, _| {
        let Ok(item) = value.get::<String>() else {
            return false;
        };
        used(
            &list,
            Change::Moved {
                item: Key::new(item),
                before: Some(before.clone()),
            },
        );
        true
    });
    row.add_controller(target);
}
