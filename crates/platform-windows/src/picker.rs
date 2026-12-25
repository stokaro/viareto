//! The picker: a window without a title bar that has a button for each
//! browser.
//!
//! WinUI has no such control. It is composed of a window with the backdrop of
//! a menu and of the buttons that Windows has in its own bars.
//!
//! Several links are a list below the entries. While the window is open its
//! upper edge and its middle stay, so that a further link moves no entry away
//! from under the pointer.

use std::time::{Duration, Instant};

use viareto_ui_model::{
    Action, Change, Content, Event, Frame, Key, KeyName, Modifier, Picker, PickerAction,
    PickerEntry, Shortcut, Signal, Size, Spot, Step, Surface, Tone,
};
use windows_core::{IInspectable, Interface, Result};
use windows_time::TimeSpan;

use crate::field;
use crate::native::win32::{self, Area};
use crate::native::winui::*;
use crate::native::{share, tray};
use crate::shell::{act, on_main, press, report, with};
use crate::ui::{
    Look, arrange, bare_handler, failed, handler, has_focus, keep, label, mark, name, resource,
    set_look, text, text_scale, tooltip, xaml,
};
use crate::waiting::{self, Links};
use crate::{images, keys, menu};

const SURFACE: Surface = Surface::Picker;
const MARGIN: f64 = 12.0;
const SPACE: f64 = 4.0;
/// The line around the window, in pixels.
const LINE: i32 = 1;
/// The side of a button for the link.
const ACTION: f64 = 32.0;
/// The width of the list of the links.
const LIST: f64 = 500.0;

/// A click beside the controls brings the window to the front, and only then
/// takes the focus from what has it. That is over by now.
const CLICK: TimeSpan = TimeSpan::from_millis(100);

pub struct Panel {
    pub window: Window,
    pub frame: Option<Frame>,
    root: Grid,
    /// What is above the list, and the list.
    parts: StackPanel,
    /// The link, the entries and the line below them.
    content: Option<StackPanel>,
    links: Option<Links>,
    cells: Vec<Button>,
    /// The entry that Return chooses while the focus is in the list.
    home: usize,
    in_row: usize,
    /// The line below the entries.
    line: TextBlock,
    actions: Vec<ButtonBase>,
    /// Where the pointer was when the picker opened.
    pointer: (i32, i32),
    /// The upper edge while it is open.
    top: Option<i32>,
    area: Area,
    /// When the last question went away.
    closed: Option<Instant>,
    /// Until when the picker takes the keyboard back, and how many times.
    keeps: Option<(Instant, u8)>,
    has_keyboard: bool,
    /// Gives the focus back after a click, see [`CLICK`].
    after_click: DispatcherQueueTimer,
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
        let parts = StackPanel::new()?;
        parts.SetSpacing(8.0)?;
        root.Children()?.Append(&parts)?;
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
                let is_active =
                    event.WindowActivationState()? != WindowActivationState::Deactivated;
                let window = with(|state| {
                    let panel = state.picker.as_mut()?;
                    panel.has_keyboard = is_active;
                    Some(panel.window.clone())
                });
                if is_active {
                    if let Some(window) = window {
                        set_above(&window, true)?;
                    }
                    let timer = with(|state| Some(state.picker.as_ref()?.after_click.clone()));
                    if let Some(timer) = timer {
                        timer.Start()?;
                    }
                    tray::told();
                    failed(start_focus());
                } else {
                    come_back();
                }
                show_held(&keys::held_now())
            },
        )))?;
        let after_click = window.DispatcherQueue()?.CreateTimer()?;
        after_click.SetInterval(CLICK)?;
        keep(after_click.Tick(bare_handler(|| {
            let timer = with(|state| Some(state.picker.as_ref()?.after_click.clone()));
            if let Some(timer) = timer {
                timer.Stop()?;
            }
            start_focus()
        })))?;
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
            parts,
            content: None,
            links: None,
            cells: Vec::new(),
            home: 0,
            in_row: 1,
            line: TextBlock::new()?,
            actions: Vec::new(),
            pointer: (0, 0),
            top: None,
            area: Area::default(),
            closed: None,
            keeps: None,
            has_keyboard: false,
            after_click,
        })
    }

    /// What the window says while it has no keyboard and nobody has asked for
    /// it.
    fn quiet(&self) -> Option<&str> {
        let Content::Picker(picker) = &self.frame.as_ref()?.content else {
            return None;
        };
        picker.quiet.as_deref().filter(|_| !self.has_keyboard)
    }

    fn focused(&self) -> Option<Spot> {
        let cell = self.cells.iter().position(has_focus).map(Spot::Entry);
        cell.or_else(|| self.links.as_ref()?.focused())
    }

    /// Return chooses an entry also while the focus is in the list. Then that
    /// entry is marked.
    fn mark_home(&self) -> Result<()> {
        let is_away = matches!(self.focused(), Some(Spot::Check(_)));
        for (at, cell) in self.cells.iter().enumerate() {
            let brush = if is_away && at == self.home {
                "SubtleFillColorSecondaryBrush"
            } else {
                "SubtleFillColorTransparentBrush"
            };
            cell.SetBackground(&resource::<Brush>(brush)?)?;
        }
        Ok(())
    }

    /// Puts new content into the window. `before` is what it shows now.
    fn fill(&mut self, picker: &Picker, before: Option<&Picker>) -> Result<()> {
        let size = match picker.icon_size {
            Size::Small => 32.0,
            Size::Medium => 48.0,
            Size::Large => 64.0,
        };
        let width = width_of(size);
        let space = f64::from(self.area.right - self.area.left) / self.area.scale * 0.9;
        let within = |width: f64| (width * text_scale()).min(space - 2.0 * MARGIN);
        let fitting = ((space - 2.0 * MARGIN) / (width + SPACE)) as usize;
        let in_row = fitting.clamp(1, picker.entries.len().max(1));
        // When only a link has come or gone, the entries stay the same
        // controls. A screen reader would read the one with the keyboard again.
        let above = |picker: &Picker| Picker {
            label: String::new(),
            waiting: None,
            note: None,
            focus: None,
            held: Vec::new(),
            actions: Vec::new(),
            ..picker.clone()
        };
        let stays = in_row == std::mem::replace(&mut self.in_row, in_row)
            && before.is_some_and(|before| above(before) == above(picker));
        let content = match self.content.take_if(|_| stays) {
            Some(content) => {
                content.Children()?.RemoveAtEnd()?;
                content
            }
            None => self.entries(picker, size, within(340.0))?,
        };
        content.Children()?.Append(&self.foot(picker)?)?;
        self.content = Some(content.clone());
        let mut parts = vec![content.cast()?];
        match &picker.waiting {
            Some(waiting) => {
                let links = match &mut self.links {
                    Some(links) => links,
                    none => none.insert(Links::new(SURFACE, turned, within(LIST))?),
                };
                links.update(waiting, turned)?;
                parts.push(links.view.cast()?);
            }
            None => self.links = None,
        }
        self.parts.SetMargin(Thickness {
            Left: MARGIN,
            Top: MARGIN,
            Right: MARGIN,
            Bottom: if picker.waiting.is_some() {
                MARGIN
            } else {
                10.0
            },
        })?;
        arrange(&self.parts.Children()?, &parts)?;
        // The screen reader says the title when the window gets the focus.
        self.window.SetTitle(&text(&picker.label))
    }

    /// The link, which has this much room, and the entries.
    fn entries(&mut self, picker: &Picker, size: f64, room: f64) -> Result<StackPanel> {
        let content = StackPanel::new()?;
        content.SetSpacing(8.0)?;
        let children = content.Children()?;
        if let Some(link) = &picker.link {
            let block = label(link, Look::Caption, Tone::Secondary)?;
            block.SetTextWrapping(TextWrapping::NoWrap)?;
            block.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
            block.SetMaxWidth(room)?;
            block.SetHorizontalAlignment(HorizontalAlignment::Center)?;
            tooltip(&block, link)?;
            children.Append(&block)?;
        }
        self.cells.clear();
        for entries in picker.entries.chunks(self.in_row) {
            let row = field::line(SPACE)?;
            row.SetHorizontalAlignment(HorizontalAlignment::Center)?;
            for entry in entries {
                let cell = cell(entry, picker, size, width_of(size))?;
                row.Children()?.Append(&cell)?;
                self.cells.push(cell);
            }
            children.Append(&row)?;
        }
        Ok(content)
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
            block.SetMaxWidth(280.0 * text_scale())?;
            block.SetHorizontalAlignment(HorizontalAlignment::Center)?;
            block.SetVerticalAlignment(VerticalAlignment::Center)?;
            Grid::SetColumn(&block, 1)?;
            Ok(block)
        };
        // Room for the longest text that can stand here, so that the window
        // keeps its size.
        let texts = picker.held.iter().map(|held| held.label.as_str());
        let texts = texts.chain(picker.note.as_ref().map(|(_, note)| note.as_str()));
        let texts = texts.chain(picker.quiet.as_deref());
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
    fn place(&mut self) -> Result<()> {
        let window = self.window.AppWindow()?;
        let Area {
            left,
            top,
            right,
            bottom,
            scale,
        } = self.area;
        // The window takes the scale of the screen that it is on.
        if self.top.is_none() {
            window.Move(PointInt32 {
                X: left + 1,
                Y: top + 1,
            })?;
        }
        let measure = || -> Result<crate::native::winui::Size> {
            self.root.Measure(crate::native::winui::Size {
                Width: f32::INFINITY,
                Height: f32::INFINITY,
            })?;
            self.root.DesiredSize()
        };
        if let Some(links) = &self.links {
            measure()?;
            links.shrink(0.0)?;
        }
        let mut size = measure()?;
        // The entries stay where they are, and the list gets what is left.
        let room = f64::from(bottom - self.top.unwrap_or(top)) / scale - 2.0;
        let over = f64::from(size.Height) - room;
        if let Some(links) = self.links.as_ref().filter(|_| over > 0.0) {
            links.shrink(over)?;
            size = measure()?;
        }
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
        let y = match self.top {
            Some(old) => old.min(bottom - height).max(top),
            None if below + height <= bottom => below,
            None => above.max(top),
        };
        self.top = Some(y);
        window.Move(PointInt32 {
            X: (across - width / 2).clamp(left, most) - side,
            Y: y,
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
    let is_quiet = is_quiet();
    if comes_forward && is_quiet {
        window.AppWindow()?.ShowWithActivation(false)?;
    } else if comes_forward {
        present(&window)?;
    }
    failed(show_held(&keys::held_now()));
    // The focus comes with the keyboard, and shows what Return chooses.
    let focus = focus.filter(|_| !is_quiet);
    if let Some(control) = focus {
        failed(control.Focus(FocusState::Keyboard).map(drop));
    }
    failed(mark_home());
    Ok(true)
}

/// The control that gets the focus, and whether the window comes to the front.
type Drawn = Option<(Option<Control>, bool)>;

fn draw(panel: &mut Panel, frame: Frame) -> Result<Drawn> {
    let Content::Picker(picker) = &frame.content else {
        return Ok(None);
    };
    let old = panel.frame.take();
    let key = |spot| match &old.as_ref()?.content {
        Content::Picker(old) => old.key_at(spot).cloned(),
        _ => None,
    };
    let had_focus = panel.focused().and_then(key);
    let had_home = key(Spot::Entry(panel.home));
    if old.is_none() {
        // The browser of the question before comes to the front about now.
        let just = |at: Instant| at.elapsed() < Duration::from_secs(1);
        let follows = panel.closed.is_some_and(just) && picker.quiet.is_none();
        panel.keeps = follows.then(|| (Instant::now() + STARTS, WINDOWS));
        panel.pointer = win32::pointer();
        panel.area = win32::area_at(panel.pointer);
        panel.top = None;
        // A new list starts at its top.
        panel.links = None;
    }
    let before = old.as_ref().and_then(|old| match &old.content {
        Content::Picker(before) => Some(before),
        _ => None,
    });
    panel.fill(picker, before)?;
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
        spot => panel.control(spot)?,
    };
    let comes_forward = old.is_none_or(|old| old.serial == frame.serial);
    panel.frame = Some(frame);
    panel.place()?;
    Ok(Some((focus, comes_forward)))
}

impl Panel {
    /// The content of the window.
    pub fn root(&self) -> &Grid {
        &self.root
    }

    fn control(&self, spot: Spot) -> Result<Option<Control>> {
        match (spot, &self.links) {
            (Spot::Entry(at), _) => {
                let cell = self.cells.get(at).or(self.cells.first());
                cell.map(Interface::cast).transpose()
            }
            (spot, Some(links)) => links.control(spot),
            (_, None) => Ok(None),
        }
    }
}

fn mark_home() -> Result<()> {
    with(|state| state.picker.as_ref().map(Panel::mark_home)).unwrap_or(Ok(()))
}

/// The user has pressed a check box. The one for all links that stands for
/// some of them turns on.
fn turned(key: &Key) {
    turn(key, None);
}

fn turn(key: &Key, wanted: Option<bool>) {
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let Some(Spot::Check(at)) = picker.find(key) else {
            return None;
        };
        let was = picker.check_at(at)?.on;
        let control = panel.links.as_ref()?.check(key)?.clone();
        Some((control, wanted.unwrap_or(was != Some(true))))
    });
    if let Some((control, on)) = found {
        // WinUI has an order of its own for the three states.
        failed(waiting::set(&control, Some(on)));
        act(SURFACE, Action::Used(key.clone(), Change::Switched(on)));
        failed(mark_home());
    }
}

/// Whether the window is there without the keyboard, and nobody has asked for
/// it.
pub fn is_quiet() -> bool {
    with(|state| state.picker.as_ref()?.quiet().map(drop)).is_some()
}

/// The window that opened without the keyboard has got it.
fn start_focus() -> Result<()> {
    let control = with(|state| {
        let panel = state.picker.as_ref()?;
        panel.frame.as_ref()?;
        let is_there = panel.focused().is_some();
        (!is_there).then(|| panel.control(Spot::Entry(panel.home)))
    });
    if let Some(control) = control.transpose()?.flatten() {
        control.Focus(FocusState::Keyboard)?;
    }
    mark_home()
}

/// Gives the keyboard to a picker that opened without it.
pub fn come() -> Result<()> {
    let window = with(|state| {
        let panel = state.picker.as_ref()?;
        panel.quiet().map(|_| panel.window.clone())
    });
    window.map_or(Ok(()), |window| present(&window))
}

/// Brings the window to the front, for a user who waits for it. So it may take
/// the keyboard.
fn present(window: &Window) -> Result<()> {
    window.Activate()?;
    win32::to_front(handle(window)?);
    Ok(())
}

pub fn hide() {
    tray::told();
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

/// The width of an entry, by the size of its icon.
fn width_of(size: f64) -> f64 {
    (size + 44.0) * text_scale()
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
    let keys = entry.keys();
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
    name(&button, &entry.label)?;
    // A screen reader says the keys after the name.
    let spoken = text(&keys.join(", "));
    AutomationProperties::SetAcceleratorKey(&button.cast::<DependencyObject>()?, &spoken)?;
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
        VirtualKey::Enter => return Some(Meaning::ChooseFocused),
        VirtualKey::Space => return Some(Meaning::UseFocused),
        VirtualKey::Tab if back => return Some(Meaning::Move(Step::Previous)),
        VirtualKey::Tab => return Some(Meaning::Move(Step::Next)),
        VirtualKey::Left => return Some(Meaning::Move(Step::Left)),
        VirtualKey::Right => return Some(Meaning::Move(Step::Right)),
        VirtualKey::Up => return Some(Meaning::Move(Step::Up)),
        VirtualKey::Down => return Some(Meaning::Move(Step::Down)),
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
            KeyName::Delete => key == VirtualKey::Delete,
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
        let focus = panel.focused().unwrap_or(Spot::Entry(panel.home));
        let press = |spot| picker.key_at(spot).cloned().map(Doing::Press);
        Some(match (meaning, focus) {
            (Meaning::Close, _) => Some(Doing::Close),
            (Meaning::Move(step), focus) => {
                let to = picker.step(focus, step, panel.in_row, panel.home);
                Some(Doing::Go(to))
            }
            (Meaning::Choose(at), _) => press(Spot::Entry(at)),
            (Meaning::Button(at), _) => press(Spot::Button(at)),
            (Meaning::Action(at), _) => {
                let action = picker.actions.get(at);
                let action = action.filter(|action| action.button.enabled);
                action.map(|action| Doing::Press(action.button.key.clone()))
            }
            (Meaning::CheckAll, _) => {
                let all = picker.key_at(Spot::Check(0)).cloned();
                all.map(|all| Doing::Turn(all, Some(true)))
            }
            (Meaning::UseFocused, spot @ Spot::Check(_)) => {
                let key = picker.key_at(spot).cloned();
                key.map(|key| Doing::Turn(key, None))
            }
            // The links are checked, and Return opens them.
            (Meaning::ChooseFocused, Spot::Check(_)) => press(Spot::Entry(panel.home)),
            (Meaning::ChooseFocused | Meaning::UseFocused, spot) => press(spot),
        })
    });
    let Some(doing) = used else {
        return Ok(());
    };
    event.SetHandled(true)?;
    match doing {
        Some(Doing::Go(spot)) => return go(spot),
        // A key that is held down chooses once, not in the next question too.
        _ if status.WasKeyDown => {}
        Some(Doing::Close) => act(SURFACE, Action::Dismissed),
        Some(Doing::Press(key)) => act(SURFACE, Action::Used(key, Change::Pressed(held))),
        Some(Doing::Turn(key, on)) => turn(&key, on),
        None => {}
    }
    Ok(())
}

/// What the picker does for a key.
enum Doing {
    Close,
    Go(Spot),
    Press(Key),
    /// `None` turns a check box to its other state.
    Turn(Key, Option<bool>),
}

fn go(spot: Spot) -> Result<()> {
    let control = with(|state| {
        let panel = state.picker.as_mut()?;
        if let Spot::Entry(at) = spot {
            panel.home = at;
        }
        Some(panel.control(spot))
    });
    if let Some(control) = control.transpose()?.flatten() {
        control.Focus(FocusState::Keyboard)?;
    }
    mark_home()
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
    fn the_list_has_keys_of_its_own() {
        let mut picker = samples::waiting();
        let waiting = picker.waiting.as_mut().expect("links wait");
        waiting.buttons[1].shortcut = Some(Shortcut::new(&[Modifier::Control], KeyName::Delete));
        let control = [Modifier::Control];
        let of =
            |key, letters: &[char], held: &[Modifier]| meaning(key, letters, None, held, &picker);
        let all = of(VirtualKey::A, &['a'], &control);
        assert_eq!(all, Some(Meaning::CheckAll));
        let discard = of(VirtualKey::Delete, &[], &control);
        assert_eq!(discard, Some(Meaning::Button(1)));
        assert_eq!(of(VirtualKey::Delete, &[], &[]), None);
    }

    #[test]
    fn tab_and_the_arrows_move() {
        let picker = picker();
        let of = |key, held: &[Modifier]| meaning(key, &[], None, held, &picker);
        assert_eq!(of(VirtualKey::Tab, &[]), Some(Meaning::Move(Step::Next)));
        assert_eq!(
            of(VirtualKey::Tab, &[Modifier::Shift]),
            Some(Meaning::Move(Step::Previous))
        );
        assert_eq!(of(VirtualKey::Down, &[]), Some(Meaning::Move(Step::Down)));
        assert_eq!(of(VirtualKey::Space, &[]), Some(Meaning::UseFocused));
        assert_eq!(of(VirtualKey::Enter, &[]), Some(Meaning::ChooseFocused));
        assert_eq!(of(VirtualKey::Escape, &[]), Some(Meaning::Close));
    }
}
