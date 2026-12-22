//! A list that the user edits: a table with a view per line, reordering by
//! drag, and the buttons below it.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::*;
use objc2_foundation::{
    NSArray, NSEdgeInsets, NSInteger, NSMutableIndexSet, NSNotification, NSObject, NSObjectProtocol,
};
use viareto_ui_model::{Change, Item, Items, Key, Tone};

use crate::controls::{
    badge, button, column, control, height, image, label, note, row, text, width,
};
use crate::used;

pub struct Lines {
    key: String,
    items: Items,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and the class has no
    // `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Lines]
    struct Source;

    unsafe impl NSObjectProtocol for Source {}
    unsafe impl NSControlTextEditingDelegate for Source {}

    unsafe impl NSTableViewDataSource for Source {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn count(&self, _: &NSTableView) -> NSInteger {
            self.ivars().items.items.len() as NSInteger
        }

        #[unsafe(method_id(tableView:pasteboardWriterForRow:))]
        fn lift(&self, _: &NSTableView, row: NSInteger) -> Option<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
            self.ivars().items.reorder.is_some().then(|| {
                let item = NSPasteboardItem::new();
                // SAFETY: a constant of the system.
                item.setString_forType(&text(&row.to_string()), unsafe { NSPasteboardTypeString });
                ProtocolObject::from_retained(item)
            })
        }

        #[unsafe(method(tableView:validateDrop:proposedRow:proposedDropOperation:))]
        fn hover(&self, _: &NSTableView, _: &ProtocolObject<dyn NSDraggingInfo>, _: NSInteger, operation: NSTableViewDropOperation) -> NSDragOperation {
            if operation == NSTableViewDropOperation::Above { NSDragOperation::Move } else { NSDragOperation::None }
        }

        #[unsafe(method(tableView:acceptDrop:row:dropOperation:))]
        fn drop_on(&self, _: &NSTableView, info: &ProtocolObject<dyn NSDraggingInfo>, row: NSInteger, _: NSTableViewDropOperation) -> bool {
            self.dropped(&info.draggingPasteboard(), row as usize).is_some()
        }
    }

    unsafe impl NSTableViewDelegate for Source {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view(&self, _: &NSTableView, _: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<NSView>> {
            self.ivars().items.items.get(row as usize).map(|item| line(item, self.mtm()))
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selected(&self, notification: &NSNotification) {
            let Some(object) = notification.object() else { return };
            let Some(table) = object.downcast_ref::<NSTableView>() else { return };
            let rows = table.selectedRowIndexes();
            let count = self.ivars().items.items.len();
            let keys = (0..count).filter(|&row| rows.containsIndex(row)).filter_map(|row| self.item(row)).collect();
            used(&self.ivars().key, Change::Selected(keys));
        }
    }

    impl Source {
        #[unsafe(method(open:))]
        fn open(&self, sender: &AnyObject) {
            let row = sender.downcast_ref::<NSTableView>().map_or(-1, |table| table.clickedRow());
            if let Some(item) = usize::try_from(row).ok().and_then(|row| self.item(row)) {
                used(&self.ivars().key, Change::Opened(item));
            }
        }
    }
);

impl Source {
    fn dropped(&self, board: &NSPasteboard, row: usize) -> Option<()> {
        // SAFETY: a constant of the system.
        let lifted = board.stringForType(unsafe { NSPasteboardTypeString })?;
        let item = self.item(lifted.to_string().parse().ok()?)?;
        let before = self.item(row);
        used(&self.ivars().key, Change::Moved { item, before });
        Some(())
    }

    fn item(&self, row: usize) -> Option<Key> {
        Some(self.ivars().items.items.get(row)?.key.clone())
    }
}

fn line(item: &Item, mtm: MainThreadMarker) -> Retained<NSView> {
    let name = label(&item.label, mtm);
    let words = column(&[&name], 1.0, mtm);
    if let Some(detail) = &item.detail {
        words.addArrangedSubview(&note(detail, Tone::Secondary, mtm));
    }
    if let Some(problem) = &item.problem {
        words.addArrangedSubview(&note(problem, Tone::Error, mtm));
    }
    let line = row(&[], 8.0, mtm);
    if let Some(icon) = &item.icon {
        let view = NSImageView::new(mtm);
        view.setImage(image(icon, 24.0).as_deref());
        line.addView_inGravity(&view, NSStackViewGravity::Leading);
    }
    if let Some(view) = item.badge.as_ref().and_then(|badge_| badge(badge_, mtm)) {
        line.addView_inGravity(&view, NSStackViewGravity::Leading);
    }
    line.addView_inGravity(&words, NSStackViewGravity::Leading);
    for row in &item.rows {
        let view = control(row.key.as_str(), &row.label, row.enabled, &row.control, mtm);
        let view = column(&[&view], 2.0, mtm);
        if let Some(problem) = &row.problem {
            view.addArrangedSubview(&note(problem, Tone::Error, mtm));
        }
        line.addView_inGravity(&view, NSStackViewGravity::Trailing);
    }
    line.setEdgeInsets(NSEdgeInsets {
        top: 5.0,
        left: 0.0,
        bottom: 5.0,
        right: 0.0,
    });
    line.into_super()
}

pub fn view(key: &str, name: &str, items: &Items, mtm: MainThreadMarker) -> Retained<NSView> {
    let source = Source::alloc(mtm).set_ivars(Lines {
        key: key.to_owned(),
        items: items.clone(),
    });
    // SAFETY: `init` of NSObject is the designated initializer.
    let source: Retained<Source> = unsafe { msg_send![super(source), init] };
    let table = NSTableView::new(mtm);
    let only = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), &text("item"));
    only.setWidth(500.0);
    table.addTableColumn(&only);
    table.setHeaderView(None);
    table.setRowHeight(44.0);
    table.setUsesAutomaticRowHeights(true);
    table.setAllowsMultipleSelection(items.remove.is_some());
    table.setAccessibilityLabel(Some(&text(name)));
    // SAFETY: the source lives as long as the program and has the method.
    unsafe {
        table.setDataSource(Some(ProtocolObject::from_ref(&*source)));
        table.setTarget(Some(&source));
        table.setDoubleAction(Some(objc2::sel!(open:)));
    }
    if items.reorder.is_some() {
        // SAFETY: a constant of the system.
        table.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeString }]));
    }
    let selected = NSMutableIndexSet::new();
    for (index, item) in items.items.iter().enumerate() {
        if items.selected.contains(&item.key) {
            selected.addIndex(index);
        }
    }
    // SAFETY: the source lives as long as the program.
    unsafe { table.setDelegate(Some(ProtocolObject::from_ref(&*source))) };
    table.reloadData();
    table.selectRowIndexes_byExtendingSelection(&selected, false);
    std::mem::forget(source);

    let scroll = NSScrollView::new(mtm);
    scroll.setDocumentView(Some(&table));
    scroll.setHasVerticalScroller(true);
    scroll.setBorderType(NSBorderType::BezelBorder);
    width(&scroll, 540.0);
    height(
        &scroll,
        (items.items.len().clamp(1, 6) as f64) * 48.0 + 24.0,
    );
    let whole = column(&[&scroll], 8.0, mtm);
    let bar = row(&[], 6.0, mtm);
    for description in &items.buttons {
        bar.addArrangedSubview(&button(description, mtm));
    }
    if !items.buttons.is_empty() {
        whole.addArrangedSubview(&bar);
    }
    whole.into_super()
}
