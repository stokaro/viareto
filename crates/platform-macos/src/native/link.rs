//! The line of the picker with the link: what the user has to know about it,
//! and the link itself or a field in which they change it. The button beside
//! it shows the link as a code in an `NSPopover`.

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2_app_kit::{
    NSAccessibility as _, NSBezierPath, NSColor, NSImage, NSImageView, NSLayoutAttribute,
    NSLayoutConstraintOrientation, NSLineBreakMode, NSPopover, NSPopoverBehavior, NSStackView,
    NSStackViewGravity, NSTextAlignment, NSTextField, NSTextInputClient as _, NSTextView,
    NSUserInterfaceItemIdentification as _, NSView, NSViewController,
};
use objc2_foundation::{NSEdgeInsets, NSPoint, NSRange, NSRect, NSRectEdge, NSSize};
use viareto_ui_model::{Code, Icon, Picker};

use super::controls::Target;
use super::picker::{ROW, fix_width, pin, small, stack};
use super::{images, text};

/// About how wide a code is, in points.
const WIDE: usize = 240;

pub struct LinkLine {
    pub view: Retained<NSStackView>,
    sign: Retained<NSImageView>,
    word: Retained<NSTextField>,
    link: Retained<NSTextField>,
    pub field: Retained<NSTextField>,
}

impl LinkLine {
    pub fn new(mtm: MainThreadMarker) -> LinkLine {
        let view = stack(ROW, 4.0, mtm);
        view.setAlignment(NSLayoutAttribute::CenterY);
        let sign = NSImageView::new(mtm);
        // The word says it.
        sign.setAccessibilityElement(false);
        fix_width(&sign, 14.0);
        let word = small("", mtm);
        let link = small("", mtm);
        link.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        let field = NSTextField::textFieldWithString(&text(""), mtm);
        // A long address goes on to the right in place of a second line.
        if let Some(cell) = field.cell() {
            cell.setScrollable(true);
            cell.setWraps(false);
        }
        let parts: [&NSView; 4] = [&sign, &word, &link, &field];
        // The row sometimes takes the full width of the panel. Keep the
        // address and its warning together in the middle either way.
        for part in parts {
            view.addView_inGravity(part, NSStackViewGravity::Center);
        }
        word.setContentCompressionResistancePriority_forOrientation(
            751.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        let gives_way: [&NSView; 2] = [&link, &field];
        for part in gives_way {
            part.setContentCompressionResistancePriority_forOrientation(
                250.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        LinkLine {
            view,
            sign,
            word,
            link,
            field,
        }
    }

    /// Shows the line for this question. What the user has typed can be newer
    /// than the text, so only a new field gets it.
    pub fn fill(&self, picker: &Picker, old: Option<&Picker>, mtm: MainThreadMarker) {
        self.view.setHidden(!picker.has_link_line());
        let sign = picker.sign.as_ref();
        let words = sign.map(|sign| sign.text.as_str());
        self.word.setStringValue(&text(words.unwrap_or_default()));
        self.word.setHidden(sign.is_none());
        self.sign.setHidden(sign.is_none());
        if let Some(sign) = sign {
            let picture = images::image(&Icon::Symbol(sign.symbol), images::MENU);
            self.sign.setImage(picture.as_deref());
            self.sign
                .setContentTintColor(Some(&NSColor::secondaryLabelColor()));
        }
        self.link
            .setStringValue(&text(picker.link_text().unwrap_or_default()));
        let whole = picker.link.as_deref().map(text);
        self.link.setToolTip(whole.as_deref());
        self.link
            .setHidden(picker.edit.is_some() || picker.link.is_none());
        self.field.setHidden(picker.edit.is_none());
        let Some(edit) = &picker.edit else { return };
        let help = edit.problem.as_deref().unwrap_or_default();
        self.field.setAccessibilityHelp(Some(&text(help)));
        if old.is_some_and(|old| old.edit.is_some()) {
            return;
        }
        let key = text(edit.key.as_str());
        self.field.setIdentifier(Some(&key));
        self.field.setAccessibilityLabel(Some(&text(&edit.label)));
        let target = ProtocolObject::from_ref(Target::shared(mtm));
        // SAFETY: the target lives as long as the program.
        unsafe { self.field.setDelegate(Some(target)) };
        self.field.setStringValue(&text(&edit.text));
    }

    /// Whether the keyboard is in the field.
    pub fn is_edited(&self) -> bool {
        !self.field.isHidden() && self.field.currentEditor().is_some()
    }

    /// An input method is composing a character there.
    pub fn composes(&self) -> bool {
        let editor = self.field.currentEditor();
        let editor = editor.as_ref().and_then(|it| it.downcast_ref());
        editor.is_some_and(NSTextView::hasMarkedText)
    }

    /// Puts the cursor behind the text. A field selects all of it, and the
    /// first letter would take its place.
    pub fn go_to_end(&self) {
        if let Some(editor) = self.field.currentEditor() {
            let end = editor.string().length();
            editor.setSelectedRange(NSRange::new(end, 0));
            editor.scrollRangeToVisible(NSRange::new(end, 0));
        }
    }

    #[cfg(feature = "probe")]
    pub fn offset_when_wide(&self, width: f64) -> f64 {
        // AppKit sometimes stretches this stack on a later presentation.
        let fill = self.view.widthAnchor().constraintEqualToConstant(width);
        let root = self.view.window().unwrap().contentView().unwrap();
        fill.setActive(true);
        root.layoutSubtreeIfNeeded();
        let area = self
            .link
            .convertRect_toView(self.link.bounds(), Some(&self.view));
        let offset = area.origin.x + (area.size.width - self.view.bounds().size.width) / 2.0;
        fill.setActive(false);
        root.layoutSubtreeIfNeeded();
        offset
    }

    #[cfg(feature = "probe")]
    pub fn read(&self) -> Option<String> {
        if self.view.isHidden() {
            return None;
        }
        let parts = [&self.word, &self.link, &self.field];
        let shown = parts.into_iter().filter(|part| !part.isHidden());
        let texts: Vec<String> = shown.map(|part| part.stringValue().to_string()).collect();
        Some(texts.join(" "))
    }
}

/// The picture of a code. It is black on white in every appearance, because a
/// camera needs that.
fn picture(code: &Code) -> Retained<NSImage> {
    let square = code.square(WIDE) as f64;
    let count = code.side + 2 * Code::EDGE;
    let side = square * count as f64;
    let shown = code.clone();
    let draw = RcBlock::new(move |area: NSRect| {
        NSColor::whiteColor().set();
        NSBezierPath::fillRect(area);
        NSColor::blackColor().set();
        for (at, _) in shown.dark.iter().enumerate().filter(|(_, dark)| **dark) {
            let (row, column) = (at / shown.side, at % shown.side);
            // AppKit counts from the bottom.
            let place = |at: usize| (Code::EDGE + at) as f64 * square;
            let corner = NSPoint::new(place(column), side - place(row) - square);
            NSBezierPath::fillRect(NSRect::new(corner, NSSize::new(square, square)));
        }
        Bool::YES
    });
    NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(side, side), false, &draw)
}

/// Shows the code beside the button, until the user clicks elsewhere or
/// presses Escape.
pub fn show_code(code: &Code, beside: &NSView, mtm: MainThreadMarker) -> Retained<NSPopover> {
    let picture = picture(code);
    let width = picture.size().width;
    let view = NSImageView::imageViewWithImage(&picture, mtm);
    view.setAccessibilityLabel(Some(&text(&code.text)));
    let words = small(&code.text, mtm);
    words.setAlignment(NSTextAlignment::Center);
    words.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
    words.setToolTip(Some(&text(&code.text)));
    // The picture says it.
    words.setAccessibilityElement(false);
    fix_width(&words, width);
    let whole = stack(super::picker::COLUMN, 8.0, mtm);
    whole.setEdgeInsets(NSEdgeInsets {
        top: 12.0,
        left: 12.0,
        bottom: 12.0,
        right: 12.0,
    });
    whole.addArrangedSubview(&view);
    whole.addArrangedSubview(&words);
    let around = NSView::new(mtm);
    around.addSubview(&whole);
    pin(&whole, &around);
    let controller = NSViewController::new(mtm);
    controller.setView(&around);
    let popover = NSPopover::new(mtm);
    popover.setContentViewController(Some(&controller));
    popover.setBehavior(NSPopoverBehavior::Transient);
    popover.showRelativeToRect_ofView_preferredEdge(beside.bounds(), beside, NSRectEdge::MinY);
    popover
}

#[cfg(feature = "probe")]
pub fn read_code(code: &NSPopover) -> Option<(String, f64)> {
    let view = code.contentViewController()?.view();
    let whole = view.subviews().firstObject()?;
    let picture = whole.subviews().firstObject()?;
    let label = picture.accessibilityLabel()?;
    Some((label.to_string(), picture.frame().size.width))
}
