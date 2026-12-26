//! A list that the user edits: the lines, their small controls, the order and
//! the buttons below.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{Align, gdk, glib};
use viareto_ui_model::{Change, Control, Item, Items, Key, Row, Surface, TextKind};

use crate::field::{self, Buttons, Late, Options, has_focus, label, name};
use crate::menu::{self, Extra, Menu};
use crate::shell::change;
use crate::{images, shell};

/// A control in a line. The label of its row is for the screen reader only,
/// because the line has the name of the item.
pub enum Small {
    Switch(gtk::Switch),
    Choice(gtk::DropDown, Options),
    Entry(gtk::Entry),
    Search(gtk::SearchEntry),
    Buttons(Buttons),
    /// Everything else is a text.
    Text(gtk::Label),
}

impl Small {
    pub fn new(surface: Surface, row: &Row) -> Small {
        let key = row.key.clone();
        match &row.control {
            Control::Switch(_) => {
                let switch = gtk::Switch::builder().valign(Align::Center).build();
                switch.connect_active_notify(move |switch| {
                    change(surface, &key, Change::Switched(switch.is_active()));
                });
                Small::Switch(switch)
            }
            Control::Choice { .. } => {
                let options = Options::new();
                let list = gtk::DropDown::builder()
                    .model(options.model())
                    .factory(&field::option_factory())
                    .list_factory(&field::list_factory(options.model()))
                    .valign(Align::Center)
                    .build();
                list.connect_selected_notify(move |list| {
                    if let Some(chosen) = field::option_of(list.selected_item()) {
                        change(surface, &key, Change::Chosen(chosen));
                    }
                });
                Small::Choice(list, options)
            }
            Control::Text(text) if text.kind == TextKind::Search => {
                let search = gtk::SearchEntry::builder()
                    .placeholder_text(&text.example)
                    .hexpand(true)
                    .build();
                search.connect_changed(move |search| {
                    change(surface, &key, Change::Typed(search.text().into()));
                });
                // Escape empties the field.
                search.connect_stop_search(|search| search.set_text(""));
                Small::Search(search)
            }
            Control::Text(text) => Small::Entry(field::entry(surface, &key, text)),
            Control::Buttons(_) => Small::Buttons(Buttons::new(surface, Align::End)),
            _ => Small::Text(gtk::Label::builder().css_classes(["dim-label"]).build()),
        }
    }

    pub fn widget(&self) -> &gtk::Widget {
        match self {
            Small::Switch(switch) => switch.upcast_ref(),
            Small::Choice(list, _) => list.upcast_ref(),
            Small::Entry(entry) => entry.upcast_ref(),
            Small::Search(search) => search.upcast_ref(),
            Small::Buttons(buttons) => buttons.holder.upcast_ref(),
            Small::Text(text) => text.upcast_ref(),
        }
    }

    pub fn set(&mut self, row: &Row, late: &mut Late) {
        name(self.widget(), &row.key);
        label(self.widget(), &row.label);
        self.widget().set_sensitive(row.enabled);
        match (&mut *self, &row.control) {
            (Small::Switch(switch), Control::Switch(on)) => switch.set_active(*on),
            (Small::Choice(list, now), Control::Choice { options, chosen }) => {
                list.set_selected(now.set(options, chosen.as_ref()));
            }
            (Small::Entry(entry), Control::Text(text)) => {
                field::set_entry(entry, row, text, late);
            }
            (Small::Search(search), Control::Text(text)) => {
                field::set_text(search, &row.key, &text.text, late);
            }
            (Small::Buttons(now), Control::Buttons(buttons)) => {
                now.set(buttons);
                return;
            }
            (Small::Text(text), Control::Value { text: value, .. }) => text.set_label(value),
            (Small::Text(text), _) => text.set_label(&row.label),
            _ => {}
        }
        let tip = row.problem.as_ref().or(row.help.as_ref());
        // The label of a switch says what it does.
        self.widget()
            .set_tooltip_text(Some(tip.unwrap_or(&row.label)));
    }
}

struct Line {
    item: Item,
    row: adw::ActionRow,
    picture: gtk::Box,
    small: Vec<Small>,
    /// What is wrong with a text field, below the whole line. Next to the
    /// field it would take the room that the text needs.
    foot: Option<gtk::Label>,
    /// The holder of the menu button or of the button that removes the line.
    end: gtk::Box,
    menu: Option<Menu>,
}

/// What a line can do besides its own menu.
#[derive(Clone, Eq, PartialEq)]
struct Abilities {
    remove: Option<String>,
    order: Option<viareto_ui_model::Reorder>,
}

pub struct List {
    surface: Surface,
    key: Key,
    pub root: gtk::Box,
    list: gtk::ListBox,
    empty: adw::ActionRow,
    lines: Vec<Line>,
    buttons: Buttons,
    /// The list as it is on the screen, for the handlers.
    now: Rc<RefCell<Items>>,
}

/// What a line is made of. One with other parts is drawn again.
fn looks(item: &Item) -> (bool, Vec<(Key, field::Kind)>) {
    let rows = item.rows.iter();
    let controls = rows.map(|row| (row.key.clone(), field::kind(&row.control)));
    (item.icon.is_some(), controls.collect())
}

/// Puts a label below everything that the row has. `field` is what the label
/// speaks about.
fn foot_of(row: &adw::ActionRow, field: &gtk::Widget) -> Option<gtk::Label> {
    let line = row.child()?;
    let foot = gtk::Label::builder()
        .wrap(true)
        .xalign(0.0)
        .visible(false)
        .css_classes(["caption", "error", "viareto-foot"])
        .build();
    row.set_child(None::<&gtk::Widget>);
    // libadwaita has the spacing for what is directly in a node of this name.
    let both = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .css_name("row")
        .build();
    both.append(&line);
    both.append(&foot);
    row.set_child(Some(&both));
    field.update_relation(&[gtk::accessible::Relation::DescribedBy(&[foot.upcast_ref()])]);
    Some(foot)
}

/// Reports that an item goes one place up or down.
fn step(surface: Surface, list: &Key, items: &Items, item: &Key, down: bool) {
    let keys: Vec<&Key> = items.items.iter().map(|item| &item.key).collect();
    let Some(at) = keys.iter().position(|key| *key == item) else {
        return;
    };
    let before = match down {
        true if at + 1 >= keys.len() => return,
        true => keys.get(at + 2),
        false if at == 0 => return,
        false => keys.get(at - 1),
    };
    let moved = Change::Moved {
        item: item.clone(),
        before: before.map(|key| (*key).clone()),
    };
    change(surface, list, moved);
}

fn selected(list: &gtk::ListBox) -> Vec<Key> {
    let mut rows = list.selected_rows();
    rows.sort_by_key(ListBoxRowExt::index);
    rows.iter()
        .map(|row| Key::new(row.widget_name().as_str()))
        .collect()
}

impl List {
    pub fn new(surface: Surface, row: &Row) -> List {
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Multiple)
            .activate_on_single_click(false)
            .css_classes(["boxed-list"])
            .build();
        name(&list, &row.key);
        field::label(&list, &row.label);
        let empty = adw::ActionRow::builder()
            .use_markup(false)
            .title_lines(0)
            .selectable(false)
            .css_classes(["dim-label"])
            .build();
        list.set_placeholder(Some(&empty));
        let buttons = Buttons::new(surface, Align::Start);
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(12)
            .build();
        root.append(&list);
        root.append(&buttons.holder);
        let this = List {
            surface,
            key: row.key.clone(),
            root,
            list,
            empty,
            lines: Vec::new(),
            buttons,
            now: Rc::default(),
        };
        this.connect();
        this
    }

    fn connect(&self) {
        let (surface, key) = (self.surface, self.key.clone());
        self.list.connect_selected_rows_changed({
            let key = key.clone();
            move |list| change(surface, &key, Change::Selected(selected(list)))
        });
        self.list.connect_row_activated({
            let key = key.clone();
            move |_, row| {
                let item = Key::new(row.widget_name().as_str());
                change(surface, &key, Change::Opened(item));
            }
        });
        let keys = gtk::EventControllerKey::new();
        // Before the list takes Space for its selection.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let now = self.now.clone();
        keys.connect_key_pressed(move |controller, typed, _, state| {
            let on_line = controller
                .widget()
                .and_downcast::<gtk::ListBox>()
                .and_then(|list| {
                    let row = list.focus_child().and_downcast::<gtk::ListBoxRow>()?;
                    row.has_focus().then_some((list, row))
                });
            let Some((list, row)) = on_line else {
                return glib::Propagation::Proceed;
            };
            let item = Key::new(row.widget_name().as_str());
            let held = crate::keys::modifiers(state);
            let with_alt = held == [viareto_ui_model::Modifier::Alt];
            let items = now.borrow().clone();
            match typed {
                gdk::Key::Up | gdk::Key::Down if with_alt && items.reorder.is_some() => {
                    step(surface, &key, &items, &item, typed == gdk::Key::Down);
                }
                gdk::Key::Delete | gdk::Key::KP_Delete
                    if held.is_empty() && items.remove.is_some() =>
                {
                    let mut lines = selected(&list);
                    if lines.is_empty() {
                        lines.push(item);
                    }
                    change(surface, &key, Change::Removed(lines));
                }
                gdk::Key::space if held.is_empty() => {
                    let mut lines = items.items.iter();
                    let Some(switch) = lines
                        .find(|line| line.key == item)
                        .and_then(|line| line.rows.iter().find(|row| row.enabled))
                        .and_then(|row| match row.control {
                            Control::Switch(on) => Some((row.key.clone(), on)),
                            _ => None,
                        })
                    else {
                        return glib::Propagation::Proceed;
                    };
                    change(surface, &switch.0, Change::Switched(!switch.1));
                }
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        self.list.add_controller(keys);
    }

    fn line(&self, item: &Item, abilities: &Abilities) -> Line {
        let row = adw::ActionRow::builder()
            .use_markup(false)
            .title_lines(0)
            .subtitle_lines(0)
            .activatable(true)
            .build();
        name(&row, &item.key);
        let picture = gtk::Box::builder().valign(Align::Center).build();
        if item.icon.is_some() {
            row.add_prefix(&picture);
        }
        if abilities.order.is_some() {
            let handle = gtk::Image::from_icon_name(images::HANDLE);
            handle.add_css_class("dim-label");
            handle.set_accessible_role(gtk::AccessibleRole::Presentation);
            row.add_prefix(&handle);
            self.let_drag(&row, &item.key);
        }
        let small: Vec<Small> = item
            .rows
            .iter()
            .map(|description| Small::new(self.surface, description))
            .collect();
        for (index, control) in small.iter().enumerate() {
            if index > 0 && matches!(control, Small::Choice(..)) {
                // The value of one line can be a text and the one of the next
                // a choice. Both take the rest of the line.
                control.widget().set_hexpand(true);
            }
            row.add_suffix(control.widget());
        }
        let end = gtk::Box::builder().valign(Align::Center).build();
        row.add_suffix(&end);
        let foot = small.iter().zip(&item.rows).find_map(|(small, row)| {
            let is_line =
                matches!(&row.control, Control::Text(text) if text.kind == TextKind::Line);
            is_line.then(|| small.widget())
        });
        let foot = foot.and_then(|field| foot_of(&row, field));
        Line {
            item: Item {
                // Nothing is drawn yet.
                label: String::new(),
                badge: None,
                menu: Vec::new(),
                ..item.clone()
            },
            row,
            picture,
            small,
            foot,
            end,
            menu: None,
        }
    }

    /// The menu of a line and the button for it. A line that can only be
    /// removed has a button for that.
    fn set_menu(&self, line: &mut Line, item: &Item, abilities: &Abilities) {
        let (surface, list, key) = (self.surface, self.key.clone(), item.key.clone());
        let remove = {
            let (list, key) = (list.clone(), key.clone());
            move || change(surface, &list, Change::Removed(vec![key.clone()]))
        };
        while let Some(child) = line.end.first_child() {
            line.end.remove(&child);
        }
        if let (Some(text), None, true) =
            (&abilities.remove, &abilities.order, item.menu.is_empty())
        {
            let button = gtk::Button::builder()
                .icon_name("user-trash-symbolic")
                .tooltip_text(text)
                .css_classes(["flat"])
                .build();
            name(&button, &item.key.part("remove"));
            label(&button, &format!("{text}: {}", item.label));
            button.connect_clicked(move |_| remove());
            line.end.append(&button);
            return;
        }
        let mut extras = Vec::new();
        if let Some(order) = &abilities.order {
            for (text, down) in [(&order.up, false), (&order.down, true)] {
                let (now, list, key) = (self.now.clone(), list.clone(), key.clone());
                extras.push(Extra {
                    label: text.clone(),
                    enabled: true,
                    run: Box::new(move || {
                        let items = now.borrow().clone();
                        step(surface, &list, &items, &key, down);
                    }),
                });
            }
        }
        if let Some(text) = &abilities.remove {
            extras.push(Extra {
                label: text.clone(),
                enabled: true,
                run: Box::new(remove),
            });
        }
        if item.menu.is_empty() && extras.is_empty() {
            line.menu = None;
            return;
        }
        let new = Menu::new(surface, &item.menu, extras);
        new.attach(&line.row);
        let button = gtk::MenuButton::builder()
            .icon_name("view-more-symbolic")
            .menu_model(&new.model)
            .css_classes(["flat"])
            .build();
        name(&button, &item.key.part("menu"));
        label(&button, &item.label);
        line.end.append(&button);
        // The gestures of the row stay, so they must know this menu only.
        if let Some(old) = &line.menu {
            old.replace(&new.model);
        } else {
            menu::on_right_click(&line.row, &new.model);
            line.menu = Some(new);
        }
    }

    fn set_line(&self, line: &mut Line, item: &Item, abilities: &Abilities, late: &mut Late) {
        line.row.set_title(&item.label);
        // There is no room next to a small control for what is wrong with it.
        let mut in_rows = item.rows.iter().find_map(|row| row.problem.as_ref());
        if let Some(foot) = &line.foot {
            foot.set_visible(in_rows.is_some());
            foot.set_label(in_rows.take().map_or("", String::as_str));
        }
        let problem = item.problem.as_ref().or(in_rows);
        let detail = problem.or(item.detail.as_ref());
        line.row.set_subtitle(detail.map_or("", String::as_str));
        if problem.is_some() {
            line.row.add_css_class("viareto-problem");
        } else {
            line.row.remove_css_class("viareto-problem");
        }
        if line.picture.first_child().is_none()
            || (&line.item.icon, &line.item.badge) != (&item.icon, &item.badge)
        {
            while let Some(child) = line.picture.first_child() {
                line.picture.remove(&child);
            }
            if let Some(icon) = &item.icon {
                let picture = images::picture(icon, item.badge.as_ref(), images::LINE);
                line.picture.append(&picture);
            }
        }
        if line.item.menu != item.menu || line.end.first_child().is_none() {
            self.set_menu(line, item, abilities);
        }
        for (control, row) in line.small.iter_mut().zip(&item.rows) {
            control.set(row, late);
        }
        line.item = item.clone();
    }

    pub fn set(&mut self, row: &Row, items: &Items, late: &mut Late) {
        let abilities = |items: &Items| Abilities {
            remove: items.remove.clone(),
            order: items.reorder.clone(),
        };
        let able = abilities(items);
        // GTK gives the focus of a row that leaves the list to the list, and
        // does so later. A row with the focus therefore stays where it is,
        // or passes the focus on before it goes.
        let focus = self.lines.iter().position(|line| has_focus(&line.row));
        let is_new = abilities(&self.now.borrow()) != able;
        let (mut old, gone): (Vec<Line>, Vec<Line>) = std::mem::take(&mut self.lines)
            .into_iter()
            .partition(|line| {
                let mut items = items.items.iter();
                !is_new
                    && items
                        .any(|item| item.key == line.item.key && looks(item) == looks(&line.item))
            });
        self.now.replace(items.clone());
        for (at, item) in items.items.iter().enumerate() {
            let place = i32::try_from(at).unwrap_or(i32::MAX);
            let known = old.iter().position(|line| line.item.key == item.key);
            let mut line = match known {
                Some(found) => old.remove(found),
                None => self.line(item, &able),
            };
            self.put(&line.row, place);
            self.set_line(&mut line, item, &able, late);
            if items.selected.contains(&item.key) {
                self.list.select_row(Some(&line.row));
            } else {
                self.list.unselect_row(&line.row);
            }
            self.lines.push(line);
        }
        if let Some(left) = gone.iter().find(|line| has_focus(&line.row)) {
            let mut lines = self.lines.iter();
            let same = lines.find(|line| line.item.key == left.item.key);
            let last = self.lines.len().saturating_sub(1);
            let near = focus.and_then(|at| self.lines.get(at.min(last)));
            if let Some(line) = same.or(near) {
                line.row.grab_focus();
            }
        }
        for line in gone {
            if line.row.parent().is_some() {
                self.list.remove(&line.row);
            }
        }
        self.empty.set_title(&items.empty);
        self.buttons.set(&items.buttons);
        self.list.set_sensitive(row.enabled);
        self.buttons.holder.set_sensitive(row.enabled);
        label(&self.list, &row.label);
    }

    /// Brings a row to its place. The places before it are taken already.
    fn put(&self, row: &adw::ActionRow, place: i32) {
        if row.parent().is_none() {
            self.list.insert(row, place);
        } else if has_focus(row) {
            while row.index() > place
                && let Some(other) = self.list.row_at_index(place)
            {
                self.list.remove(&other);
            }
        } else if row.index() != place {
            self.list.remove(row);
            self.list.insert(row, place);
        }
    }

    /// Lets the user drag the line, and drop another one of this list on it.
    fn let_drag(&self, row: &adw::ActionRow, key: &Key) {
        let own = format!("{}\n{key}", self.key);
        let source = gtk::DragSource::builder()
            .actions(gdk::DragAction::MOVE)
            .build();
        source
            .connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&own.to_value())));
        source.connect_drag_begin(|source, _| {
            let paintable = gtk::WidgetPaintable::new(source.widget().as_ref());
            source.set_icon(Some(&paintable), 0, 0);
        });
        row.add_controller(source);
        let target = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
        let clear = |row: &gtk::Widget| {
            row.remove_css_class("viareto-before");
            row.remove_css_class("viareto-after");
        };
        let is_below = |row: &gtk::Widget, y: f64| y > f64::from(row.height()) / 2.0;
        target.connect_motion(move |target, _, y| {
            if let Some(row) = target.widget() {
                clear(&row);
                row.add_css_class(match is_below(&row, y) {
                    true => "viareto-after",
                    false => "viareto-before",
                });
            }
            gdk::DragAction::MOVE
        });
        target.connect_leave(move |target| {
            if let Some(row) = target.widget() {
                clear(&row);
            }
        });
        let (surface, list, own, now) = (
            self.surface,
            self.key.clone(),
            key.clone(),
            self.now.clone(),
        );
        target.connect_drop(move |target, value, _, y| {
            let Some(row) = target.widget() else {
                return false;
            };
            clear(&row);
            let Ok(text) = value.get::<String>() else {
                return false;
            };
            let Some(("", item)) = text
                .strip_prefix(list.as_str())
                .and_then(|rest| rest.split_once('\n'))
            else {
                return false;
            };
            let item = Key::new(item);
            let keys: Vec<Key> = {
                let items = now.borrow();
                items.items.iter().map(|item| item.key.clone()).collect()
            };
            let at = keys.iter().position(|key| *key == own);
            let before = at.and_then(|at| keys.get(at + usize::from(is_below(&row, y))).cloned());
            // It would come back to its own place.
            let now = keys.iter().position(|key| *key == item);
            let stays = now.is_some_and(|now| keys.get(now + 1) == before.as_ref());
            if before.as_ref() == Some(&item) || own == item || stays {
                return false;
            }
            shell::change(surface, &list, Change::Moved { item, before });
            true
        });
        row.add_controller(target);
    }
}
