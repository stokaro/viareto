//! A list that the user edits: a table with a view per line. The order
//! changes by drag, with the arrow buttons, from the keyboard and from the context menu.

use std::cell::{Cell, OnceCell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility as _, NSAnimationContext, NSBorderType, NSButton, NSCellImagePosition,
    NSControlSize, NSControlTextEditingDelegate, NSDragOperation, NSDraggingInfo, NSEvent, NSImage,
    NSImageView, NSLayoutConstraintOrientation, NSLayoutPriorityDefaultHigh,
    NSLayoutPriorityDefaultLow, NSLayoutPriorityRequired, NSLineBreakMode, NSMenu, NSMenuItem,
    NSPasteboard, NSPasteboardItem, NSPasteboardWriting, NSResponder, NSScrollView, NSStackView,
    NSStackViewGravity, NSTableColumn, NSTableView, NSTableViewDataSource, NSTableViewDelegate,
    NSTableViewDropOperation, NSTextField, NSUserInterfaceItemIdentification as _, NSView,
};
use objc2_foundation::{
    NSArray, NSInteger, NSMutableIndexSet, NSNotification, NSObject, NSObjectProtocol, NSSize,
};
use viareto_ui_model::{Action, Change, Control, Item, Items, Key, Modifier, Reorder, Tone};

use super::controls::{self, Late, button, column, control, find, fix_width, label, note, row};
use super::{act, form, images, menu, modifiers, text, window, with};

pub const WIDTH: f64 = 540.0;
/// The most that a field in a line takes.
const FIELD: f64 = 236.0;
/// The lines that are visible without scrolling, at most.
const LINES: usize = 7;
/// The height of a line with small controls, and the room between two.
const LINE: f64 = 26.0;
const GAP: f64 = 6.0;
const ICON: f64 = 22.0;
/// The type of a line on the pasteboard, so that nothing else can be dropped
/// here and a line nowhere else.
const LIFTED: &str = "com.stokaro.viareto.line";
const HEIGHT: &str = "height of the list";

// The places of the keys, the same on every keyboard.
pub const RETURN: u16 = 36;
const SPACE: u16 = 49;
pub const BACKSPACE: u16 = 51;
pub const ENTER: u16 = 76;
pub const DELETE: u16 = 117;
const DOWN: u16 = 125;
const UP: u16 = 126;

define_class!(
    // SAFETY: NSTableView allows subclasses to override these methods, and
    // `keyDown:` passes on what it does not use. The class has no `Drop`.
    #[unsafe(super(NSTableView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = OnceCell<Retained<Source>>]
    pub struct List;

    unsafe impl NSObjectProtocol for List {}

    impl List {
        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let held = modifiers(event.modifierFlags());
            if !self.typed(event.keyCode(), &held) {
                // SAFETY: the method of the superclass with the same
                // argument.
                let () = unsafe { msg_send![super(self), keyDown: event] };
            }
        }

        #[unsafe(method_id(menuForEvent:))]
        fn menu_for_event(&self, event: &NSEvent) -> Option<Retained<NSMenu>> {
            self.menu_at(event)
        }

        /// A text field in a line takes the focus with the first click. A
        /// table wants the line to be selected before that otherwise.
        #[unsafe(method(validateProposedFirstResponder:forEvent:))]
        fn accepts(&self, responder: &NSResponder, event: Option<&NSEvent>) -> bool {
            let is_field = responder
                .downcast_ref::<NSTextField>()
                .is_some_and(|field| field.isEditable());
            // SAFETY: the method of the superclass with the same arguments.
            is_field || responder.downcast_ref::<NSButton>().is_some_and(|button| {
                button.action() == Some(sel!(moveUpOne:)) || button.action() == Some(sel!(moveDownOne:))
            }) || unsafe {
                msg_send![super(self), validateProposedFirstResponder: responder, forEvent: event]
            }
        }
    }
);

pub struct Lines {
    key: Key,
    items: RefCell<Items>,
    enabled: Cell<bool>,
    /// A drag sequence asks for a new insertion point at every mouse move.
    drag: Cell<Option<(NSInteger, usize)>>,
    arrows: OnceCell<[Retained<NSButton>; 2]>,
    remove: OnceCell<Retained<NSButton>>,
    /// The text while the list is empty.
    empty: OnceCell<Retained<NSTextField>>,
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
            self.ivars().items.borrow().items.len().cast_signed()
        }

        #[unsafe(method_id(tableView:pasteboardWriterForRow:))]
        fn lift(
            &self,
            _: &NSTableView,
            row: NSInteger,
        ) -> Option<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
            self.lifted(row).map(ProtocolObject::from_retained)
        }

        #[unsafe(method(tableView:validateDrop:proposedRow:proposedDropOperation:))]
        fn hover(
            &self,
            table: &NSTableView,
            info: &ProtocolObject<dyn NSDraggingInfo>,
            row: NSInteger,
            operation: NSTableViewDropOperation,
        ) -> NSDragOperation {
            let sequence = info.draggingSequenceNumber();
            let from = self.drag_source(sequence, || info.draggingPasteboard());
            let Some(slot) = from.and_then(|from| self.insertion(from, row, operation)) else {
                return NSDragOperation::None;
            };
            if operation == NSTableViewDropOperation::On {
                table.setDropRow_dropOperation(slot, NSTableViewDropOperation::Above);
            }
            NSDragOperation::Move
        }

        #[unsafe(method(tableView:acceptDrop:row:dropOperation:))]
        fn accept(
            &self,
            table: &NSTableView,
            info: &ProtocolObject<dyn NSDraggingInfo>,
            row: NSInteger,
            operation: NSTableViewDropOperation,
        ) -> bool {
            self.dropped(table, &info.draggingPasteboard(), row, operation)
        }
    }

    unsafe impl NSTableViewDelegate for Source {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view(
            &self,
            _: &NSTableView,
            _: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> Option<Retained<NSView>> {
            self.line(row)
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selected(&self, notification: &NSNotification) {
            let object = notification.object();
            let Some(table) = object.as_ref().and_then(|table| table.downcast_ref::<NSTableView>())
            else {
                return;
            };
            let keys = self.selection(table);
            self.enable_buttons(table);
            self.report(table, Change::Selected(keys));
        }
    }

    impl Source {
        #[unsafe(method(openLine:))]
        fn open(&self, table: &NSTableView) {
            if let Some(item) = usize::try_from(table.clickedRow()).ok().and_then(|row| self.key(row)) {
                self.report(table, Change::Opened(item));
            }
        }

        #[unsafe(method(moveUpOne:))]
        fn move_up_one(&self, sender: &NSButton) {
            self.moved_by(sender, Step::Up);
        }

        #[unsafe(method(moveDownOne:))]
        fn move_down_one(&self, sender: &NSButton) {
            self.moved_by(sender, Step::Down);
        }

        #[unsafe(method(removeLines:))]
        fn remove(&self, sender: &AnyObject) {
            let Some(view) = sender.downcast_ref::<NSView>() else { return };
            if let Some(table) = self.table(view) {
                self.remove_selected(&table);
            }
        }

        #[unsafe(method(useEntry:))]
        fn use_entry(&self, entry: &NSMenuItem) {
            let table = entry.representedObject().and_then(|table| table.downcast::<List>().ok());
            let (Some(table), Ok(tag)) = (table, usize::try_from(entry.tag())) else {
                return;
            };
            if let Some(step) = STEPS.get(tag % STEPS.len()) {
                self.step(&table, tag / STEPS.len(), *step);
            }
        }
    }
);

/// What an entry of the context menu does to its line.
#[derive(Clone, Copy)]
enum Step {
    Up,
    Down,
    Remove,
}

const STEPS: [Step; 3] = [Step::Up, Step::Down, Step::Remove];

impl List {
    fn source(&self) -> Option<&Source> {
        self.ivars().get().map(|source| &**source)
    }

    fn menu_at(&self, event: &NSEvent) -> Option<Retained<NSMenu>> {
        let point = self.convertPoint_fromView(event.locationInWindow(), None);
        let row = usize::try_from(self.rowAtPoint(point)).ok()?;
        self.source()?.context_menu(self, row)
    }

    /// Whether the key meant something for the list.
    fn typed(&self, code: u16, held: &[Modifier]) -> bool {
        let Some(source) = self.source().filter(|source| source.ivars().enabled.get()) else {
            return false;
        };
        let Ok(row) = usize::try_from(self.selectedRow()) else {
            return false;
        };
        match (code, held) {
            (UP, [Modifier::Alt]) => source.step(self, row, Step::Up),
            (DOWN, [Modifier::Alt]) => source.step(self, row, Step::Down),
            (BACKSPACE | DELETE, []) => source.remove_selected(self),
            (RETURN | ENTER, []) => {
                if let Some(item) = source.key(row) {
                    source.report(self, Change::Opened(item));
                }
                true
            }
            (SPACE, []) => source.toggle(self, row),
            _ => false,
        }
    }
}

impl Source {
    fn key(&self, row: usize) -> Option<Key> {
        let items = self.ivars().items.borrow();
        items.items.get(row).map(|item| item.key.clone())
    }

    fn selection(&self, table: &NSTableView) -> Vec<Key> {
        let rows = table.selectedRowIndexes();
        let items = self.ivars().items.borrow();
        items
            .items
            .iter()
            .enumerate()
            .filter(|(row, _)| rows.containsIndex(*row))
            .map(|(_, item)| item.key.clone())
            .collect()
    }

    fn report(&self, view: &NSView, change: Change) {
        if let Some(surface) = window::surface_of(view) {
            act(surface, Action::Used(self.ivars().key.clone(), change));
        }
    }

    fn table(&self, beside: &NSView) -> Option<Retained<List>> {
        let root = beside.window()?.contentView()?;
        find(&root, self.ivars().key.as_str())?.downcast().ok()
    }

    /// One target for the arrows of a row and the ones below other lists.
    /// A row can move several times without getting a new pair of buttons.
    fn moved_by(&self, sender: &NSButton, step: Step) {
        if !sender.isEnabled() || !self.ivars().enabled.get() {
            return;
        }
        let Some(table) = self.table(sender) else {
            return;
        };
        let row = if self.ivars().arrows.get().is_some() {
            if table.numberOfSelectedRows() != 1 {
                return;
            }
            table.selectedRow()
        } else {
            table.rowForView(sender)
        };
        if let Ok(row) = usize::try_from(row) {
            self.step(&table, row, step);
        }
    }

    fn arrows(&self, order: &Reorder, key: &Key, name: Option<&str>) -> [Retained<NSButton>; 2] {
        let arrow = |direction: &str, title: &str, selector| {
            let label = text(title);
            // SAFETY: the table retains the source. Both selectors take the
            // NSButton that sent the action.
            let button = unsafe {
                NSButton::buttonWithTitle_target_action(
                    &label,
                    Some(self),
                    Some(selector),
                    self.mtm(),
                )
            };
            let symbol = text(&format!("chevron.{direction}"));
            if let Some(image) =
                NSImage::imageWithSystemSymbolName_accessibilityDescription(&symbol, Some(&label))
            {
                button.setImage(Some(&image));
                button.setImagePosition(NSCellImagePosition::ImageOnly);
            }
            button.setToolTip(Some(&label));
            if let Some(name) = name {
                button.setControlSize(NSControlSize::Small);
                fix_width(&button, 28.0);
                button.setAccessibilityLabel(Some(&text(&format!("{title}, {name}"))));
            } else {
                button.setAccessibilityLabel(Some(&label));
            }
            button.setIdentifier(Some(&text(&format!("move-{direction}:{key}"))));
            button.setEnabled(false);
            button
        };
        [
            arrow("up", &order.up, sel!(moveUpOne:)),
            arrow("down", &order.down, sel!(moveDownOne:)),
        ]
    }

    fn enable_buttons(&self, table: &NSTableView) {
        let lines = self.ivars();
        let enabled = lines.enabled.get();
        let count = table.numberOfSelectedRows();
        if let Some(button) = lines.remove.get() {
            button.setEnabled(enabled && count > 0);
        }
        if let Some([up, down]) = lines.arrows.get() {
            let row = table.selectedRow();
            let can_move = enabled && count == 1 && row >= 0;
            up.setEnabled(can_move && row > 0);
            down.setEnabled(can_move && row + 1 < table.numberOfRows());
        }
    }

    fn remove_selected(&self, table: &NSTableView) -> bool {
        let keys = self.selection(table);
        if self.ivars().items.borrow().remove.is_none() || keys.is_empty() {
            return false;
        }
        self.report(table, Change::Removed(keys));
        true
    }

    fn step(&self, table: &NSTableView, row: usize, step: Step) -> bool {
        let Some(item) = self.key(row) else {
            return false;
        };
        if matches!(step, Step::Remove) {
            self.report(table, Change::Removed(vec![item]));
            return true;
        }
        if self.ivars().items.borrow().reorder.is_none() {
            return false;
        }
        let before = match step {
            Step::Up if row > 0 => self.key(row - 1),
            // Before the one after the next, or at the end.
            Step::Down if self.key(row + 1).is_some() => self.key(row + 2),
            // Already there. The key is used up all the same.
            _ => return true,
        };
        self.report(table, Change::Moved { item, before });
        true
    }

    /// Presses the check box of a line.
    fn toggle(&self, table: &NSTableView, row: usize) -> bool {
        let key = {
            let items = self.ivars().items.borrow();
            items.items.get(row).and_then(|item| {
                item.rows
                    .iter()
                    .find(|row| matches!(row.control, Control::Switch(_)))
                    .map(|row| row.key.clone())
            })
        };
        let view = key.and_then(|key| find(table, key.as_str()));
        let Some(button) = view
            .as_ref()
            .and_then(|view| view.downcast_ref::<NSButton>())
        else {
            return false;
        };
        // SAFETY: no sender is passed.
        unsafe { button.performClick(None) };
        true
    }

    fn line(&self, row: NSInteger) -> Option<Retained<NSView>> {
        let items = self.ivars().items.borrow();
        let index = usize::try_from(row).ok()?;
        let item = items.items.get(index)?;
        let view = line(item, self.mtm());
        let enabled = self.ivars().enabled.get();
        if let Some(order) = items.reorder.as_ref().filter(|order| order.row_buttons) {
            let [up, down] = self.arrows(order, &item.key, Some(&item.label));
            up.setEnabled(enabled && index > 0);
            down.setEnabled(enabled && index + 1 < items.items.len());
            let pair = controls::row(&[&up, &down], 4.0, self.mtm());
            // A second line of text can leave extra width in the trailing
            // group. Keep that space between the name and the controls.
            pair.setHuggingPriority_forOrientation(
                NSLayoutPriorityRequired,
                NSLayoutConstraintOrientation::Horizontal,
            );
            // Keep the overlay scroller clear of the last hit target.
            pair.setEdgeInsets(objc2_foundation::NSEdgeInsets {
                top: 0.0,
                left: 0.0,
                bottom: 0.0,
                right: 8.0,
            });
            view.addView_inGravity(&pair, NSStackViewGravity::Trailing);
        }
        // A new view has nothing that the user typed.
        set_line(&view, item, enabled, &mut Late::new());
        Some(view.into_super())
    }

    fn lifted(&self, row: NSInteger) -> Option<Retained<NSPasteboardItem>> {
        let row = usize::try_from(row).ok()?;
        let lines = self.ivars();
        if lines.items.borrow().reorder.is_none() || !lines.enabled.get() {
            return None;
        }
        self.key(row)?;
        let item = NSPasteboardItem::new();
        let line = format!("{row} {}", lines.key);
        item.setString_forType(&text(&line), &text(LIFTED))
            .then_some(item)
    }

    /// Read the pasteboard once while hovering and validate it again on drop.
    fn drag_source(
        &self,
        sequence: NSInteger,
        board: impl FnOnce() -> Retained<NSPasteboard>,
    ) -> Option<usize> {
        let drag = &self.ivars().drag;
        if let Some((seen, from)) = drag.get()
            && seen == sequence
        {
            return Some(from);
        }
        let from = self.read_source(&board())?;
        drag.set(Some((sequence, from)));
        Some(from)
    }

    fn read_source(&self, board: &NSPasteboard) -> Option<usize> {
        let line = board.stringForType(&text(LIFTED))?.to_string();
        let (from, list) = line.split_once(' ')?;
        if list != self.ivars().key.as_str() {
            return None;
        }
        from.parse().ok()
    }

    /// A drop between rows already gives an insertion point. On a row,
    /// take its place. Moving down needs the gap after it because removing
    /// the dragged row shifts the destination up by one.
    fn insertion(
        &self,
        from: usize,
        row: NSInteger,
        operation: NSTableViewDropOperation,
    ) -> Option<NSInteger> {
        let lines = self.ivars();
        let items = lines.items.borrow();
        if !lines.enabled.get() || items.reorder.is_none() || from >= items.items.len() {
            return None;
        }
        if operation == NSTableViewDropOperation::On && row > from.cast_signed() {
            row.checked_add(1)
        } else {
            Some(row)
        }
    }

    fn dropped(
        &self,
        table: &NSTableView,
        board: &NSPasteboard,
        row: NSInteger,
        operation: NSTableViewDropOperation,
    ) -> bool {
        self.ivars().drag.set(None);
        let Some(from) = self.read_source(board) else {
            return false;
        };
        let Some(slot) = self.insertion(from, row, operation) else {
            return false;
        };
        let Some(item) = self.key(from) else {
            return false;
        };
        let before = usize::try_from(slot).ok().and_then(|row| self.key(row));
        self.report(table, Change::Moved { item, before });
        true
    }

    fn context_menu(&self, table: &List, row: usize) -> Option<Retained<NSMenu>> {
        let mtm = self.mtm();
        let lines = self.ivars();
        let items = lines.items.borrow();
        let item = items.items.get(row).filter(|_| lines.enabled.get())?;
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        let surface = window::surface_of(table)?;
        let delegate = with(|state| state.delegate.clone())?;
        menu::fill(&menu, &item.menu, surface, &delegate, mtm);
        let last = items.items.len() - 1;
        let mut own: Vec<(&str, Step, bool)> = Vec::new();
        if let Some(reorder) = &items.reorder {
            own.push((&reorder.up, Step::Up, row > 0));
            own.push((&reorder.down, Step::Down, row < last));
        }
        if let Some(remove) = &items.remove {
            own.push((remove, Step::Remove, true));
        }
        if !own.is_empty() && menu.numberOfItems() > 0 {
            menu.addItem(&NSMenuItem::separatorItem(mtm));
        }
        for (title, step, is_possible) in own {
            let entry = NSMenuItem::new(mtm);
            entry.setTitle(&text(title));
            entry.setEnabled(is_possible);
            entry.setTag((row * STEPS.len() + step as usize).cast_signed());
            // SAFETY: the table keeps this source, and the entry keeps the
            // table. The source has the method.
            unsafe {
                entry.setRepresentedObject(Some(table));
                entry.setTarget(Some(self));
                entry.setAction(Some(sel!(useEntry:)));
            }
            menu.addItem(&entry);
        }
        (menu.numberOfItems() > 0).then_some(menu)
    }
}

/// The view of one line, without its values.
fn line(item: &Item, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let name = label(&item.label, mtm);
    name.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    // A long name gives way to the controls.
    name.setContentCompressionResistancePriority_forOrientation(
        NSLayoutPriorityDefaultLow,
        NSLayoutConstraintOrientation::Horizontal,
    );
    if let [kind, _] = item.rows.as_slice()
        && matches!(kind.control, Control::Choice { .. })
    {
        // A condition has its number at the end of the label. Give the
        // label its fitting width before the value gets its preferred width.
        // Cap that preference so a long name cannot crowd out the field.
        let space = name.fittingSize().width.ceil().min(FIELD / 2.0);
        let width = name
            .widthAnchor()
            .constraintGreaterThanOrEqualToConstant(space);
        width.setPriority(NSLayoutPriorityDefaultHigh + 1.0);
        width.setActive(true);
    }
    let words = column(&[&name], 1.0, mtm);
    if let Some(detail) = &item.detail {
        let detail = note(detail, Tone::Secondary, mtm);
        let is_alone = item
            .rows
            .iter()
            .all(|row| matches!(row.control, Control::Switch(_)));
        if is_alone {
            // There is nothing on the right that needs the room.
            detail.setPreferredMaxLayoutWidth(WIDTH - 90.0);
        }
        words.addArrangedSubview(&detail);
    }
    words.addArrangedSubview(&form::problem(&item.key, mtm));
    let line = row(&[], 8.0, mtm);
    // The check box comes first, as in the lists of the system.
    let (switches, others): (Vec<_>, Vec<_>) = item
        .rows
        .iter()
        .partition(|row| matches!(row.control, Control::Switch(_)));
    let part = |row: &viareto_ui_model::Row, is_first: bool| {
        let view = control(&row.key, &row.label, "", &row.control, mtm);
        let is_text = matches!(row.control, Control::Text(_));
        // The value of one line can be a text and the one of the next a
        // choice. They stand below each other when both have the same width.
        let is_value = !is_first && matches!(row.control, Control::Choice { .. });
        if is_value {
            let width = view.widthAnchor().constraintEqualToConstant(FIELD);
            width.setPriority(NSLayoutPriorityDefaultHigh);
            width.setActive(true);
        }
        if is_text || is_value {
            // Room for a scroll bar that is always there.
            view.widthAnchor()
                .constraintLessThanOrEqualToConstant(FIELD)
                .setActive(true);
        }
        let view = column(&[&view, &form::problem(&row.key, mtm)], 2.0, mtm);
        // It is as wide as the control. The free room is in the middle.
        view.setHuggingPriority_forOrientation(
            NSLayoutPriorityRequired,
            NSLayoutConstraintOrientation::Horizontal,
        );
        view
    };
    for row in switches {
        line.addView_inGravity(&part(row, true), NSStackViewGravity::Leading);
    }
    if let Some(icon) = &item.icon {
        let mut picture = images::image(icon, ICON);
        if let Some(badge) = &item.badge {
            picture = picture.map(|picture| images::with_badge(picture, badge));
        }
        let view = NSImageView::new(mtm);
        view.setImage(picture.as_deref());
        fix_width(&view, ICON);
        line.addView_inGravity(&view, NSStackViewGravity::Leading);
    }
    line.addView_inGravity(&words, NSStackViewGravity::Leading);
    for (index, row) in others.into_iter().enumerate() {
        line.addView_inGravity(&part(row, index == 0), NSStackViewGravity::Trailing);
    }
    line
}

fn set_line(view: &NSView, item: &Item, enabled: bool, late: &mut Late) {
    form::set_problem(view, &item.key, item.problem.as_deref());
    for row in &item.rows {
        controls::set(view, &row.key, enabled && row.enabled, &row.control, late);
        form::set_problem(view, &row.key, row.problem.as_deref());
    }
}

/// The lines without their values, see [`form::shape`].
fn shape(items: &[Item]) -> Vec<Item> {
    let mut items = items.to_vec();
    for item in &mut items {
        item.problem = None;
        item.rows.iter_mut().for_each(form::forget);
    }
    items
}

/// The list with its buttons, without the lines; [`set`] brings them.
pub fn view(key: &Key, name: &str, items: &Items, mtm: MainThreadMarker) -> Retained<NSView> {
    let source = Source::alloc(mtm).set_ivars(Lines {
        key: key.clone(),
        items: RefCell::new(Items {
            items: Vec::new(),
            selected: Vec::new(),
            ..items.clone()
        }),
        enabled: Cell::new(true),
        drag: Cell::new(None),
        arrows: OnceCell::new(),
        remove: OnceCell::new(),
        empty: OnceCell::new(),
    });
    // SAFETY: `init` is the designated initializer of NSObject.
    let source: Retained<Source> = unsafe { msg_send![super(source), init] };
    let table = List::alloc(mtm).set_ivars(OnceCell::new());
    // SAFETY: `init` is an initializer that NSTableView has from NSView.
    let table: Retained<List> = unsafe { msg_send![super(table), init] };
    let only = NSTableColumn::initWithIdentifier(mtm.alloc(), &text("line"));
    only.setWidth(WIDTH - 40.0);
    table.addTableColumn(&only);
    table.setHeaderView(None);
    table.setRowHeight(LINE);
    table.setIntercellSpacing(NSSize::new(8.0, GAP));
    table.setUsesAutomaticRowHeights(true);
    table.setAllowsMultipleSelection(items.remove.is_some());
    table.setIdentifier(Some(&text(key.as_str())));
    table.setAccessibilityLabel(Some(&text(name)));
    if items.reorder.is_some() {
        table.registerForDraggedTypes(&NSArray::from_retained_slice(&[text(LIFTED)]));
        table.setVerticalMotionCanBeginDrag(true);
        table.setDraggingSourceOperationMask_forLocal(NSDragOperation::Move, true);
        table.setDraggingSourceOperationMask_forLocal(NSDragOperation::None, false);
    }

    let scroll = NSScrollView::new(mtm);
    scroll.setDocumentView(Some(&table));
    scroll.setHasVerticalScroller(true);
    scroll.setBorderType(NSBorderType::BezelBorder);
    fix_width(&scroll, WIDTH);
    let height = scroll.heightAnchor().constraintEqualToConstant(LINE);
    height.setIdentifier(Some(&text(HEIGHT)));
    height.setActive(true);

    let empty = note(&items.empty, Tone::Secondary, mtm);
    empty.setTranslatesAutoresizingMaskIntoConstraints(false);
    scroll.addSubview(&empty);
    empty
        .centerXAnchor()
        .constraintEqualToAnchor(&scroll.centerXAnchor())
        .setActive(true);
    empty
        .centerYAnchor()
        .constraintEqualToAnchor(&scroll.centerYAnchor())
        .setActive(true);

    let whole = column(&[&scroll], 8.0, mtm);
    let bar = row(&[], 8.0, mtm);
    if let Some(order) = items.reorder.as_ref().filter(|order| !order.row_buttons) {
        let [up, down] = source.arrows(order, key, None);
        bar.addArrangedSubview(&up);
        bar.addArrangedSubview(&down);
        let _ = source.ivars().arrows.set([up, down]);
    }
    for description in &items.buttons {
        bar.addArrangedSubview(&button(description, mtm));
    }
    if let Some(remove) = &items.remove {
        // SAFETY: the table keeps the source, and both are in one window.
        let remove = unsafe {
            NSButton::buttonWithTitle_target_action(
                &text(remove),
                Some(&source),
                Some(sel!(removeLines:)),
                mtm,
            )
        };
        remove.setEnabled(false);
        bar.addArrangedSubview(&remove);
        let _ = source.ivars().remove.set(remove);
    }
    if !bar.arrangedSubviews().is_empty() {
        whole.addArrangedSubview(&bar);
    }
    let _ = source.ivars().empty.set(empty);
    // SAFETY: the table keeps the source, which has the method.
    unsafe {
        table.setDataSource(Some(ProtocolObject::from_ref(&*source)));
        table.setDelegate(Some(ProtocolObject::from_ref(&*source)));
        table.setTarget(Some(&source));
        table.setDoubleAction(Some(sel!(openLine:)));
    }
    let _ = table.ivars().set(source);
    whole.into_super()
}

/// Drags a line to a place in the list, for the tests.
#[cfg(feature = "probe")]
pub fn drag(view: &NSView, from: isize, to: isize) -> bool {
    let table = view.downcast_ref::<List>();
    let Some((table, source)) = table.and_then(|table| Some((table, table.source()?))) else {
        return false;
    };
    // Ask AppKit before testing our pasteboard callbacks. A local drop
    // must agree with the operation advertised by the source.
    if table.respondsToSelector(sel!(draggingSourceOperationMaskForLocal:)) {
        // SAFETY: the NSTableView drag source protocol takes a BOOL and
        // returns NSDragOperation.
        let mask: NSDragOperation =
            unsafe { msg_send![table, draggingSourceOperationMaskForLocal: true] };
        assert_eq!(mask, NSDragOperation::Move);
    }
    let Some(item) = source.lifted(from) else {
        return false;
    };
    let board = NSPasteboard::pasteboardWithUniqueName();
    board.clearContents();
    let is_there = board.writeObjects(&NSArray::from_retained_slice(&[
        ProtocolObject::from_retained(item),
    ]));
    let from = source.drag_source(1, || board.clone());
    let again = source.drag_source(1, || {
        panic!("a second pasteboard read during the same drag")
    });
    assert_eq!(from, again);
    let is_taken = is_there && source.dropped(table, &board, to, NSTableViewDropOperation::On);
    board.clearContents();
    is_taken
}

/// The context menu of a line, for the tests.
#[cfg(feature = "probe")]
pub fn context_menu(view: &NSView, row: usize) -> Option<Retained<NSMenu>> {
    let table = view.downcast_ref::<List>()?;
    table.source()?.context_menu(table, row)
}

/// Make the visible rows before restoring focus. macOS 15 otherwise waits
/// until drawing. Asking for offscreen rows here defeats table virtualization.
pub fn make_lines(root: &NSView) {
    for view in root.subviews() {
        let Some(table) = view.downcast_ref::<List>() else {
            make_lines(&view);
            continue;
        };
        let visible = table.rowsInRect(table.visibleRect());
        for row in visible.location..visible.location + visible.length {
            table.viewAtColumn_row_makeIfNecessary(0, row.cast_signed(), true);
        }
        table.layoutSubtreeIfNeeded();
    }
}

/// If a single move accounts for the whole change, the rows (and their
/// controls) can stay alive. Compare the full entries to catch edited rows.
pub(super) fn one_move<T: Eq>(old: &[T], new: &[T]) -> Option<(usize, usize)> {
    if old.len() != new.len() {
        return None;
    }
    let different = |(a, b): (&T, &T)| a != b;
    let first = old.iter().zip(new).position(different)?;
    let last = old.iter().zip(new).rposition(different)?;
    if first == last {
        return None;
    }
    if old[first] == new[last] && old[first + 1..=last] == new[first..last] {
        Some((first, last))
    } else if old[last] == new[first] && old[first..last] == new[first + 1..=last] {
        Some((last, first))
    } else {
        None
    }
}

/// Move existing views without queuing an animation behind each key press.
/// Only the first and last rows and their former occupants can change which
/// arrows are available.
fn move_row(table: &List, items: &Items, from: usize, to: usize, enabled: bool) {
    NSAnimationContext::beginGrouping();
    NSAnimationContext::currentContext().setDuration(0.0);
    table.moveRowAtIndex_toIndex(from.cast_signed(), to.cast_signed());
    NSAnimationContext::endGrouping();
    if items
        .reorder
        .as_ref()
        .is_some_and(|order| order.row_buttons)
    {
        let last = items.items.len() - 1;
        let edge = |index: usize, direction: &str, can_move: bool| {
            let line = table.viewAtColumn_row_makeIfNecessary(0, index.cast_signed(), false)?;
            let key = format!("move-{direction}:{}", items.items[index].key);
            let arrow = find(&line, &key)?;
            arrow
                .downcast_ref::<NSButton>()?
                .setEnabled(enabled && can_move);
            Some(())
        };
        if from == 0 || to == 0 {
            edge(0, "up", false);
            edge(if from == 0 { to } else { 1 }, "up", true);
        }
        if from == last || to == last {
            edge(last, "down", false);
            edge(if from == last { to } else { last - 1 }, "down", true);
        }
    }
}

/// The page can clip part of the list on a short display. AppKit's
/// scrollRowToVisible only considers the table's own scroll view.
fn reveal_move(table: &List, row: NSInteger) {
    let Some(scroll) = table.enclosingScrollView() else {
        return;
    };
    let visible = table.visibleRect();
    let line = table.rectOfRow(row);
    let above = line.origin.y - visible.origin.y;
    let below = above + line.size.height - visible.size.height;
    if above < 0.0 || below > 0.0 {
        let mut top = scroll.contentView().bounds().origin;
        top.y += if above < 0.0 { above } else { below };
        table.scrollPoint(top);
        // At the first or last row the inner list may have no room left.
        // Only then does the page itself need to move.
        let target = table.convertRect_toView(line, Some(&scroll));
        scroll.scrollRectToVisible(target);
    }
}

/// Brings the list to the state of the description.
pub fn set(view: &NSView, items: &Items, enabled: bool, late: &mut Late) {
    let Some(table) = view.downcast_ref::<List>() else {
        return;
    };
    let Some(source) = table.source() else { return };
    let lines = source.ivars();
    let was_enabled = lines.enabled.replace(enabled);
    let old = lines.items.replace(items.clone());
    table.setEnabled(enabled);
    let change = (was_enabled == enabled && items.reorder.is_some())
        .then(|| one_move(&old.items, &items.items))
        .flatten();
    let top = table
        .enclosingScrollView()
        .map(|scroll| scroll.contentView().bounds().origin);
    let unchanged = was_enabled == enabled && old.items == items.items;
    if let Some((from, to)) = change {
        move_row(table, items, from, to, enabled);
    } else if unchanged && old.selected != items.selected {
        // AppKit already changed the selection. Don't touch any editors.
    } else if was_enabled == enabled && shape(&old.items) == shape(&items.items) {
        let heights = NSMutableIndexSet::new();
        for (row, item) in items.items.iter().enumerate() {
            if old.items[row] != *item {
                heights.addIndex(row);
            }
            let line = table.viewAtColumn_row_makeIfNecessary(0, row.cast_signed(), false);
            if let Some(line) = line {
                set_line(&line, item, enabled, late);
            }
        }
        if heights.count() > 0 {
            table.noteHeightOfRowsWithIndexesChanged(&heights);
        }
    } else {
        table.reloadData();
    }
    let selected = NSMutableIndexSet::new();
    for (row, item) in items.items.iter().enumerate() {
        if items.selected.contains(&item.key) {
            selected.addIndex(row);
        }
    }
    if !table.selectedRowIndexes().isEqualToIndexSet(&selected) {
        table.selectRowIndexes_byExtendingSelection(&selected, false);
    }
    source.enable_buttons(table);
    if let Some((from, to)) = change {
        // AppKit can expose the old selection as a side effect of moving
        // rows. Keep the viewport, then reveal only a moved selection that
        // crossed its edge.
        table.layoutSubtreeIfNeeded();
        if let Some(top) = top {
            table.scrollPoint(top);
        }
        let row = table.selectedRow();
        if table.numberOfSelectedRows() == 1
            && (from.min(to).cast_signed()..=from.max(to).cast_signed()).contains(&row)
        {
            reveal_move(table, row);
        }
        return;
    }
    if unchanged {
        return;
    }
    if old
        .items
        .iter()
        .map(|item| &item.key)
        .ne(items.items.iter().map(|item| &item.key))
        && table.numberOfSelectedRows() == 1
        && old.selected == items.selected
    {
        table.scrollRowToVisible(table.selectedRow());
    }
    if let Some(empty) = lines.empty.get() {
        empty.setHidden(!items.items.is_empty());
    }
    // The lines have the height of what is in them, so they are made and
    // measured.
    for row in 0..items.items.len().min(LINES).cast_signed() {
        table.viewAtColumn_row_makeIfNecessary(0, row, true);
    }
    table.layoutSubtreeIfNeeded();
    let lines = match items.items.len().min(LINES).cast_signed() {
        0 => LINE + GAP,
        count => table.rectOfRow(count - 1).max().y,
    };
    let scroll = table.enclosingScrollView();
    let height = scroll
        .iter()
        .flat_map(|scroll| scroll.constraints())
        .find(|constraint| {
            constraint
                .identifier()
                .is_some_and(|identifier| identifier.to_string() == HEIGHT)
        });
    if let Some(height) = height {
        // The border, and a little room below the last line.
        height.setConstant(lines + 4.0);
    }
}
