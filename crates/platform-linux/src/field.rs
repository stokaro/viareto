//! A row of a form: its label, its control and what there is to say about it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{Align, gdk, gio, glib, pango};
use viareto_ui_model::{
    Button, ButtonLook, ButtonRole, Change, Choice, Control, Icon, Key, KeyName, Row, Shortcut,
    Size, Surface, Symbol, TextField, TextKind, Time, Tone,
};

use crate::shell::{change, press};
use crate::{calendar, images, keys, shortcuts};

/// Texts that the user has typed since the application described the window.
pub type Late = Vec<(Key, String)>;

/// Gives a control the name of its key, by which the shell finds it again.
pub fn name(widget: &impl IsA<gtk::Widget>, key: &Key) {
    widget.set_widget_name(key.as_str());
}

/// What a screen reader says about a control without a visible label.
pub fn label(widget: &impl IsA<gtk::Accessible>, text: &str) {
    widget.update_property(&[gtk::accessible::Property::Label(text)]);
}

pub fn has_focus(widget: &impl IsA<gtk::Widget>) -> bool {
    let widget = widget.as_ref();
    let focus = widget.root().and_then(|root| root.focus());
    focus.is_some_and(|focus| focus == *widget || focus.is_ancestor(widget))
}

fn set_visible_text(label: &gtk::Label, text: Option<&str>) {
    label.set_label(text.unwrap_or_default());
    label.set_visible(text.is_some_and(|text| !text.is_empty()));
}

/// What the space around the name of a button takes, in characters.
const PADDING: usize = 5;
/// The names that fit next to each other, in characters. More buttons are one
/// below the other.
const LONGEST: usize = 40;

/// The class of the holder.
const BUTTONS: &str = "viareto-buttons";

/// A length that grows with the size of the texts that the user has set.
pub fn scaled(length: i32) -> i32 {
    let settings = gtk::Settings::default();
    adw::LengthUnit::Sp.to_px(f64::from(length), settings.as_ref()) as i32
}

/// The same for the width or the height of a window, up to what the smallest
/// monitor has. The compositor does not say which one it will be.
pub fn on_screen(length: i32, side: impl Fn(&gdk::Rectangle) -> i32) -> i32 {
    let most = smallest(side).unwrap_or(i32::MAX);
    scaled(length).min(most)
}

/// The least width or height of all monitors.
pub fn smallest(side: impl Fn(&gdk::Rectangle) -> i32) -> Option<i32> {
    let monitors = gdk::Display::default()?.monitors();
    (0..monitors.n_items())
        .filter_map(|at| monitors.item(at).and_downcast::<gdk::Monitor>())
        .map(|monitor| side(&monitor.geometry()))
        .min()
}

fn stack(holder: &gtk::Box, is_stacked: bool) {
    let (orientation, margin) = match is_stacked {
        true => (gtk::Orientation::Vertical, 9),
        false => (gtk::Orientation::Horizontal, 0),
    };
    holder.set_orientation(orientation);
    holder.set_margin_top(margin);
    holder.set_margin_bottom(margin);
}

/// Puts the buttons of each row below each other, for a narrow window.
pub fn stack_buttons(root: &impl IsA<gtk::Widget>) {
    let mut child = root.as_ref().first_child();
    while let Some(widget) = child {
        match widget.downcast_ref::<gtk::Box>() {
            Some(holder) if holder.has_css_class(BUTTONS) => {
                stack(holder, holder.observe_children().n_items() > 1);
            }
            _ => stack_buttons(&widget),
        }
        child = widget.next_sibling();
    }
}

/// The buttons of a row or of a window, in their order.
pub struct Buttons {
    surface: Surface,
    pub holder: gtk::Box,
    /// The names that fit next to each other, in characters.
    pub room: usize,
    list: Vec<(Button, gtk::Button)>,
}

impl Buttons {
    pub fn new(surface: Surface, align: Align) -> Buttons {
        let holder = gtk::Box::builder()
            .spacing(6)
            .halign(align)
            .valign(Align::Center)
            .css_classes([BUTTONS])
            .build();
        Buttons {
            surface,
            holder,
            room: LONGEST,
            list: Vec::new(),
        }
    }

    /// The controls, in their order.
    pub fn all(&self) -> impl Iterator<Item = &gtk::Button> {
        self.list.iter().map(|(_, button)| button)
    }

    pub fn set(&mut self, buttons: &[Button]) {
        let is_same = self.list.len() == buttons.len()
            && self
                .list
                .iter()
                .zip(buttons)
                .all(|((old, _), new)| old.key == new.key);
        if !is_same {
            for (_, button) in &self.list {
                self.holder.remove(button);
            }
            self.list = buttons
                .iter()
                .map(|description| {
                    let button = button(self.surface, description);
                    self.holder.append(&button);
                    (description.clone(), button)
                })
                .collect();
        }
        for ((old, button), new) in self.list.iter_mut().zip(buttons) {
            set_button(button, new);
            *old = new.clone();
        }
        let length: usize = buttons
            .iter()
            .filter(|button| button.look != ButtonLook::Icon)
            .map(|button| button.label.chars().count() + PADDING)
            .sum();
        stack(&self.holder, length > self.room);
        self.holder.set_visible(!buttons.is_empty());
    }
}

/// A push button that reports its press.
pub fn button(surface: Surface, description: &Button) -> gtk::Button {
    let button = gtk::Button::new();
    name(&button, &description.key);
    let key = description.key.clone();
    button.connect_clicked(move |_| press(surface, &key));
    set_button(&button, description);
    button
}

pub fn set_button(button: &gtk::Button, description: &Button) {
    let image = |size| {
        description
            .icon
            .as_ref()
            .map(|icon| images::image(icon, size))
    };
    match (description.look, image(16)) {
        (ButtonLook::Icon, Some(image)) => {
            button.set_child(Some(&image));
            button.set_tooltip_text(Some(&description.label));
            label(button, &description.label);
        }
        (ButtonLook::Button, Some(image)) => {
            let both = gtk::Box::builder().spacing(6).halign(Align::Center).build();
            both.append(&image);
            both.append(&gtk::Label::new(Some(&description.label)));
            button.set_child(Some(&both));
            label(button, &description.label);
        }
        _ => button.set_label(&description.label),
    }
    button.set_sensitive(description.enabled);
    let classes = [
        (
            "suggested-action",
            description.role == ButtonRole::Default && description.look == ButtonLook::Button,
        ),
        (
            "destructive-action",
            description.role == ButtonRole::Destructive,
        ),
        ("flat", description.look != ButtonLook::Button),
        ("link", description.look == ButtonLook::Link),
    ];
    for (class, is_on) in classes {
        if is_on {
            button.add_css_class(class);
        } else {
            button.remove_css_class(class);
        }
    }
}

/// The options of a control that offers several.
pub struct Options {
    model: gio::ListStore,
    now: Vec<Choice>,
}

impl Options {
    pub fn new() -> Options {
        Options {
            model: gio::ListStore::new::<glib::BoxedAnyObject>(),
            now: Vec::new(),
        }
    }

    pub fn model(&self) -> &gio::ListStore {
        &self.model
    }

    /// Takes the options and returns the place of the chosen one.
    pub fn set(&mut self, options: &[Choice], chosen: Option<&Key>) -> u32 {
        if self.now != options {
            let objects: Vec<_> = options
                .iter()
                .map(|option| glib::BoxedAnyObject::new(option.clone()))
                .collect();
            self.model.splice(0, self.model.n_items(), &objects);
            self.now = options.to_vec();
        }
        let at = options
            .iter()
            .position(|option| Some(&option.key) == chosen);
        at.and_then(|at| u32::try_from(at).ok())
            .unwrap_or(gtk::INVALID_LIST_POSITION)
    }
}

/// The key of the option that a list has selected.
pub fn option_of(item: Option<glib::Object>) -> Option<Key> {
    let item = item?.downcast::<glib::BoxedAnyObject>().ok()?;
    let choice = item.try_borrow::<Choice>().ok()?;
    Some(choice.key.clone())
}

fn group_at(options: &gio::ListStore, at: u32) -> Option<String> {
    let option = options.item(at)?.downcast::<glib::BoxedAnyObject>().ok()?;
    let choice = option.try_borrow::<Choice>().ok()?;
    choice.group.clone()
}

/// Draws an option in the control: its picture and its name.
pub fn option_factory() -> gtk::SignalListItemFactory {
    factory(None)
}

/// Draws an option in the list. The first one of a group has the title of the
/// group above it, and the chosen one has a check mark.
pub fn list_factory(options: &gio::ListStore) -> gtk::SignalListItemFactory {
    factory(Some(options.clone()))
}

fn factory(list: Option<gio::ListStore>) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(object) = item.item().and_downcast::<glib::BoxedAnyObject>() else {
            return;
        };
        let choice = object.borrow::<Choice>();
        let line = gtk::Box::builder().spacing(8).build();
        if let Some(icon) = &choice.icon {
            let picture = images::picture(icon, choice.badge.as_ref(), images::CHOICE);
            line.append(&picture);
        }
        let text = gtk::Label::builder()
            .label(&choice.label)
            .ellipsize(pango::EllipsizeMode::End)
            .xalign(0.0)
            .build();
        line.append(&text);
        item.set_accessible_label(&choice.label);
        let Some(options) = &list else {
            // The selected item has room for only one line. Give a translated
            // choice its width, with a limit for long browser and profile names.
            let length = choice.label.chars().count().min(32);
            text.set_width_chars(i32::try_from(length).unwrap_or_default());
            item.set_child(Some(&line));
            return;
        };
        text.set_hexpand(true);
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        check.set_accessible_role(gtk::AccessibleRole::Presentation);
        item.bind_property("selected", &check, "opacity")
            .transform_to(|_, is_chosen: bool| Some(f64::from(u8::from(is_chosen))))
            .sync_create()
            .build();
        line.append(&check);
        let both = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .build();
        let before = item.position().checked_sub(1);
        let before = before.and_then(|at| group_at(options, at));
        if let Some(group) = choice
            .group
            .as_ref()
            .filter(|group| before.as_ref() != Some(*group))
        {
            let title = gtk::Label::builder()
                .label(group)
                .xalign(0.0)
                .css_classes(["heading", "dim-label"])
                .build();
            both.append(&title);
        }
        both.append(&line);
        item.set_child(Some(&both));
        line.set_sensitive(choice.enabled);
        item.set_selectable(choice.enabled);
        item.set_activatable(choice.enabled);
    });
    factory
}

/// Puts a text into a field, unless the user is typing there.
pub fn set_text(field: &impl IsA<gtk::Editable>, key: &Key, text: &str, late: &mut Late) {
    let there = field.as_ref().text();
    if there == text {
        return;
    }
    let widget: Option<&gtk::Widget> = field.as_ref().dynamic_cast_ref();
    if widget.is_some_and(has_focus) {
        late.push((key.clone(), there.into()));
    } else {
        field.as_ref().set_text(text);
    }
}

/// A field for one line. A letter needs little room.
pub fn entry(surface: Surface, key: &Key, field: &TextField) -> gtk::Entry {
    let entry = gtk::Entry::builder().valign(Align::Center).build();
    match field.kind {
        TextKind::Letter => {
            entry.set_max_length(1);
            entry.set_width_chars(3);
            entry.set_max_width_chars(3);
            EntryExt::set_alignment(&entry, 0.5);
        }
        _ => {
            entry.set_width_chars(12);
            entry.set_max_width_chars(36);
            entry.set_hexpand(true);
        }
    }
    entry.set_activates_default(true);
    name(&entry, key);
    let key = key.clone();
    entry.connect_changed(move |entry| {
        change(surface, &key, Change::Typed(entry.text().into()));
    });
    entry
}

pub fn set_entry(entry: &gtk::Entry, row: &Row, field: &TextField, late: &mut Late) {
    entry.set_placeholder_text(Some(&field.example));
    set_text(entry, &row.key, &field.text, late);
    if row.problem.is_some() {
        entry.add_css_class("error");
    } else {
        entry.remove_css_class("error");
    }
    label(entry, &row.label);
}

/// A field for a time of day. GTK has none, so this is the field for a number
/// with the minutes of the day, written as a time.
fn clock(surface: Surface, key: &Key) -> gtk::SpinButton {
    /// One press moves the time so far, a press of Page Up by an hour.
    const STEP: f64 = 5.0;
    let day = gtk::Adjustment::new(0.0, 0.0, 24.0 * 60.0 - 1.0, STEP, 60.0, 0.0);
    let width = if calendar::has_two_halves() { 8 } else { 5 };
    let spin = gtk::SpinButton::builder()
        .adjustment(&day)
        .wrap(true)
        .update_policy(gtk::SpinButtonUpdatePolicy::IfValid)
        .width_chars(width)
        .valign(Align::Center)
        .build();
    spin.connect_input(|spin| {
        let minutes = calendar::read_minutes(&spin.text());
        Some(minutes.map(f64::from).ok_or(()))
    });
    spin.connect_output(|spin| {
        spin.set_text(&calendar::minutes(spin.value_as_int()));
        glib::Propagation::Stop
    });
    name(&spin, key);
    let key = key.clone();
    spin.connect_value_changed(move |spin| {
        let part = |part: i32| u8::try_from(part).unwrap_or_default();
        let minutes = spin.value_as_int();
        let time = Time {
            hour: part(minutes / 60),
            minute: part(minutes % 60),
        };
        change(surface, &key, Change::Timed(time));
    });
    spin
}

/// A field that takes the next combination of keys.
struct Recorder {
    holder: gtk::Box,
    button: gtk::Button,
    clear: gtk::Button,
    now: Rc<RefCell<viareto_ui_model::Recorder>>,
    waits: Rc<Cell<bool>>,
}

impl Recorder {
    fn new(surface: Surface, key: &Key, description: &viareto_ui_model::Recorder) -> Recorder {
        let holder = gtk::Box::builder().spacing(6).valign(Align::Center).build();
        let button = gtk::Button::new();
        name(&button, key);
        let clear = gtk::Button::builder()
            .icon_name("edit-clear-symbolic")
            .css_classes(["flat"])
            .build();
        name(&clear, &key.part("clear"));
        holder.append(&button);
        holder.append(&clear);
        let this = Recorder {
            holder,
            button,
            clear,
            now: Rc::new(RefCell::new(description.clone())),
            waits: Rc::default(),
        };
        this.connect(surface, key);
        this
    }

    fn connect(&self, surface: Surface, key: &Key) {
        self.clear.connect_clicked({
            let key = key.clone();
            move |_| change(surface, &key, Change::Recorded(None))
        });
        let stop = {
            let (button, now, waits) = (self.button.clone(), self.now.clone(), self.waits.clone());
            move || {
                if waits.replace(false) {
                    shortcuts::resume();
                    write(&button, &now.borrow(), false);
                }
            }
        };
        self.button.connect_clicked({
            let (now, waits) = (self.now.clone(), self.waits.clone());
            move |button| {
                waits.set(true);
                // The keys have to reach the window, also those that Viareto
                // has now.
                shortcuts::pause();
                write(button, &now.borrow(), true);
            }
        });
        let leaves = gtk::EventControllerFocus::new();
        leaves.connect_leave({
            let stop = stop.clone();
            move |_| stop()
        });
        self.button.add_controller(leaves);
        // The keys count when they are released, because the keyboard
        // repeats keys that stay down.
        let pressed: Rc<RefCell<Option<Option<Shortcut>>>> = Rc::default();
        let typed = gtk::EventControllerKey::new();
        typed.set_propagation_phase(gtk::PropagationPhase::Capture);
        typed.connect_key_pressed({
            let (waits, pressed, stop) = (self.waits.clone(), pressed.clone(), stop.clone());
            move |_, typed, code, state| {
                if !waits.get() {
                    return glib::Propagation::Proceed;
                }
                let held = keys::modifiers(state);
                match typed {
                    gdk::Key::Escape if held.is_empty() => stop(),
                    gdk::Key::BackSpace if held.is_empty() => {
                        pressed.replace(Some(None));
                    }
                    _ => {
                        if let Some(place) = keys::place(code) {
                            let name = KeyName::Place(place);
                            pressed.replace(Some(Some(Shortcut::new(&held, name))));
                        }
                    }
                }
                glib::Propagation::Stop
            }
        });
        typed.connect_key_released({
            let key = key.clone();
            move |_, _, _, _| {
                if let Some(shortcut) = pressed.take() {
                    stop();
                    change(surface, &key, Change::Recorded(shortcut));
                }
            }
        });
        self.button.add_controller(typed);
    }

    fn set(&self, row: &Row, description: &viareto_ui_model::Recorder) {
        self.now.replace(description.clone());
        write(&self.button, description, self.waits.get());
        self.clear.set_visible(description.shortcut.is_some());
        self.clear.set_tooltip_text(Some(&description.clear));
        label(
            &self.clear,
            &format!("{}: {}", description.clear, row.label),
        );
        let text = self.button.label().unwrap_or_default();
        label(&self.button, &format!("{}: {text}", row.label));
    }
}

fn write(button: &gtk::Button, description: &viareto_ui_model::Recorder, waits: bool) {
    let text = match &description.shortcut {
        _ if waits => description.waiting.clone(),
        Some(shortcut) => keys::written(shortcut),
        None => description.empty.clone(),
    };
    button.set_label(&text);
}

/// The control of a row. Rows of libadwaita have the usual ones in them.
enum Input {
    Switch(adw::SwitchRow),
    Choice(adw::ComboRow, Options),
    Entry(adw::ActionRow, gtk::Entry),
    Time(adw::ActionRow, gtk::SpinButton),
    Lines(Tall, gtk::TextView),
    Value(Tall, gtk::Label),
    Buttons(adw::ActionRow, Buttons),
    Shortcut(adw::ActionRow, Recorder),
    Note(adw::ActionRow, gtk::Image, Buttons),
}

/// A row with its control below the label.
struct Tall {
    row: adw::PreferencesRow,
    head: gtk::Box,
    title: gtk::Label,
    foot: gtk::Label,
}

impl Tall {
    fn new(control: &impl IsA<gtk::Widget>, is_value: bool) -> Tall {
        let line = |classes: &[&str]| {
            gtk::Label::builder()
                .xalign(0.0)
                .wrap(true)
                .css_classes(classes.to_vec())
                .build()
        };
        let title = line(if is_value {
            &["caption", "dim-label"]
        } else {
            &[]
        });
        let foot = line(&["caption", "dim-label"]);
        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .margin_top(12)
            .margin_bottom(12)
            .margin_start(12)
            .margin_end(12)
            .build();
        let head = gtk::Box::builder().spacing(6).build();
        head.append(&title);
        content.append(&head);
        content.append(control);
        content.append(&foot);
        let row = adw::PreferencesRow::builder()
            .child(&content)
            .activatable(false)
            .focusable(false)
            .build();
        Tall {
            row,
            head,
            title,
            foot,
        }
    }

    fn set(&self, row: &Row) {
        self.row.set_title(&row.label);
        self.title.set_label(&row.label);
        let foot = row.problem.as_deref().or(row.help.as_deref());
        set_visible_text(&self.foot, foot);
        let tone = match row.problem {
            Some(_) => Tone::Error,
            None => Tone::Secondary,
        };
        images::set_tone(&self.foot, tone);
    }
}

/// What makes two rows the same control: when only the rest has changed, the
/// control stays and gets the new values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Switch,
    Choice,
    Text(TextKind),
    Time,
    Value,
    Buttons,
    Shortcut,
    Items,
    Note,
}

pub const fn kind(control: &Control) -> Kind {
    match control {
        Control::Switch(_) => Kind::Switch,
        Control::Choice { .. } => Kind::Choice,
        Control::Text(field) => Kind::Text(field.kind),
        Control::Time(_) => Kind::Time,
        Control::Value { .. } => Kind::Value,
        Control::Buttons(_) => Kind::Buttons,
        Control::Shortcut(_) => Kind::Shortcut,
        Control::Items(_) => Kind::Items,
        Control::Note { .. } => Kind::Note,
    }
}

const fn lines(size: Size) -> i32 {
    match size {
        Size::Small => 72,
        Size::Medium => 140,
        Size::Large => 240,
    }
}

fn editor(surface: Surface, key: &Key, size: Size, is_code: bool) -> (gtk::Frame, gtk::TextView) {
    let view = gtk::TextView::builder()
        .monospace(is_code)
        .wrap_mode(gtk::WrapMode::WordChar)
        .top_margin(8)
        .bottom_margin(8)
        .left_margin(8)
        .right_margin(8)
        // Tab goes on to the next control, as in the rest of the window.
        .accepts_tab(is_code)
        .build();
    if is_code {
        view.set_input_hints(gtk::InputHints::NO_SPELLCHECK | gtk::InputHints::NO_EMOJI);
    }
    name(&view, key);
    let key = key.clone();
    view.buffer().connect_changed(move |buffer| {
        change(surface, &key, Change::Typed(content(buffer)));
    });
    let scrolls = gtk::ScrolledWindow::builder()
        .child(&view)
        .min_content_height(scaled(lines(size)))
        .build();
    let frame = gtk::Frame::builder().child(&scrolls).build();
    (frame, view)
}

pub fn content(buffer: &gtk::TextBuffer) -> String {
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, false).into()
}

/// A row with a label on the left and a control on the right.
fn plain(control: Option<&gtk::Widget>) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .use_markup(false)
        .subtitle_lines(0)
        .title_lines(0)
        .build();
    if let Some(control) = control {
        row.add_suffix(control);
    }
    row
}

pub struct Field {
    input: Input,
    /// Before the label of a row that the organization manages.
    lock: gtk::Image,
}

impl Field {
    /// The row without its values. A list is not a row, see `list.rs`.
    pub fn new(surface: Surface, row: &Row) -> Option<Field> {
        let key = &row.key;
        let input = match &row.control {
            Control::Switch(_) => {
                let row = adw::SwitchRow::builder()
                    .use_markup(false)
                    .subtitle_lines(0)
                    .title_lines(0)
                    .build();
                let key = key.clone();
                row.connect_active_notify(move |row| {
                    change(surface, &key, Change::Switched(row.is_active()));
                });
                Input::Switch(row)
            }
            Control::Choice { .. } => {
                let options = Options::new();
                let row = adw::ComboRow::builder()
                    .use_markup(false)
                    .subtitle_lines(0)
                    .title_lines(0)
                    .factory(&option_factory())
                    .list_factory(&list_factory(options.model()))
                    .model(options.model())
                    .build();
                let key = key.clone();
                row.connect_selected_notify(move |row| {
                    if let Some(chosen) = option_of(row.selected_item()) {
                        change(surface, &key, Change::Chosen(chosen));
                    }
                });
                Input::Choice(row, options)
            }
            Control::Text(field) => match field.kind {
                TextKind::Lines(size) | TextKind::Code(size) => {
                    let is_code = matches!(field.kind, TextKind::Code(_));
                    let (frame, view) = editor(surface, key, size, is_code);
                    Input::Lines(Tall::new(&frame, false), view)
                }
                _ => {
                    let entry = entry(surface, key, field);
                    let row = plain(Some(entry.upcast_ref()));
                    row.set_activatable_widget(Some(&entry));
                    Input::Entry(row, entry)
                }
            },
            Control::Time(_) => {
                let spin = clock(surface, key);
                let row = plain(Some(spin.upcast_ref()));
                row.set_activatable_widget(Some(&spin));
                Input::Time(row, spin)
            }
            Control::Value { .. } => {
                let value = gtk::Label::builder()
                    .xalign(0.0)
                    .wrap(true)
                    .wrap_mode(pango::WrapMode::WordChar)
                    .selectable(true)
                    .build();
                name(&value, key);
                Input::Value(Tall::new(&value, true), value)
            }
            Control::Buttons(_) => {
                let buttons = Buttons::new(surface, Align::End);
                Input::Buttons(plain(Some(buttons.holder.upcast_ref())), buttons)
            }
            Control::Shortcut(description) => {
                let recorder = Recorder::new(surface, key, description);
                let row = plain(Some(recorder.holder.upcast_ref()));
                Input::Shortcut(row, recorder)
            }
            Control::Note { .. } => {
                let sign = gtk::Image::new();
                let buttons = Buttons::new(surface, Align::End);
                let row = plain(Some(buttons.holder.upcast_ref()));
                Input::Note(row, sign, buttons)
            }
            Control::Items(_) => return None,
        };
        let lock = images::image(&Icon::Symbol(Symbol::Managed), 16);
        Some(Field { input, lock })
    }

    pub fn widget(&self) -> &gtk::Widget {
        match &self.input {
            Input::Switch(row) => row.upcast_ref(),
            Input::Choice(row, _) => row.upcast_ref(),
            Input::Time(row, _) => row.upcast_ref(),
            Input::Entry(row, _)
            | Input::Buttons(row, _)
            | Input::Shortcut(row, _)
            | Input::Note(row, _, _) => row.upcast_ref(),
            Input::Lines(tall, _) | Input::Value(tall, _) => tall.row.upcast_ref(),
        }
    }

    /// The lock is in the row only while it is needed: a row keeps room for a
    /// picture that nobody sees.
    fn show_lock(&self, is_managed: bool) {
        if self.lock.parent().is_some() == is_managed {
            return;
        }
        if let Input::Lines(tall, _) | Input::Value(tall, _) = &self.input {
            match is_managed {
                true => tall.head.prepend(&self.lock),
                false => tall.head.remove(&self.lock),
            }
        } else if let Some(row) = self.widget().downcast_ref::<adw::ActionRow>() {
            match is_managed {
                true => row.add_prefix(&self.lock),
                false => row.remove(&self.lock),
            }
        }
    }

    /// Brings the row to the state of the description.
    pub fn set(&mut self, row: &Row, late: &mut Late) {
        let widget = self.widget().clone();
        self.show_lock(row.is_managed);
        match &mut self.input {
            Input::Lines(tall, _) | Input::Value(tall, _) => tall.set(row),
            _ => {
                if let Some(action) = widget.downcast_ref::<adw::ActionRow>() {
                    action.set_title(&row.label);
                    let more = row.problem.as_ref().or(row.help.as_ref());
                    action.set_subtitle(more.map_or("", String::as_str));
                    if row.problem.is_some() {
                        action.add_css_class("viareto-problem");
                    } else {
                        action.remove_css_class("viareto-problem");
                    }
                }
            }
        }
        match (&mut self.input, &row.control) {
            (Input::Switch(switch), Control::Switch(on)) => {
                name(switch, &row.key);
                switch.set_active(*on);
            }
            (Input::Choice(list, now), Control::Choice { options, chosen }) => {
                name(list, &row.key);
                list.set_selected(now.set(options, chosen.as_ref()));
            }
            (Input::Entry(_, entry), Control::Text(field)) => set_entry(entry, row, field, late),
            (Input::Time(_, spin), Control::Time(time)) => {
                let minutes = f64::from(time.hour) * 60.0 + f64::from(time.minute);
                if (spin.value() - minutes).abs() > 0.5 {
                    spin.set_value(minutes);
                } else if spin.text().is_empty() {
                    // Midnight is the value of a new field, which has no text
                    // before the first change.
                    spin.set_text(&calendar::minutes(spin.value_as_int()));
                }
                label(spin, &row.label);
            }
            (Input::Lines(_, view), Control::Text(field)) => {
                let there = content(&view.buffer());
                if there != field.text {
                    if has_focus(view) {
                        late.push((row.key.clone(), there));
                    } else {
                        view.buffer().set_text(&field.text);
                    }
                }
                label(view, &row.label);
            }
            (Input::Value(_, value), Control::Value { text, tone, code }) => {
                value.set_label(text);
                images::set_tone(value, *tone);
                if *code {
                    value.add_css_class("monospace");
                } else {
                    value.remove_css_class("monospace");
                }
            }
            (Input::Buttons(_, now), Control::Buttons(buttons)) => now.set(buttons),
            (Input::Shortcut(_, recorder), Control::Shortcut(description)) => {
                recorder.set(row, description);
            }
            (
                Input::Note(line, sign, now),
                Control::Note {
                    tone,
                    spoken,
                    buttons,
                    ..
                },
            ) => {
                // A form can reveal a notice even when it has no buttons.
                name(line, &row.key);
                line.set_subtitle(&row.note().unwrap_or_default());
                let symbol = match tone {
                    Tone::Success => Symbol::Success,
                    Tone::Warning => Symbol::Warning,
                    Tone::Error => Symbol::Error,
                    Tone::Plain | Tone::Secondary | Tone::Info => Symbol::Info,
                };
                sign.set_icon_name(Some(images::symbol(symbol)));
                // A hidden sign would still take its place in the row.
                match (sign.parent().is_some(), *tone != Tone::Plain) {
                    (false, true) => line.add_prefix(sign),
                    (true, false) => line.remove(sign),
                    _ => {}
                }
                images::set_tone(sign, *tone);
                let spoken = spoken.as_deref().unwrap_or_default();
                sign.update_property(&[gtk::accessible::Property::Label(spoken)]);
                now.set(buttons);
            }
            // The shape of the page says that the kinds are the same.
            _ => {}
        }
        widget.set_sensitive(row.enabled);
    }
}
