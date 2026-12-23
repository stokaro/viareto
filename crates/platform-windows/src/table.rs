//! A list to read, with columns: the history and the log. The tools and the
//! notes are above the list.
//!
//! WinUI has no table. This one is composed of a `ListView`, a line with the
//! names of the columns and a `Thumb` at the end of each of them.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use viareto_ui_model::{
    Cell as Content, Change, Column, Entry, Group, Key, Modifier, Record, Room, Row, Surface,
    Table, Tone,
};
use windows_core::{IInspectable, Interface, Result};

use crate::field::{self, CARD, Field, Late};
use crate::list::{Small, selected};
use crate::native::winui::*;
use crate::shell::{change, with};
use crate::ui::{Look, handler, has_focus, keep, key_of, label, mark, name, show, text, xaml};
use crate::{images, keys, menu};

/// The size of a new window.
pub const SIZE: (f64, f64) = (860.0, 480.0);
const ICON: f64 = 16.0;
/// The room between two columns, and between an icon and its text.
const SPACE: f64 = 12.0;
/// No column gets narrower than this.
const LEAST: f64 = 48.0;
/// What a line leaves free at its sides.
const EDGE: f64 = 12.0;
/// So close to an end of the list the user is at it.
const NEAR: f64 = 4.0;

/// How wide a column is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Width {
    value: f64,
    /// It shares what the others leave, and `value` is its part.
    shares: bool,
}

impl Width {
    fn length(self) -> GridLength {
        GridLength {
            Value: self.value,
            GridUnitType: match self.shares {
                true => GridUnitType::Star,
                false => GridUnitType::Pixel,
            },
        }
    }
}

/// Moves the line between a column and the next one. All columns together stay
/// as wide as before. `now` has the widths on the screen.
fn drag(widths: &[Width], now: &[f64], at: usize, by: f64) -> Vec<Width> {
    let mut wanted = now.to_vec();
    let [left, right, ..] = &mut wanted[at..] else {
        return widths.to_vec();
    };
    let by = by.clamp((LEAST - *left).min(0.0), (*right - LEAST).max(0.0));
    *left += by;
    *right -= by;
    // The parts of the columns that share are their widths, so they stay right.
    let widths = widths.iter().zip(wanted);
    widths
        .map(|(width, value)| Width { value, ..*width })
        .collect()
}

/// Lines that go and lines that come, at one place of the list.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Step {
    at: usize,
    removed: usize,
    added: Range<usize>,
}

/// The way from the old lines to the new ones, one step after the other.
/// `stays` has the old place of each new line that is there already, in rising
/// order. A line that has changed its order goes and comes back.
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

/// A line of the list. The title of a group is one too.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    /// With the key of the first record below it.
    Title(String, Option<Key>),
    Record(Record),
}

fn lines(groups: &[Group]) -> Vec<Line> {
    let mut lines = Vec::new();
    for group in groups {
        if let Some(title) = &group.label {
            let first = group.records.first().map(|record| record.key.clone());
            lines.push(Line::Title(title.clone(), first));
        }
        lines.extend(group.records.iter().cloned().map(Line::Record));
    }
    lines
}

/// Whether the line looks the same. Its menu is read when it opens.
fn is_same(old: &Record, new: &Record) -> bool {
    old.key == new.key && old.label == new.label && old.cells == new.cells
}

/// The old place of each line that stays, in rising order. A title stays as
/// long as a line that was below it does.
fn staying(old: &[Line], new: &[Line]) -> Vec<Option<usize>> {
    let mut places = HashMap::new();
    let mut titles = HashMap::new();
    let mut title = None;
    for (at, line) in old.iter().enumerate() {
        match line {
            Line::Title(text, _) => title = Some((at, text)),
            Line::Record(record) => {
                places.insert(&record.key, (at, record));
                titles.extend(title.map(|title| (&record.key, title)));
            }
        }
    }
    let mut least = 0;
    let mut stays = Vec::new();
    for (at, line) in new.iter().enumerate() {
        let was = match line {
            Line::Title(text, _) => {
                let below = new[at + 1..].iter().map_while(|line| match line {
                    Line::Record(record) => Some(&record.key),
                    Line::Title(..) => None,
                });
                let mut known = below.filter_map(|key| titles.get(key));
                known
                    .next()
                    .filter(|(_, old)| *old == text)
                    .map(|(at, _)| *at)
            }
            Line::Record(record) => {
                let known = places.get(&record.key);
                known
                    .filter(|(_, old)| is_same(old, record))
                    .map(|(at, _)| *at)
            }
        };
        let was = was.filter(|was| *was >= least);
        least = was.map_or(least, |was| was + 1);
        stays.push(was);
    }
    stays
}

/// What the handlers know about the list on the screen.
#[derive(Default)]
struct Now {
    menus: HashMap<Key, Vec<Entry>>,
    selected: Vec<Key>,
    removes: bool,
}

/// The end of the list that is in view.
#[derive(Clone, Copy, Eq, PartialEq)]
enum End {
    First,
    Last,
    Neither,
}

pub struct View {
    pub root: Grid,
    surface: Surface,
    key: Key,
    tools: Vec<Small>,
    /// The search, for its shortcut.
    pub search: Option<AutoSuggestBox>,
    notes: StackPanel,
    shown: Vec<Row>,
    head: Grid,
    pub list: ListView,
    empty: TextBlock,
    widths: Rc<RefCell<Vec<Width>>>,
    /// The columns of the head and of each line.
    grids: Rc<RefCell<Vec<Grid>>>,
    lines: Vec<Line>,
    now: Rc<RefCell<Now>>,
    /// The shell changes the list, so its events do not count.
    is_busy: Rc<Cell<bool>>,
    follows: bool,
}

/// The width of a text in the font of the lines.
fn width(content: &str) -> Result<f64> {
    let block = label(content, Look::Body, Tone::Plain)?;
    block.SetTextWrapping(TextWrapping::NoWrap)?;
    block.Measure(crate::native::winui::Size {
        Width: f32::INFINITY,
        Height: f32::INFINITY,
    })?;
    Ok(f64::from(block.DesiredSize()?.Width))
}

/// How wide the columns are before the user changes that.
fn widths(columns: &[Column]) -> Result<Vec<Width>> {
    let one = |column: &Column| {
        Ok(match &column.room {
            Room::For(example) => Width {
                value: width(example)?.max(width(&column.label)?) + ICON + SPACE,
                shares: false,
            },
            Room::Rest => Width {
                value: 1.0,
                shares: true,
            },
        })
    };
    columns.iter().map(one).collect()
}

/// An empty line with the columns.
fn columns(widths: &[Width]) -> Result<Grid> {
    let grid = Grid::new()?;
    grid.SetColumnSpacing(SPACE)?;
    let columns = grid.ColumnDefinitions()?;
    for width in widths {
        let column = ColumnDefinition::new()?;
        column.SetWidth(width.length())?;
        columns.Append(&column)?;
    }
    Ok(grid)
}

fn set_widths(grid: &Grid, widths: &[Width]) -> Result<()> {
    let columns = grid.ColumnDefinitions()?;
    for (at, width) in (0..).zip(widths) {
        columns.GetAt(at)?.SetWidth(width.length())?;
    }
    Ok(())
}

fn short(content: &str, look: Look, tone: Tone) -> Result<TextBlock> {
    let block = label(content, look, tone)?;
    block.SetTextWrapping(TextWrapping::NoWrap)?;
    block.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
    block.SetVerticalAlignment(VerticalAlignment::Center)?;
    Ok(block)
}

fn cell(content: &Content) -> Result<FrameworkElement> {
    let block = short(&content.text, Look::Body, content.tone)?;
    // The pointer over a shortened text shows all of it.
    keep(block.IsTextTrimmedChanged(handler(
        |block: &TextBlock, _: &IsTextTrimmedChangedEventArgs| {
            let tip: Option<IInspectable> = match block.IsTextTrimmed()? {
                true => Some(PropertyValue::CreateString(&block.Text()?)?),
                false => None,
            };
            ToolTipService::SetToolTip(block, tip.as_ref())
        },
    )))?;
    let Some(icon) = &content.icon else {
        return block.cast();
    };
    let both: Grid = xaml(
        "<Grid ColumnSpacing='8'><Grid.ColumnDefinitions><ColumnDefinition Width='Auto'/>\
         <ColumnDefinition Width='*'/></Grid.ColumnDefinitions></Grid>",
    )?;
    let picture = images::picture(icon, None, ICON)?;
    picture.SetVerticalAlignment(VerticalAlignment::Center)?;
    both.Children()?.Append(&picture)?;
    Grid::SetColumn(&block, 1)?;
    both.Children()?.Append(&block)?;
    both.cast()
}

/// The line of the list that a part of it belongs to.
fn line_of(part: &IInspectable) -> Option<ListViewItem> {
    let mut at: DependencyObject = part.cast().ok()?;
    loop {
        if let Ok(line) = at.cast::<ListViewItem>() {
            return Some(line);
        }
        at = VisualTreeHelper::GetParent(&at).ok()?;
    }
}

fn focused_line(list: &ListView) -> Option<ListViewItem> {
    let focus = FocusManager::GetFocusedElementWithRoot(&list.XamlRoot().ok()?);
    line_of(&focus.ok()?).filter(|_| has_focus(list))
}

/// Whether the user sees a part of the line.
fn is_in_view(list: &ListView, line: &ListViewItem) -> bool {
    let place = || -> Result<(f64, f64)> {
        let start = line.TransformToVisual(list)?;
        let top = f64::from(start.TransformPoint(Point::default())?.Y);
        Ok((top, top + line.ActualHeight()?))
    };
    let height = list.ActualHeight().unwrap_or_default();
    place().is_ok_and(|(top, bottom)| bottom > 0.0 && top < height)
}

/// The part that scrolls, once the list is on the screen.
fn scroller(part: &DependencyObject) -> Option<ScrollViewer> {
    if let Ok(scroller) = part.cast() {
        return Some(scroller);
    }
    let count = VisualTreeHelper::GetChildrenCount(part).ok()?;
    (0..count).find_map(|at| scroller(&VisualTreeHelper::GetChild(part, at).ok()?))
}

impl View {
    pub fn new(surface: Surface, table: &Table) -> Result<View> {
        let root: Grid = xaml(
            "<Grid Padding='24,4,24,16' RowSpacing='12'><Grid.RowDefinitions>\
             <RowDefinition Height='Auto'/><RowDefinition Height='Auto'/>\
             <RowDefinition Height='*'/></Grid.RowDefinitions></Grid>",
        )?;
        let bar = field::line(8.0)?;
        let mut tools = Vec::new();
        let mut search = None;
        for row in &table.tools {
            let tool = Small::new(surface, row)?;
            bar.Children()?.Append(&tool.element()?)?;
            if let Small::Search(field) = &tool {
                search = Some(field.field.clone());
            }
            tools.push(tool);
        }
        show(&bar, !tools.is_empty())?;
        let notes = StackPanel::new()?;
        notes.SetSpacing(4.0)?;
        let card: Border = xaml(CARD)?;
        let inside: Grid = xaml(
            "<Grid><Grid.RowDefinitions><RowDefinition Height='Auto'/><RowDefinition Height='*'/>\
             </Grid.RowDefinitions></Grid>",
        )?;
        let known = with(|state| {
            let mut known = state.widths.iter();
            let (_, widths) = known.find(|(of, _)| *of == surface)?;
            Some(widths.clone())
        });
        let widths = match known.filter(|known| known.len() == table.columns.len()) {
            Some(known) => known,
            None => widths(&table.columns)?,
        };
        let head = columns(&widths)?;
        let list: ListView =
            xaml("<ListView SelectionMode='Extended' TabNavigation='Once' Padding='0,4'/>")?;
        mark(&list, &table.key)?;
        name(&list, &table.label)?;
        let empty = label("", Look::Body, Tone::Secondary)?;
        empty.SetHorizontalAlignment(HorizontalAlignment::Center)?;
        empty.SetVerticalAlignment(VerticalAlignment::Center)?;
        let top: Border = xaml(
            "<Border BorderBrush='{ThemeResource DividerStrokeColorDefaultBrush}' \
             BorderThickness='0,0,0,1' Padding='12,8'/>",
        )?;
        top.SetChild(&head)?;
        inside.Children()?.Append(&top)?;
        for part in [list.cast::<FrameworkElement>()?, empty.cast()?] {
            Grid::SetRow(&part, 1)?;
            inside.Children()?.Append(&part)?;
        }
        card.SetChild(&inside)?;
        for (at, part) in [
            (0, bar.cast::<FrameworkElement>()?),
            (1, notes.cast()?),
            (2, card.cast()?),
        ] {
            Grid::SetRow(&part, at)?;
            root.Children()?.Append(&part)?;
        }
        let this = View {
            root,
            surface,
            key: table.key.clone(),
            tools,
            search,
            notes,
            shown: Vec::new(),
            head: head.clone(),
            list,
            empty,
            widths: Rc::new(RefCell::new(widths)),
            grids: Rc::new(RefCell::new(vec![head])),
            lines: Vec::new(),
            now: Rc::default(),
            is_busy: Rc::default(),
            follows: table.follows,
        };
        this.draw_head(&table.columns)?;
        this.connect()?;
        Ok(this)
    }

    /// The names of the columns, and what moves the lines between them.
    fn draw_head(&self, columns: &[Column]) -> Result<()> {
        let children = self.head.Children()?;
        for (at, column) in columns.iter().enumerate() {
            let title = short(&column.label, Look::Caption, Tone::Secondary)?;
            Grid::SetColumn(&title, i32::try_from(at).unwrap_or_default())?;
            children.Append(&title)?;
            if at + 1 == columns.len() {
                continue;
            }
            let thumb: Thumb = xaml(
                "<Thumb Width='12' Margin='0,-8,-12,-8' HorizontalAlignment='Right' \
                 IsTabStop='False' AutomationProperties.AccessibilityView='Raw'><Thumb.Template>\
                 <ControlTemplate TargetType='Thumb'><Grid Background='Transparent'>\
                 <Border Width='1' Margin='0,8' HorizontalAlignment='Center' \
                 Background='{ThemeResource DividerStrokeColorDefaultBrush}'/></Grid>\
                 </ControlTemplate></Thumb.Template></Thumb>",
            )?;
            let arrows = InputSystemCursor::Create(InputSystemCursorShape::SizeWestEast)?;
            thumb.SetProtectedCursor(&arrows)?;
            Grid::SetColumn(&thumb, i32::try_from(at).unwrap_or_default())?;
            let (head, widths, grids) =
                (self.head.clone(), self.widths.clone(), self.grids.clone());
            keep(thumb.DragDelta(handler(
                move |_: &IInspectable, event: &DragDeltaEventArgs| {
                    let columns = head.ColumnDefinitions()?;
                    let mut now = Vec::new();
                    for at in 0..columns.Size()? {
                        now.push(columns.GetAt(at)?.ActualWidth()?);
                    }
                    let wanted = drag(&widths.borrow(), &now, at, event.HorizontalChange()?);
                    widths.borrow_mut().clone_from(&wanted);
                    for grid in &*grids.borrow() {
                        set_widths(grid, &wanted)?;
                    }
                    Ok(())
                },
            )))?;
            children.Append(&thumb)?;
        }
        Ok(())
    }

    fn connect(&self) -> Result<()> {
        let surface = self.surface;
        let (key, now, is_busy) = (self.key.clone(), self.now.clone(), self.is_busy.clone());
        keep(self.list.SelectionChanged(handler(
            move |list: &IInspectable, _: &SelectionChangedEventArgs| {
                let chosen = selected(&list.cast()?)?;
                if !is_busy.get() && now.borrow().selected != chosen {
                    now.borrow_mut().selected.clone_from(&chosen);
                    change(surface, &key, Change::Selected(chosen));
                }
                Ok(())
            },
        )))?;
        let key = self.key.clone();
        keep(self.list.DoubleTapped(handler(
            move |_: &IInspectable, event: &DoubleTappedRoutedEventArgs| {
                let line = line_of(&event.OriginalSource()?);
                if let Some(line) = line.and_then(|line| key_of(&line)) {
                    change(surface, &key, Change::Opened(line));
                    event.SetHandled(true)?;
                }
                Ok(())
            },
        )))?;
        let (key, now) = (self.key.clone(), self.now.clone());
        keep(self.list.PreviewKeyDown(handler(
            move |_: &IInspectable, event: &KeyRoutedEventArgs| {
                let typed = event.Key()?;
                let held = keys::held();
                let chosen = now.borrow().selected.clone();
                let with_control = held == [Modifier::Control];
                let what = match typed {
                    VirtualKey::C | VirtualKey::Insert if with_control => Change::Copied(chosen),
                    VirtualKey::Delete if held.is_empty() && now.borrow().removes => {
                        Change::Removed(chosen)
                    }
                    VirtualKey::Enter if held.is_empty() => {
                        let line = line_of(&event.OriginalSource()?);
                        let Some(line) = line.and_then(|line| key_of(&line)) else {
                            return Ok(());
                        };
                        // Several lines have a button of their own in the
                        // window.
                        if chosen.len() > 1 {
                            return Ok(());
                        }
                        Change::Opened(line)
                    }
                    _ => return Ok(()),
                };
                if !matches!(&what, Change::Copied(keys) | Change::Removed(keys) if keys.is_empty())
                {
                    change(surface, &key, what);
                }
                event.SetHandled(true)
            },
        )))?;
        let (list, now) = (self.list.clone(), self.now.clone());
        keep(self.list.ContextRequested(handler(
            move |_: &UIElement, event: &ContextRequestedEventArgs| {
                let Some(line) = line_of(&event.OriginalSource()?) else {
                    return Ok(());
                };
                let entries = key_of(&line).and_then(|key| now.borrow().menus.get(&key).cloned());
                let Some(entries) = entries.filter(|entries| !entries.is_empty()) else {
                    return Ok(());
                };
                // The menu belongs to the selection, as in the other lists of
                // Windows.
                if !line.IsSelected()? {
                    let chosen = list.SelectedItems()?;
                    chosen.Clear()?;
                    chosen.Append(&line)?;
                }
                let options = FlyoutShowOptions::new()?;
                let mut place = Point::default();
                if event.TryGetPosition(&line, &mut place)? {
                    options.SetPosition(Some(place))?;
                }
                let menu = menu::menu(surface, &entries, Vec::new())?;
                menu.ShowAtWithOptions(&line, &options)?;
                event.SetHandled(true)
            },
        )))?;
        // A list that follows opens at its end.
        let follows = self.follows;
        keep(self.list.Loaded(handler(
            move |list: &IInspectable, _: &RoutedEventArgs| match follows {
                true => to_end(&list.cast()?, End::Last),
                false => Ok(()),
            },
        )))
    }

    /// Keeps the widths that the user has given the columns.
    pub fn remember(&self) {
        let widths = self.widths.borrow().clone();
        with(|state| {
            state.widths.retain(|(of, _)| *of != self.surface);
            state.widths.push((self.surface, widths));
        });
    }

    /// Brings the content to the state of the description.
    pub fn set(&mut self, table: &Table, late: &mut Late) -> Result<()> {
        self.is_busy.set(true);
        let result = self.draw(table, late);
        self.is_busy.set(false);
        result
    }

    fn draw(&mut self, table: &Table, late: &mut Late) -> Result<()> {
        for (tool, row) in self.tools.iter_mut().zip(&table.tools) {
            tool.set(row, late)?;
        }
        if self.shown != table.notes {
            self.set_notes(&table.notes, late)?;
        }
        self.empty.SetText(&text(&table.empty))?;
        show(&self.empty, table.groups.is_empty())?;
        self.set_lines(table)
    }

    fn set_notes(&mut self, notes: &[Row], late: &mut Late) -> Result<()> {
        let children = self.notes.Children()?;
        children.Clear()?;
        for note in notes {
            if let Some(mut field) = Field::new(self.surface, note)? {
                field.set(note, late)?;
                children.Append(&field.element()?)?;
            }
        }
        self.shown = notes.to_vec();
        show(&self.notes, !notes.is_empty())
    }

    fn end(&self) -> End {
        let start = match self.follows {
            true => End::Last,
            false => End::First,
        };
        let place = || -> Result<Option<End>> {
            let Some(scroller) = scroller(&self.list.cast()?) else {
                return Ok(None);
            };
            let (at, last) = (scroller.VerticalOffset()?, scroller.ScrollableHeight()?);
            Ok(Some(match at <= NEAR {
                _ if self.follows && at >= last - NEAR => End::Last,
                true => End::First,
                false => End::Neither,
            }))
        };
        place().ok().flatten().unwrap_or(start)
    }

    fn set_lines(&mut self, table: &Table) -> Result<()> {
        let new = lines(&table.groups);
        *self.now.borrow_mut() = Now {
            menus: new
                .iter()
                .filter_map(|line| match line {
                    Line::Record(record) => Some((record.key.clone(), record.menu.clone())),
                    Line::Title(..) => None,
                })
                .collect(),
            selected: table.selected.clone(),
            removes: table.removes,
        };
        if self.lines != new {
            let end = self.end();
            self.change(&new)?;
            to_end(&self.list, end)?;
        }
        if selected(&self.list)? != table.selected {
            let chosen = self.list.SelectedItems()?;
            chosen.Clear()?;
            let items = self.list.Items()?;
            for at in 0..items.Size()? {
                let line = items.GetAt(at)?;
                if key_of(&line).is_some_and(|key| table.selected.contains(&key)) {
                    chosen.Append(&line)?;
                }
            }
        }
        Ok(())
    }

    /// Changes only the lines that are different, so that the others keep their
    /// place on the screen.
    fn change(&mut self, new: &[Line]) -> Result<()> {
        let items = self.list.Items()?;
        let focused = focused_line(&self.list).filter(|line| is_in_view(&self.list, line));
        let widths = self.widths.borrow().clone();
        let stays = staying(&self.lines, new);
        let mut place = 0;
        for step in steps(self.lines.len(), &stays) {
            let at = number(step.at);
            for _ in 0..step.removed {
                items.RemoveAt(at)?;
            }
            // The head has the first grid, and each line one after it.
            let mut grids = self.grids.borrow_mut();
            grids.drain(step.at + 1..step.at + 1 + step.removed);
            for (at, line) in step.added.clone().zip(&new[step.added]) {
                let (line, grid) = draw_line(line, &widths)?;
                items.InsertAt(number(at), &line)?;
                grids.insert(at + 1, grid);
            }
            place = at;
        }
        self.lines = new.to_vec();
        match focused {
            Some(focused) => self.keep_focus(key_of(&focused), place),
            None => Ok(()),
        }
    }

    /// The line with the keyboard may be gone or drawn again, and WinUI also
    /// takes the others out of the window for a moment when the list gets
    /// shorter. `place` is where the last change was.
    fn keep_focus(&self, key: Option<Key>, place: u32) -> Result<()> {
        self.list.UpdateLayout()?;
        let items = self.list.Items()?;
        let count = items.Size()?;
        if has_focus(&self.list) || count == 0 {
            return Ok(());
        }
        let mut wanted = place.min(count - 1);
        for at in 0..count {
            if key.is_some() && key_of(&items.GetAt(at)?) == key {
                wanted = at;
            }
        }
        let line: ListViewItem = items.GetAt(wanted)?.cast()?;
        line.Focus(FocusState::Programmatic).map(drop)
    }
}

fn number(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

fn to_end(list: &ListView, end: End) -> Result<()> {
    let items = list.Items()?;
    let count = items.Size()?;
    let at = match end {
        End::First => 0,
        End::Last => count.saturating_sub(1),
        End::Neither => return Ok(()),
    };
    match count {
        0 => Ok(()),
        _ => list.ScrollIntoView(&items.GetAt(at)?),
    }
}

/// A line with its columns. A title is a line that cannot be chosen.
fn draw_line(line: &Line, widths: &[Width]) -> Result<(ListViewItem, Grid)> {
    let item: ListViewItem = xaml(&format!(
        "<ListViewItem HorizontalContentAlignment='Stretch' Padding='{EDGE},0' MinHeight='32'/>"
    ))?;
    let grid = columns(widths)?;
    match line {
        Line::Title(title, _) => {
            let block = short(title, Look::Strong, Tone::Plain)?;
            Grid::SetColumnSpan(&block, i32::try_from(widths.len()).unwrap_or(1))?;
            grid.Children()?.Append(&block)?;
            name(&item, title)?;
            // It is no control that is off, so it is not pale.
            item.Resources()?.Insert(
                &crate::ui::boxed("ListViewItemDisabledThemeOpacity")?,
                &PropertyValue::CreateDouble(1.0)?,
            )?;
            item.SetIsEnabled(false)?;
        }
        Line::Record(record) => {
            for (at, content) in (0..).zip(&record.cells) {
                let cell = cell(content)?;
                Grid::SetColumn(&cell, at)?;
                grid.Children()?.Append(&cell)?;
            }
            mark(&item, &record.key)?;
            name(&item, &record.label)?;
        }
    }
    item.SetContent(&grid)?;
    Ok((item, grid))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(key: char) -> Record {
        Record {
            key: Key::new(key.to_string()),
            label: key.to_string(),
            cells: Vec::new(),
            menu: Vec::new(),
        }
    }

    /// A big letter is a title, a small one a record.
    fn drawn(letters: &str) -> Vec<Line> {
        let line = |letter: char| match letter.is_uppercase() {
            true => Line::Title(letter.to_string(), None),
            false => Line::Record(record(letter)),
        };
        letters.chars().map(line).collect()
    }

    fn walk(old: &str, new: &str) -> (String, usize) {
        let (before, after) = (drawn(old), drawn(new));
        let letters: Vec<char> = new.chars().collect();
        let mut now: Vec<char> = old.chars().collect();
        let steps = steps(before.len(), &staying(&before, &after));
        for step in &steps {
            let end = step.at + step.removed;
            now.splice(step.at..end, letters[step.added.clone()].iter().copied());
        }
        (now.into_iter().collect(), steps.len())
    }

    #[test]
    fn only_different_lines_are_touched() {
        for (old, new, count) in [
            ("Aabc", "Aabc", 0),
            // A new link of today, and an old one that goes.
            ("AabBcd", "AxabBc", 2),
            ("AabBcd", "CxAabBcd", 1),
            // The log loses its first lines and gets new ones.
            ("AabBcd", "AbBcdCef", 2),
            ("Aa", "", 1),
            ("", "Aab", 1),
            // The line that went down is drawn again.
            ("Aabc", "Abca", 2),
            // A title without any of its lines is another one.
            ("AaBb", "AxBb", 1),
        ] {
            assert_eq!(walk(old, new), (new.to_owned(), count), "{old} to {new}");
        }
    }

    #[test]
    fn a_drag_keeps_the_width_of_the_list() {
        let fixed = |value| Width {
            value,
            shares: false,
        };
        let rest = |value| Width {
            value,
            shares: true,
        };
        let widths = [fixed(100.0), rest(1.0), rest(1.0)];
        let now = [100.0, 200.0, 200.0];
        let all = |widths: &[Width]| widths.iter().map(|width| width.value).sum::<f64>();
        let wider = drag(&widths, &now, 0, 50.0);
        assert_eq!(wider, [fixed(150.0), rest(150.0), rest(200.0)]);
        // No column disappears.
        let least = drag(&widths, &now, 1, 1000.0);
        assert_eq!(least[2], rest(LEAST));
        let least = drag(&widths, &now, 0, -1000.0);
        assert_eq!(least[0], fixed(LEAST));
        assert!((all(&least) - all(&wider)).abs() < 0.001);
        // There is nothing after the last one to take the room from.
        assert_eq!(drag(&widths, &now, 2, 10.0), widths);
    }
}
