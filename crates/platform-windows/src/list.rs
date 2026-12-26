//! A list that the user edits: the lines, their small controls, the order and
//! the buttons below.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use viareto_ui_model::{
    Change, Control as Kinds, Item, Items, Key, Modifier, Row, Surface, Symbol, TextKind, Tone,
};
use windows_core::{IInspectable, Interface, Result};

use crate::field::{self, Buttons, CARD, Entry, Late, Options, Switch, with_state};
use crate::menu::{self, Extra};
use crate::native::winui::*;
use crate::shell::change;
use crate::ui::{
    Look, describe, handler, keep, key_of, label, mark, name, resource, set_look, set_visible_text,
    show, text, tooltip, xaml,
};
use crate::{images, keys};

const CHOICE: f64 = 168.0;

/// A control in a line. The label of its row is for the screen reader only,
/// because the line has the name of the item.
pub enum Small {
    Switch(Switch),
    Choice(Options),
    Entry(Entry),
    Search(Search),
    Buttons(Buttons),
    /// Everything else is a text.
    Text(TextBlock),
}

/// The sign of a search.
pub fn glass() -> Result<FontIcon> {
    let glass = FontIcon::new()?;
    glass.SetGlyph(&text("\u{E721}"))?;
    Ok(glass)
}

/// A field with a magnifying glass.
pub struct Search {
    pub field: AutoSuggestBox,
    known: Rc<RefCell<String>>,
}

impl Search {
    fn new(surface: Surface, key: &Key) -> Result<Search> {
        let field = AutoSuggestBox::new()?;
        field.SetWidth(240.0)?;
        field.SetQueryIcon(&glass()?)?;
        mark(&field, key)?;
        let known: Rc<RefCell<String>> = Rc::default();
        let (there, own) = (known.clone(), key.clone());
        keep(field.TextChanged(handler(
            move |field: &AutoSuggestBox, _: &AutoSuggestBoxTextChangedEventArgs| {
                let now = field.Text()?.to_string_lossy();
                if there.replace(now.clone()) != now {
                    change(surface, &own, Change::Typed(now));
                }
                Ok(())
            },
        )))?;
        Ok(Search { field, known })
    }

    fn set(&self, key: &Key, wanted: &str, late: &mut Late) -> Result<()> {
        let there = self.field.Text()?.to_string_lossy();
        if there == wanted {
            self.known.replace(there);
        } else if crate::ui::has_focus(&self.field) {
            self.known.replace(there.clone());
            late.push((key.clone(), there));
        } else {
            self.known.replace(wanted.to_owned());
            self.field.SetText(&text(wanted))?;
        }
        Ok(())
    }
}

impl Small {
    pub fn new(surface: Surface, row: &Row) -> Result<Small> {
        let key = &row.key;
        Ok(match &row.control {
            Kinds::Switch(_) => Small::Switch(Switch::new(surface, key)?),
            Kinds::Choice { .. } => {
                let options = Options::new(surface, key)?;
                // The ones of all lines are below each other.
                options.list.SetMinWidth(CHOICE)?;
                Small::Choice(options)
            }
            Kinds::Text(field) if field.kind == TextKind::Search => {
                Small::Search(Search::new(surface, key)?)
            }
            Kinds::Text(field) => {
                let entry = Entry::new(surface, key, field.kind)?;
                if field.kind == TextKind::Line {
                    // With large text the name of the line needs the room.
                    entry.field.SetWidth(field::LINE)?;
                }
                Small::Entry(entry)
            }
            Kinds::Buttons(_) => Small::Buttons(Buttons::new(surface)?),
            _ => Small::Text(label("", Look::Body, Tone::Secondary)?),
        })
    }

    pub fn element(&self) -> Result<FrameworkElement> {
        match self {
            Small::Switch(switch) => switch.switch.cast(),
            Small::Choice(options) => options.list.cast(),
            Small::Entry(entry) => entry.field.cast(),
            Small::Search(search) => search.field.cast(),
            Small::Buttons(buttons) => buttons.holder.cast(),
            Small::Text(text) => text.cast(),
        }
    }

    pub fn set(&mut self, row: &Row, late: &mut Late) -> Result<()> {
        let element = self.element()?;
        name(&element, &row.label)?;
        match (&mut *self, &row.control) {
            (Small::Switch(switch), Kinds::Switch(on)) => switch.set(*on)?,
            (Small::Choice(now), Kinds::Choice { options, chosen }) => {
                now.set(options, chosen.as_ref())?;
            }
            (Small::Entry(entry), Kinds::Text(field)) => entry.set(field, late)?,
            (Small::Search(search), Kinds::Text(field)) => {
                search.field.SetPlaceholderText(&text(&field.example))?;
                search.set(&row.key, &field.text, late)?;
            }
            (Small::Buttons(now), Kinds::Buttons(buttons)) => {
                return now.set(&with_state(buttons, row.enabled));
            }
            (Small::Text(block), Kinds::Value { text: value, .. }) => {
                return block.SetText(&text(value));
            }
            (Small::Text(block), _) => return block.SetText(&text(&row.label)),
            _ => {}
        }
        element.cast::<Control>()?.SetIsEnabled(row.enabled)?;
        // The label of a switch says what it does.
        let tip = row.problem.as_ref().or(row.help.as_ref());
        tooltip(&element, tip.unwrap_or(&row.label))
    }
}

/// What a line can do besides its own menu.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Abilities {
    remove: Option<String>,
    order: Option<viareto_ui_model::Reorder>,
}

struct Line {
    item: Item,
    able: Abilities,
    root: ListViewItem,
    picture: Border,
    title: TextBlock,
    detail: TextBlock,
    small: Vec<Small>,
    /// The holder of the menu button or of the button that removes the line.
    end: Border,
}

pub struct List {
    surface: Surface,
    key: Key,
    pub root: StackPanel,
    list: ListView,
    /// Above the lines, the label and what a field has below its label.
    head: StackPanel,
    title: TextBlock,
    foot: TextBlock,
    empty: TextBlock,
    lines: Vec<Line>,
    buttons: Buttons,
    /// The list as it is on the screen, for the handlers.
    now: Rc<RefCell<Items>>,
    /// The shell changes the list, so its events do not count.
    is_busy: Rc<Cell<bool>>,
}

/// What a line is made of. One with other parts is drawn again.
fn looks(item: &Item) -> (bool, Vec<(Key, field::Kind)>) {
    let rows = item.rows.iter();
    let controls = rows.map(|row| (row.key.clone(), field::kind(&row.control)));
    (item.icon.is_some(), controls.collect())
}

/// The row with what the user sets in a line, which takes the free room: a
/// text, or what follows a choice.
fn value_of(rows: &[Row]) -> Option<usize> {
    (0..rows.len()).rfind(|index| match &rows[*index].control {
        Kinds::Text(text) => text.kind == TextKind::Line,
        Kinds::Choice { .. } => *index > 0,
        _ => false,
    })
}

/// Where an item is that goes one place up or down: before which other one.
/// `None` when it is at the end already.
fn step(items: &Items, item: &Key, down: bool) -> Option<Change> {
    let keys: Vec<&Key> = items.items.iter().map(|item| &item.key).collect();
    let at = keys.iter().position(|key| *key == item)?;
    let before = match down {
        true if at + 1 >= keys.len() => return None,
        true => keys.get(at + 2),
        false => Some(keys.get(at.checked_sub(1)?)?),
    };
    Some(Change::Moved {
        item: item.clone(),
        before: before.map(|key| (*key).clone()),
    })
}

/// The part of the list with the keyboard, and how it has got it.
fn focused(list: &ListView) -> Option<(UIElement, FocusState)> {
    let root = list.XamlRoot().ok()?;
    let element = FocusManager::GetFocusedElementWithRoot(&root).ok()?;
    let element: UIElement = element.cast().ok()?;
    let how = element.FocusState().ok()?;
    crate::ui::has_focus(list).then_some((element, how))
}

/// What the user moved, from the order before and after it. The event of the
/// list has only what is drawn in the line.
fn moved(before: &[Key], after: &[Key]) -> Option<Change> {
    if before == after {
        return None;
    }
    let is_it = |item: &Key| {
        let rest = |keys: &[Key]| keys.iter().filter(|key| *key != item).cloned().collect();
        let (before, after): (Vec<Key>, Vec<Key>) = (rest(before), rest(after));
        before == after
    };
    let at = after.iter().position(is_it)?;
    Some(Change::Moved {
        item: after[at].clone(),
        before: after.get(at + 1).cloned(),
    })
}

/// The switch of a line, which the space bar changes.
fn switch(items: &Items, item: &Key) -> Option<(Key, bool)> {
    let line = items.items.iter().find(|line| line.key == *item)?;
    let row = line.rows.iter().find(|row| row.enabled)?;
    match row.control {
        Kinds::Switch(on) => Some((row.key.clone(), on)),
        _ => None,
    }
}

fn order(list: &ListView) -> Result<Vec<Key>> {
    let items = list.Items()?;
    let mut keys = Vec::new();
    for at in 0..items.Size()? {
        keys.extend(key_of(&items.GetAt(at)?));
    }
    Ok(keys)
}

/// The keys of the selected lines, from the top.
pub fn selected(list: &ListView) -> Result<Vec<Key>> {
    let chosen = list.SelectedItems()?;
    let mut keys = Vec::new();
    for at in 0..chosen.Size()? {
        keys.extend(key_of(&chosen.GetAt(at)?));
    }
    let mut order = order(list)?;
    order.retain(|key| keys.contains(key));
    Ok(order)
}

impl List {
    pub fn new(surface: Surface, row: &Row) -> Result<List> {
        // The page scrolls, and the list is as long as its lines.
        let list: ListView = xaml(
            "<ListView SelectionMode='Extended' TabNavigation='Local' Padding='4' \
             ScrollViewer.VerticalScrollMode='Disabled' \
             ScrollViewer.VerticalScrollBarVisibility='Disabled'/>",
        )?;
        mark(&list, &row.key)?;
        let empty = label("", Look::Body, Tone::Secondary)?;
        empty.SetMargin(Thickness {
            Left: 16.0,
            Top: 14.0,
            Right: 16.0,
            Bottom: 14.0,
        })?;
        let head = StackPanel::new()?;
        head.SetMargin(Thickness {
            Left: 16.0,
            Top: 12.0,
            Right: 16.0,
            Bottom: 4.0,
        })?;
        let title = label("", Look::Body, Tone::Plain)?;
        let foot = label("", Look::Caption, Tone::Secondary)?;
        head.Children()?.Append(&title)?;
        head.Children()?.Append(&foot)?;
        let card: Border = xaml(CARD)?;
        let both = StackPanel::new()?;
        both.Children()?.Append(&head)?;
        both.Children()?.Append(&empty)?;
        both.Children()?.Append(&list)?;
        card.SetChild(&both)?;
        let buttons = Buttons::new(surface)?;
        let root = StackPanel::new()?;
        root.SetSpacing(8.0)?;
        root.SetMargin(Thickness {
            Left: 0.0,
            Top: 0.0,
            Right: 0.0,
            Bottom: 8.0,
        })?;
        root.Children()?.Append(&card)?;
        root.Children()?.Append(&buttons.holder)?;
        let this = List {
            surface,
            key: row.key.clone(),
            root,
            list,
            head,
            title,
            foot,
            empty,
            lines: Vec::new(),
            buttons,
            now: Rc::default(),
            is_busy: Rc::default(),
        };
        this.connect()?;
        Ok(this)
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
        // A line moves alone, as on the other platforms.
        keep(self.list.DragItemsStarting(handler(
            |_: &IInspectable, event: &DragItemsStartingEventArgs| {
                event.SetCancel(event.Items()?.Size()? > 1)
            },
        )))?;
        let (key, now) = (self.key.clone(), self.now.clone());
        keep(self.list.DragItemsCompleted(handler(
            move |list: &ListViewBase, _: &DragItemsCompletedEventArgs| {
                let before: Vec<Key> = {
                    let items = now.borrow();
                    items.items.iter().map(|item| item.key.clone()).collect()
                };
                let after = order(&list.cast()?)?;
                if let Some(moved) = moved(&before, &after) {
                    change(surface, &key, moved);
                }
                Ok(())
            },
        )))?;
        let (key, now) = (self.key.clone(), self.now.clone());
        // Before the list takes the space bar for its selection.
        keep(self.list.PreviewKeyDown(handler(
            move |list: &IInspectable, event: &KeyRoutedEventArgs| {
                // The keyboard is in a small control of the line otherwise.
                let Ok(line) = event.OriginalSource()?.cast::<ListViewItem>() else {
                    return Ok(());
                };
                let Some(item) = key_of(&line) else {
                    return Ok(());
                };
                let held = keys::held();
                let with_alt = held == [Modifier::Alt];
                let items = now.borrow().clone();
                match event.Key()? {
                    typed @ (VirtualKey::Up | VirtualKey::Down)
                        if with_alt && items.reorder.is_some() =>
                    {
                        if let Some(step) = step(&items, &item, typed == VirtualKey::Down) {
                            change(surface, &key, step);
                        }
                    }
                    VirtualKey::Delete if held.is_empty() && items.remove.is_some() => {
                        let mut lines = selected(&list.cast()?)?;
                        if lines.is_empty() {
                            lines.push(item);
                        }
                        change(surface, &key, Change::Removed(lines));
                    }
                    VirtualKey::Enter if held.is_empty() => {
                        change(surface, &key, Change::Opened(item));
                    }
                    VirtualKey::Space if held.is_empty() => {
                        let Some((switch, on)) = switch(&items, &item) else {
                            return Ok(());
                        };
                        change(surface, &switch, Change::Switched(!on));
                    }
                    _ => return Ok(()),
                }
                event.SetHandled(true)
            },
        )))
    }

    fn line(&self, item: &Item, able: &Abilities) -> Result<Line> {
        let root: ListViewItem = xaml(
            "<ListViewItem HorizontalContentAlignment='Stretch' Padding='12,0,8,0' \
             MinHeight='52'/>",
        )?;
        mark(&root, &item.key)?;
        let value = value_of(&item.rows);
        // The values of all lines stand below each other. In a narrow window
        // they give way, so that the button at the end stays in it.
        let column = value.map(|_| {
            let most = field::LINE;
            format!("<ColumnDefinition Width='3*' MaxWidth='{most}'/>")
        });
        let grid: Grid = xaml(&format!(
            "<Grid ColumnSpacing='12' Padding='0,8'><Grid.ColumnDefinitions>\
             <ColumnDefinition Width='Auto'/><ColumnDefinition Width='*'/>\
             <ColumnDefinition Width='Auto'/>{}<ColumnDefinition Width='Auto'/>\
             </Grid.ColumnDefinitions><Grid.RowDefinitions><RowDefinition Height='Auto'/>\
             <RowDefinition Height='Auto'/></Grid.RowDefinitions></Grid>",
            column.unwrap_or_default(),
        ))?;
        let picture = Border::new()?;
        show(&picture, item.icon.is_some())?;
        picture.SetVerticalAlignment(VerticalAlignment::Center)?;
        let texts = StackPanel::new()?;
        texts.SetVerticalAlignment(VerticalAlignment::Center)?;
        let title = label("", Look::Body, Tone::Plain)?;
        let detail = label("", Look::Caption, Tone::Secondary)?;
        texts.Children()?.Append(&title)?;
        if value.is_some() {
            // It leaves no room beside it for what is wrong with it.
            Grid::SetRow(&detail, 1)?;
            Grid::SetColumn(&detail, 1)?;
            Grid::SetColumnSpan(&detail, 4)?;
            detail.SetMargin(Thickness {
                Left: 0.0,
                Top: 4.0,
                Right: 0.0,
                Bottom: 0.0,
            })?;
            grid.Children()?.Append(&detail)?;
        } else {
            texts.Children()?.Append(&detail)?;
        }
        let controls = field::line(12.0)?;
        let mut small = Vec::new();
        let mut parts: Vec<FrameworkElement> =
            vec![picture.cast()?, texts.cast()?, controls.cast()?];
        for (index, description) in item.rows.iter().enumerate() {
            let control = Small::new(self.surface, description)?;
            let element = control.element()?;
            element.SetVerticalAlignment(VerticalAlignment::Center)?;
            if Some(index) == value {
                // As wide as its column.
                element.SetWidth(f64::NAN)?;
                element.SetHorizontalAlignment(HorizontalAlignment::Stretch)?;
                parts.push(element);
            } else {
                controls.Children()?.Append(&element)?;
            }
            small.push(control);
        }
        let end = Border::new()?;
        end.SetVerticalAlignment(VerticalAlignment::Center)?;
        parts.push(end.cast()?);
        for (at, part) in (0..).zip(&parts) {
            Grid::SetColumn(part, at)?;
            grid.Children()?.Append(part)?;
        }
        root.SetContent(&grid)?;
        let (surface, list, key) = (self.surface, self.key.clone(), item.key.clone());
        keep(root.DoubleTapped(handler(
            move |_: &IInspectable, event: &DoubleTappedRoutedEventArgs| {
                change(surface, &list, Change::Opened(key.clone()));
                event.SetHandled(true)
            },
        )))?;
        Ok(Line {
            item: Item {
                // Nothing is drawn yet.
                label: String::new(),
                icon: None,
                ..item.clone()
            },
            able: able.clone(),
            root,
            picture,
            title,
            detail,
            small,
            end,
        })
    }

    /// The menu of a line and the button for it. A line that can only be
    /// removed has a button for that.
    fn set_menu(&self, line: &Line, item: &Item, able: &Abilities) -> Result<()> {
        let (surface, list, key) = (self.surface, self.key.clone(), item.key.clone());
        let remove = {
            let (list, key) = (list.clone(), key.clone());
            move || change(surface, &list, Change::Removed(vec![key.clone()]))
        };
        let end = |symbol: Symbol, part: &str| -> Result<Button> {
            let button = Button::new()?;
            button.SetStyle(&resource::<Style>("SubtleButtonStyle")?)?;
            button.SetContent(&images::symbol_icon(symbol, 16.0)?)?;
            mark(&button, &item.key.part(part))?;
            line.end.SetChild(&button)?;
            Ok(button)
        };
        if let (Some(text), None, true) = (&able.remove, &able.order, item.menu.is_empty()) {
            let button = end(Symbol::Remove, "remove")?;
            tooltip(&button, text)?;
            name(&button, &format!("{text}: {}", item.label))?;
            return keep(
                button.Click(handler(move |_: &IInspectable, _: &RoutedEventArgs| {
                    remove();
                    Ok(())
                })),
            );
        }
        let mut extras = Vec::new();
        if let Some(order) = &able.order {
            for (text, down) in [(&order.up, false), (&order.down, true)] {
                let (now, list, key) = (self.now.clone(), list.clone(), key.clone());
                extras.push(Extra {
                    label: text.clone(),
                    enabled: true,
                    run: Box::new(move || {
                        let step = step(&now.borrow(), &key, down);
                        if let Some(step) = step {
                            change(surface, &list, step);
                        }
                    }),
                });
            }
        }
        if let Some(text) = &able.remove {
            extras.push(Extra {
                label: text.clone(),
                enabled: true,
                run: Box::new(remove),
            });
        }
        if item.menu.is_empty() && extras.is_empty() {
            return Ok(());
        }
        let menu = menu::menu(surface, &item.menu, extras)?;
        let button = Button::new()?;
        button.SetStyle(&resource::<Style>("SubtleButtonStyle")?)?;
        let dots = FontIcon::new()?;
        dots.SetGlyph(&text("\u{E712}"))?;
        dots.SetFontSize(16.0)?;
        button.SetContent(&dots)?;
        mark(&button, &item.key.part("menu"))?;
        name(&button, &item.label)?;
        button.SetFlyout(&menu)?;
        line.end.SetChild(&button)?;
        // A right click, a long press and the menu key open the same.
        line.root.SetContextFlyout(&menu)
    }

    fn set_line(&self, line: &mut Line, item: &Item, late: &mut Late) -> Result<()> {
        line.title.SetText(&text(&item.label))?;
        // There is no room next to a small control for what is wrong with it.
        let in_rows = item.rows.iter().find_map(|row| row.problem.as_ref());
        let problem = item.problem.as_ref().or(in_rows);
        let detail = problem.or(item.detail.as_ref());
        set_visible_text(&line.detail, detail.map(String::as_str))?;
        let tone = match problem {
            Some(_) => Tone::Error,
            None => Tone::Secondary,
        };
        set_look(&line.detail, Look::Caption, tone)?;
        let spoken = [Some(&item.label), detail].into_iter().flatten();
        let spoken: Vec<&str> = spoken.map(String::as_str).collect();
        name(&line.root, &spoken.join(", "))?;
        if (&line.item.icon, &line.item.badge) != (&item.icon, &item.badge)
            && let Some(icon) = &item.icon
        {
            let picture = images::picture(icon, item.badge.as_ref(), images::LINE)?;
            line.picture.SetChild(&picture)?;
        }
        if line.item.menu != item.menu || line.item.label != item.label {
            self.set_menu(line, item, &line.able)?;
        }
        for (control, row) in line.small.iter_mut().zip(&item.rows) {
            control.set(row, late)?;
        }
        line.item = item.clone();
        Ok(())
    }

    /// `label` is the one of the row, when nothing else says what the list is.
    pub fn set(
        &mut self,
        row: &Row,
        label: Option<&str>,
        items: &Items,
        late: &mut Late,
    ) -> Result<()> {
        set_visible_text(&self.title, label)?;
        let words = field::foot(row);
        set_visible_text(&self.foot, words)?;
        set_look(&self.foot, Look::Caption, field::foot_tone(row))?;
        show(&self.head, label.or(words).is_some())?;
        describe(&self.list, words.unwrap_or_default())?;
        self.is_busy.set(true);
        let result = self.draw(row, items, late);
        self.is_busy.set(false);
        result
    }

    fn draw(&mut self, row: &Row, items: &Items, late: &mut Late) -> Result<()> {
        let able = Abilities {
            remove: items.remove.clone(),
            order: items.reorder.clone(),
        };
        self.now.replace(items.clone());
        let mut old = std::mem::take(&mut self.lines);
        for item in &items.items {
            let is_it = |line: &Line| {
                line.item.key == item.key && looks(&line.item) == looks(item) && line.able == able
            };
            let mut line = match old.iter().position(is_it) {
                Some(found) => old.remove(found),
                None => self.line(item, &able)?,
            };
            self.set_line(&mut line, item, late)?;
            self.lines.push(line);
        }
        self.arrange()?;
        if selected(&self.list)? != items.selected {
            let focus = focused(&self.list);
            let chosen = self.list.SelectedItems()?;
            chosen.Clear()?;
            for line in &self.lines {
                if items.selected.contains(&line.item.key) {
                    chosen.Append(&line.root)?;
                }
            }
            // The list gives the keyboard to a line that is selected.
            if let Some((element, how)) = focus {
                element.Focus(how)?;
            }
        }
        self.list.SetCanReorderItems(able.order.is_some())?;
        self.list.SetCanDragItems(able.order.is_some())?;
        self.list.SetAllowDrop(able.order.is_some())?;
        self.empty.SetText(&text(&items.empty))?;
        show(
            &self.empty,
            items.items.is_empty() && !items.empty.is_empty(),
        )?;
        show(&self.list, !items.items.is_empty())?;
        self.buttons.set(&with_state(&items.buttons, row.enabled))?;
        self.list.SetIsEnabled(row.enabled)?;
        name(&self.list, &row.label)
    }

    /// Brings the lines into their order. One that stays keeps the keyboard.
    fn arrange(&self) -> Result<()> {
        let items = self.list.Items()?;
        let mut wanted: Vec<IInspectable> = Vec::new();
        for line in &self.lines {
            wanted.push(line.root.cast()?);
        }
        for at in (0..items.Size()?).rev() {
            if !wanted.contains(&items.GetAt(at)?) {
                items.RemoveAt(at)?;
            }
        }
        for (at, element) in (0..).zip(&wanted) {
            if at < items.Size()? && items.GetAt(at)? == *element {
                continue;
            }
            let mut there = 0;
            let mut had_focus = false;
            if items.IndexOf(element, &mut there)? {
                had_focus = crate::ui::has_focus(element);
                items.RemoveAt(there)?;
            }
            items.InsertAt(at, element)?;
            if had_focus {
                self.list.UpdateLayout()?;
                element
                    .cast::<ListViewItem>()?
                    .Focus(FocusState::Programmatic)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(keys: &[&str]) -> Items {
        Items {
            items: keys.iter().map(|key| Item::new(*key, *key)).collect(),
            ..Items::default()
        }
    }

    fn before(change: Option<Change>) -> Option<Option<String>> {
        match change {
            Some(Change::Moved { before, .. }) => Some(before.map(|key| key.to_string())),
            _ => None,
        }
    }

    #[test]
    fn a_step_names_the_line_that_comes_next() {
        let items = items(&["a", "b", "c"]);
        let step = |key: &str, down| before(step(&items, &key.into(), down));
        assert_eq!(step("a", true), Some(Some("c".into())));
        assert_eq!(step("b", true), Some(None));
        assert_eq!(step("c", true), None);
        assert_eq!(step("a", false), None);
        assert_eq!(step("c", false), Some(Some("b".into())));
    }

    #[test]
    fn a_drag_is_seen_in_the_new_order() {
        let keys = |keys: &[&str]| -> Vec<Key> { keys.iter().map(|key| (*key).into()).collect() };
        let old = keys(&["a", "b", "c"]);
        let moved = |after: &[&str]| match moved(&old, &keys(after)) {
            Some(Change::Moved { item, before }) => {
                Some((item.to_string(), before.map(|key| key.to_string())))
            }
            _ => None,
        };
        let is =
            |item: &str, before: Option<&str>| Some((item.to_owned(), before.map(str::to_owned)));
        assert_eq!(moved(&["b", "c", "a"]), is("a", None));
        assert_eq!(moved(&["c", "a", "b"]), is("c", Some("a")));
        // One line went down, or the other one up. It is the same.
        assert_eq!(moved(&["b", "a", "c"]), is("b", Some("a")));
        assert_eq!(moved(&["a", "b", "c"]), None);
    }
}
