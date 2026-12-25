//! The icon beside the clock, its menu and its messages.
//!
//! Windows shows the icon and says when the user wants the menu. The menu is
//! one of WinUI, with the icons and the look of the others. Such a menu needs
//! a window, so there is one that nobody sees.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use viareto_ui_model::{
    Action, Alert, ButtonRole, Change, Command, Content, Dialog, Entry, Frame, Icon, Key, KeyName,
    Modifier, Shortcut, Signal, Surface, Tone, Tray,
};
use windows_core::{IInspectable, Interface, Result};
use windows_time::TimeSpan;

use crate::native::message::{self, Message, Open, Sign};
use crate::native::tray::{self as bar, Notice};
use crate::native::{win32, winui::*};
use crate::shell::{act, change, on_main, press, report, with};
use crate::ui::{bare_handler, failed, handler, keep, key_of, text};
use crate::window::PROGRAM;
use crate::{images, keys, menu, picker};

const SURFACE: Surface = Surface::TrayMenu;

/// How often to look whether the user still holds a key.
const LOOK: TimeSpan = TimeSpan::from_millis(50);

/// What the task bar shows.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    icon: Icon,
    is_marked: bool,
    label: String,
    side: u32,
    ink: [u8; 3],
}

/// The tray as the application described it last.
pub struct Item {
    pub frame: Frame,
    /// The window that hears what the user does with the icon.
    pub ear: Option<u64>,
    drawn: Option<Drawn>,
    menu: Option<MenuFlyout>,
    /// Looks at the keys while the menu is open and one is held.
    look: Option<DispatcherQueueTimer>,
    /// When the menu was closed.
    closed: Option<Instant>,
    message: Option<Shown>,
}

/// A message on the screen.
struct Shown {
    alert: Alert,
    open: Open,
    /// Tells it from the ones before it.
    number: u64,
}

/// The window behind the menu.
#[derive(Clone)]
pub struct Host {
    pub window: Window,
    root: Grid,
}

impl Host {
    fn new() -> Result<Host> {
        let window = Window::new()?;
        // A screen reader says it when the menu opens.
        window.SetTitle(&text(PROGRAM))?;
        let frame = window.AppWindow()?;
        let presenter: OverlappedPresenter = frame.Presenter()?.cast()?;
        presenter.SetBorderAndTitleBar(false, false)?;
        presenter.SetIsResizable(false)?;
        presenter.SetIsMinimizable(false)?;
        presenter.SetIsMaximizable(false)?;
        presenter.SetIsAlwaysOnTop(true)?;
        frame.SetIsShownInSwitchers(false)?;
        win32::vanish(frame.Id()?.Value);
        let root = Grid::new()?;
        window.SetContent(&root)?;
        keep(window.Activated(handler(
            |_: &IInspectable, event: &WindowActivatedEventArgs| {
                // The user went on with something else.
                match event.WindowActivationState()? == WindowActivationState::Deactivated {
                    true => close(),
                    false => Ok(()),
                }
            },
        )))?;
        Ok(Host { window, root })
    }
}

fn close() -> Result<()> {
    match with(|state| state.tray.as_ref()?.menu.clone()) {
        Some(menu) => menu.Hide(),
        None => Ok(()),
    }
}

/// Whether there was a menu to close.
pub fn close_menu() -> bool {
    let is_open = with(|state| {
        let item = state.tray.as_ref();
        item.is_some_and(|item| item.menu.is_some())
    });
    failed(close());
    is_open
}

fn listen() -> Option<u64> {
    let heard = bar::listen(|notice| match notice {
        Notice::Used(place) => on_main(move || used(place)),
        Notice::Read => on_main(|| failed(picker::come())),
        Notice::Changed => on_main(|| failed(redraw())),
        // Windows does not wait for what comes later.
        Notice::Ending => report(Signal::Ending),
    });
    match heard {
        Ok(ear) => Some(ear),
        Err(error) => {
            failed(Err(error));
            None
        }
    }
}

/// The user has clicked the icon or pressed a key on it.
fn used(place: (i32, i32)) {
    // The click that opened the menu and is meant to close it has closed it
    // already, because it took the keyboard from the menu.
    let just = |closed: Instant| closed.elapsed() < Duration::from_millis(300);
    let is_done = with(|state| {
        let item = state.tray.as_mut()?;
        Some(item.menu.is_some() || item.closed.take().is_some_and(just))
    });
    match is_done {
        Some(true) => failed(close()),
        Some(false) => open(place),
        None => {}
    }
}

/// Opens the menu at the icon, or at the pointer when the user hides the icon.
pub fn open_menu() {
    let ear = with(|state| {
        let item = state.tray.as_ref()?;
        Some(item.ear.filter(|_| item.drawn.is_some()))
    });
    if let Some(ear) = ear {
        let place = ear.and_then(bar::middle);
        open(place.unwrap_or_else(win32::pointer));
    }
}

fn open(place: (i32, i32)) {
    // The answer of the application comes while the menu is open, or before.
    report(Signal::Opening(SURFACE));
    on_main(move || failed(show_menu(place)));
}

/// The side on which the menu has room.
fn placement(place: (i32, i32), area: win32::Area) -> FlyoutPlacementMode {
    let is_low = place.1 > i32::midpoint(area.top, area.bottom);
    let is_right = place.0 > i32::midpoint(area.left, area.right);
    match (is_low, is_right) {
        (true, true) => FlyoutPlacementMode::TopEdgeAlignedRight,
        (true, false) => FlyoutPlacementMode::TopEdgeAlignedLeft,
        (false, true) => FlyoutPlacementMode::BottomEdgeAlignedRight,
        (false, false) => FlyoutPlacementMode::BottomEdgeAlignedLeft,
    }
}

fn show_menu(place: (i32, i32)) -> Result<()> {
    let is_open = with(|state| state.tray.as_ref().map(|item| item.menu.is_some()));
    if is_open != Some(false) {
        return Ok(());
    }
    let host = match with(|state| state.host.clone()) {
        Some(host) => host,
        None => {
            let host = Host::new()?;
            with(|state| state.host = Some(host.clone()));
            host
        }
    };
    let menu = MenuFlyout::new()?;
    menu.SetShouldConstrainToRootBounds(false)?;
    menu.SetPlacement(placement(place, win32::area_at(place)))?;
    let window = host.window.clone();
    keep(
        menu.Closed(handler(move |_: &IInspectable, _: &IInspectable| {
            let look = with(|state| {
                let item = state.tray.as_mut()?;
                item.menu = None;
                item.closed = Some(Instant::now());
                item.look.take()
            });
            if let Some(timer) = look {
                timer.Stop()?;
            }
            window.AppWindow()?.Hide()
        })),
    )?;
    let look = host.window.DispatcherQueue()?.CreateTimer()?;
    look.SetInterval(LOOK)?;
    let this = menu.clone();
    keep(look.Tick(bare_handler(move || name_now(&this))))?;
    let entries = with(|state| {
        let item = state.tray.as_mut()?;
        item.menu = Some(menu.clone());
        item.look = Some(look);
        Some(tray_of(&item.frame)?.entries.clone())
    });
    fill(&menu, &entries.unwrap_or_default())?;
    watch_keys(&menu)?;

    let frame = host.window.AppWindow()?;
    frame.Move(PointInt32 {
        X: place.0,
        Y: place.1,
    })?;
    frame.Resize(SizeInt32 {
        Width: 1,
        Height: 1,
    })?;
    host.window.Activate()?;
    win32::to_front(frame.Id()?.Value);
    let root = host.root;
    if root.IsLoaded()? {
        return menu.ShowAt(&root);
    }
    // The first menu waits for the window.
    let menu = RefCell::new(Some(menu));
    keep(root.Loaded(handler(
        move |root: &IInspectable, _: &RoutedEventArgs| match menu.take() {
            Some(menu) => menu.ShowAt(&root.cast::<FrameworkElement>()?),
            None => Ok(()),
        },
    )))
}

fn tray_of(frame: &Frame) -> Option<&Tray> {
    match &frame.content {
        Content::Tray(tray) => Some(tray),
        _ => None,
    }
}

fn fill(menu: &MenuFlyout, entries: &[Entry]) -> Result<()> {
    let items = menu.Items()?;
    items.Clear()?;
    menu::fill(&items, SURFACE, entries)?;
    name_now(menu)
}

/// The commands of the menu itself, without those of the menus in it.
fn commands(entries: &[Entry]) -> impl Iterator<Item = &Command> {
    entries.iter().filter_map(|entry| match entry {
        Entry::Command(command) => Some(command),
        _ => None,
    })
}

/// Names the entries for what they do now, and looks again until the user
/// holds no key. The menu hears of a key only while it has the keyboard, and
/// the user often lets go before: the key can be a part of the shortcut that
/// opens the menu.
fn name_now(menu: &MenuFlyout) -> Result<()> {
    let held = keys::held_now();
    if let Some(timer) = with(|state| state.tray.as_ref()?.look.clone()) {
        if held.is_empty() {
            timer.Stop()?;
        } else {
            timer.Start()?;
        }
    }
    name_for(menu, &held)
}

/// Names the entries for what they do while these keys are held.
fn name_for(menu: &MenuFlyout, held: &[Modifier]) -> Result<()> {
    let names: Vec<(Key, String)> = with(|state| {
        let tray = tray_of(&state.tray.as_ref()?.frame)?;
        let names = commands(&tray.entries).filter_map(|command| {
            let other = command.alternate.as_ref()?;
            let name = match held.contains(&other.modifier) {
                true => &other.label,
                false => &command.label,
            };
            Some((command.key.clone(), name.clone()))
        });
        Some(names.collect())
    })
    .unwrap_or_default();
    let items = menu.Items()?;
    for at in 0..items.Size()? {
        let item = items.GetAt(at)?;
        let key = key_of(&item);
        let name = names.iter().find(|(of, _)| Some(of) == key.as_ref());
        if let (Some((_, name)), Ok(item)) = (name, item.cast::<MenuFlyoutItem>())
            && item.Text()? != name.as_str()
        {
            item.SetText(&text(name))?;
        }
    }
    Ok(())
}

/// Whether these keys are the shortcut. `letters` is what the pressed key
/// types.
fn is_pressed(shortcut: &Shortcut, letters: &[char], held: &[Modifier]) -> bool {
    let KeyName::Character(wanted) = shortcut.key else {
        return false;
    };
    let mut wanted = wanted.to_lowercase();
    let is_key = wanted.next().is_some_and(|key| letters.contains(&key));
    is_key
        && held.len() == shortcut.modifiers.len()
        && held.iter().all(|key| shortcut.modifiers.contains(key))
}

/// The keys beside the shortcut of a command, if the pressed ones are it. The
/// key for the other meaning of the command can be added to its shortcut.
fn meaning(command: &Command, letters: &[char], held: &[Modifier]) -> Option<Vec<Modifier>> {
    let shortcut = command.shortcut.as_ref()?;
    if is_pressed(shortcut, letters, held) {
        return Some(Vec::new());
    }
    let other = command.alternate.as_ref()?.modifier;
    let mut rest = held.to_vec();
    rest.retain(|key| *key != other);
    (rest.len() < held.len() && is_pressed(shortcut, letters, &rest)).then(|| vec![other])
}

/// Reads the keys that the menu of WinUI does not know: the shortcuts that
/// are next to the entries, and the key that gives an entry another meaning.
fn watch_keys(menu: &MenuFlyout) -> Result<()> {
    let items = menu.Items()?;
    if items.Size()? == 0 {
        return Ok(());
    }
    // The part that is on the screen comes with the entries.
    let menu = menu.clone();
    let is_watched = Cell::new(false);
    keep(
        items
            .GetAt(0)?
            .Loaded(handler(move |item: &IInspectable, _: &RoutedEventArgs| {
                let mut at: DependencyObject = item.cast()?;
                while !is_watched.get() {
                    if let Ok(presenter) = at.cast::<MenuFlyoutPresenter>() {
                        is_watched.set(true);
                        watch_keys_of(&menu, &presenter)?;
                        break;
                    }
                    at = VisualTreeHelper::GetParent(&at)?;
                }
                Ok(())
            })),
    )
}

fn watch_keys_of(menu: &MenuFlyout, presenter: &MenuFlyoutPresenter) -> Result<()> {
    let this = menu.clone();
    keep(presenter.PreviewKeyDown(handler(
        move |_: &IInspectable, event: &KeyRoutedEventArgs| {
            name_now(&this)?;
            let held = keys::held();
            let key = event.Key()?;
            if keys::modifier(key) == Some(Modifier::Alt) {
                // It would end the menu.
                return event.SetHandled(true);
            }
            let letters = keys::letters(key, event.KeyStatus()?.ScanCode);
            let chosen = with(|state| {
                let tray = tray_of(&state.tray.as_ref()?.frame)?;
                let mut commands = commands(&tray.entries).filter(|command| command.enabled);
                commands.find_map(|command| {
                    let with = meaning(command, &letters, &held)?;
                    Some((command.key.clone(), with))
                })
            });
            if let Some((key, with)) = chosen {
                event.SetHandled(true)?;
                this.Hide()?;
                change(SURFACE, &key, Change::Pressed(with));
            }
            Ok(())
        },
    )))?;
    let this = menu.clone();
    keep(
        presenter.PreviewKeyUp(handler(move |_: &IInspectable, _: &KeyRoutedEventArgs| {
            name_now(&this)
        })),
    )
}

/// Draws the icon again when the task bar has changed.
fn redraw() -> Result<()> {
    let (icon, is_marked, label, is_visible, ear, drawn) = match with(|state| {
        let item = state.tray.as_ref()?;
        let tray = tray_of(&item.frame)?;
        Some((
            tray.icon.clone(),
            tray.is_marked,
            tray.label.clone(),
            tray.visible,
            item.ear,
            item.drawn.clone(),
        ))
    }) {
        Some(tray) => tray,
        None => return Ok(()),
    };
    let Some(ear) = ear else { return Ok(()) };
    let wanted = is_visible.then(|| Drawn {
        icon,
        is_marked,
        label,
        side: bar::side(),
        ink: bar::ink(),
    });
    if wanted == drawn {
        return Ok(());
    }
    match &wanted {
        Some(wanted) => {
            let pixels = images::on_bar(&wanted.icon, wanted.is_marked, wanted.side, wanted.ink)?;
            bar::show(ear, &wanted.label, &pixels)?;
        }
        None => bar::hide(),
    }
    with(|state| {
        if let Some(item) = &mut state.tray {
            item.drawn = wanted;
        }
    });
    Ok(())
}

pub fn show(frame: Frame) {
    let Some(entries) = tray_of(&frame).map(|tray| tray.entries.clone()) else {
        return;
    };
    let wanted = match &frame.dialog {
        Some(Dialog::Alert(alert)) => Some(alert.clone()),
        // A menu has no window for a sheet or a panel.
        _ => None,
    };
    let is_new = with(|state| state.tray.is_none());
    let ear = is_new.then(listen).flatten();
    let menu = with(|state| {
        let Some(item) = &mut state.tray else {
            state.tray = Some(Item {
                frame,
                ear,
                drawn: None,
                menu: None,
                look: None,
                closed: None,
                message: None,
            });
            return None;
        };
        let old = std::mem::replace(&mut item.frame, frame);
        let has_changed = tray_of(&old).is_none_or(|old| old.entries != entries);
        item.menu.clone().filter(|_| has_changed)
    });
    if let Some(menu) = menu {
        failed(fill(&menu, &entries));
    }
    failed(redraw());
    set_message(wanted);
}

fn sign(tone: Tone) -> Sign {
    match tone {
        Tone::Plain | Tone::Secondary => Sign::None,
        Tone::Info | Tone::Success => Sign::Info,
        Tone::Warning => Sign::Warning,
        Tone::Error => Sign::Error,
    }
}

pub fn message(from: &str, alert: &Alert) -> Message {
    let is_default = |role| move |button: &viareto_ui_model::Button| button.role == role;
    let mut buttons = alert.buttons.iter();
    let default = buttons.position(is_default(ButtonRole::Default));
    // Return never destroys something.
    let has_danger = alert
        .buttons
        .iter()
        .any(is_default(ButtonRole::Destructive));
    let cancel = alert
        .buttons
        .iter()
        .position(is_default(ButtonRole::Cancel));
    Message {
        from: from.to_owned(),
        title: alert.title.clone(),
        text: alert.text.clone(),
        sign: sign(alert.tone),
        buttons: alert.buttons.iter().map(|b| b.label.clone()).collect(),
        default: default.or(cancel.filter(|_| has_danger)).unwrap_or(0),
    }
}

/// Brings the message to what is wanted.
fn set_message(wanted: Option<Alert>) {
    let (old, label) = with(|state| {
        let Some(item) = &mut state.tray else {
            return (None, String::new());
        };
        let label = tray_of(&item.frame).map(|tray| tray.label.clone());
        (item.message.take(), label.unwrap_or_default())
    });
    let new = match (old, wanted) {
        (Some(mut shown), Some(alert))
            if shown.alert.title == alert.title && shown.alert.buttons == alert.buttons =>
        {
            if shown.alert.text != alert.text {
                shown.open.set_text(&alert.text);
            }
            shown.alert = alert;
            Some(shown)
        }
        (old, wanted) => {
            if let Some(old) = &old {
                old.open.close();
            }
            let number = old.map_or(0, |old| old.number + 1);
            wanted.map(|alert| {
                let open = message::ask(message(&label, &alert), move |answer| {
                    on_main(move || answered(number, answer));
                });
                Shown {
                    alert,
                    open,
                    number,
                }
            })
        }
    };
    with(|state| {
        if let Some(item) = &mut state.tray {
            item.message = new;
        }
    });
}

/// The user is done with the message that has this number.
fn answered(number: u64, answer: Result<Option<usize>>) {
    let shown = with(|state| {
        let item = state.tray.as_mut()?;
        item.message.take_if(|shown| shown.number == number)
    });
    let Some(shown) = shown else { return };
    match answer {
        Ok(Some(at)) => {
            if let Some(button) = shown.alert.buttons.get(at) {
                press(SURFACE, &button.key);
            }
        }
        Ok(None) => act(SURFACE, Action::Dismissed),
        Err(error) => {
            failed(Err(error));
            act(SURFACE, Action::Dismissed);
        }
    }
}

/// Takes the icon and what belongs to it away for good.
pub fn hide() {
    failed(close());
    let item = with(|state| state.tray.take());
    if let Some(item) = item {
        if let Some(shown) = item.message {
            shown.open.close();
        }
        if let Some(ear) = item.ear {
            bar::stop(ear);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_ui_model::Button;

    #[test]
    fn a_menu_opens_to_the_middle_of_the_screen() {
        let area = win32::Area {
            left: -1000,
            top: 0,
            right: 0,
            bottom: 800,
            scale: 1.0,
        };
        for (place, wanted) in [
            ((-10, 820), FlyoutPlacementMode::TopEdgeAlignedRight),
            ((-990, 820), FlyoutPlacementMode::TopEdgeAlignedLeft),
            ((-10, 5), FlyoutPlacementMode::BottomEdgeAlignedRight),
            ((-990, 5), FlyoutPlacementMode::BottomEdgeAlignedLeft),
        ] {
            assert_eq!(placement(place, area), wanted, "{place:?}");
        }
    }

    #[test]
    fn a_shortcut_needs_its_modifiers_and_no_others() {
        let shortcut = Shortcut::new(&[Modifier::Control], KeyName::Character('Q'));
        assert!(is_pressed(&shortcut, &['q'], &[Modifier::Control]));
        assert!(is_pressed(&shortcut, &['й', 'q'], &[Modifier::Control]));
        assert!(!is_pressed(&shortcut, &['q'], &[]));
        assert!(!is_pressed(&shortcut, &['w'], &[Modifier::Control]));
        let held = [Modifier::Control, Modifier::Shift];
        assert!(!is_pressed(&shortcut, &['q'], &held));
    }

    #[test]
    fn a_shortcut_with_one_more_key_has_the_other_meaning() {
        let shortcut = Shortcut::new(&[Modifier::Control], KeyName::Character('1'));
        let plain = Command::new("a", "A").shortcut(shortcut);
        let both = plain.clone().alternate(Modifier::Alt, "Start A");
        let (control, alt, shift) = (Modifier::Control, Modifier::Alt, Modifier::Shift);
        for (command, held, wanted) in [
            (&plain, &[control][..], Some(vec![])),
            (&plain, &[control, alt], None),
            (&both, &[control], Some(vec![])),
            (&both, &[control, alt], Some(vec![alt])),
            (&both, &[alt], None),
            (&both, &[control, alt, shift], None),
        ] {
            assert_eq!(meaning(command, &['1'], held), wanted, "{held:?}");
        }
    }

    #[test]
    fn return_presses_the_safe_button() {
        let alert = |buttons| Alert {
            title: "Title".into(),
            text: "Text".into(),
            tone: Tone::Error,
            buttons,
        };
        let remove = || Button::new("remove", "Remove").role(ButtonRole::Destructive);
        let cancel = || Button::new("cancel", "Cancel").role(ButtonRole::Cancel);
        let close = || Button::new("close", "Close").role(ButtonRole::Default);
        for (buttons, wanted) in [
            (vec![remove(), cancel()], 1),
            (vec![cancel(), close()], 1),
            (vec![close()], 0),
        ] {
            let message = message("Viareto", &alert(buttons));
            assert_eq!(message.default, wanted, "{message:?}");
            assert_eq!(message.sign, Sign::Error);
        }
    }
}
