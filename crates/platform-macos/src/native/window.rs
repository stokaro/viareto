//! A window with a form, such as the settings or an editor, or with a list to
//! read. Several pages are a toolbar of panes, and the search and the filters
//! of a list are in the toolbar as well. A dialog is a sheet of the window.

use std::cell::RefCell;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibilityAnnouncementKey, NSAccessibilityAnnouncementRequestedNotification,
    NSAccessibilityPostNotificationWithUserInfo, NSAccessibilityPriorityKey,
    NSAccessibilityPriorityLevel, NSAlert, NSApplication, NSBackingStoreType, NSModalResponse,
    NSResponder, NSSavePanel, NSSearchToolbarItem, NSTextField, NSTextView, NSToolbar,
    NSToolbarDelegate, NSToolbarDisplayMode, NSToolbarItem, NSUserInterfaceItemIdentification as _,
    NSView, NSWindow, NSWindowDelegate, NSWindowStyleMask, NSWindowToolbarStyle,
};
use objc2_foundation::{
    NSArray, NSDictionary, NSNotification, NSNumber, NSObject, NSObjectProtocol, NSPoint, NSRange,
    NSRect, NSSize, NSString,
};
use viareto_ui_model::{
    Action, Change, Content, Control, Dialog, Form, Frame, Key, Page, Row, Section, SelectedPath,
    Signal, Surface, Table, TextField, TextKind,
};

use super::controls::{self, Late, find};
use super::{
    act, alert, files, form, images, is_hidden, list, press, recorder, report, table, text, with,
};

/// More than a window has, so that the search for one ends.
const MOST_CONTROLS: usize = 500;

pub struct Window {
    pub frame: Frame,
    window: Retained<NSWindow>,
    delegate: Retained<Keeper>,
    /// The sheet in front.
    front: Option<Front>,
}

/// Whether the window asks where several links should go.
#[cfg(feature = "updates")]
pub fn has_waiting_links() -> bool {
    with(|state| {
        let mut windows = state.windows.iter();
        windows.any(|one| one.frame.surface == Surface::Waiting && one.window.isVisible())
    })
}

struct Front {
    dialog: Dialog,
    window: Retained<NSWindow>,
    /// The system's alert, which owns the window then.
    _alert: Option<Retained<NSAlert>>,
}

pub struct Kept {
    surface: Surface,
    pages: RefCell<Vec<Page>>,
    tools: RefCell<Vec<Row>>,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and the class has no
    // `Drop`. The methods have the signatures of their protocols.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Kept]
    pub struct Keeper;

    unsafe impl NSObjectProtocol for Keeper {}

    impl Keeper {
        #[unsafe(method(choosePage:))]
        fn choose_page(&self, item: &NSToolbarItem) {
            press(self.ivars().surface, &item.itemIdentifier().to_string(), Vec::new());
        }

        /// Command+F. AppKit asks the delegate of the window in front when no
        /// view in it knows the command.
        #[unsafe(method(beginSearch:))]
        fn begin_search(&self, _: Option<&AnyObject>) {
            let window = window_of(self.ivars().surface);
            let items = window.and_then(|window| window.toolbar()).map(|toolbar| toolbar.items());
            for item in items.iter().flatten() {
                if let Some(item) = item.downcast_ref::<NSSearchToolbarItem>() {
                    item.beginSearchInteraction();
                }
            }
        }
    }

    unsafe impl NSWindowDelegate for Keeper {
        /// The application closes the window, because something may still
        /// have to be asked.
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, _: &NSWindow) -> bool {
            act(self.ivars().surface, Action::Dismissed);
            false
        }

        /// The settings can have changed while another app was in front.
        #[unsafe(method(windowDidBecomeKey:))]
        fn became_key(&self, _: &NSNotification) {
            report(Signal::Opening(self.ivars().surface));
        }

        #[unsafe(method(windowDidResignKey:))]
        fn resigned_key(&self, _: &NSNotification) {
            recorder::stop(self.mtm());
        }
    }

    unsafe impl NSToolbarDelegate for Keeper {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn item(&self, _: &NSToolbar, key: &NSString, _: bool) -> Option<Retained<NSToolbarItem>> {
            self.pane(key).or_else(|| self.tool(key))
        }

        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn default_items(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.keys()
        }

        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn allowed_items(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.keys()
        }

        #[unsafe(method_id(toolbarSelectableItemIdentifiers:))]
        fn selectable_items(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.keys()
        }
    }
);

impl Keeper {
    fn new(surface: Surface, mtm: MainThreadMarker) -> Retained<Keeper> {
        let this = Keeper::alloc(mtm).set_ivars(Kept {
            surface,
            pages: RefCell::default(),
            tools: RefCell::default(),
        });
        // SAFETY: `init` is the designated initializer of NSObject.
        unsafe { msg_send![super(this), init] }
    }

    fn pane(&self, key: &NSString) -> Option<Retained<NSToolbarItem>> {
        let pages = self.ivars().pages.borrow();
        let wanted = key.to_string();
        let page = pages.iter().find(|page| page.key.as_str() == wanted)?;
        let item = NSToolbarItem::initWithItemIdentifier(self.mtm().alloc(), key);
        item.setLabel(&text(&page.label));
        let icon = page
            .icon
            .as_ref()
            .and_then(|icon| images::image(icon, 20.0));
        item.setImage(icon.as_deref());
        // SAFETY: the window with the toolbar goes before this object, which
        // has the method.
        unsafe {
            item.setTarget(Some(self));
            item.setAction(Some(sel!(choosePage:)));
        }
        Some(item)
    }

    /// The search or a filter of a list.
    fn tool(&self, key: &NSString) -> Option<Retained<NSToolbarItem>> {
        let tools = self.ivars().tools.borrow();
        let wanted = key.to_string();
        let row = tools.iter().find(|row| row.key.as_str() == wanted)?;
        let mtm = self.mtm();
        if let Control::Text(TextField {
            kind: TextKind::Search,
            example,
            ..
        }) = &row.control
        {
            let item = NSSearchToolbarItem::initWithItemIdentifier(mtm.alloc(), key);
            controls::prepare_search(&item.searchField(), &row.key, &row.label, example, mtm);
            return Some(item.into_super());
        }
        let item = NSToolbarItem::initWithItemIdentifier(mtm.alloc(), key);
        let view = controls::control(&row.key, &row.label, &row.label, &row.control, mtm);
        item.setLabel(&text(&row.label));
        item.setToolTip(Some(&text(&row.label)));
        item.setView(Some(&view));
        Some(item)
    }

    fn keys(&self) -> Retained<NSArray<NSString>> {
        let kept = self.ivars();
        let (pages, tools) = (kept.pages.borrow(), kept.tools.borrow());
        let pages = pages.iter().map(|page| &page.key);
        let keys = pages.chain(tools.iter().map(|tool| &tool.key));
        let keys: Vec<_> = keys.map(|key| text(key.as_str())).collect();
        NSArray::from_retained_slice(&keys)
    }
}

fn window_of(surface: Surface) -> Option<Retained<NSWindow>> {
    with(|state| {
        let mut windows = state.windows.iter();
        let window = windows.find(|window| window.frame.surface == surface)?;
        Some(window.window.clone())
    })
}

/// Lets VoiceOver say something that has happened. The application asks for it
/// and not the window: from a window macOS 26 takes it, and macOS 15 says
/// nothing.
pub fn say(words: &str, mtm: MainThreadMarker) {
    let words = text(words);
    let level = NSNumber::new_isize(NSAccessibilityPriorityLevel::High.0);
    // SAFETY: the names are constants of the system. It documents the user
    // info for this notification as a string and a number under these keys,
    // and the application as the element that asks for it.
    unsafe {
        let keys = [NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey];
        let values: [&AnyObject; 2] = [&words, &level];
        let info = NSDictionary::from_slices(&keys, &values);
        NSAccessibilityPostNotificationWithUserInfo(
            &NSApplication::sharedApplication(mtm),
            NSAccessibilityAnnouncementRequestedNotification,
            Some(&info),
        );
    }
}

/// The surface that a view belongs to.
pub fn surface_of(view: &NSView) -> Option<Surface> {
    let of = view.window()?;
    with(|state| {
        let picker = state.picker.as_ref().filter(|panel| panel.frame.is_some());
        if picker.is_some_and(|panel| ***panel.window == *of) {
            return Some(Surface::Picker);
        }
        state
            .windows
            .iter()
            .find(|window| {
                window.window == of
                    || window
                        .front
                        .as_ref()
                        .is_some_and(|front| front.window == of)
            })
            .map(|window| window.frame.surface)
    })
}

/// Takes a window out of the state. While it is out, its controls report
/// nothing, so the shell can change them.
fn take(surface: Surface) -> Option<Window> {
    with(|state| {
        let at = state
            .windows
            .iter()
            .position(|window| window.frame.surface == surface)?;
        Some(state.windows.swap_remove(at))
    })
}

fn put(window: Window) {
    with(|state| state.windows.push(window));
}

pub fn show(frame: Frame, mtm: MainThreadMarker) {
    let surface = frame.surface;
    let old = take(surface);
    // The same frame again asks for the window itself.
    let comes_forward = old
        .as_ref()
        .is_none_or(|old| old.frame.serial == frame.serial);
    let mut late = Late::new();
    let mut this = match old {
        Some(mut old) => {
            let same = old.frame.is_rtl == frame.is_rtl;
            old.frame.is_rtl = frame.is_rtl;
            old.draw(
                same.then_some(&old.frame.content),
                &frame.content,
                &mut late,
                mtm,
            );
            old.frame = frame;
            old
        }
        None => {
            let new = Window::new(frame, mtm);
            new.draw(None, &new.frame.content, &mut late, mtm);
            new.place(surface);
            new
        }
    };
    let opens = this.front(&mut late, mtm);
    let window = this.window.clone();
    put(this);
    if !is_hidden() {
        if comes_forward {
            #[expect(deprecated, reason = "its replacement needs macOS 14")]
            NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
            window.makeKeyAndOrderFront(None);
        }
        if let Some(opens) = opens {
            opens.begin(surface, &window);
        }
    }
    for (key, typed) in late {
        act(surface, Action::Used(key, Change::Typed(typed)));
    }
}

/// macOS activates the URL handler, which can raise its old Settings
/// window along with a new link. Keep that window and its editing state
/// for the next explicit Settings command. Leave an open sheet alone.
pub(super) fn put_settings_away() {
    let settings = with(|state| {
        let window = state
            .windows
            .iter()
            .find(|window| window.frame.surface == Surface::Settings)?;
        window.frame.dialog.is_none().then(|| window.window.clone())
    });
    if let Some(window) = settings
        && window.isVisible()
        && !window.isMiniaturized()
        && window.attachedSheet().is_none()
    {
        window.orderOut(None);
    }
}

pub fn hide(surface: Surface, mtm: MainThreadMarker) {
    recorder::stop(mtm);
    if let Some(mut window) = take(surface) {
        window.end_front();
        window.window.orderOut(None);
    }
}

/// Brings the fields that nobody types in back to the description.
pub fn settle(_: MainThreadMarker) {
    let surfaces: Vec<Surface> = with(|state| {
        let windows = state.windows.iter();
        windows.map(|window| window.frame.surface).collect()
    });
    for surface in surfaces {
        let Some(window) = take(surface) else {
            continue;
        };
        let mut late = Late::new();
        match (&window.frame.content, window.window.contentView()) {
            (Content::Form(form), Some(root)) => form::set(&root, sections(form), &mut late),
            (Content::Table(table), _) => window.set_tools(table, &mut late),
            _ => {}
        }
        if let Some(Front {
            dialog: Dialog::Sheet(sheet),
            window: front,
            ..
        }) = &window.front
            && let Some(root) = front.contentView()
        {
            form::set(&root, &sheet.sections, &mut late);
        }
        // What is being typed was reported when it was typed.
        put(window);
    }
}

fn page(form: &Form) -> Option<&Page> {
    form.pages.iter().find(|page| page.key == form.page)
}

fn sections(form: &Form) -> &[Section] {
    page(form).map_or(&[], |page| &page.sections)
}

fn panel(title: &str, mtm: MainThreadMarker) -> Retained<NSWindow> {
    let area = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(400.0, 200.0));
    // SAFETY: the window is kept by a `Retained` and not released by closing.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(
            mtm.alloc(),
            area,
            NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
            NSBackingStoreType::Buffered,
            true,
        );
        window.setReleasedWhenClosed(false);
        window
    };
    window.setTitle(&text(title));
    window.setAutorecalculatesKeyViewLoop(true);
    window
}

impl Window {
    fn new(frame: Frame, mtm: MainThreadMarker) -> Window {
        let window = panel("", mtm);
        let delegate = Keeper::new(frame.surface, mtm);
        window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        Window {
            frame,
            window,
            delegate,
            front: None,
        }
    }

    /// Puts a new window where the user left it the last time.
    fn place(&self, surface: Surface) {
        if is_hidden() {
            return;
        }
        let name = text(&surface.name().replace(' ', "-"));
        let content = self.window.contentView().map(|view| view.fittingSize());
        if !self.window.setFrameUsingName(&name) {
            self.window.center();
        }
        self.window.setFrameAutosaveName(&name);
        // The page may be another one than at that time. A window with a list
        // has the size that the user gave it.
        if let (Content::Form(_), Some(size)) = (&self.frame.content, content) {
            fit(&self.window, size);
        }
    }

    fn draw(&self, old: Option<&Content>, new: &Content, late: &mut Late, mtm: MainThreadMarker) {
        match (old, new) {
            (None, Content::Form(form)) => self.draw_form(None, form, late, mtm),
            (Some(Content::Form(old)), Content::Form(form)) => {
                self.draw_form(Some(old), form, late, mtm);
            }
            (None, Content::Table(table)) => self.draw_table(None, table, late, mtm),
            (Some(Content::Table(old)), Content::Table(table)) => {
                self.draw_table(Some(old), table, late, mtm);
            }
            // A surface keeps its kind of content.
            _ => {}
        }
    }

    fn draw_table(
        &self,
        old: Option<&Table>,
        table: &Table,
        late: &mut Late,
        mtm: MainThreadMarker,
    ) {
        self.window.setTitle(&text(&table.title));
        if old.is_none() {
            let mask = NSWindowStyleMask::Resizable | NSWindowStyleMask::Miniaturizable;
            self.window.setStyleMask(self.window.styleMask() | mask);
            self.delegate.ivars().tools.replace(table.tools.clone());
            if !table.tools.is_empty() {
                self.window.setToolbar(Some(&self.toolbar(mtm)));
            }
            let name = format!("{} list", self.frame.surface.name()).replace(' ', "-");
            self.window
                .setContentView(Some(&table::view(table, &name, mtm)));
            self.window.setContentMinSize(table::SMALLEST);
            self.window.setContentSize(table::SIZE);
        }
        self.set_tools(table, late);
        if let Some(root) = self.window.contentView() {
            root.layoutSubtreeIfNeeded();
            table::set(&root, old, table, late, mtm);
            if old.is_none() {
                // The arrow keys work at once.
                let list = table::list_in(&root, table);
                self.window.setInitialFirstResponder(list.as_deref());
                if let Some(list) = &list {
                    table::fit_columns(list);
                }
            }
        }
    }

    /// Brings the search and the filters to the state of the description.
    fn set_tools(&self, table: &Table, late: &mut Late) {
        for (view, row) in self.tools().iter().zip(&table.tools) {
            controls::set(view, &row.key, row.enabled, &row.control, late);
        }
    }

    /// The views in the toolbar.
    pub fn tools(&self) -> Vec<Retained<NSView>> {
        let items = self.window.toolbar().map(|toolbar| toolbar.items());
        let items = items.iter().flat_map(|items| items.iter());
        items
            .filter_map(|item| match item.downcast_ref::<NSSearchToolbarItem>() {
                Some(item) => Some(
                    Retained::into_super(item.searchField())
                        .into_super()
                        .into_super(),
                ),
                None => item.view(),
            })
            .collect()
    }

    fn toolbar(&self, mtm: MainThreadMarker) -> Retained<NSToolbar> {
        let toolbar = NSToolbar::initWithIdentifier(mtm.alloc(), &text(self.frame.surface.name()));
        toolbar.setDelegate(Some(ProtocolObject::from_ref(&*self.delegate)));
        toolbar.setAllowsUserCustomization(false);
        toolbar.setDisplayMode(NSToolbarDisplayMode::IconOnly);
        toolbar
    }

    pub fn content(&self) -> Option<Retained<NSView>> {
        self.window.contentView()
    }

    fn draw_form(&self, old: Option<&Form>, form: &Form, late: &mut Late, mtm: MainThreadMarker) {
        self.draw_toolbar(old, form, mtm);
        let title = match page(form) {
            Some(page) if form.pages.len() > 1 => &page.label,
            _ => &form.title,
        };
        self.window.setTitle(&text(title));
        let shape = |form: &Form| {
            (
                form.page.clone(),
                form::page_shape(sections(form)),
                form.buttons.clone(),
            )
        };
        let focus = Focus::of(&self.window);
        let old_root = self.window.contentView();
        let scrolled = old_root.as_ref().and_then(|root| form::scrolled(root));
        let grows = |old: &Form| {
            let is_same = old.page == form.page && old.buttons == form.buttons;
            let root = old_root.as_ref().filter(|_| is_same);
            root.is_some_and(|root| form::grow(root, sections(old), sections(form), mtm))
        };
        let same = old.is_some_and(|old| shape(old) == shape(form));
        let is_new = !same && old.is_none_or(|old| !grows(old));
        if is_new {
            let view = form::view(None, sections(form), &form.buttons, mtm);
            fill(&self.window, &view);
        }
        if let Some(root) = self.window.contentView() {
            if let Some(old) = old.filter(|_| !is_new) {
                form::update_menus(&root, sections(old), sections(form));
                if same
                    && form.reveals(old).is_empty()
                    && form::update_order(&root, sections(old), sections(form), late)
                {
                    return;
                }
            }
            form::set(&root, sections(form), late);
            controls::direction(&root, self.frame.is_rtl);
            // The focus can go back to a line of a list.
            root.layoutSubtreeIfNeeded();
            list::make_lines(&root);
            // Another page starts at its beginning.
            let is_same = old.is_some_and(|old| old.page == form.page);
            if is_same {
                focus.restore(&self.window, late);
            }
            fit(&self.window, root.fittingSize());
            if is_new && old.is_some() {
                start_at_the_first(&self.window, &root, !is_same);
            }
            if let Some(scrolled) = scrolled.filter(|_| is_new && is_same) {
                root.layoutSubtreeIfNeeded();
                form::scroll_to(&root, scrolled);
            }
            let reveals = old.map_or(&[][..], |old| form.reveals(old));
            if !reveals.is_empty() {
                root.layoutSubtreeIfNeeded();
                form::show(&root, reveals);
            }
        }
    }

    fn draw_toolbar(&self, old: Option<&Form>, form: &Form, mtm: MainThreadMarker) {
        if form.pages.len() < 2 {
            return;
        }
        let panes = |form: &Form| -> Vec<Page> {
            let pages = form.pages.iter().cloned();
            pages
                .map(|page| Page {
                    sections: Vec::new(),
                    ..page
                })
                .collect()
        };
        if old.map(panes) != Some(panes(form)) {
            // The order of toolbar items follows the system. Keep General
            // at the start when only the application changed direction.
            let system = NSApplication::sharedApplication(mtm).userInterfaceLayoutDirection();
            let system_rtl = system == objc2_app_kit::NSUserInterfaceLayoutDirection::RightToLeft;
            let mut pages = panes(form);
            if self.frame.is_rtl != system_rtl {
                pages.reverse();
            }
            self.delegate.ivars().pages.replace(pages);
            let toolbar = self.toolbar(mtm);
            toolbar.setDisplayMode(NSToolbarDisplayMode::IconAndLabel);
            self.window
                .setToolbarStyle(NSWindowToolbarStyle::Preference);
            self.window.setToolbar(Some(&toolbar));
            if self.frame.is_rtl != system_rtl {
                for item in toolbar.items() {
                    if item.itemIdentifier().to_string() == form.page.as_str() {
                        item.setVisibilityPriority(
                            objc2_app_kit::NSToolbarItemVisibilityPriorityHigh,
                        );
                    }
                }
            }
        }
        if let Some(toolbar) = self.window.toolbar() {
            toolbar.setSelectedItemIdentifier(Some(&text(form.page.as_str())));
        }
    }

    /// Brings the sheet to the state of the frame. Returns one that has to
    /// open.
    fn front(&mut self, late: &mut Late, mtm: MainThreadMarker) -> Option<Opens> {
        let wanted = self.frame.dialog.clone();
        if let (Some(front), Some(wanted)) = (&mut self.front, &wanted) {
            if front.dialog == *wanted {
                return None;
            }
            if let (Dialog::Sheet(old), Dialog::Sheet(new)) = (&front.dialog, wanted)
                && old.title == new.title
                && old.buttons == new.buttons
                && form::shape(&old.sections) == form::shape(&new.sections)
                && let Some(root) = front.window.contentView()
            {
                form::set(&root, &new.sections, late);
                fit(&front.window, root.fittingSize());
                front.dialog = wanted.clone();
                return None;
            }
        }
        self.end_front();
        let wanted = wanted?;
        let (front, opens) = match &wanted {
            Dialog::Alert(description) => {
                let alert = alert::describe(description, mtm);
                let front = Front {
                    dialog: wanted.clone(),
                    window: alert.window(),
                    _alert: Some(alert.clone()),
                };
                (front, Opens::Alert(alert, description.clone()))
            }
            Dialog::Sheet(sheet) => {
                let window = panel(&sheet.title, mtm);
                let view = form::view(Some(&sheet.title), &sheet.sections, &sheet.buttons, mtm);
                fill(&window, &view);
                form::set(&view, &sheet.sections, late);
                controls::direction(&view, self.frame.is_rtl);
                fit(&window, view.fittingSize());
                // The first thing to fill in has the focus.
                let first = sheet
                    .sections
                    .iter()
                    .flat_map(|section| &section.rows)
                    .find(|row| matches!(row.control, Control::Text(_)))
                    .and_then(|row| find(&view, row.key.as_str()));
                window.setInitialFirstResponder(first.as_deref());
                let front = Front {
                    dialog: wanted.clone(),
                    window: window.clone(),
                    _alert: None,
                };
                (front, Opens::Sheet(window))
            }
            Dialog::File(file) => {
                let panel = files::describe(file, mtm);
                let front = Front {
                    dialog: wanted.clone(),
                    window: Retained::into_super(panel.clone()).into_super(),
                    _alert: None,
                };
                (front, Opens::File(panel, file.key.clone()))
            }
        };
        self.front = Some(front);
        Some(opens)
    }

    fn end_front(&mut self) {
        if let Some(front) = self.front.take() {
            if front.window.isSheet() {
                self.window.endSheet(&front.window);
            }
            front.window.orderOut(None);
        }
    }
}

/// A sheet on its way to the screen.
enum Opens {
    Alert(Retained<NSAlert>, viareto_ui_model::Alert),
    Sheet(Retained<NSWindow>),
    File(Retained<NSSavePanel>, Key),
}

impl Opens {
    fn begin(self, surface: Surface, over: &NSWindow) {
        match self {
            Opens::Alert(alert, wanted) => {
                let shown = alert.window();
                let done = RcBlock::new(move |answer: NSModalResponse| {
                    answered(surface, &shown, &wanted, answer);
                });
                alert.beginSheetModalForWindow_completionHandler(over, Some(&done));
            }
            Opens::Sheet(sheet) => over.beginSheet_completionHandler(&sheet, None),
            // Another process of the system draws this panel, and it would come
            // to the user's screen from a window beside it. A test answers
            // the panel without that.
            Opens::File(..) if is_hidden() => {}
            Opens::File(panel, key) => {
                let shown = panel.clone();
                let done = RcBlock::new(move |answer: NSModalResponse| {
                    let file = files::chosen(&shown, answer);
                    // It is on the screen still, and the next sheet waits.
                    shown.orderOut(None);
                    picked(surface, &shown, &key, file);
                });
                panel.beginSheetModalForWindow_completionHandler(over, &done);
            }
        }
    }
}

/// The user answered an alert, which is off the screen now.
pub fn answered(
    surface: Surface,
    shown: &NSWindow,
    wanted: &viareto_ui_model::Alert,
    answer: NSModalResponse,
) {
    if ends(surface, shown)
        && let Some(key) = alert::pressed(wanted, answer)
    {
        press(surface, key.as_str(), Vec::new());
    }
}

/// The user chose a file, or canceled the panel.
pub fn picked(surface: Surface, shown: &NSWindow, key: &Key, file: Option<SelectedPath>) {
    if ends(surface, shown) {
        act(
            surface,
            match file {
                Some(file) => Action::Used(key.clone(), Change::Files(vec![file])),
                None => Action::Dismissed,
            },
        );
    }
}

/// Forgets the dialog in front. `false` when the application has closed it
/// itself, so that its answer does not count.
fn ends(surface: Surface, shown: &NSWindow) -> bool {
    let front = with(|state| {
        let mut windows = state.windows.iter_mut();
        let window = windows.find(|window| window.frame.surface == surface)?;
        window
            .front
            .take_if(|front| std::ptr::eq(&*front.window, shown))
    });
    front.is_some()
}

/// Changes the content and leaves the upper left corner where it is.
fn fill(window: &NSWindow, view: &NSView) {
    let corner = corner(window);
    window.setContentView(Some(view));
    window.setFrameTopLeftPoint(corner);
}

fn corner(window: &NSWindow) -> NSPoint {
    let frame = window.frame();
    NSPoint::new(frame.origin.x, frame.origin.y + frame.size.height)
}

/// Gives the window the size of its content. The upper left corner stays.
fn fit(window: &NSWindow, size: NSSize) {
    let Some(view) = window.contentView() else {
        return;
    };
    let now = view.frame().size;
    if (now.width - size.width).abs() < 0.5 && (now.height - size.height).abs() < 0.5 {
        return;
    }
    let corner = corner(window);
    window.setContentSize(size);
    window.setFrameTopLeftPoint(corner);
}

/// Tells the window where Tab starts. AppKit knows it for the first content
/// of a window only: with other content Tab does nothing until the user has
/// clicked a control. `takes_focus` gives the first control the focus as well,
/// as when a window opens, unless the user is in the toolbar.
fn start_at_the_first(window: &NSWindow, root: &NSView, takes_focus: bool) {
    window.recalculateKeyViewLoop();
    // The loop has the toolbar too, and may have it first.
    // SAFETY: the views of the loop belong to the window.
    let next = |view: &NSView| unsafe { view.nextValidKeyView() };
    let first = std::iter::successors(next(root), |view| next(view))
        .take(MOST_CONTROLS)
        .find(|view| view.isDescendantOf(root));
    window.setInitialFirstResponder(first.as_deref());
    let is_free = window
        .firstResponder()
        .is_none_or(|responder| responder.downcast::<NSWindow>().is_ok());
    if let Some(first) = first.filter(|_| takes_focus && is_free) {
        window.makeFirstResponder(Some(&first));
    }
}

/// The control with the focus, and what the user is doing in it.
struct Focus {
    first: Option<Retained<NSResponder>>,
    key: Option<String>,
    /// The text as typed, with the selected part.
    typed: Option<(String, NSRange)>,
}

/// The key of the control with the focus.
#[cfg(feature = "probe")]
pub fn focused(window: &NSWindow) -> Option<String> {
    Focus::of(window).key
}

impl Focus {
    fn of(window: &NSWindow) -> Focus {
        let first = window.firstResponder();
        let mut focus = Focus {
            first: first.clone(),
            key: None,
            typed: None,
        };
        let Some(view) = first.and_then(|first| first.downcast::<NSView>().ok()) else {
            return focus;
        };
        focus.key = view.identifier().map(|key| key.to_string());
        if let Some(editor) = view.downcast_ref::<NSTextView>() {
            focus.typed = Some((editor.string().to_string(), editor.selectedRange()));
            if editor.isFieldEditor() {
                // One editor serves all fields of a window. Its delegate is
                // the field.
                // SAFETY: the delegate is asked for and used at once.
                let field: Option<Retained<AnyObject>> = unsafe { msg_send![editor, delegate] };
                focus.key = field
                    .as_ref()
                    .and_then(|field| field.downcast_ref::<NSTextField>())
                    .and_then(|field| field.identifier())
                    .map(|key| key.to_string());
            }
        }
        focus
    }

    /// Gives the focus back when the view that had it is gone.
    fn restore(self, window: &NSWindow, late: &mut Late) {
        let now = window.firstResponder();
        let is_there = match (&now, &self.first) {
            (Some(now), Some(first)) => now == first,
            _ => false,
        };
        let (Some(key), Some(root)) = (self.key, window.contentView()) else {
            return;
        };
        if is_there {
            return;
        }
        let Some(view) = find(&root, &key) else {
            return;
        };
        window.makeFirstResponder(Some(&view));
        let Some((typed, selected)) = self.typed else {
            return;
        };
        let first = window.firstResponder();
        let Some(editor) = first
            .as_ref()
            .and_then(|first| first.downcast_ref::<NSTextView>())
        else {
            return;
        };
        if editor.string().to_string() != typed {
            editor.setString(&text(&typed));
            late.retain(|(other, _)| other.as_str() != key);
            late.push((key.as_str().into(), typed));
        }
        editor.setSelectedRange(selected);
    }
}

/// For the tests.
#[cfg(feature = "probe")]
impl Window {
    pub fn window(&self) -> Retained<NSWindow> {
        self.window.clone()
    }

    pub fn sheet(&self) -> Option<(Dialog, Retained<NSWindow>)> {
        self.front
            .as_ref()
            .map(|front| (front.dialog.clone(), front.window.clone()))
    }
}
