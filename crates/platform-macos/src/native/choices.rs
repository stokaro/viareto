//! The entries of the picker: icons in rows, or a list of names.
//!
//! AppKit has no control for either that a key, a click and a menu of its own
//! belong to for each entry, so both are buttons without a border, with the
//! icon and the texts on them. The entry that Return opens has the color that
//! a menu gives the chosen line. The list scrolls.

use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{MainThreadMarker, MainThreadOnly, Message as _, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility as _, NSBox, NSBoxType, NSButton, NSColor, NSFocusRingType, NSFont,
    NSImageView, NSLayoutAttribute, NSLayoutConstraint, NSLayoutConstraintOrientation,
    NSLayoutPriorityDefaultLow, NSLineBreakMode, NSMenu, NSScrollView, NSStackView,
    NSStackViewDistribution, NSTextAlignment, NSTextField, NSTitlePosition,
    NSUserInterfaceItemIdentification as _, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSEdgeInsets, NSPoint, NSSize};
use viareto_ui_model::{Badge, Icon, Layout, Picker, PickerEntry, Size, Surface};

use super::picker::{KeyPanel, contains, fix_width, pin, small, stack};
use super::{form, images, menu, text, with};

const ROW: NSUserInterfaceLayoutOrientation = NSUserInterfaceLayoutOrientation::Horizontal;
const COLUMN: NSUserInterfaceLayoutOrientation = NSUserInterfaceLayoutOrientation::Vertical;
const ACROSS: NSLayoutConstraintOrientation = NSLayoutConstraintOrientation::Horizontal;
const DOWN: NSLayoutConstraintOrientation = NSLayoutConstraintOrientation::Vertical;
/// The least width of an entry in a row. Its name needs it.
const NARROWEST: f64 = 72.0;
/// The width of the list.
const LIST: f64 = 340.0;
/// So many entries of a list always show, on the smallest screen too.
const LEAST: f64 = 3.0;

define_class!(
    // SAFETY: NSButton allows subclasses to override this method. The class
    // has no `Drop`.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct EntryButton;

    unsafe impl NSObjectProtocol for EntryButton {}

    impl EntryButton {
        /// The icon and the texts are part of the button.
        #[unsafe(method_id(hitTest:))]
        fn hit(&self, point: NSPoint) -> Option<Retained<NSView>> {
            // SAFETY: the method of the superclass with the same argument.
            let hit: Option<Retained<NSView>> = unsafe { msg_send![super(self), hitTest: point] };
            let this: &NSView = self;
            hit.map(|_| this.retain())
        }
    }
);

struct Cell {
    entry: PickerEntry,
    /// Marks the entry for Return.
    around: Retained<NSBox>,
    button: Retained<NSButton>,
    picture: Retained<NSImageView>,
    /// The texts, and whether each is a remark.
    texts: Vec<(Retained<NSTextField>, bool)>,
}

/// The rows of a list, which scroll.
struct List {
    scroll: Retained<NSScrollView>,
    rows: Retained<NSStackView>,
    height: Retained<NSLayoutConstraint>,
}

pub struct Choices {
    pub view: Retained<NSStackView>,
    list: Option<List>,
    cells: Vec<Cell>,
    look: Option<(Size, bool, Layout)>,
    in_row: usize,
    /// The height of an entry of the list.
    line: f64,
    /// The least size. While the user looks for an entry it is the size with
    /// all of them, so that the panel does not jump with every letter.
    least: [Retained<NSLayoutConstraint>; 2],
    full: NSSize,
}

impl Choices {
    pub fn new(mtm: MainThreadMarker) -> Choices {
        let view = stack(COLUMN, 4.0, mtm);
        view.setAlignment(NSLayoutAttribute::CenterX);
        let least = [view.widthAnchor(), view.heightAnchor()]
            .map(|side| side.constraintGreaterThanOrEqualToConstant(0.0));
        for side in &least {
            side.setActive(true);
        }
        Choices {
            view,
            list: None,
            cells: Vec::new(),
            look: None,
            in_row: 1,
            line: 0.0,
            least,
            full: NSSize::ZERO,
        }
    }

    /// How many entries stand side by side.
    pub fn in_row(&self) -> usize {
        self.in_row
    }

    pub fn button(&self, at: usize) -> Option<&Retained<NSButton>> {
        self.cells.get(at).map(|cell| &cell.button)
    }

    /// Shows the entries in a panel that may be `space` wide.
    pub fn fill(
        &mut self,
        panel: &KeyPanel,
        picker: &Picker,
        old: Option<&Picker>,
        space: f64,
        mtm: MainThreadMarker,
    ) {
        // Adjacent buttons share an edge. The icon has at least six points
        // on each side. A long name can use all but the last point.
        let width = (icon_size(picker) + 12.0).max(NARROWEST);
        let fitting = match picker.layout {
            Layout::Row => (space / width).floor() as usize,
            Layout::List => 1,
        };
        let in_row = fitting.clamp(1, picker.entries.len().max(1));
        // A new link can reuse the row prepared at startup or for the
        // previous link. A fresh scrolling list must start at the top.
        // Within a question, keeping the focused button also lets VoiceOver
        // announce a waiting link instead of reading the button again.
        let look = (picker.icon_size, picker.show_names, picker.layout);
        let stays = (old.is_some() || picker.layout == Layout::Row)
            && self.look == Some(look)
            && self.in_row == in_row
            && self.cells.len() == picker.entries.len()
            && self
                .cells
                .iter()
                .zip(&picker.entries)
                .all(|(cell, next)| cell.matches(next));
        if stays {
            for (cell, entry) in self.cells.iter_mut().zip(&picker.entries) {
                // A browser can replace a profile picture in place.
                if old.is_none()
                    && (matches!(entry.icon, Icon::File(_))
                        || matches!(entry.badge, Some(Badge::Picture(Icon::File(_)))))
                {
                    load_picture(&cell.picture, entry, icon_size(picker));
                }
                if cell.entry.menu != entry.menu {
                    cell.set_menu(entry, mtm);
                    cell.entry.menu.clone_from(&entry.menu);
                }
            }
        } else {
            self.look = Some(look);
            self.in_row = in_row;
            let entries = picker.entries.iter();
            self.cells = entries
                .map(|entry| Cell::new(panel, entry, picker, width, mtm))
                .collect();
            match picker.layout {
                Layout::Row => self.fill_rows(mtm),
                Layout::List => self.fill_list(space, mtm),
            }
        }
        self.stretch(picker);
    }

    fn clear(&mut self) {
        self.list = None;
        for view in self.view.arrangedSubviews() {
            view.removeFromSuperview();
        }
    }

    fn fill_rows(&mut self, mtm: MainThreadMarker) {
        self.clear();
        for cells in self.cells.chunks(self.in_row) {
            let row = stack(ROW, 0.0, mtm);
            // A center gravity area can keep its old inset after a wide
            // panel shrinks, pushing the last browsers out of view. Give
            // surplus space equally to the two ends of the current row.
            row.setDistribution(NSStackViewDistribution::Fill);
            let left = NSView::new(mtm);
            let right = NSView::new(mtm);
            row.addArrangedSubview(&left);
            for cell in cells {
                row.addArrangedSubview(&cell.around);
            }
            row.addArrangedSubview(&right);
            left.widthAnchor()
                .constraintEqualToAnchor(&right.widthAnchor())
                .setActive(true);
            let tight = left.widthAnchor().constraintEqualToConstant(0.0);
            tight.setPriority(NSLayoutPriorityDefaultLow + 1.0);
            tight.setActive(true);
            self.view.addArrangedSubview(&row);
        }
    }

    fn fill_list(&mut self, space: f64, mtm: MainThreadMarker) {
        if self.list.is_none() {
            self.clear();
        }
        let list = self.list.get_or_insert_with(|| {
            let rows = stack(COLUMN, 0.0, mtm);
            let scroll = form::from_the_top(&rows, mtm);
            self.view.addArrangedSubview(&scroll);
            // It takes the width of the panel, and the panel is not narrower.
            for constraint in [
                scroll
                    .widthAnchor()
                    .constraintGreaterThanOrEqualToConstant(LIST.min(space)),
                scroll
                    .widthAnchor()
                    .constraintEqualToAnchor(&self.view.widthAnchor()),
            ] {
                constraint.setActive(true);
            }
            let height = scroll.heightAnchor().constraintEqualToConstant(0.0);
            height.setActive(true);
            List {
                scroll,
                rows,
                height,
            }
        });
        for view in list.rows.arrangedSubviews() {
            view.removeFromSuperview();
        }
        for cell in &self.cells {
            list.rows.addArrangedSubview(&cell.around);
            cell.around
                .widthAnchor()
                .constraintEqualToAnchor(&list.rows.widthAnchor())
                .setActive(true);
        }
        let top = NSPoint::new(0.0, 0.0);
        list.scroll.contentView().scrollToPoint(top);
        list.scroll
            .reflectScrolledClipView(&list.scroll.contentView());
    }

    /// Gives the view the size that it has with all entries.
    fn stretch(&mut self, picker: &Picker) {
        if let Some(list) = &self.list {
            let all = picker.room() as f64;
            self.line = line(picker);
            list.height.setConstant(self.line * all);
        }
        let is_full = picker.entries.len() >= picker.room();
        let full = if is_full { NSSize::ZERO } else { self.full };
        self.least[0].setConstant(full.width);
        self.least[1].setConstant(match self.list {
            Some(_) => 0.0,
            None => full.height,
        });
        if is_full {
            self.full = self.view.fittingSize();
        }
    }

    /// Makes the list shorter by this much, as far as it can be.
    pub fn shrink(&self, by: f64) {
        if let Some(list) = &self.list {
            let height = list.height.constant();
            let least = height.min(self.line * LEAST);
            list.height.setConstant((height - by).max(least).floor());
        }
    }

    /// Marks an entry without moving the list or the keyboard.
    pub fn mark(&self, home: Option<usize>) {
        for (at, cell) in self.cells.iter().enumerate() {
            cell.mark(home == Some(at));
        }
    }

    /// Whether the user can choose any of them.
    pub fn enable(&self, on: bool) {
        for cell in &self.cells {
            cell.button.setEnabled(on);
        }
    }

    pub fn show(&self, at: usize) {
        if let (Some(_), Some(cell)) = (&self.list, self.cells.get(at)) {
            cell.around.scrollRectToVisible(cell.around.bounds());
        }
    }

    /// The entry at a place in the panel.
    pub fn at(&self, place: NSPoint) -> Option<usize> {
        // An entry that is scrolled out of view is not there.
        let list = self.list.as_ref().map(|list| list.scroll.contentView());
        if list.is_some_and(|clip| !contains(&clip, place)) {
            return None;
        }
        self.cells
            .iter()
            .position(|cell| cell.button.isEnabled() && contains(&cell.around, place))
    }
}

#[cfg(feature = "probe")]
impl Choices {
    pub fn labels(&self) -> Vec<String> {
        let labels = self.cells.iter();
        labels
            .filter_map(|cell| cell.button.accessibilityLabel())
            .map(|label| label.to_string())
            .collect()
    }

    pub fn named(&self, name: &str) -> Option<Retained<NSButton>> {
        let cell = self.cells.iter().find(|cell| cell.entry.label == name)?;
        Some(cell.button.clone())
    }

    /// The entries as left, bottom, width and height.
    pub fn areas(&self) -> Vec<[f64; 4]> {
        let cells = self.cells.iter();
        let areas = cells.map(|cell| cell.around.convertRect_toView(cell.around.bounds(), None));
        areas
            .map(|area| (area.origin, area.size))
            .map(|(origin, size)| [origin.x, origin.y, size.width, size.height])
            .collect()
    }

    /// The entry with the mark.
    pub fn marked(&self) -> Option<String> {
        let clear = NSColor::clearColor();
        let mut cells = self.cells.iter();
        let cell = cells.find(|cell| cell.around.fillColor() != clear)?;
        Some(cell.entry.label.clone())
    }

    /// How far the list is scrolled, how much shows, and how long it is.
    pub fn scrolled(&self) -> Option<[f64; 3]> {
        let List { scroll, rows, .. } = self.list.as_ref()?;
        let shown = scroll.documentVisibleRect();
        Some([shown.origin.y, shown.size.height, rows.fittingSize().height])
    }
}

fn icon_size(picker: &Picker) -> f64 {
    match (picker.layout, picker.icon_size) {
        (Layout::Row, Size::Small) => 48.0,
        (Layout::Row, Size::Medium) => 64.0,
        (Layout::Row, Size::Large) => 96.0,
        (Layout::List, Size::Small) => 20.0,
        (Layout::List, Size::Medium) => 24.0,
        (Layout::List, Size::Large) => 32.0,
    }
}

/// The height of an entry of the list. It is the same for all of them, also
/// where a text has another height than the one before it.
fn line(picker: &Picker) -> f64 {
    icon_size(picker) + 8.0
}

fn load_picture(view: &NSImageView, entry: &PickerEntry, size: f64) {
    let mut image = images::image(&entry.icon, size);
    if let Some(badge) = &entry.badge {
        image = image.map(|image| images::with_badge(image, badge));
    }
    view.setImage(image.as_deref());
}

/// A picture of this size, also when there is none.
fn picture(entry: &PickerEntry, size: f64, mtm: MainThreadMarker) -> Retained<NSImageView> {
    let view = NSImageView::new(mtm);
    load_picture(&view, entry, size);
    fix_width(&view, size);
    view.heightAnchor()
        .constraintEqualToConstant(size)
        .setActive(true);
    view
}

impl Cell {
    fn new(
        panel: &KeyPanel,
        entry: &PickerEntry,
        picker: &Picker,
        width: f64,
        mtm: MainThreadMarker,
    ) -> Cell {
        let button = EntryButton::alloc(mtm).set_ivars(());
        // SAFETY: the usual initializer of a view.
        let button: Retained<EntryButton> = unsafe { msg_send![super(button), init] };
        let button = Retained::into_super(button);
        button.setTitle(&text(""));
        // SAFETY: the panel lives as long as the program and has the method.
        unsafe {
            button.setTarget(Some(panel));
            button.setAction(Some(sel!(chooseEntry:)));
        }
        button.setIdentifier(Some(&text(entry.key.as_str())));
        button.setAccessibilityLabel(Some(&text(&entry.label)));
        let tooltip = picker.tooltip(entry).map(text);
        button.setToolTip(tooltip.as_deref());
        button.setBordered(false);
        button.setFocusRingType(NSFocusRingType::None);
        // What is on it decides its size.
        for side in [ACROSS, DOWN] {
            button.setContentHuggingPriority_forOrientation(1.0, side);
            button.setContentCompressionResistancePriority_forOrientation(1.0, side);
        }
        let keys = entry.keys();
        // Without it the tooltip is the help, and that is the name once more.
        button.setAccessibilityHelp(Some(&text(&keys.join(", "))));

        let picture = picture(entry, icon_size(picker), mtm);
        let hint = small(&keys.join("  "), mtm);
        let name = small(&entry.name, mtm);
        name.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        let mut texts = vec![(hint.clone(), true), (name.clone(), false)];
        let face = match picker.layout {
            Layout::Row => {
                let face = stack(COLUMN, 1.0, mtm);
                face.setAlignment(NSLayoutAttribute::CenterX);
                // The pointer is on the icon, and the keys are not below it.
                face.addArrangedSubview(&hint);
                face.addArrangedSubview(&picture);
                if picker.show_names {
                    name.setAlignment(NSTextAlignment::Center);
                    face.addArrangedSubview(&name);
                    name.widthAnchor()
                        .constraintLessThanOrEqualToConstant(width - 2.0)
                        .setActive(true);
                }
                face.setEdgeInsets(insets(2.0, 1.0, 3.0));
                fix_width(&face, width);
                face
            }
            Layout::List => {
                let face = stack(ROW, 8.0, mtm);
                face.addArrangedSubview(&picture);
                name.setFont(Some(&NSFont::systemFontOfSize(NSFont::systemFontSize())));
                // The name gives way, and it takes the room that is left.
                name.setContentCompressionResistancePriority_forOrientation(100.0, ACROSS);
                name.setContentHuggingPriority_forOrientation(100.0, ACROSS);
                face.addArrangedSubview(&name);
                if let Some(detail) = &entry.detail {
                    let detail = small(detail, mtm);
                    detail.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                    detail.setContentCompressionResistancePriority_forOrientation(200.0, ACROSS);
                    face.addArrangedSubview(&detail);
                    texts.push((detail, true));
                }
                hint.setAlignment(NSTextAlignment::Right);
                hint.widthAnchor()
                    .constraintGreaterThanOrEqualToConstant(24.0)
                    .setActive(true);
                face.addArrangedSubview(&hint);
                face.heightAnchor()
                    .constraintEqualToConstant(line(picker))
                    .setActive(true);
                // Room for the scroll bar, which lies over the entries.
                face.setEdgeInsets(NSEdgeInsets {
                    right: 14.0,
                    ..insets(4.0, 8.0, 4.0)
                });
                face
            }
        };
        // The button says all of it.
        picture.setAccessibilityElement(false);
        for (text, _) in &texts {
            text.setAccessibilityElement(false);
        }
        button.addSubview(&face);
        pin(&face, &button);

        let around = NSBox::new(mtm);
        around.setBoxType(NSBoxType::Custom);
        around.setTitlePosition(NSTitlePosition::NoTitle);
        around.setCornerRadius(match picker.layout {
            Layout::Row => 10.0,
            Layout::List => 6.0,
        });
        around.setBorderWidth(0.0);
        around.setContentViewMargins(NSSize::new(0.0, 0.0));
        around.setContentView(Some(&button));
        // A box does not take its size from what is in it.
        pin(&button, &around);
        let cell = Cell {
            entry: entry.clone(),
            around,
            button,
            picture,
            texts,
        };
        cell.set_menu(entry, mtm);
        cell.mark(false);
        cell
    }

    // The site in the context menu changes independently of the button.
    fn matches(&self, entry: &PickerEntry) -> bool {
        let old = &self.entry;
        old.key == entry.key
            && old.label == entry.label
            && old.name == entry.name
            && old.detail == entry.detail
            && old.digit == entry.digit
            && old.letter == entry.letter
            && old.icon == entry.icon
            && old.badge == entry.badge
    }

    fn set_menu(&self, entry: &PickerEntry, mtm: MainThreadMarker) {
        let context = if !entry.menu.is_empty()
            && let Some(delegate) = with(|state| state.delegate.clone())
        {
            let context = NSMenu::new(mtm);
            context.setAutoenablesItems(false);
            menu::fill(&context, &entry.menu, Surface::Picker, &delegate, mtm);
            Some(context)
        } else {
            None
        };
        // SAFETY: a view keeps its menu. An empty menu removes the old one.
        unsafe { self.button.setMenu(context.as_deref()) };
    }

    fn mark(&self, is_marked: bool) {
        let chosen = NSColor::alternateSelectedControlTextColor;
        let back = match is_marked {
            true => NSColor::selectedContentBackgroundColor(),
            false => NSColor::clearColor(),
        };
        self.around.setFillColor(&back);
        for (text, is_remark) in &self.texts {
            let color = match (is_marked, is_remark) {
                (true, true) => chosen().colorWithAlphaComponent(0.8),
                (true, false) => chosen(),
                (false, true) => NSColor::secondaryLabelColor(),
                (false, false) => NSColor::labelColor(),
            };
            text.setTextColor(Some(&color));
        }
        // Only a symbol takes a color.
        let color = is_marked.then(chosen);
        self.picture.setContentTintColor(color.as_deref());
    }
}

fn insets(top: f64, side: f64, bottom: f64) -> NSEdgeInsets {
    NSEdgeInsets {
        top,
        left: side,
        bottom,
        right: side,
    }
}
