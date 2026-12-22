//! A window with a list to read: the history and the log. The tools are in
//! the toolbar, the notes above the list and the buttons below it.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility as _, NSBox, NSBoxType, NSControl, NSControlTextEditingDelegate, NSEvent,
    NSFont, NSImageScaling, NSImageView, NSLineBreakMode, NSMenu, NSMenuDelegate, NSScrollView,
    NSStackView, NSStackViewDistribution, NSStackViewGravity, NSTableCellView, NSTableColumn,
    NSTableColumnResizingOptions, NSTableRowView, NSTableView, NSTableViewColumnAutoresizingStyle,
    NSTableViewDataSource, NSTableViewDelegate, NSTextField,
    NSUserInterfaceItemIdentification as _, NSView,
};
use objc2_foundation::{
    NSEdgeInsets, NSIndexSet, NSInteger, NSMutableIndexSet, NSNotification, NSObject,
    NSObjectProtocol, NSPoint, NSSize,
};
use viareto_ui_model::{Action, Button, Cell, Change, Key, Record, Room, Row, Table, Tone};

use super::controls::{self, Late, button, column, control, find, label, note, row};
use super::list::{BACKSPACE, DELETE, ENTER, RETURN};
use super::{act, images, is_hidden, menu, text, window, with};

/// The size of a new window without its toolbar, and the smallest one.
pub const SIZE: NSSize = NSSize::new(860.0, 480.0);
pub const SMALLEST: NSSize = NSSize::new(520.0, 240.0);
const LINE: f64 = 24.0;
const ICON: f64 = 16.0;
/// The room between the edge of a cell and its text.
const EDGE: f64 = 2.0;
/// A column that takes the space that is left has at least this much.
const LEAST: f64 = 120.0;

const NOTES: &str = "notes of the list";
const BAR: &str = "buttons of the list";
const EMPTY: &str = "text of the empty list";
// The kinds of views that the table uses again.
const WORDS: &str = "words";
const PICTURE: &str = "picture and words";
const TITLE: &str = "title of a group";

define_class!(
    // SAFETY: NSTableView allows subclasses to override `keyDown:`, which
    // passes on what it does not use. `copy:` is an action that AppKit looks
    // for in the view with the focus. The class has no `Drop`.
    #[unsafe(super(NSTableView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = std::cell::OnceCell<Retained<Source>>]
    pub struct Records;

    unsafe impl NSObjectProtocol for Records {}

    impl Records {
        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            if !self.typed(event) {
                // SAFETY: the method of the superclass with the same
                // argument.
                let () = unsafe { msg_send![super(self), keyDown: event] };
            }
        }

        #[unsafe(method(copy:))]
        fn copy(&self, _: Option<&AnyObject>) {
            if let Some(source) = self.source() {
                source.with_selection(self, Change::Copied);
            }
        }
    }
);

/// A line on the screen.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Title(String),
    Record(Record),
}

impl Line {
    fn key(&self) -> Option<&Key> {
        match self {
            Line::Title(_) => None,
            Line::Record(record) => Some(&record.key),
        }
    }
}

pub struct Lines {
    key: Key,
    removes: bool,
    lines: RefCell<Vec<Line>>,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and the class has no
    // `Drop`. The methods have the signatures of their protocols.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Lines]
    pub struct Source;

    unsafe impl NSObjectProtocol for Source {}
    unsafe impl NSControlTextEditingDelegate for Source {}

    unsafe impl NSTableViewDataSource for Source {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn count(&self, _: &NSTableView) -> NSInteger {
            self.ivars().lines.borrow().len().cast_signed()
        }
    }

    unsafe impl NSTableViewDelegate for Source {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view(
            &self,
            table: &NSTableView,
            column: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> Option<Retained<NSView>> {
            self.cell(table, column, row)
        }

        #[unsafe(method(tableView:isGroupRow:))]
        fn is_group(&self, _: &NSTableView, row: NSInteger) -> bool {
            self.key(row).is_none()
        }

        #[unsafe(method_id(tableView:selectionIndexesForProposedSelection:))]
        fn may_select(&self, _: &NSTableView, proposed: &NSIndexSet) -> Retained<NSIndexSet> {
            let lines = self.ivars().lines.borrow();
            let records = lines.iter().enumerate().filter(|(row, line)| {
                line.key().is_some() && proposed.containsIndex(*row)
            });
            indexes(records.map(|(row, _)| row))
        }

        #[unsafe(method(tableView:didAddRowView:forRow:))]
        fn added(&self, _: &NSTableView, view: &NSTableRowView, row: NSInteger) {
            let lines = self.ivars().lines.borrow();
            let line = usize::try_from(row).ok().and_then(|row| lines.get(row));
            if let Some(Line::Record(record)) = line {
                view.setAccessibilityLabel(Some(&text(&record.label)));
            }
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selected(&self, notification: &NSNotification) {
            let object = notification.object();
            let table = object.as_ref().and_then(|table| table.downcast_ref::<NSTableView>());
            if let Some(table) = table {
                self.report(table, Change::Selected(self.selection(table)));
            }
        }
    }

    unsafe impl NSMenuDelegate for Source {
        /// AppKit marks the line under the pointer and asks for its menu.
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_opens(&self, menu: &NSMenu) {
            let table = self.table_of(menu);
            menu.removeAllItems();
            if let Some(table) = table {
                self.fill_menu(menu, &table, table.clickedRow());
            }
        }
    }

    impl Source {
        #[unsafe(method(openLine:))]
        fn open(&self, table: &NSTableView) {
            self.open_line(table, table.clickedRow());
        }
    }
);

fn indexes(rows: impl Iterator<Item = usize>) -> Retained<NSIndexSet> {
    let indexes = NSMutableIndexSet::new();
    rows.for_each(|row| indexes.addIndex(row));
    indexes.into_super()
}

impl Records {
    fn source(&self) -> Option<&Source> {
        self.ivars().get().map(|source| &**source)
    }

    /// Whether the key meant something for the list.
    fn typed(&self, event: &NSEvent) -> bool {
        let Some(source) = self.source() else {
            return false;
        };
        if !super::modifiers(event.modifierFlags()).is_empty() {
            return false;
        }
        match event.keyCode() {
            // Several lines have a button of their own in the window.
            RETURN | ENTER if self.numberOfSelectedRows() == 1 => {
                source.open_line(self, self.selectedRow());
                true
            }
            BACKSPACE | DELETE if source.ivars().removes => {
                source.with_selection(self, Change::Removed)
            }
            _ => false,
        }
    }
}

impl Source {
    fn key(&self, row: NSInteger) -> Option<Key> {
        let lines = self.ivars().lines.borrow();
        lines.get(usize::try_from(row).ok()?)?.key().cloned()
    }

    fn selection(&self, table: &NSTableView) -> Vec<Key> {
        let rows = table.selectedRowIndexes();
        let lines = self.ivars().lines.borrow();
        let selected = lines
            .iter()
            .enumerate()
            .filter(|(row, _)| rows.containsIndex(*row));
        selected
            .filter_map(|(_, line)| line.key().cloned())
            .collect()
    }

    fn report(&self, table: &NSTableView, change: Change) {
        if let Some(surface) = window::surface_of(table) {
            act(surface, Action::Used(self.ivars().key.clone(), change));
        }
    }

    fn open_line(&self, table: &NSTableView, row: NSInteger) {
        if let Some(key) = self.key(row) {
            self.report(table, Change::Opened(key));
        }
    }

    /// `false` when no line is selected.
    fn with_selection(&self, table: &NSTableView, change: fn(Vec<Key>) -> Change) -> bool {
        let keys = self.selection(table);
        let has_any = !keys.is_empty();
        if has_any {
            self.report(table, change(keys));
        }
        has_any
    }

    fn table_of(&self, menu: &NSMenu) -> Option<Retained<Records>> {
        let tables: Vec<_> = with(|state| {
            let windows = state.windows.iter();
            windows.filter_map(window::Window::content).collect()
        });
        tables
            .iter()
            .filter_map(|root| find(root, self.ivars().key.as_str())?.downcast().ok())
            .find(|table: &Retained<Records>| table.menu().as_deref() == Some(menu))
    }

    fn fill_menu(&self, menu: &NSMenu, table: &NSTableView, row: NSInteger) {
        let lines = self.ivars().lines.borrow();
        let line = usize::try_from(row).ok().and_then(|row| lines.get(row));
        let delegate = with(|state| state.delegate.clone());
        if let (Some(Line::Record(record)), Some(surface), Some(delegate)) =
            (line, window::surface_of(table), delegate)
        {
            menu::fill(menu, &record.menu, surface, &delegate, self.mtm());
        }
    }

    fn cell(
        &self,
        table: &NSTableView,
        column: Option<&NSTableColumn>,
        row: NSInteger,
    ) -> Option<Retained<NSView>> {
        let lines = self.ivars().lines.borrow();
        let line = lines.get(usize::try_from(row).ok()?)?;
        let (kind, cell) = match (line, column) {
            // The title goes across all columns.
            (Line::Title(_), Some(_)) => return None,
            (Line::Title(title), None) => (TITLE, &Cell::new(title)),
            (Line::Record(_), None) => return None,
            (Line::Record(record), Some(column)) => {
                let index: usize = column.identifier().to_string().parse().ok()?;
                let cell = record.cells.get(index)?;
                (if cell.icon.is_some() { PICTURE } else { WORDS }, cell)
            }
        };
        // SAFETY: no owner is passed.
        let used = unsafe { table.makeViewWithIdentifier_owner(&text(kind), None) };
        let view = used
            .and_then(|view| view.downcast::<NSTableCellView>().ok())
            .unwrap_or_else(|| new_cell(kind, self.mtm()));
        // SAFETY: both are subviews of the cell, which keeps them.
        let (words, picture) = unsafe { (view.textField(), view.imageView()) };
        if let Some(words) = words {
            words.setStringValue(&text(&cell.text));
            if kind != TITLE {
                words.setTextColor(Some(&images::color(cell.tone)));
            }
        }
        if let Some(picture) = picture {
            let icon = cell.icon.as_ref();
            picture.setImage(icon.and_then(|icon| images::image(icon, ICON)).as_deref());
        }
        Some(view.into_super())
    }
}

/// A cell without its values.
fn new_cell(kind: &str, mtm: MainThreadMarker) -> Retained<NSTableCellView> {
    let cell = NSTableCellView::new(mtm);
    cell.setIdentifier(Some(&text(kind)));
    let words = label("", mtm);
    words.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    // The pointer over a shortened text shows all of it.
    words.setAllowsExpansionToolTips(true);
    words.setTranslatesAutoresizingMaskIntoConstraints(false);
    if kind == TITLE {
        words.setFont(Some(&NSFont::boldSystemFontOfSize(
            NSFont::smallSystemFontSize(),
        )));
        words.setTextColor(Some(&images::color(Tone::Secondary)));
    }
    cell.addSubview(&words);
    let mut constraints = vec![
        words
            .centerYAnchor()
            .constraintEqualToAnchor(&cell.centerYAnchor()),
        words
            .trailingAnchor()
            .constraintLessThanOrEqualToAnchor_constant(&cell.trailingAnchor(), -EDGE),
    ];
    if kind == PICTURE {
        let picture = NSImageView::new(mtm);
        picture.setImageScaling(NSImageScaling::ScaleProportionallyDown);
        picture.setTranslatesAutoresizingMaskIntoConstraints(false);
        cell.addSubview(&picture);
        constraints.extend([
            picture
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&cell.leadingAnchor(), EDGE),
            picture
                .centerYAnchor()
                .constraintEqualToAnchor(&cell.centerYAnchor()),
            picture.widthAnchor().constraintEqualToConstant(ICON),
            words
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&picture.trailingAnchor(), 5.0),
        ]);
        // SAFETY: the picture is a subview of the cell, which keeps it.
        unsafe { cell.setImageView(Some(&picture)) };
    } else {
        constraints.push(
            words
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&cell.leadingAnchor(), EDGE),
        );
    }
    for constraint in constraints {
        constraint.setActive(true);
    }
    // SAFETY: the field is a subview of the cell, which keeps it.
    unsafe { cell.setTextField(Some(&words)) };
    cell
}

/// The content of a new window, without the lines; [`set`] brings them.
pub fn view(table: &Table, name: &str, mtm: MainThreadMarker) -> Retained<NSView> {
    let list = list(table, name, mtm);
    let scroll = NSScrollView::new(mtm);
    scroll.setDocumentView(Some(&list));
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    let empty = note("", Tone::Secondary, mtm);
    empty.setIdentifier(Some(&text(EMPTY)));
    empty.setFont(Some(&NSFont::systemFontOfSize(NSFont::systemFontSize())));
    empty.setTranslatesAutoresizingMaskIntoConstraints(false);
    scroll.addSubview(&empty);
    for constraint in [
        empty
            .centerXAnchor()
            .constraintEqualToAnchor(&scroll.centerXAnchor()),
        empty
            .centerYAnchor()
            .constraintEqualToAnchor(&scroll.centerYAnchor()),
    ] {
        constraint.setActive(true);
    }

    let whole = column(&[], 0.0, mtm);
    whole.setDistribution(NSStackViewDistribution::Fill);
    let holder = |key: &str| {
        let holder = column(&[], 0.0, mtm);
        holder.setIdentifier(Some(&text(key)));
        holder
    };
    let parts: [&NSView; 3] = [&holder(NOTES), &scroll, &holder(BAR)];
    for part in parts {
        add(&whole, part);
    }
    whole.into_super()
}

/// Adds a view that is as wide as the column.
fn add(column: &NSStackView, view: &NSView) {
    column.addArrangedSubview(view);
    view.widthAnchor()
        .constraintEqualToAnchor(&column.widthAnchor())
        .setActive(true);
}

/// Gives the columns the room that the window has.
pub fn fit_columns(list: &NSView) {
    if let Some(list) = list.downcast_ref::<Records>() {
        list.sizeToFit();
    }
}

fn list(table: &Table, name: &str, mtm: MainThreadMarker) -> Retained<Records> {
    let source = Source::alloc(mtm).set_ivars(Lines {
        key: table.key.clone(),
        removes: table.removes,
        lines: RefCell::default(),
    });
    // SAFETY: `init` is the designated initializer of NSObject.
    let source: Retained<Source> = unsafe { msg_send![super(source), init] };
    let list = Records::alloc(mtm).set_ivars(std::cell::OnceCell::new());
    // SAFETY: `init` is an initializer that NSTableView has from NSView.
    let list: Retained<Records> = unsafe { msg_send![super(list), init] };
    let is_rest = |column: &viareto_ui_model::Column| column.room == Room::Rest;
    let taken: f64 = table.columns.iter().map(|column| width(&column.room)).sum();
    let rest = table
        .columns
        .iter()
        .filter(|column| is_rest(column))
        .count();
    for (index, description) in table.columns.iter().enumerate() {
        let column = NSTableColumn::initWithIdentifier(mtm.alloc(), &text(&index.to_string()));
        column.setTitle(&text(&description.label));
        let mut resizing = NSTableColumnResizingOptions::UserResizingMask;
        if is_rest(description) {
            resizing |= NSTableColumnResizingOptions::AutoresizingMask;
            column.setMinWidth(LEAST);
            column.setWidth(((SIZE.width - taken) / rest as f64).max(LEAST));
        } else {
            column.setMinWidth(40.0);
            column.setWidth(width(&description.room));
        }
        column.setResizingMask(resizing);
        list.addTableColumn(&column);
    }
    list.setColumnAutoresizingStyle(
        NSTableViewColumnAutoresizingStyle::UniformColumnAutoresizingStyle,
    );
    list.setRowHeight(LINE);
    list.setUsesAlternatingRowBackgroundColors(true);
    list.setAllowsMultipleSelection(true);
    list.setAllowsColumnReordering(false);
    list.setIdentifier(Some(&text(table.key.as_str())));
    list.setAccessibilityLabel(Some(&text(&table.label)));
    if !is_hidden() {
        // The widths that the user has given the columns come back.
        list.setAutosaveName(Some(&text(name)));
        list.setAutosaveTableColumns(true);
    }
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    // SAFETY: the table keeps the source, which has the method, and the menu.
    unsafe {
        menu.setDelegate(Some(ProtocolObject::from_ref(&*source)));
        list.setMenu(Some(&menu));
        list.setDataSource(Some(ProtocolObject::from_ref(&*source)));
        list.setDelegate(Some(ProtocolObject::from_ref(&*source)));
        list.setTarget(Some(&source));
        list.setDoubleAction(Some(sel!(openLine:)));
    }
    let _ = list.ivars().set(source);
    list
}

/// The width of a column with the example in it. Its cell may have an icon.
fn width(room: &Room) -> f64 {
    let Room::For(example) = room else {
        return 0.0;
    };
    let mtm = MainThreadMarker::new();
    let words = mtm.map_or(100.0, |mtm| label(example, mtm).fittingSize().width);
    (words + ICON + 5.0 + 2.0 * EDGE).ceil()
}

/// The list in the content of a window.
pub fn list_in(root: &NSView, table: &Table) -> Option<Retained<NSView>> {
    find(root, table.key.as_str())
}

/// Brings the content to the state of the description.
pub fn set(
    root: &NSView,
    old: Option<&Table>,
    new: &Table,
    late: &mut Late,
    mtm: MainThreadMarker,
) {
    if let Some(notes) = holder(root, NOTES) {
        if old.map(|old| &old.notes) != Some(&new.notes) {
            fill(&notes, new.notes.iter().map(|note| above(note, mtm)));
        }
        for row in &new.notes {
            controls::set(&notes, &row.key, row.enabled, &row.control, late);
        }
    }
    if let Some(bar) = holder(root, BAR) {
        let shape = |buttons: &[Button]| -> Vec<Button> {
            let buttons = buttons.iter().cloned();
            buttons.map(|button| button.enabled(true)).collect()
        };
        if old.map(|old| shape(&old.buttons)) != Some(shape(&new.buttons)) {
            fill(
                &bar,
                (!new.buttons.is_empty()).then(|| below(&new.buttons, mtm)),
            );
        }
        for button in &new.buttons {
            let view = find(&bar, button.key.as_str());
            let view = view.as_ref().and_then(|view| view.downcast_ref());
            if let Some(view) = view {
                NSControl::setEnabled(view, button.enabled);
            }
        }
    }
    let empty = find(root, EMPTY);
    if let Some(empty) = empty
        .as_ref()
        .and_then(|view| view.downcast_ref::<NSTextField>())
    {
        empty.setStringValue(&text(&new.empty));
        empty.setHidden(!new.groups.is_empty());
    }
    let list = list_in(root, new).and_then(|view| view.downcast::<Records>().ok());
    if let Some(list) = list {
        set_lines(&list, old.is_none(), new);
    }
}

fn holder(root: &NSView, key: &str) -> Option<Retained<NSStackView>> {
    find(root, key)?.downcast().ok()
}

/// Gives a part of the window another content. An empty part takes no room.
fn fill(holder: &NSStackView, views: impl IntoIterator<Item = Retained<NSView>>) {
    for view in holder.arrangedSubviews() {
        view.removeFromSuperview();
    }
    for view in views {
        add(holder, &view);
    }
    holder.setHidden(holder.arrangedSubviews().is_empty());
}

fn separator(mtm: MainThreadMarker) -> Retained<NSBox> {
    let line = NSBox::new(mtm);
    line.setBoxType(NSBoxType::Separator);
    line
}

fn with_margin(view: &NSStackView) {
    view.setEdgeInsets(NSEdgeInsets {
        top: 10.0,
        left: 16.0,
        bottom: 10.0,
        right: 16.0,
    });
}

/// Something to say about the whole list.
fn above(row: &Row, mtm: MainThreadMarker) -> Retained<NSView> {
    let words = control(&row.key, &row.label, &row.label, &row.control, mtm);
    let content = controls::row(&[&words], 0.0, mtm);
    with_margin(&content);
    below_each_other([&content, &separator(mtm)], mtm)
}

fn below(buttons: &[Button], mtm: MainThreadMarker) -> Retained<NSView> {
    let bar = row(&[], 8.0, mtm);
    with_margin(&bar);
    for (index, description) in buttons.iter().enumerate() {
        // The one that belongs to the whole list stands apart.
        let gravity = if index == 0 && buttons.len() > 1 {
            NSStackViewGravity::Leading
        } else {
            NSStackViewGravity::Trailing
        };
        bar.addView_inGravity(&button(description, mtm), gravity);
    }
    below_each_other([&separator(mtm), &bar], mtm)
}

fn below_each_other(views: [&NSView; 2], mtm: MainThreadMarker) -> Retained<NSView> {
    let stack = column(&[], 0.0, mtm);
    for view in views {
        add(&stack, view);
    }
    stack.into_super()
}

/// What the user looks at.
struct Place {
    is_top: bool,
    is_end: bool,
    /// The first line that is visible, and where it is.
    first: Option<(Key, f64)>,
}

impl Place {
    fn of(list: &Records) -> Option<Place> {
        let clip = list.enclosingScrollView()?.contentView();
        let area = clip.bounds();
        let source = list.source()?;
        let rows = list.rowsInRect(area);
        let first = (rows.location..rows.location + rows.length).find_map(|row| {
            let row = row.cast_signed();
            let top = list.rectOfRow(row).origin.y;
            Some((
                source.key(row).filter(|_| top >= area.origin.y)?,
                top - area.origin.y,
            ))
        });
        Some(Place {
            // The header of the list is over its beginning.
            is_top: area.origin.y <= 0.5,
            is_end: area.max().y >= list.bounds().max().y - LINE / 2.0,
            first,
        })
    }

    fn restore(self, list: &Records, follows: bool) {
        let lines = list.numberOfRows();
        if follows && self.is_end {
            list.scrollRowToVisible(lines - 1);
            return;
        }
        let (Some(scroll), Some(source)) = (list.enclosingScrollView(), list.source()) else {
            return;
        };
        if self.is_top {
            return;
        }
        let row = self.first.and_then(|(key, below)| {
            let row = (0..lines).find(|row| source.key(*row).as_ref() == Some(&key))?;
            Some((row, below))
        });
        if let Some((row, below)) = row {
            let clip = scroll.contentView();
            let place = NSPoint::new(0.0, list.rectOfRow(row).origin.y - below);
            clip.scrollToPoint(place);
            scroll.reflectScrolledClipView(&clip);
        }
    }
}

fn set_lines(list: &Records, is_new: bool, table: &Table) {
    let Some(source) = list.source() else { return };
    let mut lines = Vec::new();
    for group in &table.groups {
        lines.extend(group.label.clone().map(Line::Title));
        lines.extend(group.records.iter().cloned().map(Line::Record));
    }
    if is_new || *source.ivars().lines.borrow() != lines {
        let place = Place::of(list);
        source.ivars().lines.replace(lines);
        list.reloadData();
        list.layoutSubtreeIfNeeded();
        if let Some(place) = place {
            place.restore(list, table.follows);
        }
    }
    let selected = {
        let lines = source.ivars().lines.borrow();
        let is_selected = |line: &Line| line.key().is_some_and(|key| table.selected.contains(key));
        let rows = lines.iter().enumerate();
        indexes(
            rows.filter(|(_, line)| is_selected(line))
                .map(|(row, _)| row),
        )
    };
    if !list.selectedRowIndexes().isEqualToIndexSet(&selected) {
        list.selectRowIndexes_byExtendingSelection(&selected, false);
    }
}

/// The menu of a line, for the tests.
#[cfg(feature = "probe")]
pub fn context_menu(view: &NSView, row: usize) -> Option<Retained<NSMenu>> {
    let list = view.downcast_ref::<Records>()?;
    let menu = NSMenu::new(list.mtm());
    menu.setAutoenablesItems(false);
    list.source()?.fill_menu(&menu, list, row.cast_signed());
    Some(menu)
}

/// Opens a line the way a double click does, for the tests.
#[cfg(feature = "probe")]
pub fn open(view: &NSView, row: usize) -> bool {
    let list = view.downcast_ref::<Records>();
    let source = list.and_then(|list| Some((list, list.source()?)));
    if let Some((list, source)) = source {
        source.open_line(list, row.cast_signed());
    }
    source.is_some()
}
