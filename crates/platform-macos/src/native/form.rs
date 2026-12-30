//! The rows of a window. A grid puts the names before the controls in
//! the reading direction of the application.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSBox, NSBoxType, NSGridCell, NSGridCellPlacement, NSGridRowAlignment,
    NSGridView, NSImageView, NSScreen, NSScrollView, NSStackView, NSStackViewGravity, NSTextField,
    NSUserInterfaceItemIdentification as _, NSView,
};
use objc2_foundation::{NSArray, NSEdgeInsets, NSObjectProtocol, NSPoint, NSRange, NSRect, NSSize};
use viareto_ui_model::{
    Button, Control, Items, Key, Row, Section, Symbol, TextField, TextKind, Time, Tone,
};

use super::controls::{self, Late, button, column, control, find, heading, label, note, row};
use super::{images, text};

/// Every page has at least this width, so the window keeps its own when the
/// user goes from one to the other.
const WIDTH: f64 = 640.0;
const MARGIN: f64 = 24.0;
/// What a window has above and below its rows: the title, the toolbar and the
/// buttons.
const AROUND: f64 = 170.0;
/// The most that a page of the settings shows without scrolling, so that the
/// window does not jump to the height of the screen for the longest one.
const TALLEST_PAGE: f64 = 600.0;
/// The distance between a check box and its title.
const INDENT: f64 = 20.0;

/// The rows without their values. While this stays the same, the views stay
/// as well, and with them the focus and what the user is doing.
pub fn shape(sections: &[Section]) -> Vec<Section> {
    let mut sections = sections.to_vec();
    for row in sections.iter_mut().flat_map(|section| &mut section.rows) {
        forget(row);
    }
    sections
}

/// The choices can be updated in place in the pop-up buttons of a page.
/// Leave controls inside list rows and dialogs to their own shape checks.
pub fn page_shape(sections: &[Section]) -> Vec<Section> {
    let mut sections = shape(sections);
    for row in sections.iter_mut().flat_map(|section| &mut section.rows) {
        if let Control::Choice { options, .. } = &mut row.control {
            options.clear();
        }
    }
    sections
}

/// A move or a change of selection can also reorder the destination menus
/// and enable a button below the table. No other control needs updating.
/// The page structure, including button labels, has already been checked.
pub fn update_order(root: &NSView, was: &[Section], now: &[Section], late: &mut Late) -> bool {
    let old = was.iter().flat_map(|section| &section.rows);
    let new = now.iter().flat_map(|section| &section.rows);
    let mut updates = Vec::new();
    let mut has_list = false;
    for (before, after) in old.zip(new) {
        if before == after {
            continue;
        }
        if before.enabled != after.enabled || before.problem != after.problem {
            return false;
        }
        match (&before.control, &after.control) {
            (Control::Choice { .. }, Control::Choice { .. }) => {}
            (Control::Items(a), Control::Items(b))
                if b.reorder.as_ref().is_some_and(|order| order.row_buttons)
                    && (a.items == b.items
                        || super::list::one_move(&a.items, &b.items).is_some()) =>
            {
                has_list = true
            }
            _ => return false,
        }
        updates.push(after);
    }
    if !has_list {
        return false;
    }
    for row in updates {
        controls::set(root, &row.key, row.enabled, &row.control, late);
    }
    true
}

pub fn update_menus(root: &NSView, was: &[Section], now: &[Section]) {
    for (before, after) in was.iter().zip(now) {
        for (old, new) in before.rows.iter().zip(&after.rows) {
            if let Control::Choice { options: had, .. } = &old.control
                && let Control::Choice { options, .. } = &new.control
                && had != options
            {
                controls::replace_options(root, &new.key, had, options);
            }
        }
    }
}

pub fn forget(row: &mut Row) {
    row.problem = None;
    row.enabled = true;
    row.words.clear();
    let disabled = |buttons: &mut Vec<Button>| {
        for button in buttons {
            button.enabled = false;
        }
    };
    match &mut row.control {
        Control::Switch(on) => *on = false,
        Control::Choice { chosen, .. } => *chosen = None,
        Control::Text(TextField { text, .. }) => text.clear(),
        Control::Time(time) => *time = Time::default(),
        Control::Value { text, tone, .. } => {
            text.clear();
            *tone = Tone::Plain;
        }
        Control::Shortcut(recorder) => recorder.shortcut = None,
        Control::Buttons(buttons) | Control::Note { buttons, .. } => disabled(buttons),
        Control::Items(Items {
            items,
            selected,
            buttons,
            ..
        }) => {
            items.clear();
            selected.clear();
            disabled(buttons);
        }
    }
}

/// The view for the rows, without their values.
pub fn view(
    title: Option<&str>,
    sections: &[Section],
    buttons: &[Button],
    mtm: MainThreadMarker,
) -> Retained<NSView> {
    let grid = NSGridView::gridViewWithNumberOfColumns_rows(2, 0, mtm);
    grid.setRowSpacing(10.0);
    grid.setColumnSpacing(8.0);
    grid.setRowAlignment(NSGridRowAlignment::FirstBaseline);
    grid.columnAtIndex(0)
        .setXPlacement(NSGridCellPlacement::Trailing);
    fit_names(&grid, sections, mtm);
    for (index, section) in sections.iter().enumerate() {
        if index > 0 {
            let line = NSBox::new(mtm);
            line.setBoxType(NSBoxType::Separator);
            whole(&grid, &line, NSGridCellPlacement::Fill);
        }
        if let Some(title) = &section.title {
            whole(&grid, &heading(title, mtm), NSGridCellPlacement::Leading);
        }
        for at in 0..section.rows.len() {
            add(&grid, section, at, mtm);
        }
        if let Some(explanation) = &section.note {
            let explanation = note(explanation, Tone::Secondary, mtm);
            explanation.setPreferredMaxLayoutWidth(super::list::WIDTH);
            whole(&grid, &explanation, NSGridCellPlacement::Leading);
        }
    }
    let content = column(&[], 16.0, mtm);
    if let Some(title) = title {
        content.addArrangedSubview(&heading(title, mtm));
    }
    content.addArrangedSubview(&grid);
    let page = NSView::new(mtm);
    // The buttons do not scroll, and they have room above them at any time.
    let (below, tallest) = if buttons.is_empty() {
        (20.0, TALLEST_PAGE)
    } else {
        (4.0, f64::INFINITY)
    };
    let rows = scrolling(&content, below, tallest, mtm);
    page.addSubview(&rows);
    for constraint in [
        rows.leadingAnchor()
            .constraintEqualToAnchor(&page.leadingAnchor()),
        rows.trailingAnchor()
            .constraintEqualToAnchor(&page.trailingAnchor()),
        rows.topAnchor().constraintEqualToAnchor(&page.topAnchor()),
    ] {
        constraint.setActive(true);
    }
    if buttons.is_empty() {
        rows.bottomAnchor()
            .constraintEqualToAnchor(&page.bottomAnchor())
            .setActive(true);
    } else {
        let bar = row(&[], 8.0, mtm);
        for description in buttons {
            bar.addView_inGravity(&button(description, mtm), NSStackViewGravity::Trailing);
        }
        bar.setTranslatesAutoresizingMaskIntoConstraints(false);
        page.addSubview(&bar);
        for constraint in [
            bar.widthAnchor()
                .constraintEqualToAnchor(&grid.widthAnchor()),
            bar.centerXAnchor()
                .constraintEqualToAnchor(&page.centerXAnchor()),
            bar.topAnchor()
                .constraintEqualToAnchor_constant(&rows.bottomAnchor(), 12.0),
            bar.bottomAnchor()
                .constraintEqualToAnchor_constant(&page.bottomAnchor(), -20.0),
        ] {
            constraint.setActive(true);
        }
    }
    if title.is_none() {
        page.widthAnchor()
            .constraintGreaterThanOrEqualToConstant(WIDTH)
            .setActive(true);
    }
    page
}

/// A list or a text across both columns can be wider than the two of them.
/// Without a width of its own the first column then takes any part of that, and
/// not the same one each time.
fn fit_names(grid: &NSGridView, sections: &[Section], mtm: MainThreadMarker) {
    let labels = sections.iter().filter(|section| has_labels(section));
    let widest = labels
        .flat_map(|section| &section.rows)
        .filter(|row| has_label(&row.control))
        .map(|row| name_of(row, mtm).fittingSize().width)
        .fold(0.0, f64::max);
    if widest > 0.0 {
        grid.columnAtIndex(0).setWidth(widest.ceil());
    }
}

/// Adds the rows that are new at the end of a page, and says whether that is
/// all that differs. The controls that are there stay: VoiceOver reads a new
/// one with the focus again, and on macOS 15 says nothing else then.
pub fn grow(root: &NSView, old: &[Section], new: &[Section], mtm: MainThreadMarker) -> bool {
    let (old, new) = (shape(old), shape(new));
    let (Some((short, above)), Some((long, same))) = (old.split_last(), new.split_last()) else {
        return false;
    };
    let count = short.rows.len();
    if above != same || long.note.is_some() || long.rows.len() <= count {
        return false;
    }
    let mut start = long.clone();
    start.rows.truncate(count);
    if start != *short || has_labels(short) != has_labels(long) {
        return false;
    }
    let Some(grid) = grid_of(root) else {
        return false;
    };
    for at in count..long.rows.len() {
        add(&grid, long, at, mtm);
    }
    fit_names(&grid, &new, mtm);
    true
}

fn grid_of(root: &NSView) -> Option<Retained<NSGridView>> {
    let page = rows_of(root)?.documentView()?;
    let content = page.subviews().firstObject()?;
    let parts = content.subviews();
    parts
        .iter()
        .find_map(|view| view.downcast::<NSGridView>().ok())
}

define_class!(
    // SAFETY: NSView allows subclasses to override this method. The class has
    // no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    struct FromTheTop;

    unsafe impl NSObjectProtocol for FromTheTop {}

    impl FromTheTop {
        /// A page starts at its top, also when it is longer than the window.
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

fn page(mtm: MainThreadMarker) -> Retained<FromTheTop> {
    let page = FromTheTop::alloc(mtm).set_ivars(());
    // SAFETY: `init` is an initializer that the class has from NSView.
    let page: Retained<FromTheTop> = unsafe { msg_send![super(page), init] };
    page.setTranslatesAutoresizingMaskIntoConstraints(false);
    page
}

/// A list that starts at its top and scrolls when it is longer than its room.
/// It is as wide as that room.
pub fn from_the_top(list: &NSView, mtm: MainThreadMarker) -> Retained<NSScrollView> {
    let page = page(mtm);
    page.addSubview(list);
    super::picker::pin(list, &page);
    let scroll = NSScrollView::new(mtm);
    scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
    scroll.setDrawsBackground(false);
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    scroll.setDocumentView(Some(&page));
    let room = scroll.contentView();
    for constraint in [
        page.topAnchor().constraintEqualToAnchor(&room.topAnchor()),
        page.leadingAnchor()
            .constraintEqualToAnchor(&room.leadingAnchor()),
        page.widthAnchor()
            .constraintEqualToAnchor(&room.widthAnchor()),
    ] {
        constraint.setActive(true);
    }
    scroll
}

/// The rows with a margin. They scroll when the screen has no room for all of
/// them, so that the buttons below stay on it.
fn scrolling(
    content: &NSView,
    below: f64,
    tallest: f64,
    mtm: MainThreadMarker,
) -> Retained<NSScrollView> {
    let page = page(mtm);
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    page.addSubview(content);
    let scroll = NSScrollView::new(mtm);
    scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
    scroll.setDrawsBackground(false);
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    scroll.setDocumentView(Some(&page));
    let room = NSScreen::mainScreen(mtm)
        .map_or(700.0, |screen| screen.visibleFrame().size.height - AROUND);
    let whole = scroll
        .heightAnchor()
        .constraintEqualToAnchor(&page.heightAnchor());
    // Below everything that keeps a control from being squeezed.
    whole.setPriority(200.0);
    for constraint in [
        content
            .centerXAnchor()
            .constraintEqualToAnchor(&page.centerXAnchor()),
        content
            .leadingAnchor()
            .constraintGreaterThanOrEqualToAnchor_constant(&page.leadingAnchor(), MARGIN),
        content
            .topAnchor()
            .constraintEqualToAnchor_constant(&page.topAnchor(), 20.0),
        content
            .bottomAnchor()
            .constraintEqualToAnchor_constant(&page.bottomAnchor(), -below),
        page.widthAnchor()
            .constraintEqualToAnchor(&scroll.widthAnchor()),
        scroll
            .heightAnchor()
            .constraintLessThanOrEqualToConstant(room.min(tallest).max(300.0)),
        whole,
    ] {
        constraint.setActive(true);
    }
    scroll
}

/// How far the rows of a page are scrolled.
pub fn scrolled(root: &NSView) -> Option<NSPoint> {
    rows_of(root).map(|rows| rows.contentView().bounds().origin)
}

pub fn scroll_to(root: &NSView, place: NSPoint) {
    if let Some(page) = rows_of(root).and_then(|rows| rows.documentView()) {
        page.scrollPoint(place);
    }
}

/// The most height for the rows of a page, for the tests.
#[cfg(feature = "probe")]
pub fn squeeze(root: &NSView, height: f64) {
    if let Some(rows) = rows_of(root) {
        rows.heightAnchor()
            .constraintLessThanOrEqualToConstant(height)
            .setActive(true);
    }
}

/// Scrolls as little as it takes to have the rows in view. The first ones count
/// when there is no room for all of them.
pub fn show(root: &NSView, rows: &[Key]) {
    let Some(scroll) = rows_of(root) else { return };
    let edges = rows
        .iter()
        .filter_map(|row| edges_of(&scroll, row.as_str()));
    let Some((top, bottom)) = edges.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else {
        return;
    };
    let room = scroll.documentVisibleRect().size;
    let (top, bottom) = (top - 10.0, bottom + 10.0);
    if let Some(page) = scroll.documentView() {
        page.scrollRectToVisible(NSRect::new(
            NSPoint::new(0.0, top),
            NSSize::new(room.width, (bottom - top).min(room.height)),
        ));
    }
}

/// Whether a control is in the visible part of the page, for the tests.
#[cfg(feature = "probe")]
pub fn is_in_view(root: &NSView, key: &str) -> bool {
    rows_of(root).is_some_and(|scroll| {
        let seen = scroll.documentVisibleRect();
        edges_of(&scroll, key).is_some_and(|(top, bottom)| {
            top >= seen.origin.y && bottom <= seen.origin.y + seen.size.height
        })
    })
}

/// Where a control begins and ends on its page.
fn edges_of(scroll: &NSScrollView, key: &str) -> Option<(f64, f64)> {
    let page = scroll.documentView()?;
    let view = find(&page, key)?;
    let area = view.convertRect_toView(view.bounds(), Some(&page));
    Some((area.origin.y, area.origin.y + area.size.height))
}

fn rows_of(root: &NSView) -> Option<Retained<NSScrollView>> {
    let views = root.subviews();
    views
        .iter()
        .find_map(|view| view.downcast::<NSScrollView>().ok())
}

/// A line of the grid with one view across both columns.
fn whole(grid: &NSGridView, view: &NSView, placement: NSGridCellPlacement) {
    let row = grid.addRowWithViews(&NSArray::from_slice(&[view]));
    row.mergeCellsInRange(NSRange::new(0, 2));
    row.cellAtIndex(0).setXPlacement(placement);
}

/// Without a label on the left the check boxes start at the edge, and so do
/// the buttons that belong to them.
fn has_labels(section: &Section) -> bool {
    let any = |is: fn(&Control) -> bool| section.rows.iter().any(|row| is(&row.control));
    any(|control| !matches!(control, Control::Switch(_) | Control::Buttons(_)))
        || !any(|control| matches!(control, Control::Switch(_)))
}

/// Whether the label of a row stands in the first column.
const fn has_label(control: &Control) -> bool {
    !matches!(
        control,
        Control::Switch(_) | Control::Items(_) | Control::Note { .. }
    )
}

fn name_of(row: &Row, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let end = if row.is_verbatim { "" } else { ":" };
    label(&format!("{}{end}", row.label), mtm)
}

fn add(grid: &NSGridView, section: &Section, at: usize, mtm: MainThreadMarker) {
    let row = &section.rows[at];
    if section.has_label_above(at) {
        whole(grid, &name_of(row, mtm), NSGridCellPlacement::Leading);
    }
    let view = control(&row.key, &row.label, &row.label, &row.control, mtm);
    let stack = column(&[&view], 4.0, mtm);
    let indent = if matches!(row.control, Control::Switch(_)) {
        INDENT
    } else {
        0.0
    };
    stack.addArrangedSubview(&indented(&problem(&row.key, mtm), indent, mtm));
    if let Some(help) = &row.help {
        let help = note(help, Tone::Secondary, mtm);
        let lock = images::symbol(Symbol::Managed).filter(|_| row.is_managed);
        match lock {
            Some(lock) => {
                // The words beside it say the same.
                let lock = NSImageView::imageViewWithImage(&lock, mtm);
                lock.setContentTintColor(Some(&images::color(Tone::Secondary)));
                lock.setAccessibilityElement(false);
                let both = controls::row(&[&*lock as &NSView, &help], 4.0, mtm);
                stack.addArrangedSubview(&indented(&both, indent, mtm));
            }
            None => stack.addArrangedSubview(&indented(&help, indent, mtm)),
        }
    }
    match row.control {
        Control::Items(_) | Control::Note { .. } => {
            whole(grid, &stack, NSGridCellPlacement::Leading);
        }
        // A check box has its label itself, and the buttons say what they do.
        Control::Switch(_) | Control::Buttons(_) if !has_labels(section) => {
            whole(grid, &stack, NSGridCellPlacement::Leading);
        }
        Control::Switch(_) => {
            let empty = NSGridCell::emptyContentView(mtm);
            grid.addRowWithViews(&NSArray::from_slice(&[&*empty, &stack]));
        }
        _ => {
            let name = name_of(row, mtm);
            let line = grid.addRowWithViews(&NSArray::from_slice(&[&*name as &NSView, &stack]));
            if let Control::Text(TextField {
                kind: TextKind::Lines(_) | TextKind::Code(_),
                ..
            }) = row.control
            {
                // Such a field has no baseline. The label stands at the top.
                line.setRowAlignment(NSGridRowAlignment::None);
                line.setYPlacement(NSGridCellPlacement::Top);
            }
        }
    }
}

fn indented(view: &NSView, indent: f64, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let holder = row(&[view], 0.0, mtm);
    holder.setEdgeInsets(NSEdgeInsets {
        top: 0.0,
        left: indent,
        bottom: 0.0,
        right: 0.0,
    });
    // An empty problem takes no room.
    holder.setHidden(view.isHidden());
    holder
}

fn problem_key(key: &Key) -> String {
    format!("problem:{key}")
}

/// The place for what is wrong with a value. It is there from the beginning,
/// so that a problem that comes and goes does not take the focus.
pub fn problem(key: &Key, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let field = note("", Tone::Error, mtm);
    field.setIdentifier(Some(&text(&problem_key(key))));
    field.setHidden(true);
    field
}

pub fn set_problem(root: &NSView, key: &Key, problem: Option<&str>) {
    let Some(view) = find(root, &problem_key(key)) else {
        return;
    };
    if let Some(field) = view.downcast_ref::<NSTextField>() {
        field.setStringValue(&text(problem.unwrap_or_default()));
    }
    view.setHidden(problem.is_none());
    // SAFETY: the superview is used at once, while the view is in it.
    let holder = unsafe { view.superview() };
    if let Some(holder) = holder.filter(|holder| {
        holder
            .downcast_ref::<NSStackView>()
            .is_some_and(|stack| stack.arrangedSubviews().count() == 1)
    }) {
        holder.setHidden(problem.is_none());
    }
}

/// Brings the controls to the state of the description.
pub fn set(root: &NSView, sections: &[Section], late: &mut Late) {
    for row in sections.iter().flat_map(|section| &section.rows) {
        controls::set(root, &row.key, row.enabled, &row.control, late);
        set_problem(root, &row.key, row.problem.as_deref());
        describe(root, row);
    }
}

/// Gives a screen reader the text below the control. A row of buttons has it
/// at the first one, and so has a note, which cannot have the keyboard.
fn describe(root: &NSView, row: &Row) {
    let key = match &row.control {
        Control::Buttons(buttons) | Control::Note { buttons, .. } => {
            buttons.first().map(|button| &button.key)
        }
        _ => Some(&row.key),
    };
    if let Some(view) = key.and_then(|key| find(root, key.as_str())) {
        let note = row.note().map(|note| format!("{}: {note}", row.label));
        let words = note.as_deref().or(row.problem.as_deref());
        let words = words.or(row.help.as_deref());
        view.setAccessibilityHelp(words.map(text).as_deref());
    }
}
