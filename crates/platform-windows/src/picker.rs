//! The picker: a window without a title bar that has a button for each
//! browser.
//!
//! WinUI has no such control. It is composed of a window with the backdrop of
//! a menu and of the buttons that Windows has in its own bars. The field that
//! finds an entry is the one of Windows. A key that belongs to nothing else
//! goes into it, wherever the focus is.
//!
//! The window opens with the usual choice under the pointer. The second click
//! of a double click on a link chooses nothing.
//!
//! Several links are a list below the entries. While the window is open its
//! upper edge and its middle stay, so that a further link moves no entry away
//! from under the pointer.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use viareto_ui_model::{
    self as model, Action, Change, Content, Event, Frame, Key, KeyName, Layout, Modifier, Opening,
    Picker, PickerAction, PickerEntry, Point, Shortcut, Signal, Spot, Step, Surface, Tone,
};
use windows_core::{IInspectable, Interface, Result};
use windows_time::TimeSpan;

use crate::choices::Choices;
use crate::field;
use crate::link::{self, LinkLine};
use crate::list::glass;
use crate::native::win32::{self, Area};
use crate::native::winui::*;
use crate::native::{share, tray};
use crate::shell::{act, change, on_main, report, with};
use crate::ui::{
    Look, arrange, bare_handler, describe, failed, handler, has_focus, keep, key_of, label, mark,
    name, set_look, set_visible_text, show as set_visible, text, text_scale, tooltip, xaml,
};
use crate::waiting::{self, Links, check_box};
use crate::{keys, search};

const SURFACE: Surface = Surface::Picker;
const MARGIN: f64 = 12.0;
/// The space between the parts of the window.
const GAP: f64 = 8.0;
/// The line around the window, in pixels.
const LINE: i32 = 1;
/// The side of a button for the link.
const ACTION: f64 = 32.0;
/// The least width of what is in the window. A link needs it.
const NARROWEST: f64 = 340.0;
/// The width of the list of the links.
const LIST: f64 = 500.0;

/// A click beside the controls brings the window to the front, and only then
/// takes the focus from what has it. That is over by now.
const CLICK: TimeSpan = TimeSpan::from_millis(100);
/// How often the window looks whether a double click is over.
const LOOK: TimeSpan = TimeSpan::from_millis(30);

pub struct Panel {
    pub window: Window,
    pub frame: Option<Frame>,
    root: Grid,
    /// Everything in the window. What the user can be in stays the same
    /// control while the question changes.
    parts: StackPanel,
    search: SearchField,
    choices: Choices,
    line_above: Border,
    /// The link, when it is more than a text or the line says something else.
    link: LinkLine,
    /// The code of the link, once it was open.
    code: Option<FlyoutBase>,
    always: Always,
    links: Option<Links>,
    /// The entry that Return chooses.
    home: usize,
    /// Return was pressed before the entries for the text came.
    waits: Option<Vec<Modifier>>,
    /// The line below the entries.
    line: TextBlock,
    /// Where the pointer was when the picker opened, where it was last, and
    /// whether the user has moved it since then.
    opening: Option<Opening>,
    pointer: Option<(i32, i32)>,
    has_moved: bool,
    /// Where the window is while it is open.
    place: Option<model::Area>,
    area: Area,
    /// When the last question went away.
    closed: Option<Instant>,
    /// Until when the picker takes the keyboard back, and how many times.
    keeps: Option<(Instant, u8)>,
    has_keyboard: bool,
    /// Gives the focus back after a click, see [`CLICK`].
    after_click: DispatcherQueueTimer,
    /// Lets clicks through when a double click is over.
    lets_click: DispatcherQueueTimer,
}

/// The field that finds an entry.
struct SearchField {
    field: AutoSuggestBox,
    /// What the application knows of the text.
    known: Rc<RefCell<String>>,
    /// The field inside tells every letter at once.
    inner: RefCell<Option<TextBox>>,
}

impl SearchField {
    fn new() -> Result<SearchField> {
        let field = AutoSuggestBox::new()?;
        field.SetQueryIcon(&glass()?)?;
        field.SetVisibility(Visibility::Collapsed)?;
        let known: Rc<RefCell<String>> = Rc::default();
        let there = known.clone();
        keep(field.TextChanged(handler(
            move |field: &AutoSuggestBox, _: &AutoSuggestBoxTextChangedEventArgs| {
                tell(field, &there, field.Text()?.to_string_lossy());
                Ok(())
            },
        )))?;
        Ok(SearchField {
            field,
            known,
            inner: RefCell::new(None),
        })
    }

    /// The field inside is there once the control has been measured.
    fn inner(&self) -> Option<TextBox> {
        if let Some(inner) = &*self.inner.borrow() {
            return Some(inner.clone());
        }
        let inner = search::inner(&self.field.cast().ok()?)?;
        let (field, there) = (self.field.clone(), self.known.clone());
        keep(inner.TextChanged(handler(
            move |inner: &IInspectable, _: &TextChangedEventArgs| {
                let inner: TextBox = inner.cast()?;
                tell(&field, &there, inner.Text()?.to_string_lossy());
                Ok(())
            },
        )))
        .ok()?;
        self.inner.replace(Some(inner.clone()));
        Some(inner)
    }

    fn typed(&self) -> String {
        let text = match self.inner() {
            Some(inner) => inner.Text(),
            None => self.field.Text(),
        };
        text.map(|text| text.to_string_lossy()).unwrap_or_default()
    }

    /// Changes the text without a word to the application.
    fn set(&self, wanted: &str) -> Result<()> {
        self.known.replace(wanted.to_owned());
        if self.typed() != wanted {
            self.field.SetText(&text(wanted))?;
            if let Some(inner) = self.inner() {
                inner.SetText(&text(wanted))?;
            }
        }
        Ok(())
    }

    /// The field of a list is always there. The one of a row comes with the
    /// first letter and goes when it is empty and the user has left it.
    fn is_shown(&self, picker: &Picker) -> bool {
        let filter = picker.filter.as_ref();
        filter.is_some_and(|filter| {
            filter.stays || has_focus(&self.field) || !self.typed().is_empty()
        })
    }
}

fn tell(field: &AutoSuggestBox, known: &RefCell<String>, now: String) {
    if known.replace(now.clone()) != now
        && let Some(key) = key_of(field)
    {
        change(SURFACE, &key, Change::Typed(now));
    }
}

/// The check box that makes a rule of the choice.
struct Always {
    check: CheckBox,
    title: TextBlock,
    detail: TextBlock,
}

impl Always {
    fn new() -> Result<Always> {
        let one_line = |look, tone| -> Result<TextBlock> {
            let block = label("", look, tone)?;
            block.SetTextWrapping(TextWrapping::NoWrap)?;
            block.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
            Ok(block)
        };
        let title = one_line(Look::Body, Tone::Plain)?;
        let detail = one_line(Look::Caption, Tone::Secondary)?;
        let words = StackPanel::new()?;
        words.Children()?.Append(&title)?;
        words.Children()?.Append(&detail)?;
        let check = check_box(&words, turned)?;
        Ok(Always {
            check,
            title,
            detail,
        })
    }

    fn show(&self, picker: &Picker) -> Result<()> {
        set_visible(&self.check, picker.always.is_some())?;
        let Some(always) = &picker.always else {
            return Ok(());
        };
        mark(&self.check, &always.check.key)?;
        name(&self.check, &always.check.label)?;
        self.title.SetText(&text(&always.check.label))?;
        set_visible_text(&self.detail, always.detail.as_deref())?;
        describe(&self.check, always.detail.as_deref().unwrap_or_default())?;
        self.check.SetHorizontalAlignment(match picker.layout {
            Layout::Row => HorizontalAlignment::Center,
            Layout::List => HorizontalAlignment::Left,
        })?;
        waiting::set(&self.check, always.check.on)
    }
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
        parts.SetSpacing(GAP)?;
        parts.SetMargin(Thickness {
            Left: MARGIN,
            Top: MARGIN,
            Right: MARGIN,
            Bottom: MARGIN,
        })?;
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
                    failed(mark_home());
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
        let lets_click = window.DispatcherQueue()?.CreateTimer()?;
        lets_click.SetInterval(LOOK)?;
        keep(lets_click.Tick(bare_handler(let_click)))?;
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
        let line_above: Border = xaml(
            "<Border Height='1' Background='{ThemeResource DividerStrokeColorDefaultBrush}'/>",
        )?;
        Ok(Panel {
            window,
            frame: None,
            root,
            parts,
            search: SearchField::new()?,
            choices: Choices::new()?,
            line_above,
            link: LinkLine::new(SURFACE)?,
            code: None,
            always: Always::new()?,
            links: None,
            home: 0,
            waits: None,
            line: TextBlock::new()?,
            opening: None,
            pointer: None,
            has_moved: false,
            place: None,
            area: Area::default(),
            closed: None,
            keeps: None,
            has_keyboard: false,
            after_click,
            lets_click,
        })
    }

    #[cfg(feature = "probe")]
    pub fn marked(&self) -> Option<Key> {
        self.choices.marked()
    }

    #[cfg(feature = "probe")]
    pub fn code(&self) -> Option<&FlyoutBase> {
        self.code.as_ref()
    }

    /// The question in it.
    fn picker(&self) -> Option<&Picker> {
        match &self.frame.as_ref()?.content {
            Content::Picker(picker) => Some(picker),
            _ => None,
        }
    }

    /// What the window says while it has no keyboard and nobody has asked for
    /// it.
    fn quiet(&self) -> Option<&str> {
        let quiet = self.picker()?.quiet.as_deref();
        quiet.filter(|_| !self.has_keyboard)
    }

    fn focused(&self) -> Option<Spot> {
        if has_focus(&self.search.field) {
            return Some(Spot::Filter);
        }
        if self.link.is_edited() {
            return Some(Spot::Link);
        }
        if has_focus(&self.always.check) {
            return Some(Spot::Always);
        }
        let entry = self.choices.focused().map(Spot::Entry);
        entry.or_else(|| self.links.as_ref()?.focused())
    }

    /// Return chooses an entry also while the focus is in a field, a check box
    /// or the list. So that entry is marked. Returns whether the search field
    /// came or went.
    fn mark_home(&self) -> Result<bool> {
        let Some(picker) = self.picker() else {
            return Ok(false);
        };
        let before = self.search.field.Visibility()?;
        set_visible(&self.search.field, self.search.is_shown(picker))?;
        let has_changed = self.search.field.Visibility()? != before;
        let focus = self.focused();
        let is_marked =
            self.quiet().is_none() && focus.is_none_or(|focus| picker.is_for_return(focus));
        self.choices.mark(is_marked.then_some(self.home))?;
        if is_marked {
            self.choices.show(self.home)?;
        }
        Ok(has_changed)
    }

    /// The entry for a Return that came before the entries for the text.
    fn chosen_late(&mut self, picker: &Picker) -> Option<(Key, Vec<Modifier>)> {
        let is_ready = picker.has_found(&self.search.typed());
        let held = self.waits.take_if(|_| is_ready)?;
        let key = picker.key_at(Spot::Entry(self.home))?;
        Some((key.clone(), held))
    }

    /// Puts new content into the window. `before` is what it shows now.
    fn fill(&mut self, picker: &Picker, before: Option<&Picker>) -> Result<()> {
        let space = f64::from(self.area.right - self.area.left) / self.area.scale * 0.9;
        let space = space - 2.0 * MARGIN;
        let within = |width: f64| (width * text_scale()).min(space);
        if let Some(filter) = &picker.filter {
            let field = &self.search.field;
            mark(field, &filter.key)?;
            name(field, &filter.label)?;
            field.SetPlaceholderText(&text(&filter.label))?;
            // The user may have typed on since then.
            if before.is_none() {
                self.search.set(&filter.text)?;
            }
        }
        set_visible(&self.search.field, self.search.is_shown(picker))?;
        self.choices.fill(picker, before, space, pointed)?;
        self.choices.enable(!picker.is_blocked())?;
        self.link.fill(picker, before, within(NARROWEST))?;
        self.always.show(picker)?;
        let foot = self.foot(picker)?;
        self.parts.SetMinWidth(within(NARROWEST))?;
        let mut parts: Vec<UIElement> = vec![
            self.search.field.cast()?,
            self.choices.view.cast()?,
            self.line_above.cast()?,
            self.link.view.cast()?,
            foot.cast()?,
            self.always.check.cast()?,
        ];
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
        arrange(&self.parts.Children()?, &parts)?;
        // The screen reader says the title when the window gets the focus.
        self.window.SetTitle(&text(&picker.label))
    }

    /// The line below the entries, with the buttons for the link.
    fn foot(&mut self, picker: &Picker) -> Result<Grid> {
        // The line is in the middle.
        let before = picker.actions.iter().filter(|action| action.before);
        let before = before.count();
        let side = ACTION * before.max(picker.actions.len() - before) as f64;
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
        for words in picker.lines().chain(picker.link_text()) {
            let room = block(words)?;
            room.SetOpacity(0.0)?;
            let view = AccessibilityView::Raw;
            AutomationProperties::SetAccessibilityView(&room.cast::<DependencyObject>()?, view)?;
            foot.Children()?.Append(&room)?;
        }
        self.line = block("")?;
        foot.Children()?.Append(&self.line)?;
        for (is_before, place, column) in [
            (true, HorizontalAlignment::Left, 0),
            (false, HorizontalAlignment::Right, 2),
        ] {
            let side = field::line(0.0)?;
            side.SetHorizontalAlignment(place)?;
            Grid::SetColumn(&side, column)?;
            for description in &picker.actions {
                if description.before == is_before {
                    side.Children()?.Append(&action(description)?)?;
                }
            }
            foot.Children()?.Append(&side)?;
        }
        Ok(foot)
    }

    /// The middle of the icon that Return opens, in a window of this width.
    fn middle(&self, width: f64) -> Result<Option<Point>> {
        let above = match self.search.field.Visibility()? {
            Visibility::Visible => f64::from(self.search.field.DesiredSize()?.Height) + GAP,
            _ => 0.0,
        };
        let middle = self.choices.middle(self.home, width - 2.0 * MARGIN)?;
        Ok(middle.map(|(x, y)| (x + MARGIN, y + MARGIN + above)))
    }

    /// Gives the window the size of its content and a place at the pointer.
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
        if self.place.is_none() {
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
        self.choices.note_size()?;
        // The entries stay where they are and keep their room as long as they
        // can. The list of the links gets what is left.
        let edge = self.place.map_or(f64::from(top), |place| place.top);
        let room = (f64::from(bottom) - edge) / scale - 2.0;
        let over = |size: crate::native::winui::Size| {
            Some(f64::from(size.Height) - room).filter(|over| *over > 0.0)
        };
        if let (Some(links), Some(by)) = (&self.links, over(size)) {
            links.shrink(by)?;
            size = measure()?;
        }
        if let Some(by) = over(size) {
            self.choices.shrink(by)?;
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
        let whole = (
            f64::from(inner.Width + 2 * LINE),
            f64::from(inner.Height + 2 * LINE),
        );
        let is_quiet = self.quiet().is_some();
        let middle = self.middle(f64::from(size.Width))?.filter(|_| !is_quiet);
        let line = f64::from(LINE);
        let under = middle.map(|(x, y)| (x * scale + line, y * scale + line));
        let Some(opening) = &mut self.opening else {
            return Ok(());
        };
        opening.area = model::Area {
            left: f64::from(left),
            top: f64::from(top),
            width: f64::from(right - left),
            height: f64::from(bottom - top),
        };
        let (x, y) = opening.corner(whole, under, self.place);
        let (x, y) = (x.round(), y.round());
        self.place = Some(model::Area {
            left: x,
            top: y,
            width: whole.0,
            height: whole.1,
        });
        window.Move(PointInt32 {
            X: x as i32 - side,
            Y: y as i32,
        })
    }
}

/// A click that comes now can still be the second one of a double click on the
/// link. The window lets clicks through when that is over.
fn let_click() -> Result<()> {
    let ready = with(|state| {
        let panel = state.picker.as_ref()?;
        let is_waiting = panel.frame.is_some() && is_second_click(panel);
        if is_waiting {
            return None;
        }
        // Windows reports the pointer again only when it moves on.
        let (x, y) = point(win32::pointer());
        let (line, scale) = (f64::from(LINE), panel.area.scale);
        let below = panel.place.and_then(|place| {
            let inside = (
                (x - place.left - line) / scale,
                (y - place.top - line) / scale,
            );
            panel.choices.at(inside, &panel.root)
        });
        Some((panel.root.clone(), panel.lets_click.clone(), below))
    });
    if let Some((root, timer, below)) = ready {
        root.SetIsHitTestVisible(true)?;
        timer.Stop()?;
        if let Some(key) = below {
            pointed(&key);
        }
    }
    Ok(())
}

fn is_second_click(panel: &Panel) -> bool {
    let (time, distance) = win32::double_click();
    let at = point(win32::pointer());
    panel
        .opening
        .is_some_and(|opening| opening.is_second_click(at, time, distance))
}

fn point((x, y): (i32, i32)) -> Point {
    (f64::from(x), f64::from(y))
}

/// The pointer is over this entry. As in a menu, it becomes the one that
/// Return opens, but only when the user has moved the pointer there. Windows
/// also reports the pointer when something moves below it.
fn pointed(key: &Key) {
    let now = win32::pointer();
    let entry = with(|state| {
        let panel = state.picker.as_mut()?;
        let Some(Spot::Entry(at)) = panel.picker()?.find(key) else {
            return None;
        };
        panel.has_moved |= !panel.opening?.is_at_rest(point(now));
        let is_same = panel.pointer.replace(now) == Some(now);
        if is_same || !panel.has_moved || panel.quiet().is_some() || panel.home == at {
            return None;
        }
        panel.home = at;
        // A field and a check box keep the keyboard.
        let has_focus = matches!(panel.focused(), Some(Spot::Entry(_)) | None);
        Some(panel.choices.button(at).cloned().filter(|_| has_focus))
    });
    if let Some(button) = entry {
        if let Some(button) = button {
            failed(button.Focus(FocusState::Programmatic).map(drop));
        }
        failed(mark_home());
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
    let is_new = panel.frame.is_none();
    let result = draw(&mut panel, frame);
    let window = panel.window.clone();
    with(|state| state.picker = Some(panel));
    let Some((focus, comes_forward, chosen)) = result? else {
        return Ok(false);
    };
    let is_quiet = is_quiet();
    if comes_forward && is_quiet {
        window.AppWindow()?.ShowWithActivation(false)?;
    } else if comes_forward {
        present(&window)?;
    }
    if is_new {
        with(|state| {
            let opening = state.picker.as_mut().and_then(|it| it.opening.as_mut());
            if let Some(opening) = opening {
                opening.show(Instant::now());
            }
        });
    }
    failed(show_held(&keys::held_now()));
    // The focus comes with the keyboard, and shows what Return chooses.
    let focus = focus.filter(|_| !is_quiet);
    if let Some(control) = focus {
        failed(focus_on(&control));
    }
    failed(mark_home());
    if let Some((key, held)) = chosen {
        act(SURFACE, Action::Used(key, Change::Pressed(held)));
    }
    Ok(true)
}

/// The control that gets the focus, whether the window comes to the front, and
/// the entry for a Return that came before.
type Drawn = Option<(Option<Control>, bool, Option<(Key, Vec<Modifier>)>)>;

fn draw(panel: &mut Panel, frame: Frame) -> Result<Drawn> {
    let Content::Picker(picker) = &frame.content else {
        return Ok(None);
    };
    let old = panel.frame.take();
    let had_focus = panel.focused();
    if old.is_none() {
        // The browser of the question before comes to the front about now.
        let just = |at: Instant| at.elapsed() < Duration::from_secs(1);
        let follows = panel.closed.is_some_and(just) && picker.quiet.is_none();
        panel.keeps = follows.then(|| (Instant::now() + STARTS, WINDOWS));
        let pointer = win32::pointer();
        panel.area = win32::area_at(pointer);
        let area = model::Area::default();
        panel.opening = Some(Opening::new(point(pointer), area, panel.area.scale));
        panel.pointer = None;
        panel.has_moved = false;
        panel.place = None;
        panel.waits = None;
        // A new list starts at its top.
        panel.links = None;
        // The one of the question before is not the first of this one.
        panel.root.SetIsHitTestVisible(false)?;
        panel.lets_click.Start()?;
    }
    let before = old.as_ref().and_then(|old| match &old.content {
        Content::Picker(before) => Some(before),
        _ => None,
    });
    panel.fill(picker, before)?;
    let start = picker.start();
    let (spot, home) = before.map_or((Spot::Entry(start), start), |old| {
        picker.after(old, had_focus, panel.home)
    });
    panel.home = home;
    let chosen = panel.chosen_late(picker);
    // What is still in the list has the keyboard still.
    let focus = match spot {
        spot if panel.focused() == Some(spot) => None,
        spot => panel.control(spot)?,
    };
    let comes_forward = old.is_none_or(|old| old.serial == frame.serial);
    panel.frame = Some(frame);
    panel.place()?;
    Ok(Some((focus, comes_forward, chosen)))
}

impl Panel {
    /// The content of the window.
    pub fn root(&self) -> &Grid {
        &self.root
    }

    fn control(&self, spot: Spot) -> Result<Option<Control>> {
        match (spot, &self.links) {
            (Spot::Entry(at), _) => {
                let button = self.choices.button(at).or(self.choices.button(0));
                button.map(Interface::cast).transpose()
            }
            (Spot::Filter, _) => Ok(Some(self.search.field.cast()?)),
            (Spot::Link, _) => Ok(Some(self.link.field.cast()?)),
            (Spot::Always, _) => Ok(Some(self.always.check.cast()?)),
            (spot, Some(links)) => links.control(spot),
            (_, None) => Ok(None),
        }
    }
}

fn mark_home() -> Result<()> {
    let has_changed = with(|state| state.picker.as_ref().map(Panel::mark_home));
    if has_changed.transpose()? == Some(true) {
        refit()?;
    }
    Ok(())
}

/// Gives the open window the size of its content. Windows tells about it at
/// once, so the panel is not in the state then.
fn refit() -> Result<()> {
    let panel = with(|state| state.picker.take_if(|panel| panel.frame.is_some()));
    let Some(mut panel) = panel else {
        return Ok(());
    };
    let result = panel.place();
    with(|state| state.picker = Some(panel));
    result
}

/// The user has pressed a check box. The one for all links that stands for
/// some of them turns on.
fn turned(key: &Key) {
    turn(key, None);
}

fn turn(key: &Key, wanted: Option<bool>) {
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        let picker = panel.picker()?;
        let (was, control) = match picker.find(key)? {
            Spot::Always => {
                let always = picker.always.as_ref()?;
                (always.check.on, panel.always.check.clone())
            }
            Spot::Check(at) => {
                let control = panel.links.as_ref()?.check(key)?.clone();
                (picker.check_at(at)?.on, control)
            }
            _ => return None,
        };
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
    close_code();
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
    if let Some(code) = description.code.clone() {
        keep(button.Click(handler(
            move |button: &IInspectable, _: &RoutedEventArgs| {
                let shown = link::show_code(&code, &button.cast()?)?;
                with(|state| {
                    if let Some(panel) = &mut state.picker {
                        panel.code = Some(shown);
                    }
                });
                Ok(())
            },
        )))?;
    }
    Ok(button)
}

/// Takes the code off the screen.
fn close_code() {
    if let Some(code) = with(|state| state.picker.as_mut()?.code.take()) {
        failed(code.Hide());
    }
}

/// Gives the keyboard to a control. A field for the link has its cursor behind
/// the text, because a letter would take the place of a selected one.
fn focus_on(control: &Control) -> Result<()> {
    match control.cast::<TextBox>() {
        Ok(field) => LinkLine::enter(&field),
        Err(_) => control.Focus(FocusState::Keyboard).map(drop),
    }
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

/// Says what the held keys do.
fn show_held(held: &[Modifier]) -> Result<()> {
    let shown = with(|state| {
        let panel = state.picker.as_ref()?;
        let picker = panel.picker()?;
        let (tone, words) = picker.line(held, panel.quiet().is_some());
        let is_link = picker.link_text() == Some(words);
        let whole = picker.link.clone().filter(|_| is_link);
        Some((panel.line.clone(), tone, words.to_owned(), whole))
    });
    let Some((line, tone, words, link)) = shown else {
        return Ok(());
    };
    line.SetText(&text(&words))?;
    if let Some(link) = link {
        tooltip(&line, &link)?;
    }
    set_look(&line, Look::Caption, tone)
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
    key: VirtualKey,
    /// What the key types, in the layout of the user and in the Latin one.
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
    let back = held.contains(&Modifier::Shift);
    match key {
        VirtualKey::Escape if focus == Spot::Link => return Some(Meaning::GiveUp),
        // The text is a link there, and the arrows go through it.
        VirtualKey::Left | VirtualKey::Right if focus == Spot::Link => return None,
        VirtualKey::Escape if !text.is_empty() => return Some(Meaning::Clear),
        VirtualKey::Escape => return Some(Meaning::Close),
        VirtualKey::Enter => return Some(Meaning::ChooseFocused),
        VirtualKey::Space if in_field => return None,
        VirtualKey::Space => return Some(Meaning::UseFocused),
        VirtualKey::Tab if back => return Some(Meaning::Move(Step::Previous)),
        VirtualKey::Tab => return Some(Meaning::Move(Step::Next)),
        // These go through the text. Entries side by side need them more.
        VirtualKey::Left | VirtualKey::Right
            if in_field && (picker.layout == Layout::List || !held.is_empty()) =>
        {
            return None;
        }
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
    let control = |key| Shortcut::new(&[Modifier::Control], KeyName::Character(key));
    let action = picker
        .actions
        .iter()
        .position(|action| action.button.shortcut.as_ref().is_some_and(is_pressed));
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

/// An input method takes the key.
const PROCESSED: VirtualKey = VirtualKey(229);

/// Whether a key that has no other meaning goes into the field: one that types
/// something, and the one that deletes.
fn is_text(key: VirtualKey, letters: &[char], held: &[Modifier], text: &str) -> bool {
    let is_plain = held.iter().all(|modifier| *modifier == Modifier::Shift);
    let types = |letter: &char| !letter.is_control();
    is_plain
        && match key {
            VirtualKey::Back => !text.is_empty(),
            PROCESSED => true,
            _ => letters.first().is_some_and(types),
        }
}

/// Puts the keyboard into the field, after its text.
fn enter() -> Result<()> {
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        panel.frame.as_ref()?;
        Some(panel.search.field.clone())
    });
    let Some(field) = found else {
        return Ok(());
    };
    if field.Visibility()? != Visibility::Visible {
        set_visible(&field, true)?;
        // It takes the keyboard only when it has a place.
        refit()?;
        field.UpdateLayout()?;
    }
    field.Focus(FocusState::Keyboard)?;
    let inner = with(|state| state.picker.as_ref()?.search.inner());
    if let Some(inner) = inner {
        let end = i32::try_from(inner.Text()?.len()).unwrap_or_default();
        inner.SetSelectionStart(end)?;
    }
    mark_home()
}

fn same(held: &[Modifier], wanted: &[Modifier]) -> bool {
    held.len() == wanted.len() && wanted.iter().all(|modifier| held.contains(modifier))
}

/// A key was pressed.
fn typed(event: &KeyRoutedEventArgs) -> Result<()> {
    let mut held = keys::held();
    show_held(&held)?;
    let key = event.Key()?;
    let status = event.KeyStatus()?;
    let letters = keys::letters(key, status.ScanCode);
    let mut is_for_field = false;
    let used = with(|state| {
        let panel = state.picker.as_ref()?;
        let picker = panel.picker()?;
        let focus = panel.focused().unwrap_or(Spot::Entry(panel.home));
        let text = panel.search.typed();
        let pressed = Pressed {
            key,
            letters: &letters,
            place: keys::place(status.ScanCode).filter(|_| !status.IsExtendedKey),
            held: &held,
            focus,
            text: &text,
        };
        let Some(meaning) = meaning(&pressed, picker) else {
            let in_field = matches!(focus, Spot::Filter | Spot::Link);
            let is_elsewhere = !in_field && picker.filter.is_some();
            is_for_field = is_elsewhere && is_text(key, &letters, &held, &text);
            return None;
        };
        let press = |spot| picker.key_at(spot).cloned().map(Doing::Press);
        let doing = match (meaning, focus) {
            (Meaning::Close, _) => Some(Doing::Close),
            (Meaning::Clear, _) => Some(Doing::Clear),
            (Meaning::GiveUp, _) => {
                let edit = picker.edit.as_ref();
                edit.map(|edit| Doing::Press(edit.cancel.clone()))
            }
            (Meaning::Find, _) => Some(Doing::Enter),
            (Meaning::Move(step), focus) => {
                let in_row = panel.choices.in_row();
                Some(Doing::Go(picker.step(focus, step, in_row, panel.home)))
            }
            (Meaning::Choose(at), _) => press(Spot::Entry(at)),
            (Meaning::Button(at), _) => press(Spot::Button(at)),
            (Meaning::Action(at), _) => {
                let action = picker.actions.get(at);
                let action = action.filter(|action| action.button.enabled);
                action.map(|action| match action.code {
                    Some(_) => Doing::Show(action.button.key.clone()),
                    None => Doing::Press(action.button.key.clone()),
                })
            }
            (Meaning::CheckAll, _) => {
                let all = picker.key_at(Spot::Check(0)).cloned();
                all.map(|all| Doing::Turn(all, Some(true)))
            }
            (Meaning::UseFocused, spot @ (Spot::Check(_) | Spot::Always)) => {
                let key = picker.key_at(spot).cloned();
                key.map(|key| Doing::Turn(key, None))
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
        Some((doing, focus == Spot::Filter && types_digit))
    });
    let Some((doing, is_for_digit)) = used else {
        // The field gets the key that the user has pressed for it.
        return if is_for_field { enter() } else { Ok(()) };
    };
    event.SetHandled(true)?;
    if is_for_digit {
        held.retain(|modifier| *modifier != Modifier::Shift);
    }
    match doing {
        Some(Doing::Go(spot)) => return go(spot),
        Some(Doing::Enter) => return enter(),
        // A key that is held down chooses once, not in the next question too.
        _ if status.WasKeyDown => {}
        Some(Doing::Close) => act(SURFACE, Action::Dismissed),
        Some(Doing::Clear) => return clear(),
        Some(Doing::Wait) => {
            with(|state| {
                if let Some(panel) = &mut state.picker {
                    panel.waits = Some(held);
                }
            });
        }
        Some(Doing::Press(key)) => act(SURFACE, Action::Used(key, Change::Pressed(held))),
        Some(Doing::Show(key)) => return show_code_of(&key),
        Some(Doing::Turn(key, on)) => turn(&key, on),
        None => {}
    }
    Ok(())
}

/// Takes the text out of the field and goes back to the entry.
fn clear() -> Result<()> {
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        let key = panel.picker()?.filter.as_ref()?.key.clone();
        Some((key, panel.home, panel.search.set("")))
    });
    let Some((key, home, result)) = found else {
        return Ok(());
    };
    result?;
    change(SURFACE, &key, Change::Typed(String::new()));
    go(Spot::Entry(home))
}

/// The keys of a button that shows a code.
fn show_code_of(key: &Key) -> Result<()> {
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        let mut actions = panel.picker()?.actions.iter();
        let code = actions
            .find(|action| action.button.key == *key)?
            .code
            .clone()?;
        Some((code, panel.line.clone()))
    });
    if let Some((code, line)) = found {
        act(
            SURFACE,
            Action::Used(key.clone(), Change::Pressed(Vec::new())),
        );
        let shown = link::show_code(&code, &line.cast()?)?;
        with(|state| {
            if let Some(panel) = &mut state.picker {
                panel.code = Some(shown);
            }
        });
    }
    Ok(())
}

/// What the picker does for a key.
enum Doing {
    Close,
    /// Empties the field and goes back to the entry.
    Clear,
    Enter,
    /// Chooses once the entries for the text are there.
    Wait,
    Go(Spot),
    Press(Key),
    /// Shows the code of the button with this key.
    Show(Key),
    /// `None` turns a check box to its other state.
    Turn(Key, Option<bool>),
}

fn go(spot: Spot) -> Result<()> {
    if spot == Spot::Filter {
        return enter();
    }
    let control = with(|state| {
        let panel = state.picker.as_mut()?;
        if let Spot::Entry(at) = spot {
            panel.home = at;
        }
        Some(panel.control(spot))
    });
    if let Some(control) = control.transpose()?.flatten() {
        focus_on(&control)?;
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

    /// What a key means while the focus is on the first entry.
    fn of(
        picker: &Picker,
        key: VirtualKey,
        letters: &[char],
        place: Option<&str>,
        held: &[Modifier],
    ) -> Option<Meaning> {
        let pressed = Pressed {
            key,
            letters,
            place,
            held,
            focus: Spot::Entry(0),
            text: "",
        };
        meaning(&pressed, picker)
    }

    #[test]
    fn in_the_field_only_the_digits_choose() {
        let picker = picker();
        let of = |key, letters: &[char], place, held: &[Modifier], text| {
            let pressed = Pressed {
                key,
                letters,
                place,
                held,
                focus: Spot::Filter,
                text,
            };
            meaning(&pressed, &picker)
        };
        let (f, none) = (Some("KeyF"), &[][..]);
        assert_eq!(of(VirtualKey::F, &['f'], f, none, ""), None);
        let digit = Some("Digit2");
        let second = Some(Meaning::Choose(1));
        assert_eq!(of(VirtualKey::Number2, &['2'], digit, none, "wo"), second);
        // On a Czech keyboard this key types a letter for the text.
        assert_eq!(of(VirtualKey::Number2, &['ě'], digit, none, "wo"), None);
        assert_eq!(of(VirtualKey::Space, &[' '], None, none, "wo"), None);
        let step = |step| Some(Meaning::Move(step));
        assert_eq!(
            of(VirtualKey::Down, &[], None, none, "wo"),
            step(Step::Down)
        );
        assert_eq!(
            of(VirtualKey::Left, &[], None, none, "wo"),
            step(Step::Left)
        );
        let shift = &[Modifier::Shift][..];
        assert_eq!(of(VirtualKey::Left, &[], None, shift, "wo"), None);
        assert_eq!(
            of(VirtualKey::Escape, &[], None, none, "wo"),
            Some(Meaning::Clear)
        );
        assert_eq!(
            of(VirtualKey::Escape, &[], None, none, ""),
            Some(Meaning::Close)
        );
    }

    #[test]
    fn what_types_something_goes_into_the_field() {
        let (none, shift) = (&[][..], &[Modifier::Shift][..]);
        assert!(is_text(VirtualKey::W, &['w'], none, ""));
        assert!(is_text(VirtualKey::W, &['w'], shift, ""));
        assert!(is_text(PROCESSED, &[], none, ""));
        assert!(!is_text(VirtualKey::W, &['w'], &[Modifier::Control], ""));
        assert!(!is_text(VirtualKey::F5, &[], none, ""));
        assert!(!is_text(VirtualKey::Back, &['\u{8}'], none, ""));
        assert!(is_text(VirtualKey::Back, &['\u{8}'], none, "w"));
    }

    #[test]
    fn keys_choose_by_what_they_type_and_by_their_place() {
        let picker = picker();
        let of = |key, letters: &[char], place| of(&picker, key, letters, place, &[]);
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
        let of = |held: &[Modifier]| of(&picker, VirtualKey::C, &['c'], Some("KeyC"), held);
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
        let of = |key, letters: &[char], held: &[Modifier]| of(&picker, key, letters, None, held);
        let all = of(VirtualKey::A, &['a'], &control);
        assert_eq!(all, Some(Meaning::CheckAll));
        let discard = of(VirtualKey::Delete, &[], &control);
        assert_eq!(discard, Some(Meaning::Button(1)));
        assert_eq!(of(VirtualKey::Delete, &[], &[]), None);
    }

    #[test]
    fn tab_and_the_arrows_move() {
        let picker = picker();
        let of = |key, held: &[Modifier]| of(&picker, key, &[], None, held);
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
