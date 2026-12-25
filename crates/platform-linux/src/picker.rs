//! The picker: a window without a title bar that has a button for each
//! browser.
//!
//! GTK has no such control. It is composed of an `AdwWindow` and flat
//! buttons. X11 lets it appear at the pointer. On Wayland it is a surface of a
//! layer, which can do that too. Where the compositor has no layers, it
//! chooses the place of the window.
//!
//! Several links are a list below the entries. While the window is open its
//! upper edge stays, so that a further link moves no entry away from under the
//! pointer.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gdk4_x11::X11Surface;
use gtk::{Align, gdk, glib, pango};
use viareto_ui_model::{
    Action, Content, Frame, Key, KeyName, Modifier, Picker, PickerAction, PickerEntry, Shortcut,
    Size, Spot, Step, Surface, Tone,
};

use crate::field::{self, label, name};
use crate::layer::{self, Found, Search};
use crate::menu::{self, Menu};
use crate::native::{Keyboard, Layer};
use crate::shell::{act, press_with, server, with};
use crate::waiting::Links;
use crate::{front, images, keys, x11};

const SURFACE: Surface = Surface::Picker;
const MARGIN: i32 = 16;
const SPACE: i32 = 4;
/// The room for the shadow around a surface of a layer, as in the style.
const SHADOW: i32 = 24;

pub struct Panel {
    pub window: adw::Window,
    /// The window as a surface of a layer, where the compositor has them.
    layer: Option<Layer>,
    app: adw::Application,
    pub frame: Option<Frame>,
    /// What is above the list, and the list.
    parts: gtk::Box,
    content: Option<gtk::Box>,
    /// What is above and below the entries. It changes with every link.
    around: Vec<gtk::Widget>,
    links: Option<Links>,
    cells: Vec<gtk::Button>,
    /// The entry that Return chooses while the focus is in the list.
    home: usize,
    in_row: usize,
    /// The line below the entries.
    line: gtk::Label,
    actions: Vec<gtk::Button>,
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
    /// The upper edge while it is open.
    top: Option<i32>,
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
    let typing = gtk::EventControllerKey::new();
    // Before a button takes Return or Space.
    typing.set_propagation_phase(gtk::PropagationPhase::Capture);
    typing.connect_key_pressed(|_, key, code, held| typed(key, code, held));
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
    let press = gtk::GestureClick::new();
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    press.connect_pressed(|press, _, _, _| {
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
        let (window, layer) = window(app, &parts);
        Panel {
            window,
            layer,
            app: app.clone(),
            frame: None,
            parts,
            content: None,
            around: Vec::new(),
            links: None,
            cells: Vec::new(),
            home: 0,
            in_row: 1,
            line: gtk::Label::new(None),
            actions: Vec::new(),
            down: HashSet::new(),
            spot: None,
            search: None,
            words: None,
            has_keyboard: false,
            loose: None,
            holds: false,
            placed: None,
            output: None,
            top: None,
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
        let height = self.spot.map(|spot| spot.height(self.top)).or_else(highest);
        height.unwrap_or(640)
    }

    fn focused(&self) -> Option<Spot> {
        let cell = self.cells.iter().position(WidgetExt::has_focus);
        cell.map(Spot::Entry)
            .or_else(|| self.links.as_ref()?.focused())
    }

    fn control(&self, spot: Spot) -> Option<gtk::Widget> {
        match spot {
            Spot::Entry(at) => {
                let cell = self.cells.get(at).or(self.cells.first());
                cell.cloned().map(Cast::upcast)
            }
            Spot::Check(at) => self.links.as_ref()?.check(at).map(Cast::upcast),
            Spot::Button(at) => self.links.as_ref()?.button(at).map(Cast::upcast),
        }
    }

    /// Puts new content into the window.
    fn fill(&mut self, picker: &Picker, old: Option<&Picker>) {
        let size = match picker.icon_size {
            Size::Small => 32,
            Size::Medium => 48,
            Size::Large => 64,
        };
        let width = field::scaled(size + 44);
        let fitting = (self.space() - 2 * MARGIN) / (width + SPACE);
        let entries = picker.entries.len().max(1);
        let in_row = usize::try_from(fitting).unwrap_or(1).clamp(1, entries);
        // A screen reader would read a new entry with the focus once more.
        let look = |picker: &Picker| (picker.icon_size, picker.show_names);
        let stays =
            old.is_some_and(|old| old.entries == picker.entries && look(old) == look(picker));
        let old_content = self.content.take_if(|_| !stays || self.in_row != in_row);
        self.in_row = in_row;
        let has_entries = self.content.is_some();
        let content = self.content.get_or_insert_with(|| {
            gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(8)
                .build()
        });
        let content = content.clone();
        for widget in self.around.drain(..).filter(|_| has_entries) {
            content.remove(&widget);
        }
        if !has_entries {
            self.cells.clear();
            for entries in picker.entries.chunks(in_row) {
                let row = gtk::Box::builder()
                    .spacing(SPACE)
                    .halign(Align::Center)
                    .build();
                for entry in entries {
                    let cell = cell(entry, picker, size, width);
                    row.append(&cell);
                    self.cells.push(cell);
                }
                content.append(&row);
            }
        }
        if let Some(link) = &picker.link {
            let text = gtk::Label::builder()
                .label(link)
                .tooltip_text(link)
                .ellipsize(pango::EllipsizeMode::Middle)
                .max_width_chars(50)
                .css_classes(["caption", "dim-label"])
                .build();
            content.prepend(&text);
            self.around.push(text.upcast());
        }

        self.line = gtk::Label::builder()
            .ellipsize(pango::EllipsizeMode::End)
            .css_classes(["caption"])
            .build();
        // Room for the longest text that can stand here, so that the window
        // keeps its size.
        let texts = picker.held.iter().map(|held| held.label.as_str());
        let texts = texts.chain(picker.note.as_ref().map(|(_, note)| note.as_str()));
        let texts = texts.chain(picker.quiet.as_deref());
        let longest = texts.map(|text| text.chars().count()).max();
        let longest = i32::try_from(longest.unwrap_or_default()).unwrap_or(40);
        self.line.set_width_chars(longest.min(40));
        self.actions = picker.actions.iter().map(action).collect();
        let actions = gtk::Box::builder().spacing(6).build();
        for button in &self.actions {
            actions.append(button);
        }
        // The line stays in the middle, whether the buttons are there or not.
        let foot = gtk::CenterBox::builder()
            .center_widget(&self.line)
            .end_widget(&actions)
            .build();
        content.append(&foot);
        self.around.push(foot.upcast());
        // The screen reader says the title when the window gets the focus.
        self.window.set_title(Some(&picker.label));
        if !has_entries {
            // GTK gives the focus of a removed control to the one after it. In
            // a hidden window it does so after the next picture, whatever has
            // got the focus since.
            let links = self.links.as_ref();
            if links.is_none_or(|links| links.focused().is_none()) {
                GtkWindowExt::set_focus(&self.window, None::<&gtk::Widget>);
            }
            if let Some(old) = old_content {
                self.parts.remove(&old);
            }
            self.parts.prepend(&content);
        }
        let Some(waiting) = &picker.waiting else {
            if let Some(links) = self.links.take() {
                self.parts.remove(&links.view);
            }
            return;
        };
        let room = self.space() - 2 * MARGIN;
        let links = self.links.get_or_insert_with(|| {
            let links = Links::new(SURFACE, &waiting.all.key, room);
            self.parts.append(&links.view);
            links
        });
        links.update(SURFACE, waiting);
        // The entries stay where they are, and the list gets what is left.
        let height = self.parts.measure(gtk::Orientation::Vertical, -1).1;
        let over = height - self.room();
        if let Some(links) = self.links.as_ref().filter(|_| over > 0) {
            links.shrink(over);
        }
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
    let key = |spot| match &old.as_ref()?.content {
        Content::Picker(old) => old.key_at(spot).cloned(),
        _ => None,
    };
    let had_focus = panel.focused().and_then(key);
    let had_home = key(Spot::Entry(panel.home));
    let display = WidgetExt::display(&panel.window);
    if old.is_none() {
        panel.down.clear();
        panel.chosen = false;
        if let Some(leaves) = panel.leaves.take() {
            leaves.remove();
        }
        panel.window.set_opacity(1.0);
        panel.top = None;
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
    // An update of the open picker keeps the focus where the user put it.
    let entry = |key: &Key| match picker.find(key) {
        Some(Spot::Entry(at)) => Some(at),
        _ => None,
    };
    let home = had_home.as_ref().and_then(entry);
    let home = home.or_else(|| entry(picker.focus.as_ref()?));
    panel.home = home.unwrap_or_default();
    let spot = had_focus.and_then(|key| picker.find(&key));
    let spot = spot.unwrap_or(Spot::Entry(panel.home));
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
        control.grab_focus();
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
        panel.top = None;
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
    show_held(&keys::held());
}

/// Return chooses an entry also while the focus is in the list. Then that
/// entry is marked. The line with the focus comes into view.
fn follow_focus() {
    let found = with(|state| {
        let panel = state.picker.as_mut()?;
        let focus = panel.focused();
        if let Some(Spot::Entry(at)) = focus {
            panel.home = at;
        }
        let is_away = matches!(focus, Some(Spot::Check(_)));
        let home = is_away.then_some(panel.home);
        let place = match (focus, &panel.links) {
            (Some(Spot::Check(at)), Some(links)) if at > 0 => links.scrolls_to(at - 1),
            _ => None,
        };
        Some((panel.cells.clone(), home, place))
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
        Some((panel.window.clone(), panel.spot?, panel.top))
    });
    if let (Some(server), Some((window, spot, top))) = (server(), found) {
        let top = server.place(&window, &spot, top);
        with(|state| {
            if let Some(panel) = &mut state.picker {
                panel.top = top;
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
    let shown = (size.0 - 2 * SHADOW, size.1 - 2 * SHADOW);
    let corner = panel.spot.map(|spot| spot.corner(shown, panel.top));
    panel.top = corner.map(|(_, top)| top);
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

fn cell(entry: &PickerEntry, picker: &Picker, size: i32, width: i32) -> gtk::Button {
    let face = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .build();
    let picture = images::picture(&entry.icon, entry.badge.as_ref(), size);
    picture.set_halign(Align::Center);
    face.append(&picture);
    if picker.show_names {
        let text = gtk::Label::builder()
            .label(&entry.name)
            .ellipsize(pango::EllipsizeMode::End)
            // The button has the width, and not the name.
            .width_chars(1)
            .max_width_chars(1)
            .hexpand(true)
            .build();
        face.append(&text);
    }
    let keys = entry.keys();
    let hint = gtk::Label::builder()
        .label(keys.join("  "))
        .css_classes(["caption", "dim-label"])
        .build();
    face.append(&hint);
    let button = gtk::Button::builder()
        .child(&face)
        .css_classes(["flat", "viareto-entry"])
        .width_request(width)
        .tooltip_text(&entry.label)
        .build();
    name(&button, &entry.key);
    label(&button, &entry.label);
    // A screen reader says the keys after the name.
    let spoken = keys.join(", ");
    button.update_property(&[gtk::accessible::Property::Description(&spoken)]);
    let key = entry.key.clone();
    button.connect_clicked(move |_| press_with(SURFACE, &key, keys::held()));
    if !entry.menu.is_empty() {
        let menu = Menu::new(SURFACE, &entry.menu, Vec::new());
        menu.attach(&button);
        menu::on_right_click(&button, &menu.model);
    }
    button
}

fn action(description: &PickerAction) -> gtk::Button {
    let button = field::button(SURFACE, &description.button);
    // Its keys work anywhere in the window. Tab stays with the entries.
    button.set_focusable(false);
    button
}

/// Says what the held keys do, and shows the buttons that belong to them.
fn show_held(held: &[Modifier]) {
    let shown = with(|state| {
        let panel = state.picker.as_ref()?;
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let active = picker
            .held
            .iter()
            .find(|description| held.contains(&description.modifier));
        let (tone, words) = match (active, panel.quiet(), &picker.note) {
            (Some(active), _, _) => (Tone::Secondary, active.label.clone()),
            (None, Some(quiet), _) => (Tone::Secondary, quiet.to_owned()),
            (None, None, Some((tone, note))) => (*tone, note.clone()),
            (None, None, None) => (Tone::Secondary, String::new()),
        };
        // Without a key that shows the buttons they are always there.
        let always = !picker.held.iter().any(|held| held.shows_actions);
        let has_actions = always || active.is_some_and(|active| active.shows_actions);
        let actions = panel.actions.clone();
        Some((panel.line.clone(), tone, words, actions, has_actions))
    });
    if let Some((line, tone, words, actions, has_actions)) = shown {
        line.set_label(&words);
        images::set_tone(&line, tone);
        for button in actions {
            // A button that is not visible keeps its room.
            button.set_opacity(if has_actions { 1.0 } else { 0.0 });
            button.set_can_target(has_actions);
        }
    }
}

/// What a key means in the picker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Meaning {
    Close,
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

/// `letters` is what the key types, in the layout of the user and in a Latin
/// one. `place` is where it is on the keyboard.
fn meaning(
    key: gdk::Key,
    letters: &[char],
    place: Option<&str>,
    held: &[Modifier],
    picker: &Picker,
) -> Option<Meaning> {
    let back = held.contains(&Modifier::Shift) || key == gdk::Key::ISO_Left_Tab;
    match key {
        gdk::Key::Escape => return Some(Meaning::Close),
        gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter => {
            return Some(Meaning::ChooseFocused);
        }
        gdk::Key::space => return Some(Meaning::UseFocused),
        gdk::Key::Tab | gdk::Key::KP_Tab | gdk::Key::ISO_Left_Tab => {
            return Some(Meaning::Move(if back {
                Step::Previous
            } else {
                Step::Next
            }));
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
    if let Some(action) = action {
        return Some(Meaning::Action(action));
    }
    if let Some(waiting) = &picker.waiting {
        let button = waiting
            .buttons
            .iter()
            .position(|button| button.shortcut.as_ref().is_some_and(is_pressed));
        if let Some(button) = button {
            return Some(Meaning::Button(button));
        }
        if is_pressed(&Shortcut::new(
            &[Modifier::Control],
            KeyName::Character('a'),
        )) {
            return Some(Meaning::CheckAll);
        }
    }
    // A letter of the user goes before the place of a digit key. Some
    // keyboards, such as the Czech and the French one, type digits only
    // together with Shift.
    let entry = |matches: &dyn Fn(&PickerEntry) -> bool| {
        picker.entries.iter().position(matches).map(Meaning::Choose)
    };
    entry(&|entry| entry.letter.is_some_and(is))
        .or_else(|| entry(&|entry| entry.digit.is_some_and(is)))
        .or_else(|| {
            let digit = place?.strip_prefix("Digit")?.chars().next();
            entry(&|entry| entry.digit.is_some() && entry.digit == digit)
        })
}

fn same(held: &[Modifier], wanted: &[Modifier]) -> bool {
    held.len() == wanted.len() && wanted.iter().all(|modifier| held.contains(modifier))
}

/// A key was pressed.
fn typed(key: gdk::Key, code: u32, state: gdk::ModifierType) -> glib::Propagation {
    if with(|state| state.picker.as_ref()?.pause.as_ref().map(drop)).is_some() {
        with(|state| Some(state.picker.as_mut()?.down.insert(code)));
        wait_for_pause();
        return glib::Propagation::Stop;
    }
    show_held(&keys::modifiers(state | keys::modifier(key)));
    let held = keys::modifiers(state);
    let letters = keys::letters(key, code);
    let used = with(|state| {
        let panel = state.picker.as_mut()?;
        // A key that is held down chooses once, not in the next question too.
        let is_repeated = !panel.down.insert(code);
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let meaning = meaning(key, &letters, keys::place(code), &held, picker)?;
        let focus = panel.focused().unwrap_or(Spot::Entry(panel.home));
        let press = |spot| picker.key_at(spot).cloned().map(Doing::Press);
        let check = |at| panel.links.as_ref()?.check(at);
        let doing = match (meaning, focus) {
            (Meaning::Close, _) => Some(Doing::Close),
            (Meaning::Move(step), focus) => {
                let to = picker.step(focus, step, panel.in_row, panel.home);
                panel.control(to).map(Doing::Go)
            }
            (Meaning::Choose(at), _) => press(Spot::Entry(at)),
            (Meaning::Button(at), _) => press(Spot::Button(at)),
            (Meaning::Action(at), _) => {
                let action = picker.actions.get(at);
                let action = action.filter(|action| action.button.enabled);
                action.map(|action| Doing::Press(action.button.key.clone()))
            }
            (Meaning::CheckAll, _) => check(0).map(|all| Doing::Turn(all, true)),
            (Meaning::UseFocused, Spot::Check(at)) => check(at).map(|check| {
                let on = !check.is_active();
                Doing::Turn(check, on)
            }),
            // The links are checked, and Return opens them.
            (Meaning::ChooseFocused, Spot::Check(_)) => press(Spot::Entry(panel.home)),
            (Meaning::ChooseFocused | Meaning::UseFocused, spot) => press(spot),
        };
        Some((doing, is_repeated))
    });
    let Some((doing, is_repeated)) = used else {
        return glib::Propagation::Proceed;
    };
    match doing {
        Some(Doing::Go(control)) => {
            control.grab_focus();
        }
        _ if is_repeated => {}
        Some(Doing::Close) => act(SURFACE, Action::Dismissed),
        Some(Doing::Press(key)) => press_with(SURFACE, &key, held),
        // It reports the change itself.
        Some(Doing::Turn(check, on)) => check.set_active(on),
        None => {}
    }
    glib::Propagation::Stop
}

/// What the picker does for a key.
enum Doing {
    Close,
    Go(gtk::Widget),
    Press(Key),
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

    #[test]
    fn keys_choose_by_what_they_type_and_by_their_place() {
        let picker = picker();
        let of = |key, letters: &[char], place, held: &[Modifier]| {
            meaning(key, letters, place, held, &picker)
        };
        let key = gdk::Key::from_name;
        assert_eq!(
            of(key("2").unwrap(), &['2'], Some("Digit2"), &[]),
            Some(Meaning::Choose(1))
        );
        // The Czech keyboard types a letter there.
        assert_eq!(
            of(key("ecaron").unwrap(), &['ě'], Some("Digit2"), &[]),
            Some(Meaning::Choose(1))
        );
        assert_eq!(
            of(key("f").unwrap(), &['f'], Some("KeyF"), &[]),
            Some(Meaning::Choose(1))
        );
        // A Russian layout and the Latin one beside it.
        assert_eq!(
            of(key("Cyrillic_a").unwrap(), &['а', 'f'], Some("KeyF"), &[]),
            Some(Meaning::Choose(1))
        );
        assert_eq!(of(key("q").unwrap(), &['q'], Some("KeyQ"), &[]), None);
        assert_eq!(of(key("0").unwrap(), &['0'], Some("Digit0"), &[]), None);
    }

    #[test]
    fn a_shortcut_needs_exactly_its_modifiers() {
        let mut picker = picker();
        picker.actions[0].button.shortcut =
            Some(Shortcut::new(&[Modifier::Control], KeyName::Character('c')));
        let of = |held: &[Modifier]| {
            let key = gdk::Key::from_name("c").unwrap();
            meaning(key, &['c'], Some("KeyC"), held, &picker)
        };
        assert_eq!(of(&[Modifier::Control]), Some(Meaning::Action(0)));
        assert_eq!(of(&[Modifier::Control, Modifier::Alt]), None);
        assert_eq!(of(&[]), None);
    }

    #[test]
    fn the_list_has_keys_of_its_own() {
        let mut picker = samples::waiting();
        let waiting = picker.waiting.as_mut().expect("links wait");
        waiting.buttons[1].shortcut = Some(Shortcut::new(&[Modifier::Control], KeyName::Delete));
        let of = |name: &str, letters: &[char], held: &[Modifier]| {
            let key = gdk::Key::from_name(name).unwrap();
            meaning(key, letters, None, held, &picker)
        };
        let control = [Modifier::Control];
        assert_eq!(of("a", &['a'], &control), Some(Meaning::CheckAll));
        assert_eq!(of("Delete", &[], &control), Some(Meaning::Button(1)));
        assert_eq!(of("Delete", &[], &[]), None);
    }

    #[test]
    fn tab_and_the_arrows_move() {
        let picker = picker();
        let of = |name: &str, held: &[Modifier]| {
            meaning(gdk::Key::from_name(name).unwrap(), &[], None, held, &picker)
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
