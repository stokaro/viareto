//! The entries of the picker: icons in rows, or a list of names.
//!
//! The entries are the buttons that Windows has in its own bars. The one that
//! Return opens has the look of the button that Return presses in a dialog.
//! The list scrolls.

use std::cell::Cell;

use viareto_ui_model::{Key, Layout, Picker, PickerEntry, Point, Size, Surface, Tone};
use windows_core::{IInspectable, Interface, Result};

use crate::field;
use crate::native::winui::*;
use crate::shell::press;
use crate::ui::{
    Look, handler, has_focus, keep, label, mark, name, resource, set_look, set_on_accent, text,
    text_scale, tooltip, xaml,
};
use crate::{images, menu};

const SURFACE: Surface = Surface::Picker;
/// The space between two entries.
const SPACE: f64 = 2.0;
/// The space between the rows, and between the icon and the texts.
const GAP: f64 = 8.0;
const INSIDE: f64 = 2.0;
/// Around the icon and the texts of an entry in a row.
const PADDING: Thickness = Thickness {
    Left: 4.0,
    Top: 4.0,
    Right: 4.0,
    Bottom: 7.0,
};
/// The least width of an entry in a row. Its name needs it.
const NARROWEST: f64 = 84.0;
/// The width of the list.
const LIST: f64 = 380.0;
/// So many entries of a list always show, on the smallest screen too.
const LEAST: f64 = 3.0;

struct Entry {
    button: Button,
    name: TextBlock,
    /// The keys, and what a list has after the name.
    remarks: Vec<TextBlock>,
    is_marked: Cell<bool>,
}

pub struct Choices {
    pub view: StackPanel,
    list: Option<(ScrollViewer, StackPanel)>,
    entries: Vec<Entry>,
    in_row: usize,
    /// The size of an icon, and the width of an entry or the height of a line.
    icon: f64,
    side: f64,
    /// How many entries there is room for.
    room: usize,
    /// The size with all entries. It stays when the user looks for one.
    full: (f64, f64),
}

impl Choices {
    pub fn new() -> Result<Choices> {
        let view = StackPanel::new()?;
        view.SetSpacing(GAP)?;
        Ok(Choices {
            view,
            list: None,
            entries: Vec::new(),
            in_row: 1,
            icon: 0.0,
            side: 0.0,
            room: 0,
            full: (0.0, 0.0),
        })
    }

    /// How many entries stand side by side.
    pub fn in_row(&self) -> usize {
        self.in_row
    }

    pub fn button(&self, at: usize) -> Option<&Button> {
        self.entries.get(at).map(|entry| &entry.button)
    }

    pub fn focused(&self) -> Option<usize> {
        let mut entries = self.entries.iter();
        entries.position(|entry| has_focus(&entry.button))
    }

    /// Shows the entries of a picker that may be `space` wide. `pointed` hears
    /// of the pointer over one of them.
    pub fn fill(
        &mut self,
        picker: &Picker,
        old: Option<&Picker>,
        space: f64,
        pointed: fn(&Key),
    ) -> Result<()> {
        let (icon, side) = sizes(picker);
        let in_row = match picker.layout {
            Layout::Row => ((space + SPACE) / (side + SPACE)) as usize,
            Layout::List => 1,
        };
        let in_row = in_row.clamp(1, picker.entries.len().max(1));
        // A screen reader would read a new entry with the keyboard again.
        let look = |picker: &Picker| (picker.icon_size, picker.show_names, picker.layout);
        let stays =
            old.is_some_and(|old| old.entries == picker.entries && look(old) == look(picker));
        let is_same = (self.in_row, self.side.to_bits()) == (in_row, side.to_bits());
        if !stays || !is_same {
            (self.in_row, self.icon, self.side) = (in_row, icon, side);
            let entries = picker.entries.iter();
            self.entries = entries
                .map(|entry| Entry::new(entry, picker, icon, side, pointed))
                .collect::<Result<_>>()?;
            match picker.layout {
                Layout::Row => self.fill_rows()?,
                Layout::List => self.fill_list(space)?,
            }
        }
        self.room = picker.room();
        let is_full = picker.entries.len() >= self.room;
        let (width, height) = if is_full { (0.0, 0.0) } else { self.full };
        self.view.SetMinWidth(width)?;
        // A list has its height from the number of the entries.
        let is_list = self.list.is_some();
        self.view.SetMinHeight(if is_list { 0.0 } else { height })?;
        self.shrink(0.0)
    }

    fn fill_rows(&mut self) -> Result<()> {
        self.list = None;
        self.view.Children()?.Clear()?;
        for entries in self.entries.chunks(self.in_row) {
            let row = field::line(SPACE)?;
            row.SetHorizontalAlignment(HorizontalAlignment::Center)?;
            for entry in entries {
                row.Children()?.Append(&entry.button)?;
            }
            self.view.Children()?.Append(&row)?;
        }
        Ok(())
    }

    fn fill_list(&mut self, space: f64) -> Result<()> {
        if self.list.is_none() {
            let rows = StackPanel::new()?;
            let scroll: ScrollViewer = xaml(
                "<ScrollViewer HorizontalScrollMode='Disabled' \
                 HorizontalScrollBarVisibility='Disabled' VerticalScrollBarVisibility='Auto' \
                 IsTabStop='False'/>",
            )?;
            scroll.SetContent(&rows)?;
            scroll.SetMinWidth((LIST * text_scale()).min(space))?;
            self.view.Children()?.Clear()?;
            self.view.Children()?.Append(&scroll)?;
            self.list = Some((scroll, rows));
        }
        if let Some((scroll, rows)) = &self.list {
            rows.Children()?.Clear()?;
            for entry in &self.entries {
                rows.Children()?.Append(&entry.button)?;
            }
            scroll.ChangeViewWithOptionalAnimation(None, Some(0.0), None, true)?;
        }
        Ok(())
    }

    /// Notes the size with all entries, once the window has been measured.
    pub fn note_size(&mut self) -> Result<()> {
        if self.entries.len() >= self.room {
            let size = self.view.DesiredSize()?;
            self.full = (f64::from(size.Width), f64::from(size.Height));
        }
        Ok(())
    }

    /// Makes the list shorter by this much than it would be, as far as it can
    /// be.
    pub fn shrink(&self, by: f64) -> Result<()> {
        let Some((scroll, _)) = &self.list else {
            return Ok(());
        };
        let all = self.room as f64;
        let height = (all * self.side - by).max(LEAST.min(all) * self.side);
        scroll.SetHeight(height)
    }

    /// Whether the user can choose any of them.
    pub fn enable(&self, on: bool) -> Result<()> {
        for entry in &self.entries {
            entry.button.SetIsEnabled(on)?;
        }
        Ok(())
    }

    /// Marks the entry that Return opens.
    pub fn mark(&self, home: Option<usize>) -> Result<()> {
        for (at, entry) in self.entries.iter().enumerate() {
            entry.mark(home == Some(at))?;
        }
        Ok(())
    }

    /// The entry with the mark.
    #[cfg(feature = "probe")]
    pub fn marked(&self) -> Option<Key> {
        let mut entries = self.entries.iter();
        let entry = entries.find(|entry| entry.is_marked.get())?;
        crate::ui::key_of(&entry.button)
    }

    /// Scrolls the list so that an entry is in view.
    pub fn show(&self, at: usize) -> Result<()> {
        let Some((scroll, _)) = &self.list else {
            return Ok(());
        };
        let (from, page) = (scroll.VerticalOffset()?, scroll.Height()?);
        let top = at as f64 * self.side;
        let to = from.min(top).max(top + self.side - page);
        if (to - from).abs() > 0.5 {
            scroll.ChangeViewWithOptionalAnimation(None, Some(to), None, true)?;
        }
        Ok(())
    }

    /// The entry at a point of the element around everything.
    pub fn at(&self, (x, y): Point, root: &Grid) -> Option<Key> {
        let has = |entry: &Entry| -> Result<bool> {
            let corner = entry.button.TransformToVisual(root)?;
            let corner = corner.TransformPoint(crate::native::winui::Point::default())?;
            let (x, y) = (x - f64::from(corner.X), y - f64::from(corner.Y));
            let (width, height) = (entry.button.ActualWidth()?, entry.button.ActualHeight()?);
            Ok((0.0..width).contains(&x) && (0.0..height).contains(&y))
        };
        let mut entries = self.entries.iter();
        let entry = entries.find(|entry| has(entry).unwrap_or_default())?;
        crate::ui::key_of(&entry.button)
    }

    /// The middle of the icon of an entry, from the upper left corner of the
    /// entries, which are this wide. The window has been measured, but it has
    /// no layout yet.
    pub fn middle(&self, at: usize, width: f64) -> Result<Option<Point>> {
        let Some(entry) = self.entries.get(at) else {
            return Ok(None);
        };
        if let Some((scroll, _)) = &self.list {
            // It is scrolled as far as it has to be for this entry.
            let page = scroll.Height()?;
            let from = ((at + 1) as f64 * self.side - page).max(0.0);
            let y = (at as f64 + 0.5) * self.side - from;
            return Ok(Some((LINE.Left + self.icon / 2.0, y)));
        }
        let (row, column) = (at / self.in_row, at % self.in_row);
        let in_row = (self.entries.len() - row * self.in_row).min(self.in_row);
        let wide = in_row as f64 * (self.side + SPACE) - SPACE;
        let high = f64::from(entry.button.DesiredSize()?.Height);
        let keys = match entry.remarks.first() {
            Some(keys) => f64::from(keys.DesiredSize()?.Height),
            None => 0.0,
        };
        let x = (width - wide) / 2.0 + column as f64 * (self.side + SPACE) + self.side / 2.0;
        let y = row as f64 * (high + GAP) + PADDING.Top + keys + INSIDE + self.icon / 2.0;
        Ok(Some((x, y)))
    }
}

/// Around the icon and the texts of a line of the list.
const LINE: Thickness = Thickness {
    Left: 10.0,
    Top: 0.0,
    Right: 14.0,
    Bottom: 0.0,
};

/// The size of the icons, and the width of an entry in a row or the height of
/// a line of the list.
fn sizes(picker: &Picker) -> (f64, f64) {
    let icon: f64 = match (picker.layout, picker.icon_size) {
        (Layout::Row, Size::Small) => 48.0,
        (Layout::Row, Size::Medium) => 64.0,
        (Layout::Row, Size::Large) => 96.0,
        (Layout::List, Size::Small) => 20.0,
        (Layout::List, Size::Medium) => 24.0,
        (Layout::List, Size::Large) => 32.0,
    };
    let side = match picker.layout {
        Layout::Row => (icon + 20.0).max(NARROWEST * text_scale()),
        Layout::List => (icon + 12.0).max(20.0 * text_scale() + 12.0),
    };
    (icon, side)
}

/// A text in one line.
fn line(content: &str, look: Look, tone: Tone) -> Result<TextBlock> {
    let block = label(content, look, tone)?;
    block.SetTextWrapping(TextWrapping::NoWrap)?;
    block.SetTextTrimming(TextTrimming::CharacterEllipsis)?;
    block.SetVerticalAlignment(VerticalAlignment::Center)?;
    Ok(block)
}

impl Entry {
    fn new(
        entry: &PickerEntry,
        picker: &Picker,
        icon: f64,
        side: f64,
        pointed: fn(&Key),
    ) -> Result<Entry> {
        let picture = images::picture(&entry.icon, entry.badge.as_ref(), icon)?;
        let keys = entry.keys();
        let hint = line(&keys.join("  "), Look::Caption, Tone::Secondary)?;
        let button = Button::new()?;
        let (words, mut remarks) = match picker.layout {
            Layout::Row => {
                let face = StackPanel::new()?;
                face.SetSpacing(INSIDE)?;
                let words = line(&entry.name, Look::Caption, Tone::Plain)?;
                // The pointer is on the icon, and the keys are not below it.
                for part in [hint.cast()?, picture, words.cast::<FrameworkElement>()?] {
                    part.SetHorizontalAlignment(HorizontalAlignment::Center)?;
                    face.Children()?.Append(&part)?;
                }
                if !picker.show_names {
                    face.Children()?.RemoveAtEnd()?;
                }
                button.SetPadding(PADDING)?;
                button.SetWidth(side)?;
                button.SetContent(&face)?;
                (words, Vec::new())
            }
            Layout::List => {
                let face: Grid = xaml(
                    "<Grid ColumnSpacing='10'><Grid.ColumnDefinitions>\
                     <ColumnDefinition Width='Auto'/><ColumnDefinition Width='*'/>\
                     <ColumnDefinition Width='Auto'/><ColumnDefinition Width='Auto' MinWidth='24'/>\
                     </Grid.ColumnDefinitions></Grid>",
                )?;
                let words = line(&entry.name, Look::Body, Tone::Plain)?;
                let detail = entry.detail.as_deref().unwrap_or_default();
                let detail = line(detail, Look::Caption, Tone::Secondary)?;
                detail.SetMaxWidth(140.0 * text_scale())?;
                hint.SetHorizontalAlignment(HorizontalAlignment::Right)?;
                let parts: [FrameworkElement; 4] =
                    [picture, words.cast()?, detail.cast()?, hint.cast()?];
                for (column, part) in (0..).zip(parts) {
                    Grid::SetColumn(&part, column)?;
                    face.Children()?.Append(&part)?;
                }
                button.SetPadding(LINE)?;
                button.SetHeight(side)?;
                button.SetHorizontalAlignment(HorizontalAlignment::Stretch)?;
                button.SetHorizontalContentAlignment(HorizontalAlignment::Stretch)?;
                button.SetContent(&face)?;
                (words, vec![detail])
            }
        };
        remarks.insert(0, hint);
        button.SetStyle(&resource::<Style>("SubtleButtonStyle")?)?;
        // The color says the same.
        button.SetUseSystemFocusVisuals(false)?;
        mark(&button, &entry.key)?;
        name(&button, &entry.label)?;
        // A screen reader says the keys after the name.
        let spoken = text(&keys.join(", "));
        AutomationProperties::SetAcceleratorKey(&button.cast::<DependencyObject>()?, &spoken)?;
        if let Some(words) = picker.tooltip(entry) {
            tooltip(&button, words)?;
        }
        let key = entry.key.clone();
        keep(
            button.Click(handler(move |_: &IInspectable, _: &RoutedEventArgs| {
                press(SURFACE, &key);
                Ok(())
            })),
        )?;
        let key = entry.key.clone();
        keep(button.PointerMoved(handler(
            move |_: &IInspectable, _: &PointerRoutedEventArgs| {
                pointed(&key);
                Ok(())
            },
        )))?;
        if !entry.menu.is_empty() {
            button.SetContextFlyout(&menu::menu(SURFACE, &entry.menu, Vec::new())?)?;
        }
        Ok(Entry {
            button,
            name: words,
            remarks,
            is_marked: Cell::new(false),
        })
    }

    fn mark(&self, is_marked: bool) -> Result<()> {
        if self.is_marked.replace(is_marked) == is_marked {
            return Ok(());
        }
        let style = if is_marked {
            "AccentButtonStyle"
        } else {
            "SubtleButtonStyle"
        };
        self.button.SetStyle(&resource::<Style>(style)?)?;
        let look = if self.is_line() {
            Look::Body
        } else {
            Look::Caption
        };
        if is_marked {
            set_on_accent(&self.name, look)?;
        } else {
            set_look(&self.name, look, Tone::Plain)?;
        }
        for remark in &self.remarks {
            if is_marked {
                set_on_accent(remark, Look::Caption)?;
            } else {
                set_look(remark, Look::Caption, Tone::Secondary)?;
            }
        }
        Ok(())
    }

    /// Whether it is a line of a list, which has a place for a remark.
    fn is_line(&self) -> bool {
        self.remarks.len() > 1
    }
}
