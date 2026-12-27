//! Pictures: app icons, symbols of the icon theme and the badge of a profile.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use adw::prelude::*;
use gtk::{Align, gdk, gio, glib, pango};
use viareto_ui_model::{Badge, Icon, MARK, Symbol, Tone, is_light};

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
.viareto-entry { padding: 2px 4px 6px 4px; font-weight: normal; }
.viareto-entry.viareto-line { padding: 5px 8px; }
.viareto-entry.viareto-home { background-color: @accent_bg_color; color: @accent_fg_color; outline: none; }
.viareto-entry.viareto-home .dim-label { opacity: 0.85; }
.viareto-entry.viareto-home .viareto-badge { box-shadow: 0 0 0 1px @accent_fg_color; }
.viareto-face { border-radius: 99px; }
row.viareto-problem .subtitle { color: @error_color; }
.viareto-foot { margin: 0 12px 9px 12px; }
row.viareto-before { box-shadow: inset 0 2px @accent_color; }
row.viareto-after { box-shadow: inset 0 -2px @accent_color; }
window.viareto-cover { background: alpha(black, 0.005); }
window.viareto-layer { background: none; }
.viareto-panel {
  margin: 24px;
  border-radius: 15px;
  background-color: @window_bg_color;
  box-shadow: 0 0 0 1px alpha(black, 0.1), 0 2px 8px 2px alpha(black, 0.15), 0 4px 16px 4px alpha(black, 0.1);
}
window.viareto-nothing { background: alpha(currentColor, 0.01); box-shadow: none; }
";

/// The signs of Viareto for the panel, by their names, and the symbols that
/// it brings itself.
///
/// `-symbolic` is the only hyphen in a name. KDE looks into its theme first,
/// and for a name that is not there it cuts the name at the last hyphen: from
/// `viareto-filled-symbolic` it comes to the icon that the package installs.
const SIGNS: [(&str, &str); 5] = [
    (
        "com.stokaro.viareto.outline-symbolic",
        include_str!("../icons/com.stokaro.viareto.outline-symbolic.svg"),
    ),
    (
        "com.stokaro.viareto.filled-symbolic",
        include_str!("../icons/com.stokaro.viareto.filled-symbolic.svg"),
    ),
    (
        "com.stokaro.viareto.outline.marked-symbolic",
        include_str!("../icons/com.stokaro.viareto.outline.marked-symbolic.svg"),
    ),
    (
        "com.stokaro.viareto.filled.marked-symbolic",
        include_str!("../icons/com.stokaro.viareto.filled.marked-symbolic.svg"),
    ),
    // No icon theme has one.
    (
        "com.stokaro.viareto.code-symbolic",
        include_str!("../icons/com.stokaro.viareto.code-symbolic.svg"),
    ),
];

/// Where the panel, which is another program, finds the signs.
pub fn folder() -> PathBuf {
    glib::user_runtime_dir().join("viareto-icons")
}

fn write_signs() -> std::io::Result<()> {
    let folder = folder();
    std::fs::create_dir_all(&folder)?;
    for (name, drawing) in SIGNS {
        std::fs::write(folder.join(format!("{name}.svg")), drawing)?;
    }
    Ok(())
}

/// Adds the few styles that libadwaita has no class for.
pub fn prepare() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    add_style(STYLE);
    if let Err(error) = write_signs() {
        eprintln!("viareto: the icon for the tray was not written: {error}");
    }
    let theme = gtk::IconTheme::for_display(&display);
    theme.add_search_path(folder());
    for folder in last_folders() {
        theme.add_search_path(folder);
    }
}

/// The folders with the symbols of Adwaita, which GTK brings to every desktop.
/// It takes a picture that is directly in a folder when no theme has the name.
/// The theme of KDE has no browser and no handle to drag a line.
fn last_folders() -> Vec<PathBuf> {
    let places = glib::system_data_dirs().into_iter();
    let all = places.map(|place| place.join("icons/Adwaita/symbolic"));
    let groups = all.filter_map(|all| std::fs::read_dir(all).ok()).flatten();
    groups.flatten().map(|group| group.path()).collect()
}

/// What stands at the start of a line that can be dragged.
pub const HANDLE: &str = "list-drag-handle-symbolic";

/// The name of the symbol in the icon theme. GTK and libadwaita bring most of
/// them, the theme of the desktop or Adwaita has the others.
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
        Symbol::Mode => "view-dual-symbolic",
        Symbol::Script => "utilities-terminal-symbolic",
        Symbol::Link => "insert-link-symbolic",
        Symbol::QrCode => "com.stokaro.viareto.code-symbolic",
        Symbol::Keyboard => "input-keyboard-symbolic",
        Symbol::History => "document-open-recent-symbolic",
        Symbol::Log => "text-x-generic-symbolic",
        Symbol::Settings => "emblem-system-symbolic",
        Symbol::Diagnostics => "help-contents-symbolic",
        Symbol::Advanced => "preferences-other-symbolic",
        Symbol::Info => "dialog-information-symbolic",
        Symbol::Success => "object-select-symbolic",
        Symbol::Warning => "dialog-warning-symbolic",
        Symbol::Error => "dialog-error-symbolic",
        Symbol::Nothing => "action-unavailable-symbolic",
        Symbol::Managed => "changes-prevent-symbolic",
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

/// The sign of Viareto that a name stands for.
fn sign(name: &str, is_marked: bool) -> &'static str {
    let (name, _) = match (name.ends_with("filled"), is_marked) {
        (false, false) => SIGNS[0],
        (true, false) => SIGNS[1],
        (false, true) => SIGNS[2],
        (true, true) => SIGNS[3],
    };
    name
}

/// A picture for a panel or a menu that another program draws: the name of an
/// icon, or a file in the format PNG.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sent {
    pub name: String,
    pub data: Vec<u8>,
}

/// The side of a picture that is sent. The panel makes it smaller.
const SENT: i32 = 32;

pub fn sent(icon: Option<&Icon>, badge: Option<&Badge>) -> Sent {
    let Some(icon) = icon else {
        return Sent::default();
    };
    // The desktop draws an icon of its theme best.
    let name = match icon {
        Icon::App { path, .. } => of_theme(path).unwrap_or_default(),
        Icon::File(_) => String::new(),
        Icon::Symbol(meaning) => symbol(*meaning).to_owned(),
        Icon::Viareto(name) => sign(name, false).to_owned(),
    };
    if badge.is_none() && !name.is_empty() {
        return Sent {
            name,
            data: Vec::new(),
        };
    }
    match draw(icon, badge) {
        Some(data) => Sent {
            name: String::new(),
            data,
        },
        None => Sent {
            name: symbol(Symbol::App).to_owned(),
            data: Vec::new(),
        },
    }
}

/// The icon of the application for a panel, which another program draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    /// A name in the theme or in [`folder`]. Empty when the pictures count.
    pub name: String,
    /// The sides, and four bytes for each pixel: the alpha, red, green and
    /// blue.
    pub pictures: Vec<(i32, Vec<u8>)>,
}

/// The sides of the pictures for a panel, which takes the closest one.
const SIDES: [i32; 3] = [24, 32, 64];

pub fn item(icon: &Icon, is_marked: bool) -> Item {
    let named = |name: &str| Item {
        name: name.to_owned(),
        pictures: Vec::new(),
    };
    let known = match icon {
        Icon::Viareto(name) => return named(sign(name, is_marked)),
        Icon::App { path, .. } => of_theme(path),
        Icon::Symbol(meaning) => Some(symbol(*meaning).to_owned()),
        Icon::File(_) => None,
    };
    if let Some(name) = known.as_ref().filter(|_| !is_marked) {
        return named(name);
    }
    let pictures = SIDES.map(|side| Some((side, pixels(icon, is_marked, side)?)));
    let pictures: Vec<_> = pictures.into_iter().flatten().collect();
    if pictures.is_empty() {
        return named(known.as_deref().unwrap_or(symbol(Symbol::App)));
    }
    Item {
        name: String::new(),
        pictures,
    }
}

fn pixels(icon: &Icon, is_marked: bool, side: i32) -> Option<Vec<u8>> {
    use gtk::graphene::Rect;
    use gtk::gsk::{MaskMode, RoundedRect};

    let whole = side as f32;
    let snapshot = gtk::Snapshot::new();
    let picture = paintable(icon, side)?;
    let disc = |radius: f64, color: gdk::RGBA| {
        let part = |part: f64| (part * f64::from(side)) as f32;
        let (x, y) = (part(MARK.middle.0), part(MARK.middle.1));
        let radius = part(radius);
        let place = Rect::new(x - radius, y - radius, 2.0 * radius, 2.0 * radius);
        snapshot.push_rounded_clip(&RoundedRect::from_rect(place, radius));
        snapshot.append_color(&color, &place);
        snapshot.pop();
    };
    if is_marked {
        snapshot.push_mask(MaskMode::InvertedAlpha);
        disc(MARK.free, gdk::RGBA::BLACK);
        snapshot.pop();
    }
    picture.snapshot(&snapshot, f64::from(side), f64::from(side));
    if is_marked {
        snapshot.pop();
        // The orange of libadwaita for a warning.
        disc(MARK.radius, gdk::RGBA::new(0.9, 0.38, 0.0, 1.0));
    }
    let texture = render(snapshot, whole)?;
    let mut loader = gdk::TextureDownloader::new(&texture);
    loader.set_format(gdk::MemoryFormat::A8r8g8b8);
    let (bytes, _) = loader.download_bytes();
    Some(bytes.to_vec())
}

/// Draws without a window.
fn render(snapshot: gtk::Snapshot, side: f32) -> Option<gdk::Texture> {
    let node = snapshot.to_node()?;
    let renderer = gtk::gsk::CairoRenderer::new();
    renderer.realize(None::<&gdk::Surface>).ok()?;
    let place = gtk::graphene::Rect::new(0.0, 0.0, side, side);
    let texture = renderer.render_texture(node, Some(&place));
    renderer.unrealize();
    Some(texture)
}

/// The name of an app's icon, if the theme has it.
fn of_theme(entry: &Path) -> Option<String> {
    let icon = gio_unix::DesktopAppInfo::from_filename(entry)?.icon()?;
    let theme = gtk::IconTheme::for_display(&gdk::Display::default()?);
    let names = icon.downcast_ref::<gio::ThemedIcon>()?.names();
    let mut names = names.iter();
    names
        .find(|name| theme.has_icon(name))
        .map(ToString::to_string)
}

fn paintable(icon: &Icon, side: i32) -> Option<gdk::Paintable> {
    let theme = gtk::IconTheme::for_display(&gdk::Display::default()?);
    let named = |name: &str| {
        let direction = gtk::TextDirection::None;
        let flags = gtk::IconLookupFlags::empty();
        theme.lookup_icon(name, &[], side, 1, direction, flags)
    };
    let found = match icon {
        Icon::App { path, .. } => {
            let icon = gio_unix::DesktopAppInfo::from_filename(path)?.icon()?;
            let direction = gtk::TextDirection::None;
            let flags = gtk::IconLookupFlags::empty();
            theme.lookup_by_gicon(&icon, side, 1, direction, flags)
        }
        Icon::File(file) => return Some(gdk::Texture::from_filename(file).ok()?.upcast()),
        Icon::Symbol(meaning) => named(symbol(*meaning)),
        Icon::Viareto(name) => named(sign(name, false)),
    };
    Some(found.upcast())
}

/// Draws an icon with the sign of a profile, without a window.
fn draw(icon: &Icon, badge: Option<&Badge>) -> Option<Vec<u8>> {
    use gtk::graphene::{Point, Rect};
    use gtk::gsk;

    let side = SENT as f32;
    let snapshot = gtk::Snapshot::new();
    paintable(icon, SENT)?.snapshot(&snapshot, f64::from(side), f64::from(side));
    if let Some(badge) = badge {
        let small = (side * 0.5).round();
        let corner = Rect::new(side - small, side - small, small, small);
        snapshot.push_rounded_clip(&gsk::RoundedRect::from_rect(corner, small / 2.0));
        match badge {
            Badge::Picture(face) => {
                snapshot.translate(&Point::new(side - small, side - small));
                if let Some(face) = paintable(face, SENT) {
                    face.snapshot(&snapshot, f64::from(small), f64::from(small));
                }
            }
            Badge::Initials(letters) | Badge::Colored(letters, _) => {
                // The blue of libadwaita. The menu is not a window, so there
                // is no style to ask.
                let blue = gdk::RGBA::new(0.21, 0.52, 0.89, 1.0);
                let (under, ink) = match badge {
                    Badge::Colored(_, color) => colors(*color),
                    _ => (blue, gdk::RGBA::WHITE),
                };
                snapshot.append_color(&under, &corner);
                let text = gtk::Label::new(None).create_pango_layout(Some(letters));
                let mut font = pango::FontDescription::new();
                font.set_family("sans");
                font.set_weight(pango::Weight::Bold);
                font.set_absolute_size(f64::from(small) * 0.5 * f64::from(pango::SCALE));
                text.set_font_description(Some(&font));
                let (width, height) = text.pixel_size();
                let middle = |size: i32| side - small + (small - size as f32) / 2.0;
                snapshot.translate(&Point::new(middle(width), middle(height)));
                snapshot.append_layout(&text, &ink);
            }
        }
        snapshot.pop();
    }
    Some(render(snapshot, side)?.save_to_png_bytes().to_vec())
}

/// A color with meaning and the one of letters on it.
fn colors(color: [u8; 3]) -> (gdk::RGBA, gdk::RGBA) {
    let [red, green, blue] = color.map(|part| f32::from(part) / 255.0);
    let ink = if is_light(color) {
        gdk::RGBA::BLACK
    } else {
        gdk::RGBA::WHITE
    };
    (gdk::RGBA::new(red, green, blue, 1.0), ink)
}

/// The class for letters on this color. GTK takes colors from styles only.
fn style_of(color: [u8; 3]) -> String {
    thread_local! {
        static KNOWN: RefCell<BTreeSet<[u8; 3]>> = const { RefCell::new(BTreeSet::new()) };
    }
    let [red, green, blue] = color;
    let class = format!("viareto-{red:02x}{green:02x}{blue:02x}");
    if KNOWN.with_borrow_mut(|known| known.insert(color)) {
        let (under, ink) = colors(color);
        add_style(&format!(
            ".viareto-badge.{class} {{ background-color: {under}; color: {ink}; }}"
        ));
    }
    class
}

fn add_style(style: &str) {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(style);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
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
        Icon::Viareto(name) => gtk::Image::from_icon_name(sign(name, false)),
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
        Badge::Initials(letters) | Badge::Colored(letters, _) => {
            let sign = gtk::Label::builder()
                .label(letters)
                .css_classes(["viareto-badge"])
                .build();
            if let Badge::Colored(_, color) = badge {
                sign.add_css_class(&style_of(*color));
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kde_does_not_cut_the_name_of_a_sign() {
        for (name, _) in SIGNS {
            assert_eq!(name.trim_end_matches("-symbolic").find('-'), None, "{name}");
        }
    }
}
