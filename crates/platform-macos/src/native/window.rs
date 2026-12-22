//! A window with a form: the settings, an editor, the welcome window. Several
//! pages are a toolbar of panes. A dialog is a sheet of the window.

use std::cell::RefCell;
use std::path::PathBuf;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAlert, NSApplication, NSBackingStoreType, NSModalResponse, NSResponder, NSSavePanel,
    NSTextField, NSTextView, NSToolbar, NSToolbarDelegate, NSToolbarDisplayMode, NSToolbarItem,
    NSUserInterfaceItemIdentification as _, NSView, NSWindow, NSWindowDelegate, NSWindowStyleMask,
    NSWindowToolbarStyle,
};
use objc2_foundation::{
    NSArray, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRange, NSRect, NSSize, NSString,
};
use viareto_ui_model::{
    Action, Change, Content, Control, Dialog, Form, Frame, Key, Page, Section, Signal, Surface,
};

use super::controls::{Late, find};
use super::{act, alert, files, form, images, is_hidden, list, press, report, text, with};

pub struct Window {
    pub frame: Frame,
    window: Retained<NSWindow>,
    delegate: Retained<Keeper>,
    /// The sheet in front.
    front: Option<Front>,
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
    }

    unsafe impl NSToolbarDelegate for Keeper {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn item(&self, _: &NSToolbar, key: &NSString, _: bool) -> Option<Retained<NSToolbarItem>> {
            self.pane(key)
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

    fn keys(&self) -> Retained<NSArray<NSString>> {
        let pages = self.ivars().pages.borrow();
        let keys: Vec<_> = pages.iter().map(|page| text(page.key.as_str())).collect();
        NSArray::from_retained_slice(&keys)
    }
}

/// The surface that a view belongs to.
pub fn surface_of(view: &NSView) -> Option<Surface> {
    let of = view.window()?;
    with(|state| {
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
    let Content::Form(form) = &frame.content else {
        return;
    };
    let surface = frame.surface;
    let old = take(surface);
    // The same frame again asks for the window itself.
    let comes_forward = old
        .as_ref()
        .is_none_or(|old| old.frame.serial == frame.serial);
    let mut late = Late::new();
    let mut this = match old {
        Some(mut old) => {
            let Content::Form(before) = &old.frame.content else {
                return;
            };
            old.draw(Some(before), form, &mut late, mtm);
            old.frame = frame;
            old
        }
        None => {
            let new = Window::new(frame.clone(), mtm);
            new.draw(None, form, &mut late, mtm);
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

pub fn hide(surface: Surface) {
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
        if let (Content::Form(form), Some(root)) =
            (&window.frame.content, window.window.contentView())
        {
            form::set(&root, sections(form), &mut late);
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
        // The page may be another one than at that time.
        if let Some(size) = content {
            fit(&self.window, size);
        }
    }

    fn draw(&self, old: Option<&Form>, form: &Form, late: &mut Late, mtm: MainThreadMarker) {
        self.draw_toolbar(old, form, mtm);
        let title = match page(form) {
            Some(page) if form.pages.len() > 1 => &page.label,
            _ => &form.title,
        };
        self.window.setTitle(&text(title));
        let shape = |form: &Form| {
            (
                form.page.clone(),
                form::shape(sections(form)),
                form.buttons.clone(),
            )
        };
        let focus = Focus::of(&self.window);
        let old_root = self.window.contentView();
        let scrolled = old_root.and_then(|root| form::scrolled(&root));
        let is_new = old.is_none_or(|old| shape(old) != shape(form));
        if is_new {
            let view = form::view(None, sections(form), &form.buttons, mtm);
            fill(&self.window, &view);
        }
        if let Some(root) = self.window.contentView() {
            form::set(&root, sections(form), late);
            // The focus can go back to a line of a list.
            root.layoutSubtreeIfNeeded();
            list::make_lines(&root);
            // Another page starts at its beginning.
            let is_same = old.is_some_and(|old| old.page == form.page);
            if is_same {
                focus.restore(&self.window, late);
            }
            fit(&self.window, root.fittingSize());
            if let Some(scrolled) = scrolled.filter(|_| is_new && is_same) {
                root.layoutSubtreeIfNeeded();
                form::scroll_to(&root, scrolled);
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
            self.delegate.ivars().pages.replace(panes(form));
            let toolbar =
                NSToolbar::initWithIdentifier(mtm.alloc(), &text(self.frame.surface.name()));
            toolbar.setDelegate(Some(ProtocolObject::from_ref(&*self.delegate)));
            toolbar.setAllowsUserCustomization(false);
            toolbar.setDisplayMode(NSToolbarDisplayMode::IconAndLabel);
            self.window
                .setToolbarStyle(NSWindowToolbarStyle::Preference);
            self.window.setToolbar(Some(&toolbar));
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
pub fn picked(surface: Surface, shown: &NSWindow, key: &Key, file: Option<PathBuf>) {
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

/// The control with the focus, and what the user is doing in it.
struct Focus {
    first: Option<Retained<NSResponder>>,
    key: Option<String>,
    /// The text as typed, with the selected part.
    typed: Option<(String, NSRange)>,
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
