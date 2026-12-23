//! The picker: a window without a title bar that has a button for each
//! browser.
//!
//! WinUI has no such control. It is composed of a window with the backdrop of
//! a menu and of the buttons that Windows has in its own bars.

use std::time::{Duration, Instant};

use viareto_ui_model::{
    Action, Change, Content, Event, Frame, KeyName, Modifier, Picker, PickerAction, PickerEntry,
    Shortcut, Signal, Size, Surface, Tone,
};
use windows_core::{IInspectable, Interface, Result};

use crate::field;
use crate::native::share;
use crate::native::win32::{self, Area};
use crate::native::winui::*;
use crate::shell::{act, on_main, press, report, with};
use crate::ui::{
    Look, failed, handler, has_focus, keep, key_of, label, mark, name, resource, set_look, text,
    tooltip, xaml,
};
use crate::{images, keys, menu};

const SURFACE: Surface = Surface::Picker;
const MARGIN: f64 = 12.0;
const SPACE: f64 = 4.0;
/// The line around the window, in pixels.
const LINE: i32 = 1;
/// The side of a button for the link.
const ACTION: f64 = 32.0;

pub struct Panel {
    pub window: Window,
    pub frame: Option<Frame>,
    root: Grid,
    cells: Vec<Button>,
    in_row: usize,
    /// The line below the entries.
    line: TextBlock,
    actions: Vec<ButtonBase>,
    /// Where the pointer was when the picker opened.
    pointer: (i32, i32),
    area: Area,
    /// When the last question went away.
    closed: Option<Instant>,
    /// Until when the picker takes the keyboard back, and how many times.
    keeps: Option<(Instant, u8)>,
}

/// Whether the window stays above the others.
fn set_above(window: &Window, is_above: bool) -> Result<()> {
    let presenter: OverlappedPresenter = window.AppWindow()?.Presenter()?.cast()?;
    if presenter.IsAlwaysOnTop()? != is_above {
        presenter.SetIsAlwaysOnTop(is_above)?;
    }
    Ok(())
}

fn handle(window: &Window) -> Result<u64> {
    Ok(window.AppWindow()?.Id()?.Value)
}

/// How long a browser may need to open its window after an answer.
const STARTS: Duration = Duration::from_secs(10);
/// How many windows it may open then: the ones from its last session too.
const WINDOWS: u8 = 3;

impl Panel {
    /// The window is made once and hidden between two questions, so that it
    /// is there at once.
    pub fn new() -> Result<Panel> {
        let window = Window::new()?;
        let frame = window.AppWindow()?;
        let presenter: OverlappedPresenter = frame.Presenter()?.cast()?;
        presenter.SetBorderAndTitleBar(true, false)?;
        presenter.SetIsResizable(false)?;
        presenter.SetIsMinimizable(false)?;
        presenter.SetIsMaximizable(false)?;
        presenter.SetIsAlwaysOnTop(true)?;
        // A question is no window to go back to later.
        frame.SetIsShownInSwitchers(false)?;
        window.SetSystemBackdrop(&DesktopAcrylicBackdrop::new()?)?;
        win32::round(handle(&window)?);
        let root = Grid::new()?;
        window.SetContent(&root)?;
        keep(frame.Closing(handler(
            |_: &AppWindow, event: &AppWindowClosingEventArgs| {
                let is_open = with(|state| state.picker.as_ref()?.frame.as_ref().map(|_| ()));
                event.SetCancel(true)?;
                if is_open.is_some() {
                    act(SURFACE, Action::Dismissed);
                }
                Ok(())
            },
        )))?;
        keep(window.Activated(handler(
            |_: &IInspectable, event: &WindowActivatedEventArgs| {
                if event.WindowActivationState()? == WindowActivationState::Deactivated {
                    come_back();
                    Ok(())
                } else {
                    let window = with(|state| Some(state.picker.as_ref()?.window.clone()));
                    if let Some(window) = window {
                        set_above(&window, true)?;
                    }
                    show_held(&keys::held_now())
                }
            },
        )))?;
        // Before a button takes Return or Space.
        keep(
            root.PreviewKeyDown(handler(|_: &IInspectable, event: &KeyRoutedEventArgs| {
                typed(event)
            })),
        )?;
        keep(
            root.PreviewKeyUp(handler(|_: &IInspectable, _: &KeyRoutedEventArgs| {
                show_held(&keys::held())
            })),
        )?;
        Ok(Panel {
            window,
            frame: None,
            root,
            cells: Vec::new(),
            in_row: 1,
            line: TextBlock::new()?,
            actions: Vec::new(),
            pointer: (0, 0),
            area: Area::default(),
            closed: None,
            keeps: None,
        })
    }

    fn focused(&self) -> Option<usize> {
        self.cells.iter().position(has_focus)
    }

    /// Puts new content into the window.
    fn fill(&mut self, picker: &Picker) -> Result<()> {
        let size = match picker.icon_size {
            Size::Small => 32.0,
            Size::Medium => 48.0,
            Size::Large => 64.0,
        };
        let width = size + 44.0;
        let space = f64::from(self.area.right - self.area.left) / self.area.scale * 0.9;
        let fitting = ((space - 2.0 * MARGIN) / (width + SPACE)) as usize;
        self.in_row = fitting.clamp(1, picker.entries.len().max(1));

        let content = StackPanel::new()?;
        content.SetSpacing(8.0)?;
        content.SetMargin(Thickness {
            Left: MARGIN,
            Top: MARGIN,
            Right: MARGIN,
            Bottom: 10.0,
        })?;
        let children = content.Children()?;
        if let Some(link) = &picker.link {
            let block = label(link, Look::Caption, Tone::Secondary)?;
            block.SetTextWrapping(TextWrapping::NoWrap)?;
            block.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
            block.SetMaxWidth(340.0)?;
            block.SetHorizontalAlignment(HorizontalAlignment::Center)?;
            tooltip(&block, link)?;
            children.Append(&block)?;
        }
        self.cells.clear();
        for entries in picker.entries.chunks(self.in_row) {
            let row = field::line(SPACE)?;
            row.SetHorizontalAlignment(HorizontalAlignment::Center)?;
            for entry in entries {
                let cell = cell(entry, picker, size, width)?;
                row.Children()?.Append(&cell)?;
                self.cells.push(cell);
            }
            children.Append(&row)?;
        }
        children.Append(&self.foot(picker)?)?;
        self.root.Children()?.Clear()?;
        self.root.Children()?.Append(&content)?;
        // The screen reader says the title when the window gets the focus.
        self.window.SetTitle(&text(&picker.label))
    }

    /// The line below the entries, with the buttons for the link.
    fn foot(&mut self, picker: &Picker) -> Result<Grid> {
        // The line stays in the middle, whether the buttons are there or not.
        let side = ACTION * picker.actions.len() as f64;
        let foot: Grid = xaml(&format!(
            "<Grid ColumnSpacing='8'><Grid.ColumnDefinitions>\
             <ColumnDefinition Width='*' MinWidth='{side}'/><ColumnDefinition Width='Auto'/>\
             <ColumnDefinition Width='*' MinWidth='{side}'/></Grid.ColumnDefinitions></Grid>"
        ))?;
        let block = |content: &str| -> Result<TextBlock> {
            let block = label(content, Look::Caption, Tone::Secondary)?;
            block.SetTextWrapping(TextWrapping::NoWrap)?;
            block.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
            block.SetMaxWidth(280.0)?;
            block.SetHorizontalAlignment(HorizontalAlignment::Center)?;
            block.SetVerticalAlignment(VerticalAlignment::Center)?;
            Grid::SetColumn(&block, 1)?;
            Ok(block)
        };
        // Room for the longest text that can stand here, so that the window
        // keeps its size.
        let texts = picker.held.iter().map(|held| held.label.as_str());
        let texts = texts.chain(picker.note.as_ref().map(|(_, note)| note.as_str()));
        for words in texts {
            let room = block(words)?;
            room.SetOpacity(0.0)?;
            let view = AccessibilityView::Raw;
            AutomationProperties::SetAccessibilityView(&room.cast::<DependencyObject>()?, view)?;
            foot.Children()?.Append(&room)?;
        }
        self.line = block("")?;
        foot.Children()?.Append(&self.line)?;
        let actions = field::line(0.0)?;
        actions.SetHorizontalAlignment(HorizontalAlignment::Right)?;
        Grid::SetColumn(&actions, 2)?;
        self.actions.clear();
        for description in &picker.actions {
            let button = action(description)?;
            actions.Children()?.Append(&button)?;
            self.actions.push(button);
        }
        foot.Children()?.Append(&actions)?;
        Ok(foot)
    }

    /// Gives the window the size of its content and a place at the pointer:
    /// below it, or above it where there is no room.
    fn place(&self) -> Result<()> {
        let window = self.window.AppWindow()?;
        let Area {
            left,
            top,
            right,
            bottom,
            scale,
        } = self.area;
        // The window takes the scale of the screen that it is on.
        window.Move(PointInt32 {
            X: left + 1,
            Y: top + 1,
        })?;
        self.root.Measure(crate::native::winui::Size {
            Width: f32::INFINITY,
            Height: f32::INFINITY,
        })?;
        let size = self.root.DesiredSize()?;
        let points = |length: f32| (f64::from(length) * scale).ceil() as i32;
        // `ResizeClient` leaves room for the title bar that is not there.
        let (outer, inner) = (window.Size()?, window.ClientSize()?);
        window.Resize(SizeInt32 {
            Width: outer.Width - inner.Width + points(size.Width),
            Height: outer.Height - inner.Height + points(size.Height),
        })?;
        // The frame has a part at three sides that nobody sees, and a line.
        let (outer, inner) = (window.Size()?, window.ClientSize()?);
        let side = (outer.Width - inner.Width) / 2 - LINE;
        let (width, height) = (inner.Width + 2 * LINE, inner.Height + 2 * LINE);
        let gap = (12.0 * scale) as i32;
        let (across, down) = self.pointer;
        let most = (right - width).max(left);
        let below = down + gap;
        let above = down - gap - height;
        window.Move(PointInt32 {
            X: (across - width / 2).clamp(left, most) - side,
            Y: match below + height <= bottom {
                true => below,
                false => above.max(top),
            },
        })
    }
}

/// Makes the window before the first question.
pub fn prepare() {
    match Panel::new() {
        Ok(panel) => with(|state| state.picker = Some(panel)),
        Err(error) => failed(Err(error)),
    }
}

/// Without a window nobody can answer, and the link has to open. So it opens
/// where Return would have opened it.
pub fn show(frame: Frame) {
    let answer = answer(&frame);
    if with(|state| state.picker.is_none()) {
        prepare();
    }
    let is_there = open(frame).unwrap_or_else(|error| {
        failed(Err(error));
        false
    });
    if let (false, Some(answer)) = (is_there, answer) {
        report(Signal::Used(answer));
    }
}

fn answer(frame: &Frame) -> Option<Event> {
    let Content::Picker(picker) = &frame.content else {
        return None;
    };
    let first = picker.entries.first().map(|entry| &entry.key);
    let key = picker.focus.as_ref().or(first)?.clone();
    Some(Event {
        surface: SURFACE,
        serial: frame.serial,
        action: Action::Used(key, Change::Pressed(Vec::new())),
    })
}

/// Whether the question is on the screen.
fn open(frame: Frame) -> Result<bool> {
    let Some(mut panel) = with(|state| state.picker.take()) else {
        return Ok(false);
    };
    let result = draw(&mut panel, frame);
    let window = panel.window.clone();
    with(|state| state.picker = Some(panel));
    let Some((focus, comes_forward)) = result? else {
        return Ok(false);
    };
    if comes_forward {
        present(&window)?;
    }
    failed(show_held(&keys::held_now()));
    if let Some(cell) = focus {
        failed(cell.Focus(FocusState::Keyboard).map(drop));
    }
    Ok(true)
}

/// The entry that gets the focus, and whether the window comes to the front.
type Drawn = Option<(Option<Button>, bool)>;

fn draw(panel: &mut Panel, frame: Frame) -> Result<Drawn> {
    let Content::Picker(picker) = &frame.content else {
        return Ok(None);
    };
    let old = panel.frame.take();
    let had_focus = panel.focused().and_then(|at| key_of(&panel.cells[at]));
    if old.is_none() {
        // The browser of the question before comes to the front about now.
        let just = |at: Instant| at.elapsed() < Duration::from_secs(1);
        let follows = panel.closed.is_some_and(just);
        panel.keeps = follows.then(|| (Instant::now() + STARTS, WINDOWS));
        panel.pointer = win32::pointer();
        panel.area = win32::area_at(panel.pointer);
    }
    panel.fill(picker)?;
    // An update of the open picker keeps the focus where the user put it.
    let wanted = had_focus.filter(|_| old.is_some());
    let wanted = wanted.or_else(|| picker.focus.clone());
    let mut cells = panel.cells.iter();
    let focus = wanted.and_then(|key| cells.find(|cell| key_of(*cell).as_ref() == Some(&key)));
    let focus = focus.or(panel.cells.first()).cloned();
    let comes_forward = old.is_none_or(|old| old.serial == frame.serial);
    panel.frame = Some(frame);
    panel.place()?;
    Ok(Some((focus, comes_forward)))
}

/// Brings the window to the front. It opens only after the user has clicked a
/// link, so it may take the keyboard.
fn present(window: &Window) -> Result<()> {
    window.Activate()?;
    win32::to_front(handle(window)?);
    Ok(())
}

pub fn hide() {
    let window = with(|state| {
        let panel = state.picker.as_mut()?;
        if panel.frame.take().is_some() {
            panel.closed = Some(Instant::now());
        }
        Some(panel.window.clone())
    });
    if let Some(window) = window {
        failed(window.AppWindow().and_then(|window| window.Hide()));
    }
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
        on_main(|| {
            let window = with(|state| {
                let panel = state.picker.as_ref()?;
                panel.frame.as_ref()?;
                Some(panel.window.clone())
            });
            if let Some(window) = window {
                failed(present(&window));
            }
        });
    }
}

fn cell(entry: &PickerEntry, picker: &Picker, size: f64, width: f64) -> Result<Button> {
    let face = StackPanel::new()?;
    face.SetSpacing(4.0)?;
    let picture = images::picture(&entry.icon, entry.badge.as_ref(), size)?;
    picture.SetHorizontalAlignment(HorizontalAlignment::Center)?;
    face.Children()?.Append(&picture)?;
    if picker.show_names {
        let block = label(&entry.name, Look::Body, Tone::Plain)?;
        block.SetTextWrapping(TextWrapping::NoWrap)?;
        block.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
        block.SetHorizontalAlignment(HorizontalAlignment::Center)?;
        face.Children()?.Append(&block)?;
    }
    let keys = entry.digit.into_iter().chain(entry.letter);
    let keys: Vec<String> = keys.map(|key| key.to_uppercase().to_string()).collect();
    let hint = label(&keys.join("  "), Look::Caption, Tone::Secondary)?;
    hint.SetHorizontalAlignment(HorizontalAlignment::Center)?;
    face.Children()?.Append(&hint)?;
    let button = Button::new()?;
    button.SetStyle(&resource::<Style>("SubtleButtonStyle")?)?;
    button.SetPadding(Thickness {
        Left: 4.0,
        Top: 10.0,
        Right: 4.0,
        Bottom: 6.0,
    })?;
    button.SetWidth(width)?;
    button.SetContent(&face)?;
    mark(&button, &entry.key)?;
    // The screen reader does not need the keys in the name.
    name(&button, &entry.label)?;
    if entry.label != entry.name || !picker.show_names {
        tooltip(&button, &entry.label)?;
    }
    let key = entry.key.clone();
    keep(
        button.Click(handler(move |_: &IInspectable, _: &RoutedEventArgs| {
            press(SURFACE, &key);
            Ok(())
        })),
    )?;
    if !entry.menu.is_empty() {
        button.SetContextFlyout(&menu::menu(SURFACE, &entry.menu, Vec::new())?)?;
    }
    Ok(button)
}

fn action(description: &PickerAction) -> Result<ButtonBase> {
    let button = field::button(SURFACE, &description.button)?;
    button.SetWidth(ACTION)?;
    button.SetHeight(ACTION)?;
    button.SetPadding(Thickness::default())?;
    // Its keys work anywhere in the window. Tab stays with the entries.
    button.SetIsTabStop(false)?;
    button.SetAllowFocusOnInteraction(false)?;
    if let Some(links) = description.share.clone() {
        let title = description.button.label.clone();
        keep(
            button.Click(handler(move |_: &IInspectable, _: &RoutedEventArgs| {
                share_links(&title, &links)
            })),
        )?;
    }
    Ok(button)
}

/// Opens the dialog of Windows to share something, over the picker.
fn share_links(title: &str, links: &[String]) -> Result<()> {
    let window = with(|state| {
        let panel = state.picker.as_mut()?;
        // The keyboard belongs to that dialog now.
        panel.keeps = None;
        Some(panel.window.clone())
    });
    let Some(window) = window else {
        return Ok(());
    };
    // The dialog would be behind a window that stays above the others.
    set_above(&window, false)?;
    share::ask(handle(&window)?, title, links)
}

/// Says what the held keys do, and shows the buttons that belong to them.
fn show_held(held: &[Modifier]) -> Result<()> {
    let shown = with(|state| {
        let panel = state.picker.as_ref()?;
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let mut all = picker.held.iter();
        let active = all.find(|description| held.contains(&description.modifier));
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
    let Some((line, tone, words, actions, has_actions)) = shown else {
        return Ok(());
    };
    line.SetText(&text(&words))?;
    set_look(&line, Look::Caption, tone)?;
    for button in actions {
        // A button that is not visible keeps its room.
        button.SetOpacity(if has_actions { 1.0 } else { 0.0 })?;
        button.SetIsHitTestVisible(has_actions)?;
    }
    Ok(())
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

/// `letters` is what the key types, in the layout of the user and in the
/// Latin one. `place` is where it is on the keyboard.
fn meaning(
    key: VirtualKey,
    letters: &[char],
    place: Option<&str>,
    held: &[Modifier],
    picker: &Picker,
) -> Option<Meaning> {
    let back = held.contains(&Modifier::Shift);
    match key {
        VirtualKey::Escape => return Some(Meaning::Close),
        VirtualKey::Enter | VirtualKey::Space => return Some(Meaning::ChooseFocused),
        VirtualKey::Tab => return Some(Meaning::Move(if back { -1 } else { 1 })),
        VirtualKey::Left => return Some(Meaning::Move(-1)),
        VirtualKey::Right => return Some(Meaning::Move(1)),
        VirtualKey::Up => return Some(Meaning::Row(-1)),
        VirtualKey::Down => return Some(Meaning::Row(1)),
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
fn typed(event: &KeyRoutedEventArgs) -> Result<()> {
    let held = keys::held();
    show_held(&held)?;
    let key = event.Key()?;
    let status = event.KeyStatus()?;
    let letters = keys::letters(key, status.ScanCode);
    let used = with(|state| {
        let panel = state.picker.as_ref()?;
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let place = keys::place(status.ScanCode).filter(|_| !status.IsExtendedKey);
        let meaning = meaning(key, &letters, place, &held, picker)?;
        let entry = |at: usize| Some(picker.entries.get(at)?.key.clone());
        let chosen = match meaning {
            Meaning::Choose(at) => entry(at),
            Meaning::Action(at) => {
                let action = picker.actions.get(at);
                let action = action.filter(|action| action.button.enabled);
                action.map(|action| action.button.key.clone())
            }
            _ => None,
        };
        Some((meaning, chosen, panel.cells.clone(), panel.in_row))
    });
    let Some((meaning, chosen, cells, in_row)) = used else {
        return Ok(());
    };
    event.SetHandled(true)?;
    match meaning {
        Meaning::Move(step) => return move_focus(&cells, step, true),
        Meaning::Row(step) => return move_focus(&cells, step * in_row.cast_signed(), false),
        // A key that is held down chooses once, not in the next question too.
        _ if status.WasKeyDown => {}
        Meaning::Close => act(SURFACE, Action::Dismissed),
        Meaning::ChooseFocused => {
            let focused = cells.iter().find(|cell| has_focus(*cell));
            if let Some(key) = focused.and_then(key_of) {
                press(SURFACE, &key);
            }
        }
        Meaning::Choose(_) | Meaning::Action(_) => {
            if let Some(key) = chosen {
                act(SURFACE, Action::Used(key, Change::Pressed(held)));
            }
        }
    }
    Ok(())
}

/// Moves the focus. A step to the side goes around at the ends, one to
/// another row does not.
fn move_focus(cells: &[Button], step: isize, goes_around: bool) -> Result<()> {
    let count = cells.len().cast_signed();
    let now = cells.iter().position(has_focus).unwrap_or_default();
    let to = now.cast_signed() + step;
    let to = match goes_around {
        true => to.checked_rem_euclid(count),
        false => Some(to),
    };
    let to = to.and_then(|to| usize::try_from(to).ok());
    match to.and_then(|to| cells.get(to)) {
        Some(cell) => cell.Focus(FocusState::Keyboard).map(drop),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_ui_model::{Screen, samples};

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
        let of = |key, letters: &[char], place| meaning(key, letters, place, &[], &picker);
        let second = Some(Meaning::Choose(1));
        assert_eq!(of(VirtualKey::Number2, &['2'], Some("Digit2")), second);
        // The Czech keyboard types a letter there.
        assert_eq!(of(VirtualKey::Number2, &['ě'], Some("Digit2")), second);
        assert_eq!(of(VirtualKey::F, &['f'], Some("KeyF")), second);
        // A Russian layout and the Latin letter of the same key.
        assert_eq!(of(VirtualKey::F, &['а', 'f'], Some("KeyF")), second);
        assert_eq!(of(VirtualKey::Q, &['q'], Some("KeyQ")), None);
        assert_eq!(of(VirtualKey::Number0, &['0'], Some("Digit0")), None);
    }

    #[test]
    fn a_question_that_cannot_be_asked_has_an_answer() {
        let mut picker = picker();
        picker.focus = Some(picker.entries[1].key.clone());
        let wanted = picker.entries[1].key.clone();
        let screen = Screen::new(SURFACE, Content::Picker(picker)).expect("a picker");
        let answer = answer(screen.frame()).expect("an answer");
        assert_eq!(screen.check(&answer), Ok(()));
        let pressed = Change::Pressed(Vec::new());
        assert_eq!(answer.action, Action::Used(wanted, pressed));
    }

    #[test]
    fn a_shortcut_needs_exactly_its_modifiers() {
        let mut picker = picker();
        picker.actions[0].button.shortcut =
            Some(Shortcut::new(&[Modifier::Control], KeyName::Character('c')));
        let of = |held: &[Modifier]| meaning(VirtualKey::C, &['c'], Some("KeyC"), held, &picker);
        assert_eq!(of(&[Modifier::Control]), Some(Meaning::Action(0)));
        assert_eq!(of(&[Modifier::Control, Modifier::Alt]), None);
        assert_eq!(of(&[]), None);
    }

    #[test]
    fn tab_and_the_arrows_move() {
        let picker = picker();
        let of = |key, held: &[Modifier]| meaning(key, &[], None, held, &picker);
        assert_eq!(of(VirtualKey::Tab, &[]), Some(Meaning::Move(1)));
        assert_eq!(
            of(VirtualKey::Tab, &[Modifier::Shift]),
            Some(Meaning::Move(-1))
        );
        assert_eq!(of(VirtualKey::Down, &[]), Some(Meaning::Row(1)));
        assert_eq!(of(VirtualKey::Space, &[]), Some(Meaning::ChooseFocused));
        assert_eq!(of(VirtualKey::Escape, &[]), Some(Meaning::Close));
    }
}
