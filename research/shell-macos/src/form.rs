//! A window with rows: a grid with the labels on the left, as the settings of
//! macOS apps have it. Several pages are a toolbar of panes.

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString};
use viareto_ui_model::{Change, Control, Form, Page, Row, Tone};

use crate::controls::{button, column, control, image, label, note, row, text};
use crate::used;

pub struct Panes {
    pages: Vec<Page>,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and the class has no
    // `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Panes]
    struct Toolbar;

    unsafe impl NSObjectProtocol for Toolbar {}

    impl Toolbar {
        #[unsafe(method(choose:))]
        fn choose(&self, item: &NSToolbarItem) {
            used(&item.itemIdentifier().to_string(), Change::Pressed(Vec::new()));
        }
    }

    unsafe impl NSToolbarDelegate for Toolbar {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn item(&self, _: &NSToolbar, identifier: &NSString, _: bool) -> Option<Retained<NSToolbarItem>> {
            self.pane(identifier)
        }

        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn default_items(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.identifiers()
        }

        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn allowed_items(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.identifiers()
        }

        #[unsafe(method_id(toolbarSelectableItemIdentifiers:))]
        fn selectable_items(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.identifiers()
        }
    }
);

impl Toolbar {
    fn new(pages: Vec<Page>, mtm: MainThreadMarker) -> Retained<Toolbar> {
        let this = Toolbar::alloc(mtm).set_ivars(Panes { pages });
        // SAFETY: `init` of NSObject is the designated initializer.
        unsafe { msg_send![super(this), init] }
    }

    fn pages(&self) -> &[Page] {
        use objc2::DefinedClass as _;
        &self.ivars().pages
    }

    fn pane(&self, identifier: &NSString) -> Option<Retained<NSToolbarItem>> {
        let key = identifier.to_string();
        let page = self.pages().iter().find(|page| page.key.as_str() == key)?;
        let item =
            NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(self.mtm()), identifier);
        item.setLabel(&text(&page.label));
        item.setImage(
            page.icon
                .as_ref()
                .and_then(|icon| image(icon, 20.0))
                .as_deref(),
        );
        // SAFETY: the window keeps this object, and it has the method.
        unsafe {
            item.setTarget(Some(self));
            item.setAction(Some(sel!(choose:)));
        }
        Some(item)
    }

    fn identifiers(&self) -> Retained<NSArray<NSString>> {
        let keys: Vec<_> = self
            .pages()
            .iter()
            .map(|page| text(page.key.as_str()))
            .collect();
        NSArray::from_retained_slice(&keys)
    }
}

pub fn window(mtm: MainThreadMarker, form: &Form) -> Retained<NSWindow> {
    let controller = NSViewController::new(mtm);
    let page = form
        .pages
        .iter()
        .find(|page| page.key == form.page)
        .expect("the page is there");
    controller.setView(&content(page, form, mtm));
    let window = NSWindow::windowWithContentViewController(&controller);
    window.setStyleMask(NSWindowStyleMask::Titled | NSWindowStyleMask::Closable);
    // SAFETY: the window is kept by the caller and not released on close.
    unsafe { window.setReleasedWhenClosed(false) };
    let has_panes = form.pages.len() > 1;
    window.setTitle(&text(if has_panes { &page.label } else { &form.title }));
    if has_panes {
        let delegate = Toolbar::new(form.pages.clone(), mtm);
        let toolbar = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), &text("settings"));
        toolbar.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        toolbar.setAllowsUserCustomization(false);
        toolbar.setDisplayMode(NSToolbarDisplayMode::IconAndLabel);
        window.setToolbarStyle(NSWindowToolbarStyle::Preference);
        window.setToolbar(Some(&toolbar));
        toolbar.setSelectedItemIdentifier(Some(&text(page.key.as_str())));
        // The toolbar does not keep its delegate.
        std::mem::forget(delegate);
    }
    window.layoutIfNeeded();
    window
}

fn content(page: &Page, form: &Form, mtm: MainThreadMarker) -> Retained<NSView> {
    let grid = NSGridView::gridViewWithNumberOfColumns_rows(2, 0, mtm);
    grid.setRowSpacing(10.0);
    grid.setColumnSpacing(8.0);
    grid.setRowAlignment(NSGridRowAlignment::FirstBaseline);
    grid.columnAtIndex(0)
        .setXPlacement(NSGridCellPlacement::Trailing);
    for (index, section) in page.sections.iter().enumerate() {
        if index > 0 {
            let line = NSBox::new(mtm);
            line.setBoxType(NSBoxType::Separator);
            whole(&grid, &line, NSGridCellPlacement::Fill);
        }
        if let Some(title) = &section.title {
            let title = label(title, mtm);
            title.setFont(Some(
                &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
            ));
            whole(&grid, &title, NSGridCellPlacement::Leading);
        }
        for row in &section.rows {
            add(&grid, row, mtm);
        }
        if let Some(explanation) = &section.note {
            whole(
                &grid,
                &note(explanation, Tone::Secondary, mtm),
                NSGridCellPlacement::Leading,
            );
        }
    }
    let content = column(&[&grid], 20.0, mtm);
    if !form.buttons.is_empty() {
        let bar = row(&[], 8.0, mtm);
        for description in &form.buttons {
            bar.addView_inGravity(&button(description, mtm), NSStackViewGravity::Trailing);
        }
        content.addArrangedSubview(&bar);
        bar.widthAnchor()
            .constraintEqualToAnchor(&grid.widthAnchor())
            .setActive(true);
    }
    let margins = NSView::new(mtm);
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    margins.addSubview(&content);
    content
        .leadingAnchor()
        .constraintEqualToAnchor_constant(&margins.leadingAnchor(), 24.0)
        .setActive(true);
    content
        .trailingAnchor()
        .constraintEqualToAnchor_constant(&margins.trailingAnchor(), -24.0)
        .setActive(true);
    content
        .topAnchor()
        .constraintEqualToAnchor_constant(&margins.topAnchor(), 20.0)
        .setActive(true);
    content
        .bottomAnchor()
        .constraintEqualToAnchor_constant(&margins.bottomAnchor(), -20.0)
        .setActive(true);
    margins
}

/// A line of the grid with one view across both columns.
fn whole(grid: &NSGridView, view: &NSView, placement: NSGridCellPlacement) {
    let views = NSArray::from_slice(&[view]);
    let row = grid.addRowWithViews(&views);
    row.mergeCellsInRange(objc2_foundation::NSRange::new(0, 2));
    row.cellAtIndex(0).setXPlacement(placement);
}

fn add(grid: &NSGridView, row: &Row, mtm: MainThreadMarker) {
    let view = control(row.key.as_str(), &row.label, row.enabled, &row.control, mtm);
    let stack = column(&[&view], 4.0, mtm);
    if let Some(problem) = &row.problem {
        stack.addArrangedSubview(&note(problem, Tone::Error, mtm));
    }
    if let Some(help) = &row.help {
        stack.addArrangedSubview(&note(help, Tone::Secondary, mtm));
    }
    if matches!(row.control, Control::Items(_) | Control::Note { .. }) {
        whole(grid, &stack, NSGridCellPlacement::Leading);
        return;
    }
    let name = label(&format!("{}:", row.label), mtm);
    grid.addRowWithViews(&NSArray::from_slice(&[&*name as &NSView, &stack]));
}
