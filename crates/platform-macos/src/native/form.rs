//! The rows of a window: a grid with the labels on the left and the controls
//! on the right, the way the settings of macOS apps have it.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBox, NSBoxType, NSGridCell, NSGridCellPlacement, NSGridRowAlignment, NSGridView, NSStackView,
    NSStackViewGravity, NSTextField, NSUserInterfaceItemIdentification as _, NSView,
};
use objc2_foundation::{NSArray, NSEdgeInsets, NSRange};
use viareto_ui_model::{Button, Control, Items, Key, Row, Section, TextField, Tone};

use super::controls::{self, Late, button, column, control, find, heading, label, note, row};
use super::text;

/// Every page has at least this width, so the window keeps its own when the
/// user goes from one to the other.
const WIDTH: f64 = 640.0;
const MARGIN: f64 = 24.0;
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
        Control::Choice { chosen, .. } | Control::App { chosen, .. } => *chosen = None,
        Control::Text(TextField { text, .. }) => text.clear(),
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
    for (index, section) in sections.iter().enumerate() {
        if index > 0 {
            let line = NSBox::new(mtm);
            line.setBoxType(NSBoxType::Separator);
            whole(&grid, &line, NSGridCellPlacement::Fill);
        }
        if let Some(title) = &section.title {
            whole(&grid, &heading(title, mtm), NSGridCellPlacement::Leading);
        }
        // Without a label on the left the check boxes start at the edge.
        let has_labels = section
            .rows
            .iter()
            .any(|row| !matches!(row.control, Control::Switch(_)));
        for row in &section.rows {
            add(&grid, row, has_labels, mtm);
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
    if !buttons.is_empty() {
        let bar = row(&[], 8.0, mtm);
        for description in buttons {
            bar.addView_inGravity(&button(description, mtm), NSStackViewGravity::Trailing);
        }
        content.addArrangedSubview(&bar);
        bar.widthAnchor()
            .constraintEqualToAnchor(&grid.widthAnchor())
            .setActive(true);
    }
    let page = NSView::new(mtm);
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    page.addSubview(&content);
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
            .constraintEqualToAnchor_constant(&page.bottomAnchor(), -20.0),
    ] {
        constraint.setActive(true);
    }
    if title.is_none() {
        page.widthAnchor()
            .constraintGreaterThanOrEqualToConstant(WIDTH)
            .setActive(true);
    }
    page
}

/// A line of the grid with one view across both columns.
fn whole(grid: &NSGridView, view: &NSView, placement: NSGridCellPlacement) {
    let row = grid.addRowWithViews(&NSArray::from_slice(&[view]));
    row.mergeCellsInRange(NSRange::new(0, 2));
    row.cellAtIndex(0).setXPlacement(placement);
}

fn add(grid: &NSGridView, row: &Row, has_labels: bool, mtm: MainThreadMarker) {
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
        stack.addArrangedSubview(&indented(&help, indent, mtm));
    }
    match row.control {
        Control::Items(_) | Control::Note { .. } => {
            whole(grid, &stack, NSGridCellPlacement::Leading);
        }
        // A check box has its label itself.
        Control::Switch(_) if !has_labels => {
            whole(grid, &stack, NSGridCellPlacement::Leading);
        }
        Control::Switch(_) => {
            let empty = NSGridCell::emptyContentView(mtm);
            grid.addRowWithViews(&NSArray::from_slice(&[&*empty, &stack]));
        }
        _ => {
            let name = label(&format!("{}:", row.label), mtm);
            grid.addRowWithViews(&NSArray::from_slice(&[&*name as &NSView, &stack]));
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
    }
}
