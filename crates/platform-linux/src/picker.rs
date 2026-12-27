//! The picker: a window without a title bar that has a button for each
//! browser.
//!
//! GTK has no such control. It is composed of an `AdwWindow` and flat
//! buttons. X11 lets it appear at the pointer. On Wayland it is a surface of a
//! layer, which can do that too. Where the compositor has no layers, it
//! chooses the place of the window.
//!
//! Where the window can choose its place, it opens with the usual choice under
//! the pointer. The second click of a double click on a link chooses nothing.
//!
//! Several links are a list below the entries. While the window is open its
//! upper edge stays, so that a further link moves no entry away from under the
//! pointer.
//!
//! The field that finds an entry is the one of GTK. A key that belongs to
//! nothing else goes into it, wherever the focus is.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gdk4_x11::X11Surface;
use gtk::{Align, gdk, glib, pango};
use viareto_ui_model::{
    Action, Area, Change, Content, Frame, Key, KeyName, Layout, Modifier, Opening, Picker,
    PickerAction, PickerEntry, Point, Shortcut, Spot, Step, Surface,
};

use crate::choices::Choices;
use crate::field::{self, has_focus, label, name};
use crate::layer::{self, Found, Search};
use crate::link::{self, LinkLine};
use crate::native::{Keyboard, Layer};
use crate::shell::{act, change, press_with, server, with};
use crate::waiting::{Links, check_box, set};
use crate::{front, images, keys, x11};

const SURFACE: Surface = Surface::Picker;
const MARGIN: i32 = 16;
/// The room for the shadow around a surface of a layer, as in the style.
const SHADOW: i32 = 24;

pub struct Panel {
    pub window: adw::Window,
    /// The window as a surface of a layer, where the compositor has them.
    layer: Option<Layer>,
    app: adw::Application,
    pub frame: Option<Frame>,
    /// Everything in the window. What the user can be in stays the same
    /// control while the question changes.
    parts: gtk::Box,
    search_field: SearchField,
    choices: Choices,
    always: Always,
    /// The link below the entries, when it is more than a text or the line
    /// says something else.
    link: LinkLine,
    /// The code of the link, while it is open.
    code: Option<gtk::Popover>,
    /// The line below the entries, and the buttons at both sides of it.
    line: gtk::Label,
    sides: [gtk::Box; 2],
    actions: Vec<gtk::Button>,
    links: Option<Links>,
    /// The entry that Return chooses while the focus is somewhere else.
    home: usize,
    /// Return was pressed before the entries for the text came.
    waits: Option<Vec<Modifier>>,
    /// The keys that are down, to tell a new press from a repetition.
    down: HashSet<u32>,
    /// Where the user was when the picker opened.
    spot: Option<x11::Spot>,
    /// Looks for that place. The picker appears when it ends.
    search: Option<Search>,
    /// What a screen reader says then.
    words: Option<String>,
    /// The surface of the layer has the keyboard. GTK takes every such surface
    /// for the active window.
    has_keyboard: bool,
    /// Since when the user can leave the surface for another window.
    loose: Option<Instant>,
    /// The compositor took the keyboard away at once when that was allowed.
    holds: bool,
    /// The size and the place that the surface of the layer has.
    placed: Option<Placed>,
    /// The output that it is on.
    output: Option<gdk::Monitor>,
    /// Where it is while it is open.
    area: Option<x11::Area>,
    pointer: Pointer,
    /// When the last question went away.
    closed: Option<Instant>,
    /// The user has chosen a place, and a browser may be about to open.
    chosen: bool,
    /// Takes the window away that nobody sees any more.
    leaves: Option<glib::SourceId>,
    /// Until when the picker takes the keyboard back, and how many times.
    keeps: Option<(Instant, u8)>,
    /// Runs while the user may still be typing for another window.
    pause: Option<glib::SourceId>,
}

/// The pointer. Its places are those of the screen under X11, because the
/// window comes there somewhere else and then goes to the pointer. Wayland
/// tells only the place in the window.
#[derive(Default)]
struct Pointer {
    /// When the window came to the screen.
    came: Option<Instant>,
    /// Where it was when the window came.
    rests: Option<Opening>,
    last: Option<Point>,
    has_moved: bool,
}

/// A user who leaves the picker for another window needs longer than this.
const SLIPS: Duration = Duration::from_millis(200);
/// How long after a surface of a layer its output may go.
const LEAVES: Duration = Duration::from_millis(100);

/// The size of a window, and its upper left corner where one is known.
type Placed = ((i32, i32), Option<(i32, i32)>);

/// How long a browser may need to open its window after an answer.
const STARTS: Duration = Duration::from_secs(10);
/// How long a browser that runs already may need to come to the front.
const TOKEN_LASTS: Duration = Duration::from_millis(1500);
/// How many windows it may open then: the ones from its last session too.
const WINDOWS: u8 = 3;
/// Somebody who types leaves less time than this between two keys.
const PAUSE: Duration = Duration::from_secs(1);

/// A window for one question. It is made while there is none, so that it is
/// there at once.
fn window(app: &adw::Application, parts: &gtk::Box) -> (adw::Window, Option<Layer>) {
    let window = adw::Window::builder()
        .application(app)
        .resizable(false)
        // Instead of the least size of a window of libadwaita, which is
        // more than two browsers need.
        .width_request(1)
        .height_request(1)
        .build();
    let layer = with(|state| state.has_layers).then(|| Layer::new(&window, c"viareto-picker"));
    if layer.is_some() {
        // The compositor draws nothing around it, and GTK does not either.
        let panel = gtk::Box::builder().css_classes(["viareto-panel"]).build();
        panel.append(parts);
        window.add_css_class("viareto-layer");
        window.set_content(Some(&panel));
    } else {
        window.set_content(Some(parts));
    }
    let is_layer = layer.is_some();
    window.connect_close_request(move |_| {
        if is_layer {
            glib::timeout_add_local_once(LEAVES, closed);
        } else {
            act(SURFACE, Action::Dismissed);
        }
        glib::Propagation::Stop
    });
    window.connect_realize(|window| {
        // The size is known here, and only then the place.
        if let Some(surface) = window.surface() {
            surface.connect_layout(|_, _, _| place());
        }
    });
    if is_layer {
        // The menu of an entry has a surface too, and its events come here.
        let events = gtk::EventControllerLegacy::new();
        events.set_propagation_phase(gtk::PropagationPhase::Capture);
        events.connect_event(|events, event| {
            let window = events.widget().and_downcast::<adw::Window>();
            let focus = event.downcast_ref::<gdk::FocusEvent>();
            if let (Some(focus), Some(window)) = (focus, window) {
                keyboard_moved(&window, focus.is_in());
            }
            glib::Propagation::Proceed
        });
        window.add_controller(events);
    } else {
        window.connect_is_active_notify(|window| keyboard_moved(window, window.is_active()));
    }
    // GTK takes the mark of the focus away after a few seconds, but here it
    // tells what Return chooses.
    window.connect_focus_visible_notify(|window| {
        if !window.gets_focus_visible() && !is_quiet() {
            window.set_focus_visible(true);
        }
    });
    window.connect_focus_widget_notify(|_| follow_focus());
    window.connect_map(|_| {
        with(|state| {
            if let Some(panel) = &mut state.picker {
                panel.pointer.came = Some(Instant::now());
            }
        });
    });
    let typing = gtk::EventControllerKey::new();
    // Before a button takes Return or Space.
    typing.set_propagation_phase(gtk::PropagationPhase::Capture);
    typing.connect_key_pressed(|typing, key, code, held| {
        if typed(key, code, held) {
            return glib::Propagation::Stop;
        }
        match find(key, held) {
            // The field gets the key that the user has pressed for it.
            Some(field) => typing.forward(&field).into(),
            None => glib::Propagation::Proceed,
        }
    });
    typing.connect_key_released(|_, key, code, held| {
        // An event has the modifiers from before it.
        show_held(&keys::modifiers(held - keys::modifier(key)));
        with(|state| {
            if let Some(panel) = &mut state.picker {
                panel.down.remove(&code);
            }
        });
    });
    window.add_controller(typing);
    let moves = gtk::EventControllerMotion::new();
    moves.set_propagation_phase(gtk::PropagationPhase::Capture);
    moves.connect_enter(|_, x, y| pointed((x, y)));
    moves.connect_motion(|_, x, y| pointed((x, y)));
    window.add_controller(moves);
    let press = gtk::GestureClick::new();
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    press.connect_pressed(|press, _, x, y| {
        if is_second_click((x, y)) {
            press.set_state(gtk::EventSequenceState::Claimed);
            return;
        }
        end_pause();
        // Under X11 the window manager gives the keyboard to a window that is
        // clicked. There may be none.
        let window = press.widget().and_downcast::<adw::Window>();
        let window = window.filter(|window| !window.is_active());
        if let (Some(server), Some(window)) = (server(), window) {
            server.focus(&window, press.current_event_time());
        }
        take_keyboard();
        show_keyboard();
    });
    window.add_controller(press);
    // The question does not wait for this.
    WidgetExt::realize(&window);
    (window, layer)
}

/// The pointer is here. As in a menu, the entry below it becomes the one that
/// Return opens, but only when the user has moved it there. GTK also reports
/// it when the window comes, and when an entry moves below it.
fn pointed(point: Point) {
    let now = on_screen(point);
    let has_server = server().is_some();
    let entry = with(|state| {
        let panel = state.picker.as_mut()?;
        panel.frame.as_ref()?;
        let spot = panel.spot.filter(|_| has_server);
        let opening = spot.and_then(|spot| spot.opening());
        let pointer = &mut panel.pointer;
        let rests = pointer.rests.get_or_insert_with(|| {
            let came = pointer.came.unwrap_or_else(Instant::now);
            // Sway tells about the pointer only when it moves, and that can be
            // much later.
            let new = || Opening::new(now, Area::default(), 1.0).since(came);
            let mut opening = opening.unwrap_or_else(new);
            opening.show(came);
            opening
        });
        pointer.has_moved |= !rests.is_at_rest(now);
        let is_same = pointer.last.replace(now) == Some(now);
        if is_same || !pointer.has_moved || panel.quiet().is_some() {
            return None;
        }
        let at = panel.choices.at(point, &panel.window)?;
        let is_same = at == panel.home;
        panel.home = at;
        // A field and a check box keep the keyboard.
        let has_focus = matches!(panel.focused(), Some(Spot::Entry(_)) | None);
        let cell = panel.choices.cells().get(at).cloned();
        (!is_same).then_some(cell.filter(|_| has_focus))
    });
    if let Some(cell) = entry {
        if let Some(cell) = cell {
            cell.grab_focus();
        }
        follow_focus();
    }
}

/// A place in the window as one of [`Pointer`].
fn on_screen(point: Point) -> Point {
    server().and_then(|server| server.point()).unwrap_or(point)
}

/// Whether this click is the second one of a double click on the link.
fn is_second_click(point: Point) -> bool {
    let point = on_screen(point);
    with(|state| {
        let panel = state.picker.as_ref()?;
        let settings = panel.window.settings();
        let time = u64::try_from(settings.gtk_double_click_time()).ok()?;
        let distance = f64::from(settings.gtk_double_click_distance());
        let rests = panel.pointer.rests.as_ref()?;
        Some(rests.is_second_click(point, Duration::from_millis(time), distance))
    })
    .unwrap_or_default()
}

/// The picker got the keyboard, or lost it.
fn keyboard_moved(window: &adw::Window, is_here: bool) {
    let layer = with(|state| {
        // The one from the last question goes away.
        let panel = state.picker.as_mut().filter(|it| it.window == *window)?;
        panel.has_keyboard = is_here;
        Some(panel.layer.clone())
    });
    let Some(layer) = layer else {
        return;
    };
    if is_here {
        match layer {
            Some(layer) => loosen(&layer),
            // X11 gives the keyboard only to a window that the user clicks.
            None if server().is_none() => wait_for_pause(),
            None => {}
        }
    } else if !layer.is_some_and(|layer| holds(&layer)) {
        leave();
        come_back();
    }
    show_keyboard();
}

/// From now on the user can leave the picker for another window.
fn loosen(layer: &Layer) {
    let may_leave = with(|state| {
        let panel = state.picker.as_mut().filter(|panel| !panel.holds)?;
        panel.loose = Some(Instant::now());
        Some(())
    });
    if may_leave.is_some() {
        layer.set_keyboard(Keyboard::AsWindow);
    }
}

/// Sway, niri, labwc and Hyprland give the keyboard to a window as soon as the
/// picker lets go of it. There the picker has it until the answer.
fn holds(layer: &Layer) -> bool {
    let slipped = with(|state| {
        let panel = state.picker.as_mut()?;
        panel.frame.as_ref()?;
        let is_new = panel.loose.take()?.elapsed() < SLIPS;
        panel.holds |= is_new;
        is_new.then_some(())
    });
    if slipped.is_some() {
        layer.set_keyboard(Keyboard::Always);
    }
    slipped.is_some()
}

/// The surface of the layer is closed. The user can do that, but it also goes
/// with its output, and then the question comes back on another one.
fn closed() {
    let is_gone = with(|state| {
        let panel = state.picker.as_ref()?;
        panel.frame.as_ref()?;
        let shown = || {
            let surface = panel.window.surface()?;
            WidgetExt::display(&panel.window).monitor_at_surface(&surface)
        };
        let output = panel.output.clone().or_else(shown);
        Some(output.is_none_or(|output| !output.is_valid()))
    });
    match is_gone {
        Some(true) => {
            again();
            present_layer(false);
        }
        Some(false) => act(SURFACE, Action::Dismissed),
        None => {}
    }
}

/// Asks for the keyboard after a click on a link. `KWin` gives it to a surface
/// on the screen only when that wanted none in the frame before.
fn ask(layer: &Layer, window: &adw::Window) {
    let has_keyboard = with(|state| state.picker.as_ref().map(|panel| panel.has_keyboard));
    let clock = window.frame_clock().filter(|_| window.is_visible());
    let Some(clock) = clock.filter(|_| has_keyboard == Some(false)) else {
        layer.set_keyboard(Keyboard::Always);
        return;
    };
    layer.set_keyboard(Keyboard::Never);
    window.queue_draw();
    let drawn = Rc::new(Cell::new(None));
    let handler = Rc::clone(&drawn);
    let window = window.downgrade();
    drawn.set(Some(clock.connect_after_paint(move |clock| {
        if let Some(handler) = handler.take() {
            clock.disconnect(handler);
        }
        let layer = with(|state| {
            let panel = state.picker.as_ref()?;
            panel.frame.as_ref()?;
            let is_same = window.upgrade().is_some_and(|it| it == panel.window);
            panel.layer.clone().filter(|_| is_same)
        });
        if let Some(layer) = layer {
            layer.set_keyboard(Keyboard::Always);
        }
    })));
}

/// Asks for the keyboard for a surface of a layer that has none.
fn take_keyboard() {
    let layer = with(|state| {
        let panel = state.picker.as_ref()?;
        panel.layer.clone().filter(|_| !panel.has_keyboard)
    });
    if let Some(layer) = layer {
        layer.set_keyboard(Keyboard::Always);
    }
}

/// The field that finds an entry.
struct SearchField {
    entry: gtk::SearchEntry,
    /// An input method is composing a character, and every key is for it.
    composes: Rc<Cell<bool>>,
}

impl SearchField {
    fn new() -> SearchField {
        let entry = gtk::SearchEntry::new();
        entry.set_visible(false);
        entry.connect_changed(|entry| {
            let key = Key::from(entry.widget_name().as_str());
            let typed = entry.text().into();
            change(SURFACE, &key, Change::Typed(typed));
        });
        let composes = Rc::new(Cell::new(false));
        if let Some(text) = entry.delegate().and_downcast::<gtk::Text>() {
            let composes = Rc::clone(&composes);
            text.connect_preedit_changed(move |_, text| composes.set(!text.is_empty()));
        }
        SearchField { entry, composes }
    }

    fn typed(&self) -> String {
        self.entry.text().into()
    }

    /// The field of a list is always there. The one of a row comes with the
    /// first letter and goes when it is empty and the user has left it.
    fn is_shown(&self, picker: &Picker) -> bool {
        let filter = picker.filter.as_ref();
        filter.is_some_and(|filter| {
            filter.stays || has_focus(&self.entry) || !self.entry.text().is_empty()
        })
    }
}

/// The check box that makes a rule of the choice.
struct Always {
    check: gtk::CheckButton,
    title: gtk::Label,
    detail: gtk::Label,
}

impl Always {
    fn new() -> Always {
        let title = gtk::Label::builder()
            .ellipsize(pango::EllipsizeMode::Middle)
            .max_width_chars(50)
            .xalign(0.0)
            .build();
        let detail = gtk::Label::builder()
            .ellipsize(pango::EllipsizeMode::End)
            .max_width_chars(50)
            .xalign(0.0)
            .css_classes(["caption", "dim-label"])
            .build();
        let both = gtk::Box::new(gtk::Orientation::Vertical, 0);
        both.append(&title);
        both.append(&detail);
        // It gets the name of its key with the question.
        let check = check_box(SURFACE, &Key::from(""));
        check.set_child(Some(&both));
        check.set_visible(false);
        Always {
            check,
            title,
            detail,
        }
    }

    fn show(&self, picker: &Picker) {
        self.check.set_visible(picker.always.is_some());
        let Some(always) = &picker.always else { return };
        name(&self.check, &always.check.key);
        self.title.set_label(&always.check.label);
        label(&self.check, &always.check.label);
        let detail = always.detail.as_deref();
        self.detail.set_label(detail.unwrap_or_default());
        self.detail.set_visible(detail.is_some());
        let spoken = gtk::accessible::Property::Description(detail.unwrap_or_default());
        self.check.update_property(&[spoken]);
        self.check.set_halign(match picker.layout {
            Layout::Row => Align::Center,
            Layout::List => Align::Start,
        });
        set(&self.check, &always.check);
    }
}

impl Panel {
    pub fn new(app: &adw::Application) -> Panel {
        let parts = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .margin_top(14)
            .margin_bottom(10)
            .margin_start(MARGIN)
            .margin_end(MARGIN)
            .build();
        let link = LinkLine::new(SURFACE);
        let line = gtk::Label::builder()
            .ellipsize(pango::EllipsizeMode::End)
            .css_classes(["caption"])
            .build();
        let sides = [(); 2].map(|()| gtk::Box::builder().spacing(6).build());
        // The line stays in the middle, whether the buttons are there or not.
        let foot = gtk::CenterBox::builder()
            .start_widget(&sides[0])
            .center_widget(&line)
            .end_widget(&sides[1])
            .build();
        let (search_field, choices, always) = (SearchField::new(), Choices::new(), Always::new());
        parts.append(&search_field.entry);
        parts.append(&choices.view);
        parts.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        parts.append(&link.view);
        parts.append(&foot);
        parts.append(&always.check);
        let (window, layer) = window(app, &parts);
        Panel {
            window,
            layer,
            app: app.clone(),
            frame: None,
            parts,
            search_field,
            choices,
            always,
            link,
            code: None,
            line,
            sides,
            actions: Vec::new(),
            links: None,
            home: 0,
            waits: None,
            down: HashSet::new(),
            spot: None,
            search: None,
            words: None,
            has_keyboard: false,
            loose: None,
            holds: false,
            placed: None,
            output: None,
            area: None,
            pointer: Pointer::default(),
            closed: None,
            chosen: false,
            leaves: None,
            keeps: None,
            pause: None,
        }
    }

    /// What the window says while no key chooses anything, because nobody has
    /// asked for it.
    fn quiet(&self) -> Option<&str> {
        let Content::Picker(picker) = &self.frame.as_ref()?.content else {
            return None;
        };
        let quiet = picker.quiet.as_deref()?;
        (self.pause.is_some() || !self.is_active()).then_some(quiet)
    }

    fn is_active(&self) -> bool {
        match self.layer {
            Some(_) => self.has_keyboard,
            None => self.window.is_active(),
        }
    }

    /// The size of a surface of a layer, with the room for the shadow. GTK
    /// takes the size that it is told, also when the content grows.
    fn fit(&self) -> (i32, i32) {
        let content = AdwWindowExt::content(&self.window);
        let size = content.map(|content| {
            let width = content.measure(gtk::Orientation::Horizontal, -1).1;
            (width, content.measure(gtk::Orientation::Vertical, width).1)
        });
        let size = size.unwrap_or_default();
        // This asks for another layout.
        if self.window.default_size() != size {
            self.window.set_default_size(size.0, size.1);
        }
        size
    }

    /// Puts the content into a new window, and gives the old one back.
    ///
    /// A window that comes to the screen again is another object for a screen
    /// reader, while its content still names the one from before. The reader
    /// then knows no window at the focus, and reads it wrong.
    fn renew(&mut self) -> adw::Window {
        match self.parts.parent().and_downcast::<gtk::Box>() {
            Some(panel) => panel.remove(&self.parts),
            None => self.window.set_content(None::<&gtk::Widget>),
        }
        let (new, layer) = window(&self.app, &self.parts);
        self.layer = layer;
        self.has_keyboard = false;
        self.loose = None;
        self.placed = None;
        self.output = None;
        new.set_title(self.window.title().as_deref());
        std::mem::replace(&mut self.window, new)
    }

    /// The width that the entries may take.
    fn space(&self) -> i32 {
        let widest = || field::smallest(gdk::Rectangle::width);
        let width = self.spot.map(|spot| spot.width()).or_else(widest);
        width.unwrap_or(1280) * 9 / 10
    }

    /// The height that the window may take.
    fn room(&self) -> i32 {
        let highest = || Some(field::smallest(gdk::Rectangle::height)? * 8 / 10);
        let top = self.area.map(|area| area.y);
        let height = self.spot.map(|spot| spot.height(top)).or_else(highest);
        height.unwrap_or(640)
    }

    fn focused(&self) -> Option<Spot> {
        if has_focus(&self.search_field.entry) {
            return Some(Spot::Filter);
        }
        if self.link.is_edited() {
            return Some(Spot::Link);
        }
        if has_focus(&self.always.check) {
            return Some(Spot::Always);
        }
        let cell = self.choices.focused().map(Spot::Entry);
        cell.or_else(|| self.links.as_ref()?.focused())
    }

    fn control(&self, spot: Spot) -> Option<gtk::Widget> {
        match spot {
            Spot::Entry(at) => {
                let cells = self.choices.cells();
                cells.get(at).or(cells.first()).cloned().map(Cast::upcast)
            }
            Spot::Filter => Some(self.search_field.entry.clone().upcast()),
            Spot::Link => Some(self.link.field.clone().upcast()),
            Spot::Always => Some(self.always.check.clone().upcast()),
            Spot::Check(at) => self.links.as_ref()?.check(at).map(Cast::upcast),
            Spot::Button(at) => self.links.as_ref()?.button(at).map(Cast::upcast),
        }
    }

    /// What decides where the window goes. A window that nobody asked for
    /// stays beside the pointer.
    fn place(&self, of: &impl IsA<gtk::Widget>) -> x11::Place {
        let under = match self.area {
            _ if self.quiet().is_some() => None,
            // An open window stays, whatever is below the pointer by now.
            Some(_) => Some(Point::default()),
            None => self.choices.middle(self.home, of),
        };
        x11::Place {
            under,
            old: self.area,
        }
    }

    /// The entry for a Return that came before the entries for the text.
    fn chosen_late(&mut self, picker: &Picker) -> Option<(Key, Vec<Modifier>)> {
        let is_ready = picker.has_found(&self.search_field.typed());
        let held = self.waits.take_if(|_| is_ready)?;
        let key = picker.key_at(Spot::Entry(self.home))?;
        Some((key.clone(), held))
    }

    /// Puts new content into the window. Nothing hears of it, because there is
    /// no question in this moment.
    fn fill(&mut self, picker: &Picker, old: Option<&Picker>) {
        // The screen reader says the title when the window gets the focus.
        self.window.set_title(Some(&picker.label));
        self.link.fill(picker, old);
        if let Some(filter) = &picker.filter {
            let entry = &self.search_field.entry;
            name(entry, &filter.key);
            label(entry, &filter.label);
            entry.set_placeholder_text(Some(&filter.label));
            // The user may have typed on since then.
            if old.is_none() && entry.text() != filter.text {
                entry.set_text(&filter.text);
            }
        }
        let is_shown = self.search_field.is_shown(picker);
        self.search_field.entry.set_visible(is_shown);
        let space = self.space() - 2 * MARGIN;
        self.choices.fill(picker, old, space);
        for cell in self.choices.cells() {
            cell.set_sensitive(!picker.is_blocked());
        }
        self.always.show(picker);

        // Room for the longest text that can stand here, so that the window
        // keeps its size.
        let texts = picker.lines().chain(picker.link_text());
        let longest = texts.map(|text| text.chars().count()).max();
        let longest = i32::try_from(longest.unwrap_or_default()).unwrap_or(40);
        self.line.set_width_chars(longest.min(40));
        // It hangs at one of the buttons.
        if let Some(code) = self.code.take() {
            link::close_code(&code);
        }
        for button in self.actions.drain(..) {
            if let Some(side) = button.parent().and_downcast::<gtk::Box>() {
                side.remove(&button);
            }
        }
        self.actions = picker.actions.iter().map(action).collect();
        for (button, action) in self.actions.iter().zip(&picker.actions) {
            self.sides[usize::from(!action.before)].append(button);
        }
        if let Some(waiting) = &picker.waiting {
            let links = self.links.get_or_insert_with(|| {
                let links = Links::new(SURFACE, &waiting.all.key, space);
                self.parts.append(&links.view);
                links
            });
            links.update(SURFACE, waiting);
        } else if let Some(links) = self.links.take() {
            self.parts.remove(&links.view);
        }
        // The entries keep their room as long as they can, and the list of the
        // links gets what is left.
        self.choices.stretch(picker);
        let over = |panel: &Panel| {
            let height = panel.parts.measure(gtk::Orientation::Vertical, -1).1;
            Some(height - panel.room()).filter(|over| *over > 0)
        };
        if let (Some(links), Some(by)) = (&self.links, over(self)) {
            links.shrink(by);
        }
        if let Some(by) = over(self) {
            self.choices.shrink(by);
        }
        self.choices.note_size(picker);
    }
}

#[cfg(feature = "probe")]
impl Panel {
    pub fn lines(&self) -> (Option<String>, String) {
        (self.link.read(), self.line.label().into())
    }

    pub fn shown_code(&self) -> Option<(String, i32)> {
        let code = self.code.as_ref().filter(|code| code.is_mapped())?;
        link::read_code(code)
    }
}

pub fn show(frame: Frame, token: Option<String>) {
    let Content::Picker(picker) = &frame.content else {
        return;
    };
    let Some(mut panel) = with(|state| state.picker.take()) else {
        return;
    };
    let old = panel.frame.take();
    let had_focus = panel.focused();
    let display = WidgetExt::display(&panel.window);
    if old.is_none() {
        panel.down.clear();
        panel.chosen = false;
        panel.waits = None;
        if let Some(leaves) = panel.leaves.take() {
            leaves.remove();
        }
        panel.window.set_opacity(1.0);
        panel.area = None;
        panel.pointer = Pointer::default();
        panel.spot = None;
        // A new list starts at its top.
        if let Some(links) = panel.links.take() {
            panel.parts.remove(&links.view);
        }
        // The browser of the question before comes to the front about now.
        let just = |at: Instant| at.elapsed() < Duration::from_secs(1);
        let follows = panel.closed.is_some_and(just) && picker.quiet.is_none();
        panel.keeps = follows.then(|| (Instant::now() + STARTS, WINDOWS));
        if let Some(server) = server() {
            panel.spot = server.spot(&display);
            // A key that is still down from before must not choose.
            panel.down.extend(server.down());
        }
    }
    let before = old.as_ref().and_then(|old| match &old.content {
        Content::Picker(old) => Some(old),
        _ => None,
    });
    panel.fill(picker, before);
    let start = picker.start();
    let (spot, home) = before.map_or((Spot::Entry(start), start), |old| {
        picker.after(old, had_focus, panel.home)
    });
    panel.home = home;
    let chosen = panel.chosen_late(picker);
    // What is still in the list has the keyboard still.
    let focus = match spot {
        spot if panel.focused() == Some(spot) => None,
        spot => panel.control(spot),
    };
    let comes_forward = old.is_none_or(|old| old.serial == frame.serial);
    let has_quiet = picker.quiet.is_some();
    panel.frame = Some(frame);
    with(|state| state.picker = Some(panel));
    if !has_quiet {
        end_pause();
    }
    if let Some(control) = focus {
        go(&control);
    }
    follow_focus();
    // The content may have another size now. A window finds that out itself.
    if with(|state| state.has_layers) {
        place_layer();
    }
    if comes_forward && has_quiet {
        present_quietly();
    } else if comes_forward {
        present(token);
    }
    show_keyboard();
    if let Some((key, held)) = chosen {
        press_with(SURFACE, &key, held);
    }
}

/// Shows the surface of the layer. `false` if the compositor has no layers.
fn present_layer(wants_keyboard: bool) -> bool {
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        let is_open = panel.window.is_visible() || panel.search.is_some();
        Some((panel.layer.clone()?, panel.window.clone(), is_open))
    });
    let Some((layer, window, is_open)) = found else {
        return false;
    };
    if wants_keyboard {
        ask(&layer, &window);
        window.set_focus_visible(true);
    }
    if !is_open {
        let search = Search::start(&WidgetExt::display(&window), appear);
        with(|state| {
            if let Some(panel) = &mut state.picker {
                panel.search = Some(search);
            }
        });
    }
    true
}

/// The place of the user is known, or nobody knows it.
fn appear(found: Found) {
    let ready = with(|state| {
        let panel = state.picker.as_mut()?;
        let search = panel.search.take();
        panel.frame.as_ref()?;
        panel.spot = found.as_ref().map(|(_, spot)| *spot);
        panel.output = found.as_ref().map(|(monitor, _)| monitor.clone());
        panel.area = None;
        let words = panel.words.take();
        Some((search, panel.layer.clone()?, panel.window.clone(), words))
    });
    if let Some((search, layer, window, words)) = ready {
        drop(search);
        layer.put_on(found.as_ref().map(|(monitor, _)| monitor));
        place();
        window.set_visible(true);
        if let Some(words) = words {
            say(&words);
        }
    }
}

/// Has a screen reader say something, once the window is on the screen.
pub fn say(words: &str) {
    let window = with(|state| {
        let panel = state.picker.as_mut()?;
        if panel.search.is_some() {
            panel.words = Some(words.to_owned());
            return None;
        }
        Some(panel.window.clone())
    });
    if let Some(window) = window {
        crate::window::announce(window.upcast_ref(), words);
    }
}

/// Opens the window for a user who may be typing in another one. Under X11 it
/// leaves the keyboard there. Wayland has no way to say that, so the keys do
/// nothing until there is a pause.
fn present_quietly() {
    if present_layer(false) {
        return;
    }
    let Some(window) = with(|state| Some(state.picker.as_ref()?.window.clone())) else {
        return;
    };
    if let Some(surface) = window.surface().and_downcast::<X11Surface>() {
        // A window manager takes this time for a window that nobody wants yet.
        // https://specifications.freedesktop.org/wm-spec/latest/ar01s05.html
        surface.set_user_time(0);
    } else {
        wait_for_pause();
    }
    window.set_visible(true);
}

fn is_quiet() -> bool {
    with(|state| state.picker.as_ref()?.quiet().map(drop)).is_some()
}

/// From now on the keys count after a moment without any.
fn wait_for_pause() {
    end_pause();
    with(|state| {
        let panel = state.picker.as_mut()?;
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        picker.quiet.as_ref()?;
        panel.pause = Some(glib::timeout_add_local_once(PAUSE, || {
            with(|state| state.picker.as_mut()?.pause.take());
            show_keyboard();
        }));
        Some(())
    });
}

fn end_pause() {
    if let Some(pause) = with(|state| state.picker.as_mut()?.pause.take()) {
        pause.remove();
    }
}

/// Shows whether the keys choose something, and which entry Return chooses.
fn show_keyboard() {
    let window = with(|state| {
        let panel = state.picker.as_ref()?;
        panel.frame.as_ref()?;
        Some((panel.window.clone(), panel.quiet().is_none()))
    });
    if let Some((window, is_ready)) = window {
        window.set_focus_visible(is_ready);
    }
    follow_focus();
    show_held(&keys::held());
}

/// Return chooses an entry also while the focus is in a field, a check box or
/// the list. Then that entry is marked. What has the focus or the mark comes
/// into view.
fn follow_focus() {
    let field = with(|state| {
        let panel = state.picker.as_ref()?;
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let field = &panel.search_field;
        Some((field.entry.clone(), field.is_shown(picker)))
    });
    if let Some((field, is_shown)) = field {
        field.set_visible(is_shown);
    }
    let found = with(|state| {
        let panel = state.picker.as_mut()?;
        let focus = panel.focused();
        if let Some(Spot::Entry(at)) = focus {
            panel.home = at;
        }
        let is_marked = panel.quiet().is_none()
            && focus.is_none_or(|focus| picker_of(panel).is_some_and(|it| it.is_for_return(focus)));
        let home = is_marked.then_some(panel.home);
        let place = match (focus, &panel.links) {
            (Some(Spot::Check(at)), Some(links)) if at > 0 => links.scrolls_to(at - 1),
            _ => panel.choices.scrolls_to(panel.home),
        };
        Some((panel.choices.cells().to_vec(), home, place))
    });
    if let Some((cells, home, place)) = found {
        if let Some((place, to)) = place {
            place.set_value(to);
        }
        for (at, cell) in cells.iter().enumerate() {
            if home == Some(at) {
                cell.add_css_class("viareto-home");
            } else {
                cell.remove_css_class("viareto-home");
            }
        }
    }
}

/// Brings the window to the front, for a user who waits for it. So it may take
/// the keyboard.
fn present(token: Option<String>) {
    if present_layer(true) {
        return;
    }
    let find = || with(|state| Some(state.picker.as_ref()?.window.clone()));
    let Some(old) = find() else {
        return;
    };
    let now = front::now(&old);
    if now.is_none() && old.is_visible() && !old.is_active() {
        // Without a token, and with one from before the browser started, a
        // compositor leaves an open window where it is. It puts a new window
        // in front.
        again();
    }
    let Some(window) = find() else {
        return;
    };
    // The entry that Return chooses is marked from the start.
    window.set_focus_visible(true);
    if let Some(token) = now.or(token) {
        window.set_startup_id(&token);
    }
    window.present();
}

/// Gives the question a new window. The focus stays where it is.
fn again() {
    let Some(mut panel) = with(|state| state.picker.take()) else {
        return;
    };
    let focus = panel.focused().and_then(|spot| panel.control(spot));
    let old = panel.renew();
    with(|state| state.picker = Some(panel));
    old.destroy();
    if let Some(control) = focus {
        control.grab_focus();
    }
}

/// Notes that the user has chosen a place. A command such as the one that
/// copies the link opens nothing.
pub fn note_choice(key: &Key) {
    with(|state| {
        let Some(panel) = &mut state.picker else {
            return;
        };
        if let Some(Content::Picker(picker)) = panel.frame.as_ref().map(|it| &it.content) {
            let actions = picker.actions.iter().map(|action| &action.button);
            let below = picker.waiting.iter().flat_map(|waiting| &waiting.buttons);
            panel.chosen = !actions.chain(below).any(|button| button.key == *key);
        }
    });
}

/// The browser comes to the front with a token of the picker. GNOME takes the
/// token only while the window that asked for it has the keyboard, so that
/// window stays for a moment, and nobody sees it.
pub fn hide() {
    end_pause();
    drop(with(|state| state.picker.as_mut()?.search.take()));
    if let Some(code) = with(|state| state.picker.as_mut()?.code.take()) {
        link::close_code(&code);
    }
    // Only the compositors without layers need the window for the token.
    let keeps_window = server().is_none() && !with(|state| state.has_layers);
    let is_seen = with(|state| {
        let panel = state.picker.as_mut()?;
        if panel.frame.take().is_some() {
            panel.closed = Some(Instant::now());
        }
        let has_chosen = std::mem::take(&mut panel.chosen);
        if !keeps_window || !has_chosen || !panel.window.is_active() {
            return None;
        }
        panel.window.set_opacity(0.0);
        let leaves = glib::timeout_add_local_once(TOKEN_LASTS, || {
            with(|state| state.picker.as_mut()?.leaves.take());
            leave();
        });
        if let Some(earlier) = panel.leaves.replace(leaves) {
            earlier.remove();
        }
        Some(())
    });
    if is_seen.is_none() {
        leave();
    }
}

/// Takes the window from the screen if there is no question in it. The one
/// for the next question is ready then.
fn leave() {
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        let is_done = panel.frame.is_none() && panel.window.is_visible();
        is_done.then(|| state.picker.take())?
    });
    let Some(mut panel) = found else {
        return;
    };
    if let Some(leaves) = panel.leaves.take() {
        leaves.remove();
    }
    let old = panel.renew();
    with(|state| state.picker = Some(panel));
    old.destroy();
}

/// The browser that got the link before has just taken the keyboard, while the
/// next link still waits for an answer.
fn come_back() {
    let is_wanted = with(|state| {
        let panel = state.picker.as_mut()?;
        panel.frame.as_ref()?;
        let (until, left) = panel.keeps.take()?;
        if until < Instant::now() {
            return None;
        }
        panel.keeps = (left > 1).then_some((until, left - 1));
        Some(())
    });
    if is_wanted.is_some() {
        glib::idle_add_local_once(|| {
            let window = with(|state| {
                let panel = state.picker.as_ref()?;
                panel.frame.as_ref()?;
                Some(panel.window.clone())
            });
            let has_keyboard = with(|state| Some(state.picker.as_ref()?.is_active()));
            if window.is_some_and(|it| it.is_visible()) && has_keyboard == Some(false) {
                present(None);
            }
        });
    }
}

/// Brings the window to the pointer, where that is allowed.
fn place() {
    if with(|state| state.has_layers) {
        place_layer();
        return;
    }
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        panel.frame.as_ref()?;
        let place = panel.place(&panel.window);
        Some((panel.window.clone(), panel.spot?, place))
    });
    if let (Some(server), Some((window, spot, place))) = (server(), found) {
        let area = server.place(&window, &spot, place);
        with(|state| {
            if let Some(panel) = &mut state.picker {
                panel.area = area;
            }
        });
    }
}

/// The same for a surface of a layer. The compositor puts one without a place
/// into the middle of the output that it likes.
fn place_layer() {
    let Some(mut panel) = with(|state| state.picker.take_if(|panel| panel.frame.is_some())) else {
        return;
    };
    let size = panel.fit();
    let surface = panel.window.surface().filter(|_| panel.window.is_visible());
    if let (None, Some(surface)) = (panel.spot, &surface) {
        panel.output = WidgetExt::display(&panel.window).monitor_at_surface(surface);
        let middle = |output| x11::Spot::on(output, None);
        panel.spot = panel.output.as_ref().map(middle);
    }
    let content = AdwWindowExt::content(&panel.window);
    if let Some(content) = content.filter(|_| panel.area.is_none()) {
        // The place depends on where the usual choice is in the window, and GTK
        // gives the content its places only with the first picture.
        content.allocate(size.0, size.1, -1, None);
    }
    let shown = (size.0 - 2 * SHADOW, size.1 - 2 * SHADOW);
    let place = match panel.parts.parent() {
        Some(around) => panel.place(&around),
        None => panel.place(&panel.parts),
    };
    let corner = panel.spot.map(|spot| spot.corner(shown, place));
    panel.area = corner.map(|(x, y)| x11::Area {
        x,
        y,
        width: shown.0,
        height: shown.1,
    });
    // Every change makes the surface draw itself again, and that comes here.
    let is_new = surface.is_some() && panel.placed.replace((size, corner)) != Some((size, corner));
    if let Some(surface) = surface.filter(|_| is_new) {
        // A click on the shadow is for what is below it.
        let area = gtk::cairo::RectangleInt::new(SHADOW, SHADOW, shown.0, shown.1);
        surface.set_input_region(Some(&gtk::cairo::Region::create_rectangle(&area)));
    }
    let layer = panel.layer.clone();
    with(|state| state.picker = Some(panel));
    if let Some(layer) = layer {
        layer::place(&layer, corner.map(|(x, y)| (x - SHADOW, y - SHADOW)));
    }
}

fn action(description: &PickerAction) -> gtk::Button {
    let button = field::button(SURFACE, &description.button);
    // Its keys work anywhere in the window. Tab stays with the entries.
    button.set_focusable(false);
    if let Some(code) = description.code.clone() {
        button.connect_clicked(move |button| {
            let shown = link::show_code(&code, button);
            with(|state| {
                if let Some(panel) = &mut state.picker {
                    panel.code = Some(shown);
                }
            });
        });
    }
    button
}

/// The picker that is open.
fn picker_of(panel: &Panel) -> Option<&Picker> {
    match &panel.frame.as_ref()?.content {
        Content::Picker(picker) => Some(picker),
        _ => None,
    }
}

/// Says what the held keys do.
fn show_held(held: &[Modifier]) {
    let shown = with(|state| {
        let panel = state.picker.as_ref()?;
        let picker = picker_of(panel)?;
        let (tone, words) = picker.line(held, panel.quiet().is_some());
        // The end of a link says as much as its beginning.
        let is_link = picker.link_text() == Some(words);
        let whole = picker.link.clone().filter(|_| is_link);
        Some((panel.line.clone(), tone, words.to_owned(), whole))
    });
    if let Some((line, tone, words, link)) = shown {
        line.set_ellipsize(match link {
            Some(_) => pango::EllipsizeMode::Middle,
            None => pango::EllipsizeMode::End,
        });
        line.set_label(&words);
        line.set_tooltip_text(link.as_deref());
        images::set_tone(&line, tone);
    }
}

/// What a key means in the picker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Meaning {
    Close,
    /// Takes the text out of the field.
    Clear,
    /// Brings the link back as it was.
    GiveUp,
    /// Goes into the field.
    Find,
    Move(Step),
    /// Return.
    ChooseFocused,
    /// The space bar.
    UseFocused,
    Choose(usize),
    Action(usize),
    /// A button below the list.
    Button(usize),
    CheckAll,
}

/// A key with everything that its meaning depends on.
struct Pressed<'a> {
    key: gdk::Key,
    /// What the key types, in the layout of the user and in a Latin one.
    letters: &'a [char],
    /// Where it is on the keyboard.
    place: Option<&'a str>,
    held: &'a [Modifier],
    focus: Spot,
    /// The text in the field.
    text: &'a str,
}

/// `None` for a key that belongs to the field or to nothing.
fn meaning(pressed: &Pressed<'_>, picker: &Picker) -> Option<Meaning> {
    let &Pressed {
        key,
        letters,
        place,
        held,
        focus,
        text,
    } = pressed;
    let in_field = matches!(focus, Spot::Filter | Spot::Link);
    let is_filtering = picker.is_filtering(focus, text);
    let back = held.contains(&Modifier::Shift) || key == gdk::Key::ISO_Left_Tab;
    match key {
        gdk::Key::Escape if focus == Spot::Link => return Some(Meaning::GiveUp),
        // The text is a link there, and the arrows go through it.
        gdk::Key::Left | gdk::Key::KP_Left | gdk::Key::Right | gdk::Key::KP_Right
            if focus == Spot::Link =>
        {
            return None;
        }
        gdk::Key::Escape if !text.is_empty() => return Some(Meaning::Clear),
        gdk::Key::Escape => return Some(Meaning::Close),
        gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter => {
            return Some(Meaning::ChooseFocused);
        }
        gdk::Key::space if in_field => return None,
        gdk::Key::space => return Some(Meaning::UseFocused),
        gdk::Key::Tab | gdk::Key::KP_Tab | gdk::Key::ISO_Left_Tab => {
            return Some(Meaning::Move(if back {
                Step::Previous
            } else {
                Step::Next
            }));
        }
        // These go through the text. Entries side by side need them more.
        gdk::Key::Left | gdk::Key::KP_Left | gdk::Key::Right | gdk::Key::KP_Right
            if in_field && (picker.layout == Layout::List || !held.is_empty()) =>
        {
            return None;
        }
        gdk::Key::Left | gdk::Key::KP_Left => return Some(Meaning::Move(Step::Left)),
        gdk::Key::Right | gdk::Key::KP_Right => return Some(Meaning::Move(Step::Right)),
        gdk::Key::Up | gdk::Key::KP_Up => return Some(Meaning::Move(Step::Up)),
        gdk::Key::Down | gdk::Key::KP_Down => return Some(Meaning::Move(Step::Down)),
        _ => {}
    }
    let is = |wanted: char| {
        let mut wanted = wanted.to_lowercase();
        wanted
            .next()
            .is_some_and(|wanted| letters.contains(&wanted))
    };
    let is_pressed = |shortcut: &Shortcut| {
        let is_key = match shortcut.key {
            KeyName::Character(key) => is(key),
            KeyName::Delete => matches!(key, gdk::Key::Delete | gdk::Key::KP_Delete),
            _ => false,
        };
        is_key && same(held, &shortcut.modifiers)
    };
    let action = picker
        .actions
        .iter()
        .position(|action| action.button.shortcut.as_ref().is_some_and(is_pressed));
    let control = |key| Shortcut::new(&[Modifier::Control], KeyName::Character(key));
    // A selected part of the link can be copied.
    let is_native = |at: usize| {
        let shortcut = picker.actions[at].button.shortcut.as_ref();
        focus == Spot::Link && shortcut == Some(&control('c'))
    };
    if let Some(action) = action.filter(|at| !is_native(*at)) {
        return Some(Meaning::Action(action));
    }
    if focus == Spot::Link {
        let is_find = picker.filter.is_some() && is_pressed(&control('f'));
        return is_find.then_some(Meaning::Find);
    }
    // In the field these keys change the text.
    if let Some(waiting) = picker.waiting.as_ref().filter(|_| !in_field) {
        let button = waiting
            .buttons
            .iter()
            .position(|button| button.shortcut.as_ref().is_some_and(is_pressed));
        if let Some(button) = button {
            return Some(Meaning::Button(button));
        }
        if is_pressed(&control('a')) {
            return Some(Meaning::CheckAll);
        }
    }
    // A letter of the user goes before the place of a digit key. Some
    // keyboards, such as the Czech and the French one, type digits only
    // together with Shift. What they type without it can be a letter for the
    // field.
    let entry = |matches: &dyn Fn(&PickerEntry) -> bool| {
        picker.entries.iter().position(matches).map(Meaning::Choose)
    };
    let types_letter = letters.iter().any(|letter| letter.is_alphabetic());
    entry(&|entry| !is_filtering && entry.letter.is_some_and(is))
        .or_else(|| entry(&|entry| entry.digit.is_some_and(is)))
        .or_else(|| {
            let place = place.filter(|_| !is_filtering || !types_letter);
            let digit = place?.strip_prefix("Digit")?.chars().next();
            entry(&|entry| entry.digit.is_some() && entry.digit == digit)
        })
        .or_else(|| {
            let is_find = picker.filter.is_some() && is_pressed(&control('f'));
            is_find.then_some(Meaning::Find)
        })
}

/// Whether a key that has no other meaning goes into the field: one that types
/// something, and the one that deletes.
fn is_text(key: gdk::Key, held: &[Modifier], text: &str) -> bool {
    if held.iter().any(|modifier| *modifier != Modifier::Shift) {
        return false;
    }
    let types = |typed: char| !typed.is_control();
    // One key of several for a character.
    let begins = |name: glib::GString| name.starts_with("dead_") || name == "Multi_key";
    key.to_unicode().is_some_and(types)
        || key.name().is_some_and(begins)
        || (key == gdk::Key::BackSpace && !text.is_empty())
}

/// The field, with the keyboard in it, for a key that belongs there.
fn find(key: gdk::Key, state: gdk::ModifierType) -> Option<gtk::Text> {
    let held = keys::modifiers(state);
    let field = with(|state| {
        let panel = state.picker.as_ref()?;
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let field = &panel.search_field;
        let focus = panel.focused();
        let is_elsewhere = !matches!(focus, Some(Spot::Filter | Spot::Link));
        let wants = is_elsewhere && picker.filter.is_some() && panel.pause.is_none();
        (wants && is_text(key, &held, &field.typed())).then(|| field.entry.clone())
    })?;
    enter(&field);
    field.delegate().and_downcast()
}

/// Puts the keyboard into the field, after its text.
fn enter(field: &gtk::SearchEntry) {
    field.set_visible(true);
    field.grab_focus();
    field.set_position(-1);
}

/// Gives the keyboard to a control. A field for the link has its cursor
/// behind the text, because a letter would take the place of a selected one.
fn go(control: &gtk::Widget) {
    match control.downcast_ref::<gtk::Entry>() {
        Some(field) => LinkLine::enter(field),
        None => _ = control.grab_focus(),
    }
}

fn same(held: &[Modifier], wanted: &[Modifier]) -> bool {
    held.len() == wanted.len() && wanted.iter().all(|modifier| held.contains(modifier))
}

/// A key was pressed. `false` when it is not one of the picker.
fn typed(key: gdk::Key, code: u32, state: gdk::ModifierType) -> bool {
    if with(|state| state.picker.as_ref()?.pause.as_ref().map(drop)).is_some() {
        with(|state| Some(state.picker.as_mut()?.down.insert(code)));
        wait_for_pause();
        return true;
    }
    show_held(&keys::modifiers(state | keys::modifier(key)));
    let mut held = keys::modifiers(state);
    let letters = keys::letters(key, code);
    let used = with(|state| {
        let panel = state.picker.as_mut()?;
        // A key that is held down chooses once, not in the next question too.
        let is_repeated = !panel.down.insert(code);
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let focus = panel.focused().unwrap_or(Spot::Entry(panel.home));
        let field = &panel.search_field;
        let is_composed = match focus {
            Spot::Filter => field.composes.get(),
            Spot::Link => panel.link.composes.get(),
            _ => false,
        };
        if is_composed {
            return None;
        }
        let text = field.typed();
        let pressed = Pressed {
            key,
            letters: &letters,
            place: keys::place(code),
            held: &held,
            focus,
            text: &text,
        };
        let meaning = meaning(&pressed, picker)?;
        let press = |spot| picker.key_at(spot).cloned().map(Doing::Press);
        let check = |at| panel.links.as_ref()?.check(at);
        let doing = match (meaning, focus) {
            (Meaning::Close, _) => Some(Doing::Close),
            (Meaning::Clear, _) => {
                let home = panel.control(Spot::Entry(panel.home));
                Some(Doing::Clear(field.entry.clone(), home))
            }
            (Meaning::GiveUp, _) => {
                let edit = picker.edit.as_ref();
                edit.map(|edit| Doing::Press(edit.cancel.clone()))
            }
            (Meaning::Find, _) => Some(Doing::Enter(field.entry.clone())),
            (Meaning::Move(step), focus) => {
                let to = picker.step(focus, step, panel.choices.in_row(), panel.home);
                panel.control(to).map(Doing::Go)
            }
            (Meaning::Choose(at), _) => press(Spot::Entry(at)),
            (Meaning::Button(at), _) => press(Spot::Button(at)),
            (Meaning::Action(at), _) => {
                let action = picker.actions.get(at);
                let action = action.filter(|action| action.button.enabled);
                let is_code = action.is_some_and(|action| action.code.is_some());
                let button = panel.actions.get(at).filter(|_| is_code).cloned();
                let press = || action.map(|action| Doing::Press(action.button.key.clone()));
                button.map(Doing::Click).or_else(press)
            }
            (Meaning::CheckAll, _) => check(0).map(|all| Doing::Turn(all, true)),
            (Meaning::UseFocused, Spot::Check(at)) => check(at).map(|check| {
                let on = !check.is_active();
                Doing::Turn(check, on)
            }),
            (Meaning::UseFocused, Spot::Always) => {
                let check = panel.always.check.clone();
                let on = !check.is_active();
                Some(Doing::Turn(check, on))
            }
            (Meaning::ChooseFocused, _) if !picker.has_found(&text) => Some(Doing::Wait),
            // The links are checked, and Return opens them.
            (Meaning::ChooseFocused, Spot::Filter | Spot::Link | Spot::Always | Spot::Check(_)) => {
                press(Spot::Entry(panel.home))
            }
            (Meaning::ChooseFocused | Meaning::UseFocused, spot) => press(spot),
        };
        // With the keyboard in the field, Shift is there to type the digit.
        let types_digit = letters.first().is_some_and(char::is_ascii_digit);
        let is_for_digit = focus == Spot::Filter && types_digit;
        Some((doing, is_repeated, is_for_digit))
    });
    let Some((doing, is_repeated, is_for_digit)) = used else {
        return false;
    };
    if is_for_digit {
        held.retain(|modifier| *modifier != Modifier::Shift);
    }
    match doing {
        Some(Doing::Go(control)) => go(&control),
        Some(Doing::Enter(field)) => enter(&field),
        _ if is_repeated => {}
        Some(Doing::Clear(field, home)) => {
            // Nothing may be left to go back to. Then the entry gets the focus
            // when it comes.
            match (home, field.root()) {
                (Some(home), _) => _ = home.grab_focus(),
                (None, Some(root)) => root.set_focus(None::<&gtk::Widget>),
                (None, None) => {}
            }
            field.set_text("");
            follow_focus();
        }
        Some(Doing::Wait) => {
            with(|state| {
                if let Some(panel) = &mut state.picker {
                    panel.waits = Some(held);
                }
            });
        }
        Some(Doing::Close) => act(SURFACE, Action::Dismissed),
        Some(Doing::Press(key)) => press_with(SURFACE, &key, held),
        // It shows the code too.
        Some(Doing::Click(button)) => button.emit_clicked(),
        // It reports the change itself.
        Some(Doing::Turn(check, on)) => check.set_active(on),
        None => {}
    }
    true
}

/// What the picker does for a key.
enum Doing {
    Close,
    /// Empties the field and goes back to the entry.
    Clear(gtk::SearchEntry, Option<gtk::Widget>),
    Enter(gtk::SearchEntry),
    /// Chooses once the entries for the text are there.
    Wait,
    Go(gtk::Widget),
    Press(Key),
    Click(gtk::Button),
    Turn(gtk::CheckButton, bool),
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_ui_model::{Content, samples};

    fn picker() -> Picker {
        match samples::content(Surface::Picker) {
            Content::Picker(mut picker) => {
                for (at, entry) in picker.entries.iter_mut().enumerate() {
                    entry.digit = char::from_digit(at as u32 + 1, 10);
                    entry.letter = None;
                }
                picker.entries[1].letter = Some('F');
                picker
            }
            _ => unreachable!("the sample of the picker"),
        }
    }

    /// A key with the focus on the first entry and nothing in the field.
    fn pressed<'a>(name: &str, letters: &'a [char], place: Option<&'a str>) -> Pressed<'a> {
        Pressed {
            key: gdk::Key::from_name(name).unwrap(),
            letters,
            place,
            held: &[],
            focus: Spot::Entry(0),
            text: "",
        }
    }

    #[test]
    fn keys_choose_by_what_they_type_and_by_their_place() {
        let picker = picker();
        let of = |name, letters: &[char], place| meaning(&pressed(name, letters, place), &picker);
        assert_eq!(of("2", &['2'], Some("Digit2")), Some(Meaning::Choose(1)));
        // The Czech keyboard types a letter there.
        assert_eq!(
            of("ecaron", &['ě'], Some("Digit2")),
            Some(Meaning::Choose(1))
        );
        assert_eq!(of("f", &['f'], Some("KeyF")), Some(Meaning::Choose(1)));
        // A Russian layout and the Latin one beside it.
        assert_eq!(
            of("Cyrillic_a", &['а', 'f'], Some("KeyF")),
            Some(Meaning::Choose(1))
        );
        assert_eq!(of("q", &['q'], Some("KeyQ")), None);
        assert_eq!(of("0", &['0'], Some("Digit0")), None);
    }

    #[test]
    fn in_the_field_only_the_digits_choose() {
        let mut picker = picker();
        for (focus, text) in [(Spot::Filter, ""), (Spot::Entry(0), "ch")] {
            let of = |name, letters: &[char], place| {
                let pressed = Pressed {
                    focus,
                    text,
                    ..pressed(name, letters, place)
                };
                meaning(&pressed, &picker)
            };
            assert_eq!(of("2", &['2'], Some("Digit2")), Some(Meaning::Choose(1)));
            assert_eq!(
                of("ampersand", &['&'], Some("Digit1")),
                Some(Meaning::Choose(0))
            );
            assert_eq!(of("ecaron", &['ě'], Some("Digit2")), None);
            assert_eq!(of("f", &['f'], Some("KeyF")), None);
        }
        let of = |name, held: &[Modifier], picker: &Picker| {
            let pressed = Pressed {
                held,
                focus: Spot::Filter,
                ..pressed(name, &[], None)
            };
            meaning(&pressed, picker)
        };
        let shift = [Modifier::Shift];
        assert_eq!(of("space", &[], &picker), None);
        assert_eq!(of("Left", &[], &picker), Some(Meaning::Move(Step::Left)));
        assert_eq!(of("Left", &shift, &picker), None);
        picker.layout = Layout::List;
        assert_eq!(of("Left", &[], &picker), None);
        assert_eq!(of("Down", &[], &picker), Some(Meaning::Move(Step::Down)));
    }

    #[test]
    fn escape_empties_the_field_before_it_closes_the_window() {
        let picker = picker();
        let of = |text| {
            let pressed = Pressed {
                text,
                ..pressed("Escape", &[], None)
            };
            meaning(&pressed, &picker)
        };
        assert_eq!(of("ch"), Some(Meaning::Clear));
        assert_eq!(of(""), Some(Meaning::Close));
    }

    #[test]
    fn what_types_something_goes_into_the_field() {
        let of =
            |name, held: &[Modifier], text| is_text(gdk::Key::from_name(name).unwrap(), held, text);
        for name in ["q", "slash", "Cyrillic_a", "dead_acute"] {
            assert!(of(name, &[], ""), "{name}");
            assert!(of(name, &[Modifier::Shift], ""), "{name}");
            assert!(!of(name, &[Modifier::Control], ""), "{name}");
        }
        for name in ["F5", "Home", "Shift_L", "Delete"] {
            assert!(!of(name, &[], "ch"), "{name}");
        }
        assert!(of("BackSpace", &[], "ch"));
        assert!(!of("BackSpace", &[], ""));
    }

    #[test]
    fn a_shortcut_needs_exactly_its_modifiers() {
        let mut picker = picker();
        picker.actions[0].button.shortcut =
            Some(Shortcut::new(&[Modifier::Control], KeyName::Character('c')));
        let of = |name, letter, held: &[Modifier]| {
            let letters = [letter];
            let pressed = Pressed {
                held,
                ..pressed(name, &letters, None)
            };
            meaning(&pressed, &picker)
        };
        let control = [Modifier::Control];
        assert_eq!(of("c", 'c', &control), Some(Meaning::Action(0)));
        assert_eq!(of("c", 'c', &[Modifier::Control, Modifier::Alt]), None);
        assert_eq!(of("c", 'c', &[]), None);
        // The letter of a browser opens it in the background.
        assert_eq!(of("f", 'f', &control), Some(Meaning::Choose(1)));
        picker.entries[1].letter = None;
        let find = Pressed {
            held: &control,
            ..pressed("f", &['f'], None)
        };
        assert_eq!(meaning(&find, &picker), Some(Meaning::Find));
    }

    #[test]
    fn the_list_has_keys_of_its_own() {
        let mut picker = samples::waiting();
        let waiting = picker.waiting.as_mut().expect("links wait");
        waiting.buttons[1].shortcut = Some(Shortcut::new(&[Modifier::Control], KeyName::Delete));
        let of = |name, letters: &[char], held: &[Modifier], focus| {
            let pressed = Pressed {
                held,
                focus,
                ..pressed(name, letters, None)
            };
            meaning(&pressed, &picker)
        };
        let control = [Modifier::Control];
        let list = Spot::Check(0);
        assert_eq!(of("a", &['a'], &control, list), Some(Meaning::CheckAll));
        assert_eq!(of("Delete", &[], &control, list), Some(Meaning::Button(1)));
        assert_eq!(of("Delete", &[], &[], list), None);
        // In the field they are for the text.
        assert_eq!(of("a", &['a'], &control, Spot::Filter), None);
        assert_eq!(of("Delete", &[], &control, Spot::Filter), None);
    }

    #[test]
    fn tab_and_the_arrows_move() {
        let picker = picker();
        let of = |name, held: &[Modifier]| {
            let pressed = Pressed {
                held,
                ..pressed(name, &[], None)
            };
            meaning(&pressed, &picker)
        };
        assert_eq!(of("Tab", &[]), Some(Meaning::Move(Step::Next)));
        assert_eq!(
            of("Tab", &[Modifier::Control]),
            Some(Meaning::Move(Step::Next))
        );
        assert_eq!(
            of("ISO_Left_Tab", &[Modifier::Shift]),
            Some(Meaning::Move(Step::Previous))
        );
        assert_eq!(of("Down", &[]), Some(Meaning::Move(Step::Down)));
        assert_eq!(of("space", &[]), Some(Meaning::UseFocused));
        assert_eq!(of("Return", &[]), Some(Meaning::ChooseFocused));
        assert_eq!(of("Escape", &[]), Some(Meaning::Close));
    }
}
