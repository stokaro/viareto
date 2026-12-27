//! Pictures: app icons, the symbols of Windows and the badge of a profile.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::time::SystemTime;

use viareto_ui_model::{Badge, Icon, MARK, Symbol};
use windows_core::{Interface, Result};

use crate::native::draw::{self, Drawing, Pixels, Sign, Source};
use crate::native::{win32, winui::*};
use crate::ui::{text, xaml};

/// The size of a picture in a line of a list.
pub const LINE: f64 = 32.0;
/// The size in a list to choose from.
pub const CHOICE: f64 = 20.0;

/// The symbol in the font of Windows. Each one is in Segoe Fluent Icons and
/// in the older Segoe MDL2 Assets.
pub const fn symbol(symbol: Symbol) -> &'static str {
    match symbol {
        Symbol::Add => "\u{E710}",
        Symbol::Remove => "\u{E74D}",
        Symbol::Edit => "\u{E70F}",
        Symbol::Duplicate | Symbol::Copy => "\u{E8C8}",
        Symbol::Share => "\u{E72D}",
        Symbol::Open => "\u{E8A7}",
        Symbol::Ask => "\u{E897}",
        Symbol::PrivateWindow => "\u{E727}",
        Symbol::NewWindow => "\u{E78B}",
        Symbol::Browser => "\u{E774}",
        Symbol::App => "\u{ECAA}",
        Symbol::Rule => "\u{E8FD}",
        Symbol::Mode => "\u{E821}",
        Symbol::Script => "\u{E943}",
        Symbol::Link => "\u{E71B}",
        Symbol::QrCode => "\u{ED14}",
        Symbol::Keyboard => "\u{E765}",
        Symbol::History => "\u{E81C}",
        Symbol::Log => "\u{E9F9}",
        Symbol::Settings => "\u{E713}",
        Symbol::Diagnostics => "\u{E9D9}",
        Symbol::Advanced => "\u{E9E9}",
        Symbol::Info => "\u{E946}",
        Symbol::Success => "\u{E930}",
        Symbol::Warning => "\u{E7BA}",
        Symbol::Error => "\u{EA39}",
        Symbol::Nothing => "\u{ECE4}",
        Symbol::Managed => "\u{E72E}",
    }
}

/// The signs of Viareto as outlines in a square of 16.
const OUTLINE: &str = include_str!("../icons/outline.path");
const FILLED: &str = include_str!("../icons/filled.path");

/// The sign of Viareto that a name stands for.
pub fn sign(name: &str) -> &'static str {
    match name.ends_with("filled") {
        true => FILLED.trim(),
        false => OUTLINE.trim(),
    }
}

/// The corners of the figures in the outline of a sign.
fn figures(outline: &str) -> Vec<Vec<[f32; 2]>> {
    // The first word says that a figure in another one is a hole.
    let figures = outline.split_once(' ').map_or(outline, |(_, rest)| rest);
    let corner = |text: &str| {
        let (x, y) = text.split_once(' ')?;
        Some([x.parse().ok()?, y.parse().ok()?])
    };
    figures
        .split('z')
        .map(|figure| {
            let corners = figure.trim_start_matches('M').split('L');
            corners.filter_map(corner).collect()
        })
        .filter(|figure: &Vec<_>| !figure.is_empty())
        .collect()
}

/// The orange of Windows for something that needs attention.
const WARNING: [u8; 3] = [0xF7, 0x63, 0x0C];

/// The icon for the task bar with a dot, if it is marked. The dot of a sign
/// has the color of the sign.
pub fn on_bar(icon: &Icon, is_marked: bool, side: u32, ink: [u8; 3]) -> Result<Pixels> {
    let mut pixels = drawn(icon, side, ink)?;
    if is_marked {
        let color = match icon {
            Icon::App { .. } | Icon::File(_) => WARNING,
            Icon::Viareto(_) | Icon::Symbol(_) => ink,
        };
        mark(&mut pixels, color);
    }
    Ok(pixels)
}

/// How much of a pixel is in a disc with this radius. The distance is the one
/// between their middles.
fn share(radius: f64, distance: f64) -> f64 {
    (radius - distance + 0.5).clamp(0.0, 1.0)
}

fn mark(pixels: &mut Pixels, [red, green, blue]: [u8; 3]) {
    let side = f64::from(pixels.side);
    let (x, y) = (MARK.middle.0 * side, MARK.middle.1 * side);
    let dot = [blue, green, red, 0xFF];
    let lines = pixels.bytes.chunks_exact_mut(pixels.side as usize * 4);
    for (down, line) in lines.enumerate() {
        for (across, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let distance = (across as f64 + 0.5 - x).hypot(down as f64 + 0.5 - y);
            let left = 1.0 - share(MARK.free * side, distance);
            let new = share(MARK.radius * side, distance);
            for (part, dot) in pixel.iter_mut().zip(dot) {
                *part = (f64::from(*part) * left + f64::from(dot) * new).round() as u8;
            }
        }
    }
}

/// A sign gets this color, and a picture keeps its own ones.
fn drawn(icon: &Icon, side: u32, ink: [u8; 3]) -> Result<Pixels> {
    if let Some(from) = source(icon)
        && let Ok(pixels) = draw::draw(from, None, side, accent())
    {
        return Ok(pixels);
    }
    match icon {
        Icon::Viareto(name) => draw::draw_in(Drawing::Shape(&figures(sign(name))), side, ink),
        Icon::Symbol(meaning) => draw::draw_in(Drawing::Symbol(symbol(*meaning)), side, ink),
        Icon::App { .. } | Icon::File(_) => {
            draw::draw_in(Drawing::Symbol(symbol(Symbol::App)), side, ink)
        }
    }
}

/// What makes a picture another one. A file can get a new content.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct Known {
    description: String,
    changed: Vec<Option<SystemTime>>,
    side: u32,
}

thread_local! {
    static PICTURES: RefCell<HashMap<Known, ImageSource>> = RefCell::default();
    static ACCENT: Cell<Option<[u8; 3]>> = const { Cell::new(None) };
}

/// The color that the user chose for Windows.
fn accent() -> [u8; 3] {
    let ask = || -> Result<[u8; 3]> {
        let color = UISettings::new()?.GetColorValue(UIColorType::Accent)?;
        Ok([color.R, color.G, color.B])
    };
    ACCENT.get().unwrap_or_else(|| {
        let color = ask().unwrap_or([0x00, 0x67, 0xC0]);
        ACCENT.set(Some(color));
        color
    })
}

/// The file behind an icon that is a picture.
fn source(icon: &Icon) -> Option<Source<'_>> {
    match icon {
        Icon::App { path, .. } => Some(Source::App(path)),
        Icon::File(path) => Some(Source::File(path)),
        Icon::Symbol(_) | Icon::Viareto(_) => None,
    }
}

fn changed(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|about| about.modified()).ok()
}

/// An icon with its badge as a picture. `None` for a symbol, and when the
/// file has no picture.
pub fn bitmap(icon: &Icon, badge: Option<&Badge>, size: f64) -> Option<ImageSource> {
    let from = source(icon)?;
    let mut files = vec![from];
    let sign = badge.and_then(|badge| match badge {
        Badge::Picture(icon) => source(icon).map(Sign::Picture),
        Badge::Initials(letters) => Some(Sign::Initials(letters, None)),
        Badge::Colored(letters, color) => Some(Sign::Initials(letters, Some(*color))),
    });
    if let Some(Sign::Picture(face)) = sign {
        files.push(face);
    }
    let known = Known {
        description: format!("{from:?} {sign:?}"),
        changed: files
            .iter()
            .map(|(Source::App(path) | Source::File(path))| changed(path))
            .collect(),
        side: (size * win32::scale()).round() as u32,
    };
    if let Some(found) = PICTURES.with_borrow(|all| all.get(&known).cloned()) {
        return Some(found);
    }
    let make = |sign| -> Result<ImageSource> {
        draw::bitmap(&draw::draw(from, sign, known.side, accent())?)?.cast()
    };
    // The icon without the face is better than no icon.
    let picture = make(sign).or_else(|_| make(None)).ok()?;
    PICTURES.with_borrow_mut(|all| all.insert(known, picture.clone()));
    Some(picture)
}

/// A sign that takes the color of the text around it.
fn glyph(symbol: &str, size: f64) -> Result<FontIcon> {
    let icon = FontIcon::new()?;
    icon.SetGlyph(&text(symbol))?;
    icon.SetFontSize(size)?;
    Ok(icon)
}

/// A symbol of Windows as an element.
pub fn symbol_icon(meaning: Symbol, size: f64) -> Result<FrameworkElement> {
    glyph(symbol(meaning), size)?.cast()
}

/// A picture of this size, or one that says what it stands for. The name of
/// the entry is next to it, so a screen reader needs neither.
pub fn picture(icon: &Icon, badge: Option<&Badge>, size: f64) -> Result<FrameworkElement> {
    let element: FrameworkElement = match (icon, bitmap(icon, badge, size)) {
        (_, Some(bitmap)) => {
            let image = Image::new()?;
            image.SetSource(&bitmap)?;
            image.cast()?
        }
        (Icon::Viareto(name), None) => {
            let path = sign(name);
            xaml(&format!("<Viewbox><PathIcon Data='{path}'/></Viewbox>"))?
        }
        // A symbol is drawn for 16 pixels and looks heavy when it is as large
        // as an icon.
        (Icon::Symbol(meaning), None) => symbol_icon(*meaning, (size * 0.6).max(16.0))?,
        (Icon::App { .. } | Icon::File(_), None) => {
            symbol_icon(Symbol::App, (size * 0.6).max(16.0))?
        }
    };
    element.SetWidth(size)?;
    element.SetHeight(size)?;
    let view = AccessibilityView::Raw;
    AutomationProperties::SetAccessibilityView(&element.cast::<DependencyObject>()?, view)?;
    Ok(element)
}

/// The same for a place that takes an icon only: an entry of a menu or of the
/// navigation.
pub fn icon(icon: &Icon, badge: Option<&Badge>, size: f64) -> Result<IconElement> {
    if let Some(bitmap) = bitmap(icon, badge, size) {
        let image = ImageIcon::new()?;
        image.SetSource(&bitmap)?;
        return image.cast();
    }
    match icon {
        Icon::Symbol(meaning) => glyph(symbol(*meaning), 16.0)?.cast(),
        Icon::Viareto(name) => xaml(&format!("<PathIcon Data='{}'/>", sign(name))),
        Icon::App { .. } | Icon::File(_) => glyph(symbol(Symbol::App), 16.0)?.cast(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dot_stands_apart_from_the_picture() {
        for side in [16_u32, 20, 32] {
            let length = (side * side * 4) as usize;
            let mut pixels = Pixels {
                side,
                bytes: vec![0xFF; length],
            };
            mark(&mut pixels, WARNING);
            let at = |x: f64, y: f64| {
                let place = |part: f64| (part * f64::from(side)) as usize;
                let start = (place(y) * side as usize + place(x)) * 4;
                pixels.bytes[start..start + 4].to_vec()
            };
            let (x, y) = MARK.middle;
            assert_eq!(at(x, y), [0x0C, 0x63, 0xF7, 0xFF], "{side}");
            assert_eq!(at(0.1, 0.1), [0xFF; 4], "{side}");
            assert_eq!(at(0.5, y), [0xFF; 4], "{side}");
            let ring = f64::midpoint(MARK.radius, MARK.free);
            assert!(at(x - ring, y)[3] < 0xA0, "{side}: {:?}", at(x - ring, y));
        }
    }

    /// The letters are in the middle of the badge, so its edge has the color.
    #[test]
    fn a_container_has_its_own_color_under_its_letter() {
        let program = std::env::var_os("SystemRoot").expect("the folder of Windows");
        let program = Path::new(&program).join("explorer.exe");
        crate::native::application::prepare_thread().expect("COM starts");
        let side = 64_u32;
        let (accent, pink) = ([0x00, 0x5f, 0xb8], [0xff, 0x4b, 0xda]);
        for (own, [red, green, blue]) in [(None, accent), (Some(pink), pink)] {
            let sign = Sign::Initials("S", own);
            let picture = draw::draw(Source::App(&program), Some(sign), side, accent);
            let bytes = picture.expect("a picture").bytes;
            // The badge takes nine sixteenths of the side, at the corner.
            let (x, y) = (side - 4, side - side * 9 / 32);
            let at = (y * side + x) as usize * 4;
            assert_eq!(bytes[at..at + 4], [blue, green, red, 0xff], "{own:?}");
        }
    }

    #[test]
    fn a_sign_has_its_figures_inside_the_square() {
        // The filled one has the fork as a hole in the square.
        for (name, count) in [("tray-filled", 2), ("tray-outline", 1)] {
            let figures = figures(sign(name));
            assert_eq!(figures.len(), count, "{name}");
            for corner in figures.iter().flatten().flatten() {
                assert!((0.0..=16.0).contains(corner), "{name}: {corner}");
            }
            assert!(figures.iter().all(|figure| figure.len() > 10));
        }
    }
}
