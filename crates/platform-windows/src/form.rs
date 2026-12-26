//! The rows of one page, in cards as in the settings of Windows 11.
//!
//! Rows come and go while the user works. The others stay where they are, so
//! they keep the keyboard and the page keeps its place.

use std::cell::Cell;

use viareto_ui_model::{Control, Key, Row, Section, Surface, Tone};
use windows_core::{IInspectable, Interface, Result};

use crate::field::{Field, Kind, Late, kind};
use crate::list::List;
use crate::native::winui::*;
use crate::ui::{Look, arrange, handler, keep, label, set_visible_text};

/// What a section says before its rows.
struct Head {
    title: TextBlock,
    note: TextBlock,
}

impl Head {
    fn new() -> Result<Head> {
        let title = label("", Look::Strong, Tone::Plain)?;
        title.SetMargin(Thickness {
            Left: 1.0,
            Top: 20.0,
            Right: 0.0,
            Bottom: 2.0,
        })?;
        let level = AutomationHeadingLevel::Level2;
        AutomationProperties::SetHeadingLevel(&title.cast::<DependencyObject>()?, level)?;
        let note = label("", Look::Caption, Tone::Secondary)?;
        note.SetMargin(Thickness {
            Left: 1.0,
            Top: 0.0,
            Right: 0.0,
            Bottom: 4.0,
        })?;
        Ok(Head { title, note })
    }
}

enum Line {
    Field(Field),
    List(List),
}

struct Placed {
    key: Key,
    kind: Kind,
    line: Line,
}

impl Placed {
    fn new(surface: Surface, row: &Row) -> Result<Placed> {
        let line = match Field::new(surface, row)? {
            Some(field) => Line::Field(field),
            None => Line::List(List::new(surface, row)?),
        };
        Ok(Placed {
            key: row.key.clone(),
            kind: kind(&row.control),
            line,
        })
    }

    fn element(&self) -> Result<UIElement> {
        match &self.line {
            Line::Field(field) => field.element(),
            Line::List(list) => list.root.cast(),
        }
    }

    fn set(&mut self, section: &Section, at: usize, late: &mut Late) -> Result<()> {
        let row = &section.rows[at];
        match (&mut self.line, &row.control) {
            (Line::Field(field), _) => field.set(row, late),
            (Line::List(list), Control::Items(items)) => {
                let label = section.has_label_above(at).then_some(row.label.as_str());
                list.set(row, label, items, late)
            }
            // The kinds are the same, see `Body::set`.
            (Line::List(_), _) => Ok(()),
        }
    }
}

/// What stays free above and below the rows of [`Body::show`].
const AROUND: f64 = 8.0;

/// How far a page moves up to have the part from `top` to `bottom` in view. The
/// top counts when there is no room for all of it.
fn way_to(top: f64, bottom: f64, room: f64) -> f64 {
    let down = (bottom - room).max(0.0);
    if top < down { top } else { down }
}

fn reveal(row: &FrameworkElement) -> Result<()> {
    row.StartBringIntoView()?;
    // A row can have nothing for the keyboard, such as a text to read.
    if let Ok(first) = FocusManager::FindFirstFocusableElement(row) {
        first.cast::<UIElement>()?.Focus(FocusState::Keyboard)?;
    }
    Ok(())
}

/// The rows of a page, or of a dialog.
pub struct Body {
    surface: Surface,
    pub panel: StackPanel,
    /// Stands above all rows.
    title: Option<TextBlock>,
    heads: Vec<Head>,
    rows: Vec<Placed>,
}

impl Body {
    /// Without rows, which come with [`Body::set`].
    pub fn new(surface: Surface, title: Option<&str>) -> Result<Body> {
        let panel = StackPanel::new()?;
        panel.SetSpacing(4.0)?;
        let title = match title {
            Some(title) => {
                let block = label(title, Look::Title, Tone::Plain)?;
                block.SetMargin(Thickness {
                    Left: 0.0,
                    Top: 0.0,
                    Right: 0.0,
                    Bottom: 12.0,
                })?;
                let level = AutomationHeadingLevel::Level1;
                AutomationProperties::SetHeadingLevel(&block.cast::<DependencyObject>()?, level)?;
                Some(block)
            }
            None => None,
        };
        Ok(Body {
            surface,
            panel,
            title,
            heads: Vec::new(),
            rows: Vec::new(),
        })
    }

    /// Scrolls to a row and gives it the keyboard.
    pub fn go_to(&self, key: &Key) -> Result<()> {
        let mut rows = self.rows.iter();
        let Some(row) = rows.find(|row| row.key == *key) else {
            return Ok(());
        };
        let row: FrameworkElement = row.element()?.cast()?;
        if row.IsLoaded()? {
            return reveal(&row);
        }
        let is_done = Cell::new(false);
        keep(
            row.Loaded(handler(move |row: &IInspectable, _: &RoutedEventArgs| {
                // The row can come back to the screen later.
                if is_done.replace(true) {
                    return Ok(());
                }
                reveal(&row.cast()?)
            })),
        )
    }

    /// Scrolls as little as it takes to have the rows in view.
    pub fn show(&self, rows: &[Key], scroll: &ScrollViewer) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        // The rows have new texts.
        scroll.UpdateLayout()?;
        let mut edges: Option<(f64, f64)> = None;
        for placed in self.rows.iter().filter(|placed| rows.contains(&placed.key)) {
            let row: FrameworkElement = placed.element()?.cast()?;
            let start = row.TransformToVisual(scroll)?;
            let top = f64::from(start.TransformPoint(Point { X: 0.0, Y: 0.0 })?.Y);
            let bottom = top + row.ActualHeight()?;
            let (first, last) = edges.unwrap_or((top, bottom));
            edges = Some((first.min(top), last.max(bottom)));
        }
        let Some((top, bottom)) = edges else {
            return Ok(());
        };
        let way = way_to(top - AROUND, bottom + AROUND, scroll.ActualHeight()?);
        if way != 0.0 {
            let place = scroll.VerticalOffset()? + way;
            scroll.ChangeViewWithOptionalAnimation(None, Some(place.max(0.0)), None, true)?;
        }
        Ok(())
    }

    /// Brings the page to the state of the description.
    pub fn set(&mut self, sections: &[Section], late: &mut Late) -> Result<()> {
        let mut old = std::mem::take(&mut self.rows);
        let mut wanted: Vec<UIElement> = Vec::new();
        if let Some(title) = &self.title {
            wanted.push(title.cast()?);
        }
        for (at, section) in sections.iter().enumerate() {
            if self.heads.len() <= at {
                self.heads.push(Head::new()?);
            }
            let head = &self.heads[at];
            set_visible_text(&head.title, section.title.as_deref())?;
            set_visible_text(&head.note, section.note.as_deref())?;
            wanted.push(head.title.cast()?);
            wanted.push(head.note.cast()?);
            for (at, row) in section.rows.iter().enumerate() {
                let is_it = |old: &Placed| old.key == row.key && old.kind == kind(&row.control);
                let mut placed = match old.iter().position(is_it) {
                    Some(found) => old.remove(found),
                    None => Placed::new(self.surface, row)?,
                };
                placed.set(section, at, late)?;
                wanted.push(placed.element()?);
                self.rows.push(placed);
            }
        }
        arrange(&self.panel.Children()?, &wanted)
    }
}

#[cfg(test)]
mod tests {
    use super::way_to;

    #[test]
    fn a_page_moves_only_as_far_as_it_has_to() {
        for (top, bottom, expected) in [
            // It is in view.
            (0.0, 100.0, 0.0),
            (20.0, 60.0, 0.0),
            // Below, above, and higher than the window.
            (90.0, 130.0, 30.0),
            (-40.0, -10.0, -40.0),
            (50.0, 300.0, 50.0),
            (-20.0, 300.0, -20.0),
        ] {
            assert_eq!(way_to(top, bottom, 100.0).to_bits(), f64::to_bits(expected));
        }
    }
}
