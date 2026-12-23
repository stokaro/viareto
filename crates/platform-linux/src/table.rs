//! A window with a list to read: the history and the log. The tools and the
//! notes are above the list and the buttons below it.

use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib, pango};
use viareto_ui_model::{Button, Change, Column, Control, Group, Key, Record, Room, Surface, Table};

use crate::field::{self, Late, label, name};
use crate::images;
use crate::list::Small;
use crate::menu::{self, Menu};
use crate::shell::{change, press, with};

/// The end of the list that is in view.
#[derive(Clone, Copy)]
enum End {
    First,
    Last,
    Neither,
}

/// So close to an end the user is at it, in pixels.
const NEAR: f64 = 4.0;

/// The size of a new window.
pub const SIZE: (i32, i32) = (860, 480);
const ICON: i32 = 16;
/// The room between the icon and the text of a cell.
const SPACE: i32 = 6;
/// What the theme leaves free at both sides of a cell, with some room for a
/// text that is a little longer than the example.
const EDGES: i32 = 24;
/// A column that takes the space that is left has room for as many
/// characters.
const LEAST: i32 = 14;

/// An item of the model.
struct Line {
    /// The title of the group, which each of its lines knows.
    title: Option<String>,
    record: Record,
}

fn line_of(item: Option<glib::Object>) -> Option<glib::BoxedAnyObject> {
    item.and_downcast()
}

fn key_at(selection: &gtk::MultiSelection, at: u32) -> Option<Key> {
    let line = line_of(selection.item(at))?;
    let line = line.try_borrow::<Line>().ok()?;
    Some(line.record.key.clone())
}

/// The keys of the selected lines, from the top.
fn selected(selection: &gtk::MultiSelection) -> Vec<Key> {
    let rows = selection.selection();
    let count = u32::try_from(rows.size()).unwrap_or(u32::MAX);
    (0..count)
        .filter_map(|nth| key_at(selection, rows.nth(nth)))
        .collect()
}

/// The key of the line that a part of the list belongs to.
pub fn key_of(part: &gtk::Widget) -> Option<Key> {
    let mut at = Some(part.clone());
    while let Some(widget) = at {
        if widget.css_name() == "row" {
            // The first cell has the name.
            let cell = widget.first_child()?.first_child()?;
            return Some(Key::new(cell.widget_name().as_str()));
        }
        at = widget.parent();
    }
    None
}

/// Lines that go and lines that come, at one place of the list.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Step {
    at: usize,
    removed: usize,
    added: Range<usize>,
}

/// The way from the old lines to the new ones, one step after the other.
/// `stays` has the old place of each new line that is there already, in
/// rising order. A line that has changed its order goes and comes back.
fn steps(old: usize, stays: &[Option<usize>]) -> Vec<Step> {
    let mut steps = Vec::new();
    // The first old line that has no place yet, and the first new one.
    let (mut left, mut waits) = (0, 0);
    let last = (stays.len(), old);
    let kept = stays.iter().enumerate();
    let kept = kept.filter_map(|(new, old)| Some((new, (*old)?)));
    for (new, was) in kept.chain([last]) {
        if was > left || new > waits {
            steps.push(Step {
                at: waits,
                removed: was - left,
                added: waits..new,
            });
        }
        (left, waits) = (was + 1, new + 1);
    }
    steps
}

/// Whether the line looks the same. Its menu is read when it opens.
fn is_same(old: &Record, new: &Record) -> bool {
    old.key == new.key && old.label == new.label && old.cells == new.cells
}

/// The old group that a new one continues.
fn continued(old: &[Group], new: &Group) -> Option<usize> {
    old.iter().position(|old| {
        old.label == new.label
            && old
                .records
                .iter()
                .any(|record| new.records.iter().any(|new| new.key == record.key))
    })
}

fn objects(group: &Group, records: Range<usize>) -> Vec<glib::BoxedAnyObject> {
    let line = |record: &Record| {
        glib::BoxedAnyObject::new(Line {
            title: group.label.clone(),
            record: record.clone(),
        })
    };
    group.records[records].iter().map(line).collect()
}

fn number(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

/// The parts of the list, for the handlers.
#[derive(Clone)]
struct List {
    surface: Surface,
    key: Key,
    view: gtk::ColumnView,
    selection: gtk::MultiSelection,
    /// Has the list in it, and the menu of a line.
    holder: gtk::Overlay,
}

impl List {
    fn report(&self, what: Change) {
        change(self.surface, &self.key, what);
    }

    fn place_of(&self, key: &Key) -> Option<u32> {
        (0..self.selection.n_items()).find(|at| key_at(&self.selection, *at).as_ref() == Some(key))
    }

    /// The line with the focus.
    fn focused(&self) -> Option<Key> {
        let focus = self.view.root()?.focus()?;
        key_of(&focus).filter(|_| focus.is_ancestor(&self.view))
    }

    /// Opens the menu of the line at the pointer, or of the one with the
    /// focus.
    fn open_menu(&self, pointer: Option<(f64, f64)>) {
        let part = match pointer {
            Some((x, y)) => self.view.pick(x, y, gtk::PickFlags::DEFAULT),
            None => self.view.root().and_then(|root| root.focus()),
        };
        let Some(part) = part.filter(|part| part.is_ancestor(&self.view)) else {
            return;
        };
        let place = key_of(&part).and_then(|key| self.place_of(&key));
        let Some(place) = place else { return };
        // The menu belongs to the selection, as in the other lists of the
        // desktop.
        if !self.selection.is_selected(place) {
            self.selection.select_item(place, true);
        }
        let Some(line) = line_of(self.selection.item(place)) else {
            return;
        };
        let entries = line.borrow::<Line>().record.menu.clone();
        if entries.is_empty() {
            return;
        }
        let area = match pointer {
            Some((x, y)) => {
                let point = gtk::graphene::Point::new(x as f32, y as f32);
                let point = self.view.compute_point(&self.holder, &point);
                point.map(|point| gdk::Rectangle::new(point.x() as i32, point.y() as i32, 1, 1))
            }
            None => part.compute_bounds(&self.holder).map(|bounds| {
                let (x, y) = (bounds.x() as i32, bounds.y() as i32);
                gdk::Rectangle::new(x + EDGES, y, 1, bounds.height() as i32)
            }),
        };
        let menu = Menu::new(self.surface, &entries, Vec::new());
        menu.attach(&self.holder);
        menu::popup(&self.holder, &menu.model, area);
    }

    fn typed(&self, typed: gdk::Key, held: gdk::ModifierType, removes: bool) -> glib::Propagation {
        let held = held & gtk::accelerator_get_default_mod_mask();
        let is_copy = matches!(typed, gdk::Key::c | gdk::Key::C | gdk::Key::Insert)
            && held == gdk::ModifierType::CONTROL_MASK;
        let is_removal =
            removes && held.is_empty() && matches!(typed, gdk::Key::Delete | gdk::Key::KP_Delete);
        let keys = selected(&self.selection);
        if keys.is_empty() || !(is_copy || is_removal) {
            return glib::Propagation::Proceed;
        }
        self.report(match is_copy {
            true => Change::Copied(keys),
            false => Change::Removed(keys),
        });
        glib::Propagation::Stop
    }

    /// Connects what the user does.
    fn listen(&self, removes: bool) {
        self.selection.connect_selection_changed({
            let this = self.clone();
            move |selection, _, _| this.report(Change::Selected(selected(selection)))
        });
        self.view.connect_activate({
            let this = self.clone();
            move |_, at| {
                // Several lines have a button of their own in the window.
                if let Some(key) = key_at(&this.selection, at)
                    && this.selection.selection().size() <= 1
                {
                    this.report(Change::Opened(key));
                }
            }
        });
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed({
            let this = self.clone();
            move |_, typed, _, held| this.typed(typed, held, removes)
        });
        self.view.add_controller(keys);
        let this = self.clone();
        menu::on_request(&self.view, move |_, pointer| this.open_menu(pointer));
    }
}

/// Draws the cells of one column.
fn cells(column: usize) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let text = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(pango::EllipsizeMode::End)
            .width_chars(LEAST)
            .max_width_chars(LEAST)
            .has_tooltip(true)
            .build();
        // The pointer over a shortened text shows all of it.
        text.connect_query_tooltip(|text, _, _, _, tip| {
            tip.set_text(Some(&text.text()));
            text.layout().is_ellipsized()
        });
        let cell = gtk::Box::builder().spacing(SPACE).build();
        cell.append(&text);
        item.set_child(Some(&cell));
    });
    factory.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let holder = item.child().and_downcast::<gtk::Box>();
        let (Some(line), Some(holder)) = (line_of(item.item()), holder) else {
            return;
        };
        let line = line.borrow::<Line>();
        if column == 0 {
            name(&holder, &line.record.key);
        }
        let text = holder.last_child().and_downcast::<gtk::Label>();
        let (Some(cell), Some(text)) = (line.record.cells.get(column), text) else {
            return;
        };
        text.set_label(&cell.text);
        images::set_tone(&text, cell.tone);
        if let Some(icon) = &cell.icon {
            let image = images::image(icon, ICON);
            image.set_accessible_role(gtk::AccessibleRole::Presentation);
            holder.prepend(&image);
        }
    });
    factory.connect_unbind(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>();
        let Some(holder) = item
            .and_then(gtk::ListItem::child)
            .and_downcast::<gtk::Box>()
        else {
            return;
        };
        // The cell waits for another line, and nothing may find it meanwhile.
        holder.set_widget_name("");
        if let Some(image) = holder.first_child().filter(|part| part.is::<gtk::Image>()) {
            holder.remove(&image);
        }
    });
    factory
}

/// Says the whole line to a screen reader.
fn rows() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_bind(|_, item| {
        let row = item.downcast_ref::<gtk::ColumnViewRow>();
        if let Some(row) = row
            && let Some(line) = line_of(row.item())
        {
            row.set_accessible_label(&line.borrow::<Line>().record.label);
        }
    });
    factory
}

/// Draws the titles of the groups.
fn titles() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        if let Some(header) = item.downcast_ref::<gtk::ListHeader>() {
            let text = gtk::Label::builder().xalign(0.0).margin_start(4).build();
            header.set_child(Some(&text));
        }
    });
    factory.connect_bind(|_, item| {
        let Some(header) = item.downcast_ref::<gtk::ListHeader>() else {
            return;
        };
        let text = header.child().and_downcast::<gtk::Label>();
        if let (Some(line), Some(text)) = (line_of(header.item()), text) {
            let title = line.borrow::<Line>().title.clone();
            text.set_visible(title.is_some());
            text.set_label(&title.unwrap_or_default());
        }
    });
    factory
}

/// The width of a text, in the font of the window.
fn width(text: &str) -> i32 {
    let text = gtk::Label::new(Some(text));
    text.measure(gtk::Orientation::Horizontal, -1).1
}

fn column(at: usize, description: &Column) -> gtk::ColumnViewColumn {
    let column = gtk::ColumnViewColumn::new(Some(&description.label), Some(cells(at)));
    column.set_resizable(true);
    match &description.room {
        Room::For(example) => {
            let example = width(example) + ICON + SPACE;
            column.set_fixed_width(example.max(width(&description.label)) + EDGES);
        }
        Room::Rest => column.set_expand(true),
    }
    column
}

fn columns(view: &gtk::ColumnView) -> Vec<gtk::ColumnViewColumn> {
    let columns = view.columns();
    (0..columns.n_items())
        .filter_map(|at| columns.item(at).and_downcast())
        .collect()
}

/// The content of the window.
pub struct View {
    pub root: adw::ToolbarView,
    tools: Vec<Small>,
    notes: Vec<(Key, adw::Banner)>,
    bar: gtk::ActionBar,
    buttons: Vec<(Key, gtk::Button)>,
    empty: adw::StatusPage,
    /// A model of lines for each group.
    groups: gio::ListStore,
    list: List,
    /// What is on the screen.
    now: Vec<Group>,
}

impl View {
    /// The parts without their content. [`View::set`] brings it.
    pub fn new(surface: Surface, table: &Table) -> View {
        let root = adw::ToolbarView::new();
        root.add_top_bar(&adw::HeaderBar::new());
        let tools: Vec<Small> = table
            .tools
            .iter()
            .map(|row| Small::new(surface, row))
            .collect();
        if !tools.is_empty() {
            let line = gtk::Box::builder()
                .spacing(6)
                .css_classes(["toolbar"])
                .build();
            for tool in &tools {
                line.append(tool.widget());
            }
            root.add_top_bar(&line);
        }
        let bar = gtk::ActionBar::new();
        root.add_bottom_bar(&bar);

        let groups = gio::ListStore::new::<gio::ListStore>();
        let all = gtk::FlattenListModel::new(Some(groups.clone()));
        let selection = gtk::MultiSelection::new(Some(all));
        let view = gtk::ColumnView::builder()
            .model(&selection)
            .row_factory(&rows())
            .header_factory(&titles())
            .reorderable(false)
            // Tab goes on to the buttons, the arrow keys to the next line.
            .tab_behavior(gtk::ListTabBehavior::Item)
            .css_classes(["data-table"])
            .build();
        for (at, description) in table.columns.iter().enumerate() {
            view.append_column(&column(at, description));
        }
        let known = with(|state| {
            let mut known = state.widths.iter();
            let (_, widths) = known.find(|(of, _)| *of == surface)?;
            Some(widths.clone())
        });
        for (column, width) in columns(&view).iter().zip(known.unwrap_or_default()) {
            column.set_fixed_width(width);
        }
        name(&view, &table.key);
        label(&view, &table.label);
        let scrolls = gtk::ScrolledWindow::builder()
            .child(&view)
            .vexpand(true)
            .build();
        keep_end(&scrolls.vadjustment(), table.follows);
        let empty = adw::StatusPage::builder().can_target(false).build();
        let holder = gtk::Overlay::builder().child(&scrolls).build();
        holder.add_overlay(&empty);
        root.set_content(Some(&holder));
        let list = List {
            surface,
            key: table.key.clone(),
            view,
            selection,
            holder,
        };
        list.listen(table.removes);
        for tool in &tools {
            if let Small::Search(search) = tool {
                begin_search(search, &root);
            }
        }
        View {
            root,
            tools,
            notes: Vec::new(),
            bar,
            buttons: Vec::new(),
            empty,
            groups,
            list,
            now: Vec::new(),
        }
    }

    /// Keeps the widths that the user has given the columns.
    pub fn remember(&self) {
        let columns = columns(&self.list.view);
        let widths = columns.iter().map(gtk::ColumnViewColumn::fixed_width);
        let widths: Vec<i32> = widths.collect();
        let surface = self.list.surface;
        with(|state| {
            state.widths.retain(|(of, _)| *of != surface);
            state.widths.push((surface, widths));
        });
    }

    /// Brings the content to the state of the description.
    pub fn set(&mut self, table: &Table, late: &mut Late) {
        for (tool, row) in self.tools.iter_mut().zip(&table.tools) {
            tool.set(row, late);
        }
        self.set_notes(table);
        self.set_buttons(&table.buttons);
        let empty = glib::markup_escape_text(&table.empty);
        self.empty.set_description(Some(&empty));
        self.empty.set_visible(table.groups.is_empty());
        self.set_lines(table);
    }

    fn set_notes(&mut self, table: &Table) {
        for (key, banner) in &self.notes {
            banner.set_revealed(table.notes.iter().any(|note| note.key == *key));
        }
        for note in &table.notes {
            let Control::Note { text, buttons, .. } = &note.control else {
                continue;
            };
            let known = self.notes.iter().find(|(key, _)| *key == note.key);
            let banner = known.map(|(_, banner)| banner.clone()).unwrap_or_else(|| {
                let banner = adw::Banner::builder().use_markup(false).build();
                name(&banner, &note.key);
                if let Some(button) = buttons.first() {
                    let (surface, key) = (self.list.surface, button.key.clone());
                    banner.connect_button_clicked(move |_| press(surface, &key));
                }
                self.root.add_top_bar(&banner);
                self.notes.push((note.key.clone(), banner.clone()));
                banner
            });
            banner.set_title(&format!("{}. {text}", note.label));
            let button = buttons.first().map(|button| button.label.as_str());
            banner.set_button_label(button);
            banner.set_revealed(true);
        }
    }

    fn set_buttons(&mut self, buttons: &[Button]) {
        let known = self.buttons.iter().map(|(key, _)| key);
        if !known.eq(buttons.iter().map(|button| &button.key)) {
            for (_, button) in self.buttons.drain(..) {
                self.bar.remove(&button);
            }
            let drawn = buttons.iter().map(|description| {
                let button = field::button(self.list.surface, description);
                (description.key.clone(), button)
            });
            self.buttons = drawn.collect();
            // The one that belongs to the whole list stands apart.
            let apart = usize::from(self.buttons.len() > 1);
            for (_, button) in &self.buttons[..apart] {
                self.bar.pack_start(button);
            }
            for (_, button) in self.buttons[apart..].iter().rev() {
                self.bar.pack_end(button);
            }
            self.bar.set_visible(!buttons.is_empty());
        }
        for ((_, button), new) in self.buttons.iter().zip(buttons) {
            field::set_button(button, new);
        }
    }

    fn set_lines(&mut self, table: &Table) {
        let list = self.list.clone();
        if self.now != table.groups {
            let focus = list
                .focused()
                .and_then(|key| Some((list.place_of(&key)?, key)));
            self.change(&table.groups);
            let last = list.selection.n_items().checked_sub(1);
            if let (Some((was, key)), Some(last)) = (&focus, last)
                && list.focused().as_ref() != Some(key)
            {
                // The line with the focus is gone or drawn again.
                let at = list.place_of(key).unwrap_or(*was).min(last);
                list.view
                    .scroll_to(at, None, gtk::ListScrollFlags::FOCUS, None);
            }
        }
        let wanted = gtk::Bitset::new_empty();
        for key in &table.selected {
            if let Some(at) = list.place_of(key) {
                wanted.add(at);
            }
        }
        if !list.selection.selection().equals(&wanted) {
            let all = gtk::Bitset::new_range(0, list.selection.n_items());
            list.selection.set_selection(&wanted, &all);
        }
    }

    /// Changes only the lines that are different, so that the others keep
    /// their place on the screen.
    fn change(&mut self, new: &[Group]) {
        let old = std::mem::replace(&mut self.now, new.to_vec());
        let mut stays: Vec<Option<usize>> = new.iter().map(|new| continued(&old, new)).collect();
        // A group that has changed its order is drawn again.
        let mut least = 0;
        for place in &mut stays {
            *place = place.filter(|place| *place >= least);
            least = place.map_or(least, |place| place + 1);
        }
        for step in steps(old.len(), &stays) {
            let models = new[step.added].iter().map(|group| {
                let model = gio::ListStore::new::<glib::BoxedAnyObject>();
                model.extend_from_slice(&objects(group, 0..group.records.len()));
                model
            });
            let models: Vec<gio::ListStore> = models.collect();
            self.groups
                .splice(number(step.at), number(step.removed), &models);
        }
        for (at, (group, was)) in new.iter().zip(&stays).enumerate() {
            let model = self.groups.item(number(at)).and_downcast();
            if let (Some(was), Some(model)) = (was, model) {
                change_group(&model, &old[*was], group);
            }
        }
    }
}

fn change_group(model: &gio::ListStore, old: &Group, new: &Group) {
    let places: HashMap<&Key, usize> = old
        .records
        .iter()
        .enumerate()
        .map(|(at, record)| (&record.key, at))
        .collect();
    let mut least = 0;
    let stays: Vec<Option<usize>> = new
        .records
        .iter()
        .map(|record| {
            let at = places.get(&record.key).copied();
            let at = at.filter(|at| *at >= least && is_same(&old.records[*at], record))?;
            least = at + 1;
            Some(at)
        })
        .collect();
    for step in steps(old.records.len(), &stays) {
        let lines = objects(new, step.added);
        model.splice(number(step.at), number(step.removed), &lines);
    }
    // The menus can be different.
    for (at, (record, _)) in new
        .records
        .iter()
        .zip(&stays)
        .enumerate()
        .filter(|(_, (_, stays))| stays.is_some())
    {
        if let Some(line) = line_of(model.item(number(at))) {
            line.borrow_mut::<Line>().record = record.clone();
        }
    }
}

/// GTK keeps the lines in view where they are. At the beginning of the list a
/// new first line has to come into view, and at the end of one that follows a
/// new last line.
fn keep_end(place: &gtk::Adjustment, follows: bool) {
    let first = if follows { End::Last } else { End::First };
    let end = Rc::new(Cell::new(first));
    place.connect_value_changed({
        let end = end.clone();
        move |place| {
            let is_last = place.value() + place.page_size() >= place.upper() - NEAR;
            end.set(match place.value() <= NEAR {
                _ if follows && is_last => End::Last,
                true => End::First,
                false => End::Neither,
            });
        }
    });
    place.connect_changed(move |place| match end.get() {
        End::First => place.set_value(place.lower()),
        End::Last => place.set_value(place.upper() - place.page_size()),
        End::Neither => {}
    });
}

/// Ctrl+F goes to the search, and so does a text that is typed in the list.
fn begin_search(search: &gtk::SearchEntry, root: &adw::ToolbarView) {
    search.set_key_capture_widget(Some(root));
    let keys = gtk::ShortcutController::new();
    keys.set_scope(gtk::ShortcutScope::Managed);
    let action = gtk::CallbackAction::new({
        let search = search.clone();
        move |_, _| {
            search.grab_focus();
            glib::Propagation::Stop
        }
    });
    let trigger = gtk::ShortcutTrigger::parse_string("<Control>f");
    keys.add_shortcut(gtk::Shortcut::new(trigger, Some(action)));
    root.add_controller(keys);
}

#[cfg(feature = "probe")]
impl View {
    pub fn parts(&self) -> (gtk::ColumnView, gtk::MultiSelection) {
        (self.list.view.clone(), self.list.selection.clone())
    }
}

/// The place of a line, for the tests.
#[cfg(feature = "probe")]
pub fn find(selection: &gtk::MultiSelection, key: &str) -> Option<u32> {
    (0..selection.n_items())
        .find(|at| key_at(selection, *at).is_some_and(|found| found.as_str() == key))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Takes the steps with letters for the lines.
    fn walk(old: &str, new: &str) -> (String, usize) {
        let letters: Vec<char> = new.chars().collect();
        let mut least = 0;
        let stays: Vec<Option<usize>> = letters
            .iter()
            .map(|letter| {
                let at = old.find(*letter).filter(|at| *at >= least)?;
                least = at + 1;
                Some(at)
            })
            .collect();
        let mut now: Vec<char> = old.chars().collect();
        let steps = steps(old.len(), &stays);
        for step in &steps {
            let end = step.at + step.removed;
            now.splice(step.at..end, letters[step.added.clone()].iter().copied());
        }
        (now.into_iter().collect(), steps.len())
    }

    #[test]
    fn only_different_lines_are_touched() {
        for (old, new, count) in [
            ("abc", "abc", 0),
            ("abc", "xabc", 1),
            ("abc", "abcx", 1),
            ("abc", "ac", 1),
            ("abc", "axc", 1),
            ("abcdef", "xbdefy", 3),
            ("abc", "", 1),
            ("", "abc", 1),
            // The line that went down is drawn again.
            ("abc", "bca", 2),
        ] {
            assert_eq!(walk(old, new), (new.to_owned(), count), "{old} to {new}");
        }
    }
}
