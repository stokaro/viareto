//! Pictures: app icons, symbols of the system, Viareto's own sign and the
//! badge of a profile.

use block2::RcBlock;
use objc2::AnyThread as _;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_app_kit::{
    NSBezierPath, NSColor, NSCompositingOperation, NSFont, NSFontAttributeName,
    NSForegroundColorAttributeName, NSGraphicsContext, NSImage, NSImageResizingMode,
    NSImageSymbolConfiguration, NSStringDrawing as _, NSWindingRule, NSWorkspace,
};
use objc2_foundation::{NSDictionary, NSEdgeInsets, NSPoint, NSRect, NSSize, NSString};
use viareto_ui_model::{Badge, Icon, MARK, Symbol, Tone, is_light};

use super::text;

/// The size of a picture in a menu and in the menu bar.
pub const MENU: f64 = 16.0;
/// The size in a menu where the picture tells the entries apart. A badge on a
/// smaller one cannot be read.
pub const CHOICE: f64 = 24.0;
const BAR: f64 = 18.0;

const fn name(symbol: Symbol) -> &'static str {
    match symbol {
        Symbol::Add => "plus",
        Symbol::Remove => "minus",
        Symbol::Edit => "pencil",
        Symbol::Duplicate => "plus.square.on.square",
        Symbol::Copy => "doc.on.doc",
        Symbol::Share => "square.and.arrow.up",
        Symbol::Open => "arrow.up.forward.app",
        Symbol::Ask => "questionmark.circle",
        Symbol::PrivateWindow => "eyeglasses",
        Symbol::NewWindow => "macwindow.badge.plus",
        Symbol::Browser => "globe",
        Symbol::App => "app.dashed",
        Symbol::Rule => "arrow.triangle.branch",
        Symbol::Mode => "briefcase",
        Symbol::Script => "curlybraces",
        Symbol::Link => "link",
        Symbol::QrCode => "qrcode",
        Symbol::Keyboard => "keyboard",
        Symbol::History => "clock",
        Symbol::Log => "list.bullet.rectangle",
        Symbol::Settings => "gearshape",
        Symbol::Diagnostics => "stethoscope",
        Symbol::Advanced => "slider.horizontal.3",
        Symbol::Info => "info.circle",
        Symbol::Success => "checkmark.circle",
        Symbol::Warning => "exclamationmark.triangle",
        Symbol::Error => "xmark.octagon",
        Symbol::Nothing => "nosign",
        Symbol::Managed => "lock",
    }
}

pub fn symbol(symbol: Symbol) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&text(name(symbol)), None)
}

/// A symbol with words for a screen reader. Without them it says the name of
/// the symbol, such as "selected" for a check mark.
pub fn spoken_symbol(symbol: Symbol, words: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &text(name(symbol)),
        Some(&text(words)),
    )
}

pub fn color(tone: Tone) -> Retained<NSColor> {
    match tone {
        Tone::Plain => NSColor::labelColor(),
        Tone::Secondary | Tone::Info => NSColor::secondaryLabelColor(),
        Tone::Success => NSColor::systemGreenColor(),
        Tone::Warning => NSColor::systemOrangeColor(),
        Tone::Error => NSColor::systemRedColor(),
    }
}

/// A picture of this size. The one of an app has all its resolutions, so it
/// is sharp on every display.
pub fn image(icon: &Icon, size: f64) -> Option<Retained<NSImage>> {
    let size = NSSize::new(size, size);
    match icon {
        Icon::App { path, .. } => {
            // Safari is a link to another volume, and the icon of a link has
            // an arrow.
            let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
            let image = NSWorkspace::sharedWorkspace().iconForFile(&text(&path.to_string_lossy()));
            // The workspace hands out one object for all, so change a copy.
            let image: Retained<NSImage> = objc2_foundation::NSCopying::copy(&*image);
            image.setSize(size);
            Some(image)
        }
        Icon::File(file) => {
            let file = text(&file.to_string_lossy());
            let image = NSImage::initWithContentsOfFile(NSImage::alloc(), &file)?;
            image.setSize(size);
            Some(image)
        }
        Icon::Symbol(meaning) => symbol(*meaning),
        Icon::Viareto(name) => Some(sign(size, name.ends_with("filled"))),
    }
}

/// The picture of an entry that the user chooses among others. All have the
/// same width, so that the names start at one line.
pub fn choice(icon: &Icon, badge: Option<&Badge>) -> Option<Retained<NSImage>> {
    let picture = image(icon, CHOICE)?;
    if matches!(icon, Icon::Symbol(_)) {
        return Some(in_square(picture, CHOICE));
    }
    Some(match badge {
        Some(badge) => with_badge(picture, badge),
        None => picture,
    })
}

/// A symbol in the middle of a square. The menu colors it.
fn in_square(symbol: Retained<NSImage>, side: f64) -> Retained<NSImage> {
    let draw = RcBlock::new(move |area: NSRect| {
        symbol.drawInRect(fitted(&symbol, area, side * 0.75));
        Bool::YES
    });
    let image =
        NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(side, side), false, &draw);
    image.setTemplate(true);
    image
}

/// The picture in the menu bar.
pub fn bar(icon: &Icon, is_marked: bool) -> Option<Retained<NSImage>> {
    let picture = image(icon, BAR)?;
    Some(if is_marked { marked(picture) } else { picture })
}

/// The picture with a dot. The system gives both one color when the picture
/// is a sign.
fn marked(picture: Retained<NSImage>) -> Retained<NSImage> {
    let size = picture.size();
    let is_sign = picture.isTemplate();
    let draw = RcBlock::new(move |area: NSRect| {
        let side = area.size.width;
        let (x, y) = (MARK.middle.0 * side, (1.0 - MARK.middle.1) * side);
        let disc = |radius: f64| {
            let radius = radius * side;
            let corner = NSPoint::new(x - radius, y - radius);
            NSRect::new(corner, NSSize::new(2.0 * radius, 2.0 * radius))
        };
        NSGraphicsContext::saveGraphicsState_class();
        let around = NSBezierPath::bezierPathWithRect(area);
        around.appendBezierPathWithOvalInRect(disc(MARK.free));
        around.setWindingRule(NSWindingRule::EvenOdd);
        around.addClip();
        picture.drawInRect(area);
        NSGraphicsContext::restoreGraphicsState_class();
        if is_sign {
            NSColor::blackColor().set();
        } else {
            color(Tone::Warning).set();
        }
        NSBezierPath::bezierPathWithOvalInRect(disc(MARK.radius)).fill();
        Bool::YES
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(size, false, &draw);
    image.setTemplate(is_sign);
    image
}

/// A line that splits in two. The system colors it for the menu bar.
fn sign(size: NSSize, filled: bool) -> Retained<NSImage> {
    let draw = RcBlock::new(move |area: NSRect| {
        // The drawing is made for a square of 18.
        let unit = area.size.width / 18.0;
        let point = |x: f64, y: f64| NSPoint::new(x * unit, y * unit);
        NSColor::blackColor().set();
        if filled {
            let radius = 4.5 * unit;
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(area, radius, radius).fill();
            if let Some(context) = NSGraphicsContext::currentContext() {
                context.setCompositingOperation(NSCompositingOperation::DestinationOut);
            }
        }
        let path = NSBezierPath::bezierPath();
        path.setLineWidth(1.6 * unit);
        path.moveToPoint(point(9.0, 3.0));
        path.lineToPoint(point(9.0, 7.0));
        path.curveToPoint_controlPoint1_controlPoint2(
            point(4.5, 13.0),
            point(9.0, 10.0),
            point(4.5, 9.5),
        );
        path.moveToPoint(point(9.0, 7.0));
        path.curveToPoint_controlPoint1_controlPoint2(
            point(13.5, 13.0),
            point(9.0, 10.0),
            point(13.5, 9.5),
        );
        path.stroke();
        for (x, y) in [(9.0, 3.0), (4.5, 13.8), (13.5, 13.8)] {
            let corner = point(x - 1.7, y - 1.7);
            let size = NSSize::new(3.4 * unit, 3.4 * unit);
            NSBezierPath::bezierPathWithOvalInRect(NSRect::new(corner, size)).fill();
        }
        Bool::YES
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(size, false, &draw);
    image.setTemplate(true);
    image
}

/// `NSImageResizingModeStretch` as `NSImage.h` has it. The constants of
/// objc2-app-kit 0.3.2 are the wrong way around, and AppKit refuses a mask that
/// it should tile.
const STRETCH: NSImageResizingMode =
    NSImageResizingMode(if cfg!(target_arch = "x86_64") { 0 } else { 1 });

/// A shape with round corners. It stretches between them to any size.
pub fn round(radius: f64) -> Retained<NSImage> {
    let draw = RcBlock::new(move |area: NSRect| {
        NSColor::blackColor().set();
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(area, radius, radius).fill();
        Bool::YES
    });
    let side = 2.0 * radius + 1.0;
    let size = NSSize::new(side, side);
    let image = NSImage::imageWithSize_flipped_drawingHandler(size, false, &draw);
    image.setCapInsets(NSEdgeInsets {
        top: radius,
        left: radius,
        bottom: radius,
        right: radius,
    });
    image.setResizingMode(STRETCH);
    image
}

/// The icon of a browser with the picture or the initials of a profile in the
/// corner.
pub fn with_badge(icon: Retained<NSImage>, badge: &Badge) -> Retained<NSImage> {
    let size = icon.size();
    let side = (size.width * 0.44).round();
    let sticker = match badge {
        Badge::Picture(picture) => match image(picture, side * 0.7) {
            Some(image) => match picture {
                Icon::File(_) => Sticker::Picture(image, true),
                // Drawn by hand, a symbol is black in the dark appearance too.
                _ => Sticker::Picture(in_text_color(image), false),
            },
            None => return icon,
        },
        Badge::Initials(letters) => Sticker::Letters(text(letters), None),
        Badge::Colored(letters, color) => Sticker::Letters(text(letters), Some(*color)),
    };
    let draw = RcBlock::new(move |area: NSRect| {
        icon.drawInRect(area);
        let corner = NSPoint::new(area.size.width - side, 0.0);
        let place = NSRect::new(corner, NSSize::new(side, side));
        let disc = NSBezierPath::bezierPathWithOvalInRect(place);
        NSColor::windowBackgroundColor().set();
        disc.fill();
        match &sticker {
            Sticker::Picture(image, true) => {
                NSGraphicsContext::saveGraphicsState_class();
                disc.addClip();
                image.drawInRect(place);
                NSGraphicsContext::restoreGraphicsState_class();
            }
            Sticker::Picture(image, false) => {
                image.drawInRect(fitted(image, place, side * 0.7));
            }
            Sticker::Letters(letters, None) => {
                draw_letters(letters, place, &NSColor::labelColor());
            }
            Sticker::Letters(letters, Some(color)) => {
                let [red, green, blue] = color.map(|part| f64::from(part) / 255.0);
                NSColor::colorWithSRGBRed_green_blue_alpha(red, green, blue, 1.0).set();
                disc.fill();
                let ink = match is_light(*color) {
                    true => NSColor::blackColor(),
                    false => NSColor::whiteColor(),
                };
                draw_letters(letters, place, &ink);
            }
        }
        Bool::YES
    });
    NSImage::imageWithSize_flipped_drawingHandler(size, false, &draw)
}

fn in_text_color(symbol: Retained<NSImage>) -> Retained<NSImage> {
    let color =
        NSImageSymbolConfiguration::configurationWithHierarchicalColor(&NSColor::labelColor());
    symbol
        .imageWithSymbolConfiguration(&color)
        .unwrap_or(symbol)
}

enum Sticker {
    /// `true` for a picture that fills the disc.
    Picture(Retained<NSImage>, bool),
    /// With a color of its own under them, or the one of the window.
    Letters(Retained<NSString>, Option<[u8; 3]>),
}

/// The place of a symbol with this longest side. It keeps its proportions.
fn fitted(symbol: &NSImage, area: NSRect, longest: f64) -> NSRect {
    let own = symbol.size();
    let scale = longest / own.width.max(own.height).max(1.0);
    centered(area, NSSize::new(own.width * scale, own.height * scale))
}

fn centered(area: NSRect, size: NSSize) -> NSRect {
    let corner = NSPoint::new(
        area.origin.x + (area.size.width - size.width) / 2.0,
        area.origin.y + (area.size.height - size.height) / 2.0,
    );
    NSRect::new(corner, size)
}

fn draw_letters(letters: &NSString, place: NSRect, color: &NSColor) {
    let font = NSFont::boldSystemFontOfSize(place.size.height * 0.48);
    // SAFETY: both names are constants of the system, and each value has the
    // type that its name asks for.
    unsafe {
        let attributes = NSDictionary::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[
                &*font as &objc2::runtime::AnyObject,
                color as &objc2::runtime::AnyObject,
            ],
        );
        let size = letters.sizeWithAttributes(Some(&attributes));
        letters.drawInRect_withAttributes(centered(place, size), Some(&attributes));
    }
}
