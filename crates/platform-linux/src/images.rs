//! Pictures: app icons, symbols of the icon theme and the badge of a profile.

use std::path::Path;

use adw::prelude::*;
use gtk::{Align, gdk};
use viareto_ui_model::{Badge, Icon, Symbol, Tone};

/// The size of a picture in a line of a list.
pub const LINE: i32 = 32;
/// The size in a list to choose from.
pub const CHOICE: i32 = 24;

const STYLE: &str = "
.viareto-badge {
  background-color: @accent_bg_color;
  color: @accent_fg_color;
  border-radius: 99px;
  font-size: 8px;
  font-weight: bold;
  min-width: 14px;
  min-height: 14px;
}
.viareto-badge.viareto-large { font-size: 11px; min-width: 20px; min-height: 20px; }
.viareto-entry { padding: 8px 4px 4px 4px; font-weight: normal; }
.viareto-entry:focus { background-color: alpha(currentColor, 0.1); }
.viareto-face { border-radius: 99px; }
row.viareto-problem .subtitle { color: @error_color; }
row.viareto-before { box-shadow: inset 0 2px @accent_color; }
row.viareto-after { box-shadow: inset 0 -2px @accent_color; }
";

/// Adds the few styles that libadwaita has no class for.
pub fn prepare() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(STYLE);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// The name of the symbol in the icon theme. GTK and libadwaita bring most of
/// them, the theme of the desktop has the others.
pub const fn symbol(symbol: Symbol) -> &'static str {
    match symbol {
        Symbol::Add => "list-add-symbolic",
        Symbol::Remove => "list-remove-symbolic",
        Symbol::Edit => "document-edit-symbolic",
        Symbol::Duplicate | Symbol::Copy => "edit-copy-symbolic",
        Symbol::Share => "send-to-symbolic",
        Symbol::Open => "adw-external-link-symbolic",
        Symbol::Ask => "dialog-question-symbolic",
        Symbol::PrivateWindow => "view-conceal-symbolic",
        Symbol::NewWindow => "window-new-symbolic",
        Symbol::Browser => "web-browser-symbolic",
        Symbol::App => "view-app-grid-symbolic",
        Symbol::Rule => "view-list-symbolic",
        Symbol::Script => "utilities-terminal-symbolic",
        Symbol::Link => "insert-link-symbolic",
        Symbol::Keyboard => "input-keyboard-symbolic",
        Symbol::History => "document-open-recent-symbolic",
        Symbol::Log => "text-x-generic-symbolic",
        Symbol::Settings => "emblem-system-symbolic",
        Symbol::Advanced => "preferences-other-symbolic",
        Symbol::Info => "dialog-information-symbolic",
        Symbol::Success => "object-select-symbolic",
        Symbol::Warning => "dialog-warning-symbolic",
        Symbol::Error => "dialog-error-symbolic",
    }
}

/// The style class for a tone.
pub const fn class(tone: Tone) -> Option<&'static str> {
    match tone {
        Tone::Plain => None,
        Tone::Secondary | Tone::Info => Some("dim-label"),
        Tone::Success => Some("success"),
        Tone::Warning => Some("warning"),
        Tone::Error => Some("error"),
    }
}

pub fn set_tone(widget: &impl IsA<gtk::Widget>, tone: Tone) {
    for tone in [Tone::Secondary, Tone::Success, Tone::Warning, Tone::Error] {
        if let Some(class) = class(tone) {
            widget.remove_css_class(class);
        }
    }
    if let Some(class) = class(tone) {
        widget.add_css_class(class);
    }
}

/// The icon that a desktop entry names.
fn of_entry(path: &Path) -> Option<gtk::Image> {
    let entry = gio_unix::DesktopAppInfo::from_filename(path)?;
    Some(gtk::Image::from_gicon(&entry.icon()?))
}

/// A picture of this size, or one that says what it stands for.
pub fn image(icon: &Icon, size: i32) -> gtk::Image {
    let image = match icon {
        Icon::App { path, .. } => {
            of_entry(path).unwrap_or_else(|| gtk::Image::from_icon_name(symbol(Symbol::App)))
        }
        Icon::File(file) if file.is_file() => gtk::Image::from_file(file),
        Icon::File(_) => gtk::Image::from_icon_name(symbol(Symbol::App)),
        Icon::Symbol(meaning) => {
            let image = gtk::Image::from_icon_name(symbol(*meaning));
            // A symbol is drawn for 16 pixels and looks heavy when it is as
            // large as an icon.
            image.set_pixel_size((size / 2).max(16));
            image.set_size_request(size, size);
            return image;
        }
        Icon::Viareto(_) => gtk::Image::from_icon_name("com.stokaro.viareto"),
    };
    image.set_pixel_size(size);
    image
}

/// A picture with the sign of a profile at its corner. The name of the entry
/// is next to it, so a screen reader needs neither.
pub fn picture(icon: &Icon, badge: Option<&Badge>, size: i32) -> gtk::Widget {
    let image = image(icon, size);
    image.set_accessible_role(gtk::AccessibleRole::Presentation);
    let Some(badge) = badge else {
        return image.upcast();
    };
    let sign: gtk::Widget = match badge {
        Badge::Picture(icon) => {
            let face = self::image(icon, size / 2);
            face.set_overflow(gtk::Overflow::Hidden);
            face.add_css_class("viareto-face");
            face.upcast()
        }
        Badge::Initials(letters) => {
            let sign = gtk::Label::builder()
                .label(letters)
                .css_classes(["viareto-badge"])
                .build();
            if size > LINE {
                sign.add_css_class("viareto-large");
            }
            sign.upcast()
        }
    };
    sign.set_halign(Align::End);
    sign.set_valign(Align::End);
    let both = gtk::Overlay::builder()
        .child(&image)
        .valign(Align::Center)
        .build();
    both.add_overlay(&sign);
    both.upcast()
}
