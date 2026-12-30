//! Reads and uses the windows the way a person does, for the tests. They are
//! on the screen meanwhile.

use std::path::Path;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gio, glib};
use viareto_ui_model::{Choice, Signal, Surface};

use crate::picker::Panel;
use crate::window::Inside;
use crate::{NoDisplay, field, form, link, shell, table, tray_menu};

pub struct Probe(());

impl Probe {
    /// Prepares the shell. It gets its turn only in [`Probe::wait`].
    pub fn start(report: impl Fn(Signal) + 'static) -> Result<Probe, NoDisplay> {
        let app = shell::prepare(report)?;
        // Nothing moves, so nothing has to be waited for.
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_enable_animations(false);
        }
        app.register(None::<&gio::Cancellable>)
            .map_err(|error| NoDisplay(error.to_string()))?;
        let panel = Panel::new(&app);
        shell::with(|state| state.picker = Some(panel));
        Ok(Probe(()))
    }

    /// Lets the shell work.
    pub fn wait(&self, duration: Duration) {
        let context = glib::MainContext::default();
        let end = Instant::now() + duration;
        while Instant::now() < end {
            if !context.iteration(false) {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    pub fn dark(&self, is_dark: bool) {
        adw::StyleManager::default().set_color_scheme(match is_dark {
            true => adw::ColorScheme::ForceDark,
            false => adw::ColorScheme::ForceLight,
        });
    }

    /// The size of the texts that the user has set for the whole desktop.
    pub fn text_scale(&self, scale: f64) {
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_xft_dpi((96.0 * 1024.0 * scale) as i32);
        }
    }

    /// How many pixels a point of the screen has.
    pub fn scale(&self) -> i32 {
        let monitors = gtk::gdk::Display::default().map(|display| display.monitors());
        let first =
            monitors.and_then(|monitors| monitors.item(0)?.downcast::<gtk::gdk::Monitor>().ok());
        first.map_or(1, |monitor| monitor.scale_factor())
    }

    fn window(&self, surface: Surface) -> Option<gtk::Window> {
        shell::with(|state| {
            if surface == Surface::Picker {
                let panel = state.picker.as_ref()?;
                return Some(panel.window.clone().upcast());
            }
            let mut windows = state.windows.iter();
            let window = windows.find(|window| window.frame.surface == surface)?;
            Some(window.window.clone().upcast())
        })
    }

    /// The dialog in front, or else the window.
    fn front(&self, surface: Surface) -> Option<gtk::Widget> {
        let dialog = shell::with(|state| {
            if surface == Surface::TrayMenu {
                return state.tray.as_ref()?.front.as_ref()?.widget().cloned();
            }
            let mut windows = state.windows.iter();
            let window = windows.find(|window| window.frame.surface == surface)?;
            window.front.as_ref()?.widget().cloned()
        });
        dialog
            .map(Cast::upcast)
            .or_else(|| self.window(surface).map(Cast::upcast))
    }

    pub fn is_open(&self, surface: Surface) -> bool {
        self.window(surface)
            .is_some_and(|window| window.is_visible())
    }

    pub fn has(&self, surface: Surface, key: &str) -> bool {
        let front = self.front(surface);
        front.is_some_and(|root| form::find(&root, key).is_some())
    }

    /// The title of the window, and a line for each text and control.
    pub fn read(&self, surface: Surface) -> (String, Vec<String>) {
        let title = self.window(surface).and_then(|window| window.title());
        let mut lines = Vec::new();
        if let Some(front) = self.front(surface) {
            read(&front, &mut lines);
        }
        (title.unwrap_or_default().into(), lines)
    }

    /// Presses a button, a page of the sidebar or a switch, or Return in the
    /// field of the search. `false` when it is not there or is disabled.
    pub fn press(&self, surface: Surface, key: &str) -> bool {
        let found = self.front(surface).and_then(|root| form::find(&root, key));
        let Some(widget) = found.filter(|widget| widget.is_sensitive()) else {
            return false;
        };
        if let Some(check) = widget.downcast_ref::<gtk::CheckButton>() {
            check.set_active(!check.is_active());
        } else if let Some(button) = widget.downcast_ref::<gtk::Button>() {
            button.emit_clicked();
        } else if let Some(row) = widget.downcast_ref::<adw::SwitchRow>() {
            row.set_active(!row.is_active());
        } else if let Some(switch) = widget.downcast_ref::<gtk::Switch>() {
            switch.set_active(!switch.is_active());
        } else if let Some(entry) = widget.downcast_ref::<gtk::SearchEntry>() {
            entry.emit_activate();
        } else if let Some(row) = widget.downcast_ref::<gtk::ListBoxRow>() {
            let Some(list) = widget.parent().and_downcast::<gtk::ListBox>() else {
                return false;
            };
            if list.selection_mode() == gtk::SelectionMode::None {
                return row.activate();
            }
            list.unselect_all();
            list.select_row(Some(row));
        } else {
            return false;
        }
        true
    }

    /// Chooses the option with this name.
    pub fn select(&self, surface: Surface, key: &str, option: &str) -> bool {
        let Some(widget) = self.front(surface).and_then(|root| form::find(&root, key)) else {
            return false;
        };
        let (row, list) = (
            widget.downcast_ref::<adw::ComboRow>(),
            widget.downcast_ref::<gtk::DropDown>(),
        );
        let model = row
            .and_then(ComboRowExt::model)
            .or_else(|| list.and_then(gtk::DropDown::model));
        let Some(at) = model.and_then(|model| {
            (0..model.n_items()).find(|at| name_of(model.item(*at)).as_deref() == Some(option))
        }) else {
            return false;
        };
        if let Some(row) = row {
            row.set_selected(at);
        }
        if let Some(list) = list {
            list.set_selected(at);
        }
        true
    }

    /// Gives the focus to a control.
    pub fn focus(&self, surface: Surface, key: &str) -> bool {
        self.front(surface)
            .and_then(|root| form::find(&root, key))
            .is_some_and(|widget| widget.grab_focus())
    }

    /// The key of the control with the focus, and the cursor in its text.
    pub fn focused(&self, surface: Surface) -> Option<(String, Option<i32>)> {
        form::Focus::of(&self.window(surface)?).map(form::Focus::into_parts)
    }

    /// The line of the picker with the link, and the one below it.
    pub fn link(&self) -> (Option<String>, String) {
        shell::with(|state| {
            let panel = state.picker.as_ref()?;
            Some(panel.lines())
        })
        .unwrap_or_default()
    }

    /// From now on the code beside the picker stays without a click.
    pub fn nobody_clicks(&self) {
        link::NOBODY_CLICKS.set(true);
    }

    /// What a screen reader says for the code beside the picker, and how wide
    /// its picture is.
    pub fn code(&self) -> Option<(String, i32)> {
        shell::with(|state| state.picker.as_ref()?.shown_code())
    }

    /// The key of the entry that the picker marks as the one for Return.
    pub fn marked(&self, surface: Surface) -> Option<String> {
        fn marked(widget: &gtk::Widget) -> Option<String> {
            if widget.has_css_class("viareto-home") {
                return Some(widget.widget_name().into());
            }
            let mut child = widget.first_child();
            while let Some(widget) = child {
                if let Some(found) = marked(&widget) {
                    return Some(found);
                }
                child = widget.next_sibling();
            }
            None
        }
        marked(self.window(surface)?.upcast_ref())
    }

    /// The widget that has the focus. One that was replaced by one that looks
    /// the same is another one.
    pub fn holder(&self, surface: Surface) -> Option<gtk::Widget> {
        RootExt::focus(&self.window(surface)?)
    }

    /// Types at the cursor of the field with the focus.
    pub fn write(&self, surface: Surface, typed: &str) -> bool {
        let focus = self
            .window(surface)
            .and_then(|window| GtkWindowExt::focus(&window));
        let Some(widget) = focus else {
            return false;
        };
        if let Some(view) = widget.downcast_ref::<gtk::TextView>() {
            return view.buffer().insert_interactive_at_cursor(typed, true);
        }
        let Some(text) = widget.dynamic_cast_ref::<gtk::Editable>() else {
            return false;
        };
        let mut at = text.position();
        text.insert_text(typed, &mut at);
        text.set_position(at);
        true
    }

    pub fn written(&self, surface: Surface, key: &str) -> Option<String> {
        let widget = form::find(&self.front(surface)?, key)?;
        if let Some(view) = widget.downcast_ref::<gtk::TextView>() {
            return Some(field::content(&view.buffer()));
        }
        let text = widget.dynamic_cast_ref::<gtk::Editable>()?;
        Some(text.text().into())
    }

    /// Opens the line of a list, as a double click does.
    pub fn open_line(&self, surface: Surface, key: &str) -> bool {
        if let Some((view, rows)) = self.table(surface) {
            let at = table::find(&rows, key);
            if let Some(at) = at {
                view.emit_by_name::<()>("activate", &[&at]);
            }
            return at.is_some();
        }
        let row = self.front(surface).and_then(|root| form::find(&root, key));
        let list = row
            .as_ref()
            .and_then(WidgetExt::parent)
            .and_downcast::<gtk::ListBox>();
        let (Some(row), Some(list)) = (row.and_downcast::<gtk::ListBoxRow>(), list) else {
            return false;
        };
        list.emit_by_name::<()>("row-activated", &[&row]);
        true
    }

    /// The list of a window with one, and its lines.
    fn table(&self, surface: Surface) -> Option<(gtk::ColumnView, gtk::MultiSelection)> {
        shell::with(|state| {
            let mut windows = state.windows.iter();
            let window = windows.find(|window| window.frame.surface == surface)?;
            match &window.inside {
                Inside::Table(view) => Some(view.parts()),
                Inside::Form(_) => None,
            }
        })
    }

    /// Selects these lines of a list to read, and no others.
    pub fn select_lines(&self, surface: Surface, keys: &[&str]) -> bool {
        let Some((_, selection)) = self.table(surface) else {
            return false;
        };
        let rows = gtk::Bitset::new_empty();
        for at in keys.iter().filter_map(|key| table::find(&selection, key)) {
            rows.add(at);
        }
        selection.set_selection(&rows, &gtk::Bitset::new_range(0, selection.n_items()))
    }

    /// Scrolls to a line of a list to read, and gives it the focus.
    pub fn go_to_line(&self, surface: Surface, key: &str) -> bool {
        let found = self.table(surface);
        let found = found.and_then(|(view, rows)| Some((view, table::find(&rows, key)?)));
        if let Some((view, at)) = &found {
            view.scroll_to(*at, None, gtk::ListScrollFlags::FOCUS, None);
        }
        found.is_some()
    }

    /// The key of the line of a list to read that has the focus.
    pub fn focused_line(&self, surface: Surface) -> Option<String> {
        let focus = GtkWindowExt::focus(&self.window(surface)?)?;
        Some(table::key_of(&focus)?.to_string())
    }

    /// Where a control is in its window: left, top, width and height. `None`
    /// when it is not there or is scrolled out of view.
    pub fn bounds(&self, surface: Surface, key: &str) -> Option<[i32; 4]> {
        let window = self.window(surface)?;
        let widget = form::find(&self.front(surface)?, key)?;
        let bounds = widget.compute_bounds(&window)?;
        let sides = [bounds.x(), bounds.y(), bounds.width(), bounds.height()];
        widget
            .is_mapped()
            .then(|| sides.map(|side| side.round() as i32))
    }

    fn find_label(
        &self,
        surface: Surface,
        matches: impl Fn(&gtk::Label) -> bool,
    ) -> Option<gtk::Label> {
        fn find(widget: &gtk::Widget, matches: &dyn Fn(&gtk::Label) -> bool) -> Option<gtk::Label> {
            if let Some(label) = widget.downcast_ref::<gtk::Label>()
                && label.is_mapped()
                && matches(label)
            {
                return Some(label.clone());
            }
            let mut child = widget.first_child();
            while let Some(widget) = child {
                if let Some(found) = find(&widget, matches) {
                    return Some(found);
                }
                child = widget.next_sibling();
            }
            None
        }
        find(&self.front(surface)?, &matches)
    }

    /// The first visible label that the installed fonts cannot draw.
    pub fn missing_glyphs(&self, surface: Surface) -> Option<String> {
        self.find_label(surface, |label| label.layout().unknown_glyphs_count() > 0)
            .map(|label| label.text().to_string())
    }

    /// The layout, unlike the text of the label, knows what got cut off.
    pub fn full_text(&self, surface: Surface, text: &str) -> bool {
        self.find_label(surface, |label| label.text() == text)
            .is_some_and(|label| {
                let layout = label.layout();
                !layout.is_ellipsized() && layout.line_count() == 1
            })
    }

    /// The left edge of a label with these words.
    pub fn left_of_text(&self, surface: Surface, text: &str) -> Option<i32> {
        let window = self.window(surface)?;
        let label = self.find_label(surface, |label| label.text() == text)?;
        Some(label.compute_bounds(&window)?.x().round() as i32)
    }

    /// The entries in the menu of a line, by section.
    pub fn line_menu(&self, surface: Surface, key: &str) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(model) = self.menu_model(surface, key) {
            read_menu(&model, &mut lines);
        }
        lines
    }

    pub fn choose_in_line(&self, surface: Surface, key: &str, label: &str) -> bool {
        let row = self.front(surface).and_then(|root| form::find(&root, key));
        let action = self
            .menu_model(surface, key)
            .and_then(|model| action_of(&model, label));
        match (row, action) {
            (Some(row), Some(action)) => {
                row.activate_action(&action, None::<&glib::Variant>).is_ok()
            }
            _ => false,
        }
    }

    pub fn is_visible(&self, surface: Surface, key: &str) -> bool {
        let widget = self.window(surface).and_then(|root| form::find(&root, key));
        widget.is_some_and(|widget| widget.is_visible())
    }

    /// The entries in the menu of a button.
    pub fn menu_of(&self, surface: Surface, button: &str) -> Vec<String> {
        let mut lines = Vec::new();
        let button = self
            .window(surface)
            .and_then(|root| form::find(&root, button));
        let button = button.and_downcast::<gtk::MenuButton>();
        if let Some(model) = button.and_then(|button| button.menu_model()) {
            read_menu(&model, &mut lines);
        }
        lines
    }

    /// Chooses an entry in the menu of a button.
    pub fn choose_in(&self, surface: Surface, button: &str, label: &str) -> bool {
        let button = self
            .window(surface)
            .and_then(|root| form::find(&root, button));
        let button = button.and_downcast::<gtk::MenuButton>();
        let Some(button) = button else { return false };
        let action = button
            .menu_model()
            .and_then(|model| action_of(&model, label));
        action.is_some_and(|action| {
            button
                .activate_action(&action, None::<&glib::Variant>)
                .is_ok()
        })
    }

    /// The entries of the menu that a shortcut has opened, while it is on the
    /// screen.
    pub fn opened_menu(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(model) = tray_menu::shown() {
            read_menu(&model, &mut lines);
        }
        lines
    }

    fn menu_model(&self, surface: Surface, key: &str) -> Option<gio::MenuModel> {
        let button = form::find(&self.front(surface)?, &format!("{key}/menu"))?;
        button.downcast_ref::<gtk::MenuButton>()?.menu_model()
    }

    /// Answers the question in front.
    pub fn answer(&self, surface: Surface, key: &str) -> bool {
        let front = self.front(surface).and_downcast::<adw::AlertDialog>();
        front.is_some_and(|alert| {
            alert.emit_by_name::<()>("response", &[&key]);
            true
        })
    }

    /// Asks the window or the dialog in front to close, as Escape does.
    pub fn close(&self, surface: Surface) {
        let front = self.front(surface);
        if let Some(dialog) = front.and_downcast_ref::<adw::Dialog>() {
            dialog.close();
        } else if let Some(window) = self.window(surface) {
            window.close();
        }
    }

    /// Gives the window a size, and waits until the desktop has done it.
    pub fn resize(&self, surface: Surface, width: i32, height: i32) {
        let Some(window) = self.window(surface) else {
            return;
        };
        window.set_default_size(width, height);
        let start = Instant::now();
        while (window.width(), window.height()) != (width, height)
            && start.elapsed() < Duration::from_secs(5)
        {
            self.wait(Duration::from_millis(20));
        }
    }

    /// The corner and the size of the window on the screen, without its
    /// shadow. X11 only.
    pub fn area(&self, surface: Surface) -> Option<[i32; 4]> {
        crate::x11::area_of(&self.window(surface)?)
    }

    fn page(&self, surface: Surface) -> Option<gtk::ScrolledWindow> {
        shell::with(|state| {
            let mut windows = state.windows.iter();
            let window = windows.find(|window| window.frame.surface == surface)?;
            let Inside::Form(rows) = &window.inside else {
                return None;
            };
            Some(rows.body.as_ref()?.root.clone())
        })
    }

    /// Whether the whole height of the row fits inside the visible page.
    pub fn row_in_view(&self, surface: Surface, key: &str) -> bool {
        let Some(page) = self.page(surface) else {
            return false;
        };
        let Some(row) = form::find(&page, key).filter(|row| row.is_mapped()) else {
            return false;
        };
        row.compute_bounds(&page).is_some_and(|bounds| {
            bounds.height() > 0.0
                && bounds.y() >= 0.0
                && f64::from(bounds.y() + bounds.height()) <= page.vadjustment().page_size()
        })
    }

    /// How much of the page is out of view.
    pub fn hidden_height(&self, surface: Surface) -> Option<f64> {
        let place = self.page(surface)?.vadjustment();
        Some(place.upper() - place.page_size())
    }

    /// The width below which the rows of the page would be cut off.
    pub fn least_width(&self, surface: Surface) -> Option<i32> {
        Some(
            self.page(surface)?
                .measure(gtk::Orientation::Horizontal, -1)
                .0,
        )
    }

    /// The names of the symbols that the program would have to do without in
    /// this icon theme.
    pub fn missing_symbols(&self, theme: &str) -> Vec<&'static str> {
        use viareto_ui_model::Symbol::*;
        let Some(display) = gtk::gdk::Display::default() else {
            return Vec::new();
        };
        let settings = gtk::Settings::for_display(&display);
        let before = settings.gtk_icon_theme_name();
        settings.set_gtk_icon_theme_name(Some(theme));
        let theme = gtk::IconTheme::for_display(&display);
        let names = [
            Add,
            Remove,
            Edit,
            Duplicate,
            Copy,
            Share,
            Open,
            Ask,
            PrivateWindow,
            NewWindow,
            Browser,
            App,
            Rule,
            Mode,
            Script,
            Link,
            Keyboard,
            History,
            Log,
            Settings,
            Advanced,
            Info,
            Success,
            Warning,
            Error,
        ]
        .into_iter()
        .map(crate::images::symbol)
        .chain([crate::images::HANDLE]);
        let missing = names.filter(|name| !theme.has_icon(name)).collect();
        settings.set_gtk_icon_theme_name(before.as_deref());
        missing
    }

    /// Takes a picture of the window, or of the whole desktop where a program
    /// for that is known.
    pub fn shoot(&self, surface: Surface, file: &Path) {
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is there");
        if let Some(camera) = std::env::var_os("VIARETO_TEST_CAMERA") {
            // The desktop may still move the window into its place.
            self.wait(Duration::from_millis(700));
            let mut camera = std::process::Command::new(camera);
            let taken = camera.arg(file).status();
            assert!(taken.is_ok_and(|status| status.success()), "no picture");
        } else {
            self.photograph(surface, file).expect("a picture");
        }
        println!("{}", file.display());
    }

    /// Writes a picture of the window as it is drawn on the screen.
    pub fn photograph(&self, surface: Surface, file: &Path) -> Result<(), String> {
        let window = self.window(surface).ok_or("the window is not open")?;
        let paintable = gtk::WidgetPaintable::new(Some(&window));
        let (width, height) = (window.width(), window.height());
        let snapshot = gtk::Snapshot::new();
        paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
        let node = snapshot.to_node().ok_or("the window has no picture")?;
        let renderer = window.renderer().ok_or("the window is not drawn")?;
        let texture = renderer.render_texture(node, None);
        texture.save_to_png(file).map_err(|error| error.to_string())
    }
}

fn name_of(item: Option<glib::Object>) -> Option<String> {
    let item = item?.downcast::<glib::BoxedAnyObject>().ok()?;
    let choice = item.try_borrow::<Choice>().ok()?;
    Some(choice.label.clone())
}

fn read_menu(model: &gio::MenuModel, lines: &mut Vec<String>) {
    for at in 0..model.n_items() {
        let label = model
            .item_attribute_value(at, "label", None)
            .and_then(|label| label.get::<String>());
        if let Some(section) = model.item_link(at, "section") {
            lines.extend(label.map(|label| format!("# {label}")));
            read_menu(&section, lines);
        } else if let Some(submenu) = model.item_link(at, "submenu") {
            lines.extend(label.map(|label| format!("{label} >")));
            read_menu(&submenu, lines);
        } else {
            lines.extend(label);
        }
    }
}

fn action_of(model: &gio::MenuModel, wanted: &str) -> Option<String> {
    (0..model.n_items()).find_map(|at| {
        for link in ["section", "submenu"] {
            if let Some(inner) = model.item_link(at, link) {
                return action_of(&inner, wanted);
            }
        }
        let text = |name| {
            model
                .item_attribute_value(at, name, None)
                .and_then(|value| value.get::<String>())
        };
        (text("label").as_deref() == Some(wanted)).then(|| text("action"))?
    })
}

/// A line for each text and control below a widget, in reading order.
/// The texts in a control.
fn inner(of: &gtk::Widget) -> String {
    let mut lines = Vec::new();
    let mut child = of.first_child();
    while let Some(widget) = child {
        read(&widget, &mut lines);
        child = widget.next_sibling();
    }
    lines.join(" ")
}

fn read(widget: &gtk::Widget, lines: &mut Vec<String>) {
    if !widget.is_visible() {
        return;
    }
    let end = match widget.is_sensitive() {
        true => "",
        false => " (disabled)",
    };
    let subtitle = |row: &adw::ActionRow, lines: &mut Vec<String>| {
        lines.extend(
            row.subtitle()
                .filter(|text| !text.is_empty())
                .map(Into::into),
        );
    };
    let mark = |on: bool| if on { "[x]" } else { "[ ]" };
    if let Some(row) = widget.downcast_ref::<adw::SwitchRow>() {
        lines.push(format!("{} {}{end}", mark(row.is_active()), row.title()));
        subtitle(row.upcast_ref(), lines);
        return;
    }
    if let Some(row) = widget.downcast_ref::<adw::ComboRow>() {
        let chosen = name_of(row.selected_item()).unwrap_or_default();
        lines.push(format!("{} = {chosen}{end}", row.title()));
        subtitle(row.upcast_ref(), lines);
        return;
    }
    if let Some(list) = widget.downcast_ref::<gtk::DropDown>() {
        let chosen = name_of(list.selected_item()).unwrap_or_default();
        lines.push(format!("= {chosen}{end}"));
        return;
    }
    if let Some(switch) = widget.downcast_ref::<gtk::Switch>() {
        lines.push(format!("{}{end}", mark(switch.is_active())));
        return;
    }
    if let Some(check) = widget.downcast_ref::<gtk::CheckButton>() {
        let mark = match check.is_inconsistent() {
            true => "[-]",
            false => mark(check.is_active()),
        };
        lines.push(format!("{mark} {}{end}", inner(check.upcast_ref())));
        return;
    }
    if let Some(entry) = widget.downcast_ref::<gtk::Entry>() {
        lines.push(format!("= {:?}{end}", entry.text()));
        return;
    }
    if let Some(view) = widget.downcast_ref::<gtk::TextView>() {
        lines.push(format!("= {:?}{end}", field::content(&view.buffer())));
        return;
    }
    if let Some(banner) = widget.downcast_ref::<adw::Banner>() {
        if banner.is_revealed() {
            lines.push(banner.title().into());
            lines.extend(banner.button_label().map(|label| format!("<{label}>")));
        }
        return;
    }
    if let Some(search) = widget.downcast_ref::<gtk::SearchEntry>() {
        lines.push(format!("= {:?}{end}", search.text()));
        return;
    }
    if widget.is::<gtk::MenuButton>() || widget.is::<gtk::WindowControls>() {
        return;
    }
    if let Some(button) = widget.downcast_ref::<gtk::Button>() {
        let text = button.label().or_else(|| button.tooltip_text());
        let text = text.map_or_else(|| inner(button.upcast_ref()), Into::into);
        lines.push(format!("<{text}>{end}"));
        return;
    }
    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
        lines.extend(
            Some(label.text())
                .filter(|text| !text.is_empty())
                .map(Into::into),
        );
        return;
    }
    if let Some(row) = widget.downcast_ref::<gtk::ListBoxRow>()
        && row.is_selected()
    {
        lines.push(">".to_owned());
    }
    let start = lines.len();
    let mut child = widget.first_child();
    while let Some(widget) = child {
        read(&widget, lines);
        child = widget.next_sibling();
    }
    if widget.is::<adw::HeaderBar>() {
        // The title is known, and the rest are buttons.
        let buttons = lines.split_off(start);
        lines.extend(buttons.into_iter().filter(|line| line.starts_with('<')));
    }
}
