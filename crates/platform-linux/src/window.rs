//! A window with a form or a list to read. Several pages have a sidebar, as in
//! the settings of GNOME, and an editor has its buttons in the header bar.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{Align, gdk, glib};
use viareto_ui_model::{
    Action, Button, ButtonRole, Change, Content, Entry, Extent, Form, Frame, Key, Page, Signal,
    Surface,
};

use crate::dialog::Front;
use crate::field::{self, Late};
use crate::form::{self, Body, Focus};
use crate::images;
use crate::menu::Menu;
use crate::search::Finder;
use crate::shell::{act, on_main, press, report, with};
use crate::table;
use crate::tray;

/// The width below which the sidebar and the page are one after the other.
const NARROW: f64 = 560.0;
/// The least width of a window with one page.
const EDITOR: i32 = 480;
/// What stays free above and below the rows of an answer.
const AROUND: f64 = 12.0;

pub struct Window {
    pub frame: Frame,
    pub window: adw::ApplicationWindow,
    pub inside: Inside,
    pub front: Option<Front>,
    height: Height,
}

/// The height that the shell gave to a window. It is none that the user chose.
#[derive(Clone, Default)]
struct Height(Rc<Cell<Option<i32>>>);

/// What a window has in it, by the kind of its content.
pub enum Inside {
    Form(Rows),
    Table(table::View),
}

/// The parts of a window with a form.
pub struct Rows {
    layout: Layout,
    pub body: Option<Body>,
    /// The page and the row that the user chose in the search, until the page
    /// is there.
    wanted: Option<(Key, Key)>,
}

/// The parts around the rows.
struct Layout {
    /// Has the rows as its content.
    view: adw::ToolbarView,
    header: adw::HeaderBar,
    /// The menu of an application in GNOME, only in the settings.
    main_menu: Option<gtk::MenuButton>,
    bottom: gtk::Box,
    sidebar: Option<Sidebar>,
    /// The buttons as they were when they were made.
    buttons: Vec<(Button, gtk::Button)>,
}

/// Gives the settings a button with the menu of the tray while no panel shows
/// the icon, and takes it away again.
pub fn draw_main_menu() {
    let Some(this) = take(Surface::Settings) else {
        return;
    };
    if let Inside::Form(rows) = &this.inside {
        rows.layout.set_main_menu();
    }
    put(this);
}

struct Sidebar {
    split: adw::NavigationSplitView,
    list: gtk::ListBox,
    title: adw::NavigationPage,
    page: adw::NavigationPage,
    pages: Vec<(Key, String)>,
    finder: Finder,
}

fn page(form: &Form) -> Option<&Page> {
    form.pages.iter().find(|page| page.key == form.page)
}

/// Reads something from the form that a window has now.
pub fn read<T>(surface: Surface, what: impl FnOnce(&Form) -> Option<T>) -> Option<T> {
    with(|state| {
        let mut windows = state.windows.iter();
        let window = windows.find(|window| window.frame.surface == surface)?;
        match &window.frame.content {
            Content::Form(form) => what(form),
            _ => None,
        }
    })
}

/// The button that Escape stands for.
fn cancel(surface: Surface) -> Option<Key> {
    read(surface, |form| {
        let mut buttons = form.buttons.iter();
        let button = buttons.find(|button| button.role == ButtonRole::Cancel)?;
        Some(button.key.clone())
    })
}

/// Lets a screen reader say something that has happened in the window.
pub fn say(surface: Surface, words: &str) {
    let window = with(|state| {
        if surface == Surface::Picker {
            return Some(
                state
                    .picker
                    .as_ref()?
                    .window
                    .clone()
                    .upcast::<gtk::Widget>(),
            );
        }
        let mut windows = state.windows.iter();
        let window = windows.find(|window| window.frame.surface == surface)?;
        Some(window.window.clone().upcast())
    });
    if let Some(window) = window.filter(can_be_heard) {
        window.announce(words, gtk::AccessibleAnnouncementPriority::Medium);
    }
}

/// Without a bus for screen readers GTK describes the controls to a stand-in.
/// That one cannot announce anything, and GTK 4.14 and 4.18 crash when it is
/// asked to.
fn can_be_heard(window: &gtk::Widget) -> bool {
    let role = gtk::AccessibleRole::Window;
    let context = gtk::ATContext::create(role, window, &window.display());
    context.is_some_and(|context| context.type_().name() != "GtkTestATContext")
}

/// Takes a window out of the state. While it is out, its controls report
/// nothing, so the shell can change them.
fn take(surface: Surface) -> Option<Window> {
    with(|state| {
        let mut windows = state.windows.iter();
        let at = windows.position(|window| window.frame.surface == surface)?;
        Some(state.windows.swap_remove(at))
    })
}

fn put(window: Window) {
    with(|state| state.windows.push(window));
}

pub fn show(frame: Frame, token: Option<String>) {
    let surface = frame.surface;
    let Some(app) = with(|state| state.app.clone()) else {
        return;
    };
    let old = take(surface);
    // The same frame again asks for the window itself.
    let comes_forward = old
        .as_ref()
        .is_none_or(|old| old.frame.serial == frame.serial);
    let mut late = Late::new();
    let mut this = old.unwrap_or_else(|| Window::new(&app, frame.clone()));
    this.draw(frame, &mut late);
    this.fit_height();
    let window = this.window.clone();
    let opens = this.wants_front(&mut late);
    put(this);
    if comes_forward {
        if let Some(token) = token {
            window.set_startup_id(&token);
        }
        window.present();
    }
    if let Some(opens) = opens {
        opens.begin(surface, Some(&window), None);
    }
    for (key, typed) in late {
        act(surface, Action::Used(key, Change::Typed(typed)));
    }
}

/// Draws the rows again for a window that became narrow or wide.
fn refit(surface: Surface) {
    let Some(mut this) = take(surface) else {
        return;
    };
    let mut late = Late::new();
    if let (Inside::Form(rows), Content::Form(form)) = (&mut this.inside, &this.frame.content)
        && let (Some(body), Some(page)) = (&mut rows.body, page(form))
    {
        body.set(&page.sections, &mut late);
        rows.fit(&this.window);
        rows.reveal(&this.window, &form.page);
    }
    put(this);
    for (key, typed) in late {
        act(surface, Action::Used(key, Change::Typed(typed)));
    }
}

pub fn hide(surface: Surface) {
    let Some(mut this) = take(surface) else {
        return;
    };
    if let Some(front) = this.front.take() {
        front.end();
    }
    if let Inside::Table(table) = &this.inside {
        table.remember();
    }
    tell_size(surface, &this.window, &this.height);
    this.window.destroy();
}

/// Reports the size of the window when it is another one than before. One that
/// is as high as its rows has none yet.
fn tell_size(surface: Surface, window: &adw::ApplicationWindow, given: &Height) {
    let (width, height) = window.default_size();
    if given.0.get() == Some(height) {
        return;
    }
    let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
        return;
    };
    let extent = Extent { width, height };
    let is_new = with(|state| {
        let is_new = !state.sizes.contains(&(surface, extent));
        state.sizes.retain(|(of, _)| *of != surface);
        state.sizes.push((surface, extent));
        is_new
    });
    if is_new {
        report(Signal::Sized(surface, extent));
    }
}

/// Shows a row that the search has found.
pub fn go_to(surface: Surface, page: Key, row: Key) {
    let is_there = read(surface, |form| Some(form.page == page)) == Some(true);
    with(|state| {
        let mut windows = state.windows.iter_mut();
        let window = windows.find(|window| window.frame.surface == surface);
        if let Some(Inside::Form(rows)) = window.map(|window| &mut window.inside) {
            rows.wanted = Some((page.clone(), row));
        }
    });
    if is_there {
        refit(surface);
    } else {
        press(surface, &page);
    }
}

impl Window {
    fn new(app: &adw::Application, frame: Frame) -> Window {
        let surface = frame.surface;
        let (has_pages, is_editor) = match &frame.content {
            Content::Form(form) => (form.pages.len() > 1, form.pages.len() <= 1),
            _ => (false, false),
        };
        let across = |length| field::on_screen(length, gdk::Rectangle::width);
        let down = |length| field::on_screen(length, gdk::Rectangle::height);
        let window = adw::ApplicationWindow::builder()
            .application(app)
            // The lines of an editor have several controls next to each other.
            .width_request(across(if is_editor { EDITOR } else { 360 }))
            .height_request(294)
            .build();
        let known = with(|state| {
            state
                .sizes
                .iter()
                .find(|(of, _)| *of == surface)
                .map(|(_, extent)| *extent)
        });
        let points = |length| i32::try_from(length).unwrap_or(i32::MAX);
        let (width, height) = match known {
            Some(extent) => (points(extent.width), points(extent.height)),
            None if has_pages => (across(860), down(640)),
            None if !is_editor => (across(table::SIZE.0), down(table::SIZE.1)),
            // As high as the rows are, see `Window::fit_height`.
            None => (across(640), -1),
        };
        let given = Height::default();
        window.set_default_size(width, height);
        let inside = match &frame.content {
            Content::Table(table) => {
                let view = table::View::new(surface, table);
                window.set_content(Some(&view.root));
                Inside::Table(view)
            }
            _ => Inside::Form(Rows {
                layout: Layout::new(surface, &window, has_pages),
                body: None,
                wanted: None,
            }),
        };
        window.connect_close_request(move |_| {
            // The application closes the window, because something may still
            // have to be asked.
            act(surface, Action::Dismissed);
            glib::Propagation::Stop
        });
        // Escape does what "Cancel" does, after the control with the focus
        // had its turn.
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, typed, _, _| {
            match cancel(surface).filter(|_| typed == gdk::Key::Escape) {
                Some(key) => {
                    press(surface, &key);
                    glib::Propagation::Stop
                }
                None => glib::Propagation::Proceed,
            }
        });
        window.add_controller(keys);
        // The settings can have changed while another app was in front.
        window.connect_is_active_notify({
            let given = given.clone();
            move |window| {
                if window.is_active() {
                    report(Signal::Opening(surface));
                } else {
                    tell_size(surface, window, &given);
                }
            }
        });
        Window {
            frame,
            window,
            inside,
            front: None,
            height: given,
        }
    }

    /// Makes a new window as high as its rows are at its width, up to what the
    /// screen has. GTK by itself takes the height that they have without a
    /// limit for the width, where some texts need a line less.
    fn fit_height(&self) {
        let (width, height) = self.window.default_size();
        if height > 0 {
            return;
        }
        if let Some(content) = self.window.content() {
            let height_at = |width| content.measure(gtk::Orientation::Vertical, width).1;
            // Without a compositor the window has a border around its content,
            // which is the same on every side.
            let border = self.window.measure(gtk::Orientation::Vertical, -1).1 - height_at(-1);
            let height = height_at(width - border) + border;
            self.window.set_default_size(width, height);
            self.height.0.set(Some(height));
        }
    }

    fn draw(&mut self, frame: Frame, late: &mut Late) {
        match (&mut self.inside, &frame.content) {
            (Inside::Form(rows), Content::Form(form)) => {
                self.window.set_title(Some(&form.title));
                rows.draw(&self.window, &self.frame, frame.surface, form, late);
            }
            (Inside::Table(view), Content::Table(table)) => {
                self.window.set_title(Some(&table.title));
                view.set(table, late);
            }
            // A surface has one kind of content.
            _ => return,
        }
        self.frame = frame;
    }

    /// Brings the dialog to the state of the frame. Returns one that has to
    /// open.
    fn wants_front(&mut self, late: &mut Late) -> Option<crate::dialog::Opens> {
        let wanted = self.frame.dialog.as_ref();
        Front::change(&mut self.front, self.frame.surface, wanted, late)
    }
}

impl Rows {
    /// Brings the rows to the state of the form. `before` is the frame that
    /// they show.
    fn draw(
        &mut self,
        window: &adw::ApplicationWindow,
        before: &Frame,
        surface: Surface,
        form: &Form,
        late: &mut Late,
    ) {
        self.layout.set_pages(form);
        self.layout.set_main_menu();
        self.layout.set_buttons(surface, window, form);
        if let Some(page) = page(form) {
            let was = match &before.content {
                Content::Form(old) if self.body.is_some() => Some(old.page.clone()),
                _ => None,
            };
            let is_same_page = was.as_ref() == Some(&form.page);
            let sections = &page.sections;
            let fits = |body: &mut Body| body.shape == form::shape(sections) || body.grow(sections);
            if !is_same_page || !self.body.as_mut().is_some_and(fits) {
                // The focus and the place stay when only a row came or went.
                let focus = Focus::of(window).filter(|_| is_same_page);
                let place = self.body.as_ref().filter(|_| is_same_page);
                let place = place.map(|body| body.root.vadjustment().value());
                let mut body = Body::new(surface, &page.sections);
                body.set(&page.sections, late);
                self.layout.view.set_content(Some(&body.root));
                if let Some(focus) = focus {
                    focus.restore(window);
                }
                if let Some(place) = place {
                    keep_place(&body.root, place);
                }
                self.body = Some(body);
            } else if let Some(body) = &mut self.body {
                body.set(&page.sections, late);
            }
        }
        self.fit(window);
        self.reveal(window, &form.page);
        if let (Content::Form(old), Some(body)) = (&before.content, &self.body) {
            show_rows(&body.root, form.reveals(old));
        }
    }

    /// Scrolls to the row that the user chose in the search and gives it the
    /// keyboard, when its page is the one that is shown.
    fn reveal(&mut self, window: &adw::ApplicationWindow, shown: &Key) {
        let Some(body) = &self.body else { return };
        let Some((_, row)) = self.wanted.take_if(|(page, _)| page == shown) else {
            return;
        };
        let window = window.clone();
        let is_drawn = Cell::new(false);
        body.root.add_tick_callback(move |root, _| {
            // The rows have their places only after one frame.
            if !is_drawn.replace(true) {
                return glib::ControlFlow::Continue;
            }
            if let Some(row) = form::find(root, row.as_str()) {
                if let Some(view) = root.child().and_downcast::<gtk::Viewport>() {
                    view.scroll_to(&row, None);
                }
                if !row.grab_focus() {
                    row.child_focus(gtk::DirectionType::TabForward);
                }
                window.set_focus_visible(true);
            }
            glib::ControlFlow::Break
        });
    }

    /// Arranges the rows for the width of the window. They come as for a wide
    /// one.
    fn fit(&self, window: &adw::ApplicationWindow) {
        if let Some(body) = &self.body
            && window.current_breakpoint().is_some()
        {
            field::stack_buttons(&body.root);
        }
    }
}

/// Scrolls as little as it takes to have the rows in view, once they have
/// their size.
fn show_rows(root: &gtk::ScrolledWindow, rows: &[Key]) {
    if rows.is_empty() {
        return;
    }
    let rows = rows.to_vec();
    let is_drawn = Cell::new(false);
    root.add_tick_callback(move |root, _| {
        if !is_drawn.replace(true) {
            return glib::ControlFlow::Continue;
        }
        let place = root.vadjustment();
        let areas = rows
            .iter()
            .filter_map(|row| form::find(root, row.as_str())?.compute_bounds(root));
        let edges = areas.map(|area| {
            let top = place.value() + f64::from(area.y());
            (top, top + f64::from(area.height()))
        });
        if let Some((top, bottom)) = edges.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) {
            place.clamp_page(top - AROUND, bottom + AROUND);
        }
        glib::ControlFlow::Break
    });
}

/// Scrolls to where the page was, once the new rows have their size.
fn keep_place(root: &gtk::ScrolledWindow, place: f64) {
    let adjustment = root.vadjustment();
    let done = std::rc::Rc::new(std::cell::RefCell::new(None));
    let handler = adjustment.connect_changed({
        let done = done.clone();
        move |adjustment| {
            adjustment.set_value(place);
            if let Some(handler) = done.take() {
                adjustment.disconnect(handler);
            }
        }
    });
    done.replace(Some(handler));
}

impl Layout {
    fn new(surface: Surface, window: &adw::ApplicationWindow, has_pages: bool) -> Layout {
        let header = adw::HeaderBar::new();
        let bottom = gtk::Box::builder()
            .halign(Align::Center)
            .spacing(12)
            .margin_top(12)
            .margin_bottom(18)
            .visible(false)
            .build();
        let main_menu = (surface == Surface::Settings).then(|| {
            let button = gtk::MenuButton::builder()
                .icon_name("open-menu-symbolic")
                .primary(true)
                .visible(false)
                .build();
            form::mark(&button, "main-menu");
            header.pack_end(&button);
            button
        });
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.add_bottom_bar(&bottom);
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            NARROW,
            adw::LengthUnit::Sp,
        ));
        let sidebar = has_pages.then(|| Sidebar::new(surface, &narrow, &view));
        for is_narrow in [true, false] {
            let refit = move |_: &adw::Breakpoint| {
                // The window has the new width after this signal.
                on_main(move || refit(surface));
            };
            match is_narrow {
                true => narrow.connect_apply(refit),
                false => narrow.connect_unapply(refit),
            };
        }
        window.add_breakpoint(narrow);
        match &sidebar {
            Some(sidebar) => {
                window.set_content(Some(&sidebar.split));
                sidebar.finder.connect(surface, &sidebar.split);
            }
            None => window.set_content(Some(&view)),
        }
        Layout {
            view,
            header,
            main_menu,
            bottom,
            sidebar,
            buttons: Vec::new(),
        }
    }

    fn set_main_menu(&self) {
        let Some(button) = &self.main_menu else {
            return;
        };
        let tray = tray::missing();
        button.set_visible(tray.is_some());
        let Some(mut tray) = tray else { return };
        // The keys work in the menu of a panel only.
        for entry in &mut tray.entries {
            if let Entry::Command(command) = entry {
                command.shortcut = None;
            }
        }
        let menu = Menu::new(Surface::TrayMenu, &tray.entries, Vec::new());
        menu.attach(button);
        button.set_menu_model(Some(&menu.model));
        button.set_tooltip_text(Some(&tray.label));
        field::label(button, &tray.label);
    }

    fn set_pages(&mut self, form: &Form) {
        if let Some(sidebar) = &mut self.sidebar {
            sidebar.set(form);
        }
    }

    /// An editor has "Cancel" at the start of its header bar and "Save" at
    /// the end, in place of the buttons of the window. Without a button to
    /// cancel, the window keeps its own, and the others are below the rows.
    fn set_buttons(&mut self, surface: Surface, window: &adw::ApplicationWindow, form: &Form) {
        let is_same = self.buttons.len() == form.buttons.len()
            && form.buttons.iter().all(|new| {
                let mut old = self.buttons.iter();
                old.any(|(old, _)| (&old.key, old.role) == (&new.key, new.role))
            });
        if !is_same {
            for (_, button) in self.buttons.drain(..) {
                if let Some(bar) = button.parent().and_downcast::<gtk::Box>() {
                    if bar == self.bottom {
                        bar.remove(&button);
                    } else {
                        self.header.remove(&button);
                    }
                }
            }
            let cancels = form.buttons.iter().any(|b| b.role == ButtonRole::Cancel);
            self.header.set_show_start_title_buttons(!cancels);
            self.header.set_show_end_title_buttons(!cancels);
            // The last place of the header bar belongs to the main button.
            let mut buttons: Vec<&Button> = form.buttons.iter().collect();
            buttons.sort_by_key(|button| button.role != ButtonRole::Default);
            for description in buttons {
                let button = field::button(surface, description);
                if !cancels {
                    button.add_css_class("pill");
                    self.bottom.append(&button);
                } else if description.role == ButtonRole::Cancel {
                    self.header.pack_start(&button);
                } else {
                    self.header.pack_end(&button);
                }
                if description.role == ButtonRole::Default {
                    window.set_default_widget(Some(&button));
                }
                self.buttons.push((description.clone(), button));
            }
            self.bottom
                .set_visible(!cancels && !form.buttons.is_empty());
        }
        for (old, button) in &self.buttons {
            if let Some(new) = form.buttons.iter().find(|new| new.key == old.key) {
                field::set_button(button, new);
            }
        }
    }
}

impl Sidebar {
    fn new(surface: Surface, narrow: &adw::Breakpoint, content: &adw::ToolbarView) -> Sidebar {
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Browse)
            .css_classes(["navigation-sidebar"])
            .build();
        let scrolls = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&list)
            .build();
        let finder = Finder::new(surface, &scrolls);
        let title = adw::NavigationPage::builder()
            .title(surface.name())
            .child(&finder.root)
            .build();
        let page = adw::NavigationPage::builder()
            .title(surface.name())
            .child(content)
            .build();
        let split = adw::NavigationSplitView::builder()
            .sidebar(&title)
            .content(&page)
            .min_sidebar_width(180.0)
            .max_sidebar_width(240.0)
            .show_content(true)
            .build();
        narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
        list.connect_row_selected(move |_, row| {
            // The list also reports the page that is there already, when it
            // gets the focus.
            let chosen = row.map(|row| Key::new(row.widget_name().as_str()));
            if let Some(chosen) = chosen
                && read(surface, |form| Some(form.page != chosen)) == Some(true)
            {
                press(surface, &chosen);
            }
        });
        // By itself the list gives Tab to the next page, and so opens it.
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed({
            let (split, page) = (split.clone(), page.clone());
            let search = finder.button.clone();
            move |_, typed, _, held| {
                let back = held.contains(gdk::ModifierType::SHIFT_MASK);
                let has_moved = match typed {
                    gdk::Key::Tab | gdk::Key::KP_Tab if !back && !split.is_collapsed() => {
                        page.child_focus(gtk::DirectionType::TabForward)
                    }
                    gdk::Key::Tab | gdk::Key::KP_Tab | gdk::Key::ISO_Left_Tab => {
                        search.grab_focus()
                    }
                    _ => false,
                };
                match has_moved {
                    true => glib::Propagation::Stop,
                    false => glib::Propagation::Proceed,
                }
            }
        });
        list.add_controller(keys);
        // In a narrow window the page takes the place of the list.
        list.connect_row_activated({
            let split = split.clone();
            move |_, _| split.set_show_content(true)
        });
        Sidebar {
            split,
            list,
            title,
            page,
            pages: Vec::new(),
            finder,
        }
    }

    fn set(&mut self, form: &Form) {
        self.title.set_title(&form.title);
        self.finder.set(form);
        let pages: Vec<(Key, String)> = form
            .pages
            .iter()
            .map(|page| (page.key.clone(), page.label.clone()))
            .collect();
        if self.pages != pages {
            self.list.remove_all();
            for page in &form.pages {
                let line = gtk::Box::builder().spacing(12).build();
                if let Some(icon) = &page.icon {
                    line.append(&images::image(icon, 16));
                }
                let text = gtk::Label::builder().label(&page.label).xalign(0.0).build();
                line.append(&text);
                let row = gtk::ListBoxRow::builder().child(&line).build();
                field::name(&row, &page.key);
                field::label(&row, &page.label);
                self.list.append(&row);
            }
            self.pages = pages;
        }
        let at = form.pages.iter().position(|page| page.key == form.page);
        let row = at
            .and_then(|at| i32::try_from(at).ok())
            .and_then(|at| self.list.row_at_index(at));
        if self.list.selected_row() != row {
            self.list.select_row(row.as_ref());
        }
        if let Some(page) = page(form) {
            self.page.set_title(&page.label);
        }
    }
}
