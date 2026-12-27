//! The line of the picker with the link: what the user has to know about it,
//! and the link itself or a field in which they change it. The button beside
//! it shows the link as a code in a `GtkPopover`.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{Align, gdk, glib, pango};
use viareto_ui_model::{Change, Code, Key, Picker, Surface};

use crate::field::{has_focus, label, name};
use crate::images;
use crate::shell::change;

/// About how wide a code is.
const WIDE: usize = 240;

pub struct LinkLine {
    pub view: gtk::Box,
    sign: gtk::Image,
    word: gtk::Label,
    link: gtk::Label,
    pub field: gtk::Entry,
    /// An input method is composing a character, and every key is for it.
    pub composes: Rc<Cell<bool>>,
}

fn words() -> gtk::Label {
    gtk::Label::builder()
        .css_classes(["caption", "dim-label"])
        .build()
}

impl LinkLine {
    pub fn new(surface: Surface) -> LinkLine {
        let view = gtk::Box::builder()
            .spacing(6)
            .halign(Align::Center)
            .visible(false)
            .build();
        // The word says it.
        let sign = gtk::Image::builder()
            .pixel_size(16)
            .css_classes(["dim-label"])
            .accessible_role(gtk::AccessibleRole::Presentation)
            .build();
        let word = words();
        let link = words();
        link.set_ellipsize(pango::EllipsizeMode::Middle);
        link.set_max_width_chars(50);
        let field = gtk::Entry::builder().hexpand(true).build();
        field.connect_changed(move |field| {
            let key = Key::from(field.widget_name().as_str());
            change(surface, &key, Change::Typed(field.text().into()));
        });
        let composes = Rc::new(Cell::new(false));
        if let Some(text) = field.delegate().and_downcast::<gtk::Text>() {
            let composes = Rc::clone(&composes);
            text.connect_preedit_changed(move |_, text| composes.set(!text.is_empty()));
        }
        view.append(&sign);
        view.append(&word);
        view.append(&link);
        view.append(&field);
        LinkLine {
            view,
            sign,
            word,
            link,
            field,
            composes,
        }
    }

    /// Shows the line for this question. What the user has typed can be newer
    /// than the text, so only a new field gets it.
    pub fn fill(&self, picker: &Picker, old: Option<&Picker>) {
        self.view.set_visible(picker.has_link_line());
        let sign = picker.sign.as_ref();
        self.sign.set_visible(sign.is_some());
        self.word.set_visible(sign.is_some());
        if let Some(sign) = sign {
            self.sign.set_icon_name(Some(images::symbol(sign.symbol)));
            self.word.set_label(&sign.text);
        }
        self.link.set_label(picker.link_text().unwrap_or_default());
        self.link.set_tooltip_text(picker.link.as_deref());
        self.link
            .set_visible(picker.edit.is_none() && picker.link.is_some());
        self.field.set_visible(picker.edit.is_some());
        // The field takes the whole line.
        self.view.set_halign(match picker.edit {
            Some(_) => Align::Fill,
            None => Align::Center,
        });
        let Some(edit) = &picker.edit else { return };
        let problem = edit.problem.as_deref();
        match problem {
            Some(_) => self.field.add_css_class("error"),
            None => self.field.remove_css_class("error"),
        }
        let spoken = gtk::accessible::Property::Description(problem.unwrap_or_default());
        self.field.update_property(&[spoken]);
        if old.is_some_and(|old| old.edit.is_some()) {
            return;
        }
        name(&self.field, &edit.key);
        label(&self.field, &edit.label);
        self.field.set_text(&edit.text);
    }

    pub fn is_edited(&self) -> bool {
        has_focus(&self.field)
    }

    /// Puts the keyboard into the field, behind its text.
    pub fn enter(field: &gtk::Entry) {
        field.grab_focus();
        field.set_position(-1);
    }

    #[cfg(feature = "probe")]
    pub fn read(&self) -> Option<String> {
        if !self.view.is_visible() {
            return None;
        }
        let word = self.word.is_visible().then(|| self.word.label());
        let link = self.link.is_visible().then(|| self.link.label());
        let is_there = WidgetExt::is_visible(&self.field);
        let field = is_there.then(|| self.field.text());
        let texts: Vec<glib::GString> = [word, link, field].into_iter().flatten().collect();
        Some(texts.join(" "))
    }
}

/// The picture of a code. It is black on white in every theme, because a
/// camera needs that. A point of it is a pixel of the screen, so no square is
/// blurred.
fn picture(code: &Code, scale: i32) -> gtk::Picture {
    let scale = usize::try_from(scale.max(1)).unwrap_or(1);
    let square = code.square(WIDE);
    let (side, points) = code.points(square * scale);
    let bytes: Vec<u8> = points
        .into_iter()
        .flat_map(|dark| [if dark { 0 } else { u8::MAX }; 3])
        .collect();
    let width = i32::try_from(side).unwrap_or(i32::MAX);
    let bytes = glib::Bytes::from_owned(bytes);
    let format = gdk::MemoryFormat::R8g8b8;
    let texture = gdk::MemoryTexture::new(width, width, format, &bytes, side * 3);
    let shown = width / i32::try_from(scale).unwrap_or(1);
    let picture = gtk::Picture::for_paintable(&texture);
    picture.set_size_request(shown, shown);
    picture.set_alternative_text(Some(&code.text));
    picture
}

#[cfg(feature = "probe")]
thread_local! {
    /// A compositor closes a popover that takes all input at once, when nobody
    /// has clicked or pressed a key. A picture of the code needs one that
    /// takes none.
    pub static NOBODY_CLICKS: Cell<bool> = const { Cell::new(false) };
}

/// Shows the code beside the button, until the user clicks elsewhere or
/// presses Escape.
pub fn show_code(code: &Code, beside: &gtk::Button) -> gtk::Popover {
    let whole = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(6)
        .margin_bottom(6)
        .margin_start(6)
        .margin_end(6)
        .build();
    whole.append(&picture(code, beside.scale_factor()));
    let text = words();
    text.set_label(&code.text);
    text.set_ellipsize(pango::EllipsizeMode::Middle);
    text.set_max_width_chars(30);
    text.set_tooltip_text(Some(&code.text));
    whole.append(&text);
    let popover = gtk::Popover::builder().child(&whole).build();
    #[cfg(feature = "probe")]
    popover.set_autohide(!NOBODY_CLICKS.get());
    popover.set_parent(beside);
    let focus = beside.root().and_then(|root| root.focus());
    popover.connect_closed(move |popover| {
        // GTK would give the focus to nothing.
        if let Some(focus) = focus.as_ref().filter(|focus| focus.is_mapped()) {
            focus.grab_focus();
        }
        let popover = popover.clone();
        // GTK still works with it in this moment.
        glib::idle_add_local_once(move || popover.unparent());
    });
    popover.popup();
    popover
}

/// Takes the code away. The button that it hangs at may go right after.
pub fn close_code(popover: &gtk::Popover) {
    popover.popdown();
    popover.unparent();
}

/// The words for a screen reader and the width of the picture.
#[cfg(feature = "probe")]
pub fn read_code(popover: &gtk::Popover) -> Option<(String, i32)> {
    let picture = popover
        .child()?
        .first_child()
        .and_downcast::<gtk::Picture>()?;
    Some((picture.alternative_text()?.into(), picture.width()))
}
