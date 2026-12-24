//! The picker: a window without a title bar that has a button for each
//! browser.
//!
//! GTK has no such control. It is composed of an `AdwWindow` and flat
//! buttons. X11 lets it appear at the pointer. On Wayland the compositor
//! chooses the place.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{Align, gdk, glib, pango};
use viareto_ui_model::{
    Action, Content, Frame, Key, KeyName, Modifier, Picker, PickerAction, PickerEntry, Shortcut,
    Size, Surface, Tone,
};

use crate::field::{label, name};
use crate::menu::{self, Menu};
use crate::shell::{act, press_with, server, with};
use crate::x11::Spot;
use crate::{front, images, keys};

const SURFACE: Surface = Surface::Picker;
const MARGIN: i32 = 16;
const SPACE: i32 = 4;

pub struct Panel {
    pub window: adw::Window,
    pub frame: Option<Frame>,
    cells: Vec<gtk::Button>,
    in_row: usize,
    /// The line below the entries.
    line: gtk::Label,
    actions: Vec<gtk::Button>,
    /// The keys that are down, to tell a new press from a repetition.
    down: HashSet<u32>,
    /// Where the user was when the picker opened.
    spot: Option<Spot>,
    /// When the last question went away.
    closed: Option<Instant>,
    /// The user has chosen a place, and a browser may be about to open.
    chosen: bool,
    /// Takes the window away that nobody sees any more.
    leaves: Option<glib::SourceId>,
    /// Until when the picker takes the keyboard back, and how many times.
    keeps: Option<(Instant, u8)>,
    /// Looks whether the picker got the keyboard at all.
    waits: Option<glib::SourceId>,
}

/// How long a browser may need to open its window after an answer.
const STARTS: Duration = Duration::from_secs(10);
/// How long a browser that runs already may need to come to the front.
const TOKEN_LASTS: Duration = Duration::from_millis(1500);
/// How long a compositor may need to give the picker the keyboard.
const COMES: Duration = Duration::from_millis(500);
/// How many windows it may open then: the ones from its last session too.
const WINDOWS: u8 = 3;

impl Panel {
    /// The window is made once and hidden between two questions, so that it
    /// is there at once.
    pub fn new(app: &adw::Application) -> Panel {
        let window = adw::Window::builder()
            .application(app)
            .resizable(false)
            // Instead of the least size of a window of libadwaita, which is
            // more than two browsers need.
            .width_request(1)
            .height_request(1)
            .build();
        window.connect_close_request(|_| {
            act(SURFACE, Action::Dismissed);
            glib::Propagation::Stop
        });
        window.connect_realize(|window| {
            // The size is known here, and only then the place.
            if let Some(surface) = window.surface() {
                surface.connect_layout(|_, _, _| place());
            }
        });
        window.connect_is_active_notify(|window| {
            if window.is_active() {
                stop_waiting();
                show_held(&keys::held());
            } else {
                leave();
                come_back();
            }
        });
        // GTK takes the mark of the focus away after a few seconds, but here it
        // tells what Return chooses.
        window.connect_focus_visible_notify(|window| {
            if !window.gets_focus_visible() {
                window.set_focus_visible(true);
            }
        });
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
        // The first question does not wait for this.
        WidgetExt::realize(&window);
        Panel {
            window,
            frame: None,
            cells: Vec::new(),
            in_row: 1,
            line: gtk::Label::new(None),
            actions: Vec::new(),
            down: HashSet::new(),
            spot: None,
            closed: None,
            chosen: false,
            leaves: None,
            keeps: None,
            waits: None,
        }
    }

    /// The width that the entries may take.
    fn space(&self) -> i32 {
        let widest = || {
            // The compositor does not say which monitor it will be.
            let monitors = WidgetExt::display(&self.window).monitors();
            (0..monitors.n_items())
                .filter_map(|at| monitors.item(at).and_downcast::<gdk::Monitor>())
                .map(|monitor| monitor.geometry().width())
                .min()
        };
        let width = self.spot.map(|spot| spot.width()).or_else(widest);
        width.unwrap_or(1280) * 9 / 10
    }

    fn focused(&self) -> Option<usize> {
        self.cells.iter().position(WidgetExt::has_focus)
    }

    /// Puts new content into the window.
    fn fill(&mut self, picker: &Picker) {
        let size = match picker.icon_size {
            Size::Small => 32,
            Size::Medium => 48,
            Size::Large => 64,
        };
        let width = size + 44;
        let fitting = (self.space() - 2 * MARGIN) / (width + SPACE);
        let entries = picker.entries.len().max(1);
        self.in_row = usize::try_from(fitting).unwrap_or(1).clamp(1, entries);

        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            // For a window on the whole screen.
            .halign(Align::Center)
            .valign(Align::Center)
            .margin_top(14)
            .margin_bottom(10)
            .margin_start(MARGIN)
            .margin_end(MARGIN)
            .build();
        if let Some(link) = &picker.link {
            let text = gtk::Label::builder()
                .label(link)
                .tooltip_text(link)
                .ellipsize(pango::EllipsizeMode::Middle)
                .max_width_chars(50)
                .css_classes(["caption", "dim-label"])
                .build();
            content.append(&text);
        }
        self.cells.clear();
        for entries in picker.entries.chunks(self.in_row) {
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

        self.line = gtk::Label::builder()
            .ellipsize(pango::EllipsizeMode::End)
            .css_classes(["caption"])
            .build();
        // Room for the longest text that can stand here, so that the window
        // keeps its size.
        let texts = picker.held.iter().map(|held| held.label.as_str());
        let texts = texts.chain(picker.note.as_ref().map(|(_, note)| note.as_str()));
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
        // The screen reader says the title when the window gets the focus.
        self.window.set_title(Some(&picker.label));
        // GTK gives the focus of a removed control to the one after it. In a
        // hidden window it does so after the next picture, whatever has got
        // the focus since.
        GtkWindowExt::set_focus(&self.window, None::<&gtk::Widget>);
        self.window.set_content(Some(&content));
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
    let had_focus = panel.focused().map(|at| panel.cells[at].widget_name());
    let display = WidgetExt::display(&panel.window);
    if old.is_none() {
        panel.down.clear();
        panel.chosen = false;
        if let Some(leaves) = panel.leaves.take() {
            leaves.remove();
        }
        panel.window.set_opacity(1.0);
        // The browser of the question before comes to the front about now.
        let just = |at: Instant| at.elapsed() < Duration::from_secs(1);
        let follows = panel.closed.is_some_and(just);
        panel.keeps = follows.then(|| (Instant::now() + STARTS, WINDOWS));
        if let Some(server) = server() {
            panel.spot = server.spot(&display);
            // A key that is still down from before must not choose.
            panel.down.extend(server.down());
        }
    }
    panel.fill(picker);
    // An update of the open picker keeps the focus where the user put it.
    let wanted = had_focus
        .filter(|_| old.is_some())
        .or_else(|| picker.focus.as_ref().map(|key| key.as_str().into()));
    let mut cells = panel.cells.iter();
    let focus = wanted.and_then(|key| cells.find(|cell| cell.widget_name() == key));
    let focus = focus.or(panel.cells.first()).cloned();
    let comes_forward = old.is_none_or(|old| old.serial == frame.serial);
    panel.frame = Some(frame);
    let window = panel.window.clone();
    with(|state| state.picker = Some(panel));
    if let Some(cell) = focus {
        cell.grab_focus();
    }
    show_held(&keys::held());
    if comes_forward {
        // The entry that Return chooses is marked from the start.
        window.set_focus_visible(true);
        present(&window, token);
    }
}

/// Brings the window to the front. It opens only after the user has clicked a
/// link, so it may take the keyboard.
fn present(window: &adw::Window, token: Option<String>) {
    let now = front::now(window);
    if now.is_none() && window.is_visible() && !window.is_active() {
        // Without a token, and with one from before the browser started, a
        // compositor leaves an open window where it is. It puts a new window
        // in front.
        window.set_visible(false);
    }
    if let Some(token) = now.or(token) {
        window.set_startup_id(&token);
    }
    window.present();
    if server().is_none() {
        wait_for_keyboard(window);
    }
}

fn stop_waiting() {
    if let Some(waits) = with(|state| state.picker.as_mut()?.waits.take()) {
        waits.remove();
    }
}

/// Sway keeps a new window behind one that fills the screen, whatever token it
/// has, so nobody would see the question. A window may ask for the whole
/// screen, and then it is in front. The other window is not on the whole screen
/// any more, which it could not stay with a browser in front of it either.
fn wait_for_keyboard(window: &adw::Window) {
    stop_waiting();
    let window = window.clone();
    let waits = glib::timeout_add_local_once(COMES, move || {
        let is_asked = with(|state| {
            let panel = state.picker.as_mut()?;
            panel.waits = None;
            panel.frame.as_ref().map(|_| ())
        });
        // Without a keyboard no window ever gets it.
        let seat = WidgetExt::display(&window).default_seat();
        let has_keyboard = seat.is_some_and(|seat| {
            seat.capabilities()
                .contains(gdk::SeatCapabilities::KEYBOARD)
        });
        if is_asked.is_some() && has_keyboard && window.is_visible() && !window.is_active() {
            // A window of one size only would stay in a corner.
            window.set_resizable(true);
            window.fullscreen();
        }
    });
    with(|state| {
        if let Some(panel) = &mut state.picker {
            panel.waits = Some(waits);
        }
    });
}

/// Notes that the user has chosen a place. A command such as the one that
/// copies the link opens nothing.
pub fn note_choice(key: &Key) {
    with(|state| {
        let Some(panel) = &mut state.picker else {
            return;
        };
        if let Some(Content::Picker(picker)) = panel.frame.as_ref().map(|it| &it.content) {
            let mut actions = picker.actions.iter();
            panel.chosen = !actions.any(|action| action.button.key == *key);
        }
    });
}

/// The browser comes to the front with a token of the picker. GNOME takes the
/// token only while the window that asked for it has the keyboard, so that
/// window stays for a moment, and nobody sees it.
pub fn hide() {
    stop_waiting();
    let has_compositor = server().is_none();
    let is_seen = with(|state| {
        let panel = state.picker.as_mut()?;
        if panel.frame.take().is_some() {
            panel.closed = Some(Instant::now());
        }
        // Nothing comes in front of a window on the whole screen.
        panel.window.unfullscreen();
        panel.window.set_resizable(false);
        let has_chosen = std::mem::take(&mut panel.chosen);
        if !has_compositor || !has_chosen || !panel.window.is_active() {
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

/// Takes the window from the screen if there is no question in it.
fn leave() {
    let found = with(|state| {
        let panel = state.picker.as_mut()?;
        panel.frame.is_none().then_some(())?;
        Some((panel.window.clone(), panel.leaves.take()))
    });
    if let Some((window, leaves)) = found {
        if let Some(leaves) = leaves {
            leaves.remove();
        }
        window.set_visible(false);
    }
}

/// The browser that got the link before has just taken the keyboard, while the
/// next link still waits for an answer.
fn come_back() {
    let window = with(|state| {
        let panel = state.picker.as_mut()?;
        panel.frame.as_ref()?;
        let (until, left) = panel.keeps.take()?;
        if until < Instant::now() {
            return None;
        }
        panel.keeps = (left > 1).then_some((until, left - 1));
        Some(panel.window.clone())
    });
    if let Some(window) = window {
        glib::idle_add_local_once(move || {
            if window.is_visible() && !window.is_active() {
                present(&window, None);
            }
        });
    }
}

/// Brings the window to the pointer, where that is allowed.
fn place() {
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        panel.frame.as_ref()?;
        Some((panel.window.clone(), panel.spot?))
    });
    if let (Some(server), Some((window, spot))) = (server(), found) {
        server.place(&window, &spot);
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
    let keys: Vec<String> = entry
        .digit
        .into_iter()
        .chain(entry.letter)
        .map(|key| key.to_uppercase().to_string())
        .collect();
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
    // The screen reader does not need the keys in the name.
    label(&button, &entry.label);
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
    let button = crate::field::button(SURFACE, &description.button);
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
        let (tone, words) = match (active, &picker.note) {
            (Some(active), _) => (Tone::Secondary, active.label.clone()),
            (None, Some((tone, note))) => (*tone, note.clone()),
            (None, None) => (Tone::Secondary, String::new()),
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
    Move(isize),
    Row(isize),
    ChooseFocused,
    Choose(usize),
    Action(usize),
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
        gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter | gdk::Key::space => {
            return Some(Meaning::ChooseFocused);
        }
        gdk::Key::Tab | gdk::Key::KP_Tab | gdk::Key::ISO_Left_Tab => {
            return Some(Meaning::Move(if back { -1 } else { 1 }));
        }
        gdk::Key::Left | gdk::Key::KP_Left => return Some(Meaning::Move(-1)),
        gdk::Key::Right | gdk::Key::KP_Right => return Some(Meaning::Move(1)),
        gdk::Key::Up | gdk::Key::KP_Up => return Some(Meaning::Row(-1)),
        gdk::Key::Down | gdk::Key::KP_Down => return Some(Meaning::Row(1)),
        _ => {}
    }
    let is = |wanted: char| {
        let mut wanted = wanted.to_lowercase();
        wanted
            .next()
            .is_some_and(|wanted| letters.contains(&wanted))
    };
    let action = picker.actions.iter().position(|action| {
        matches!(&action.button.shortcut,
            Some(Shortcut { modifiers, key: KeyName::Character(key) })
                if is(*key) && same(held, modifiers))
    });
    if let Some(action) = action {
        return Some(Meaning::Action(action));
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
        let entry = |at: usize| Some(picker.entries.get(at)?.key.clone());
        let chosen = match meaning {
            Meaning::Choose(at) => entry(at),
            Meaning::ChooseFocused => entry(panel.focused()?),
            Meaning::Action(at) => {
                let action = picker
                    .actions
                    .get(at)
                    .filter(|action| action.button.enabled);
                action.map(|action| action.button.key.clone())
            }
            _ => None,
        };
        Some((meaning, is_repeated, chosen))
    });
    let Some((meaning, is_repeated, chosen)) = used else {
        return glib::Propagation::Proceed;
    };
    match meaning {
        Meaning::Move(step) => move_focus(step, true),
        Meaning::Row(step) => {
            let in_row = with(|state| state.picker.as_ref().map_or(1, |panel| panel.in_row));
            move_focus(step * in_row.cast_signed(), false);
        }
        _ if is_repeated => {}
        Meaning::Close => act(SURFACE, Action::Dismissed),
        Meaning::Choose(_) | Meaning::ChooseFocused | Meaning::Action(_) => {
            if let Some(key) = chosen {
                press_with(SURFACE, &key, held);
            }
        }
    }
    glib::Propagation::Stop
}

/// Moves the focus. A step to the side goes around at the ends, one to
/// another row does not.
fn move_focus(step: isize, goes_around: bool) {
    let cell = with(|state| {
        let panel = state.picker.as_ref()?;
        let count = panel.cells.len().cast_signed();
        let to = panel.focused().unwrap_or_default().cast_signed() + step;
        let to = match goes_around {
            true => to.checked_rem_euclid(count)?,
            false => to,
        };
        panel.cells.get(usize::try_from(to).ok()?).cloned()
    });
    if let Some(cell) = cell {
        cell.grab_focus();
    }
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
    fn tab_and_the_arrows_move() {
        let picker = picker();
        let of = |name: &str, held: &[Modifier]| {
            meaning(gdk::Key::from_name(name).unwrap(), &[], None, held, &picker)
        };
        assert_eq!(of("Tab", &[]), Some(Meaning::Move(1)));
        assert_eq!(of("Tab", &[Modifier::Control]), Some(Meaning::Move(1)));
        assert_eq!(
            of("ISO_Left_Tab", &[Modifier::Shift]),
            Some(Meaning::Move(-1))
        );
        assert_eq!(of("Down", &[]), Some(Meaning::Row(1)));
        assert_eq!(of("space", &[]), Some(Meaning::ChooseFocused));
        assert_eq!(of("Escape", &[]), Some(Meaning::Close));
    }
}
