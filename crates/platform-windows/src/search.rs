//! The search of the settings, above the names of the pages, as the settings of
//! Windows have it. The rows that it finds are in a list below the field.

use std::cell::RefCell;
use std::rc::Rc;

use viareto_ui_model::{Form, Key, Surface, Tone};
use windows_collections::IVector;
use windows_core::{IInspectable, Interface as _, Result};

use crate::list::glass;
use crate::native::winui::*;
use crate::shell::on_main;
use crate::ui::{Look, handler, keep, key_of, label, mark, name, show, text};
use crate::window::{go_to, read};

/// A row that was found, and the page that has it.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Hit {
    page: (Key, String),
    row: (Key, String),
}

impl Hit {
    /// The name of its line in the list.
    fn key(&self) -> Key {
        Key::new(format!("found/{}", self.row.0))
    }

    fn draw(&self) -> Result<ListViewItem> {
        let texts = StackPanel::new()?;
        texts.SetPadding(Thickness {
            Left: 0.0,
            Top: 8.0,
            Right: 0.0,
            Bottom: 8.0,
        })?;
        texts
            .Children()?
            .Append(&label(&self.row.1, Look::Body, Tone::Plain)?)?;
        texts
            .Children()?
            .Append(&label(&self.page.1, Look::Caption, Tone::Secondary)?)?;
        let line = ListViewItem::new()?;
        line.SetContent(&texts)?;
        mark(&line, &self.key())?;
        name(&line, &format!("{}, {}", self.row.1, self.page.1))?;
        Ok(line)
    }
}

fn hits(form: &Form, text: &str) -> Vec<Hit> {
    let found = form.find(text).into_iter();
    found
        .map(|found| Hit {
            page: (found.page.key.clone(), found.page.label.clone()),
            row: (found.row.key.clone(), found.row.label.clone()),
        })
        .collect()
}

/// The list below the field shows only what comes from a source. It opens for
/// lines that are in `Items`, and stays empty.
fn fill(field: &AutoSuggestBox, lines: Vec<ListViewItem>) -> Result<()> {
    let lines = lines.into_iter().map(|line| line.cast().map(Some));
    let lines = lines.collect::<Result<Vec<Option<IInspectable>>>>()?;
    field.SetItemsSource(&IVector::<IInspectable>::from_marshaled(lines)?)
}

/// The field that the control has inside.
fn inner(part: &DependencyObject) -> Option<TextBox> {
    if let Ok(field) = part.cast() {
        return Some(field);
    }
    let count = VisualTreeHelper::GetChildrenCount(part).ok()?;
    (0..count).find_map(|at| inner(&VisualTreeHelper::GetChild(part, at).ok()?))
}

pub struct Finder {
    pub field: AutoSuggestBox,
}

impl Finder {
    pub fn new(surface: Surface) -> Result<Finder> {
        let field = AutoSuggestBox::new()?;
        field.SetQueryIcon(&glass()?)?;
        // The field keeps what the user typed while the arrow keys go through
        // the list.
        field.SetUpdateTextOnSelect(false)?;
        mark(&field, &Key::new("search"))?;
        let found: Rc<RefCell<Vec<Hit>>> = Rc::default();
        let there = found.clone();
        keep(field.TextChanged(handler(
            move |field: &AutoSuggestBox, event: &AutoSuggestBoxTextChangedEventArgs| {
                if event.Reason()? != AutoSuggestionBoxTextChangeReason::UserInput {
                    return Ok(());
                }
                let typed = field.Text()?.to_string_lossy();
                eprintln!("DIAG changed: '{typed}'");
                let known = read(surface, |form| {
                    let empty = form.search.as_ref().map(|search| search.empty.clone());
                    Some((hits(form, &typed), empty.unwrap_or_default()))
                });
                let Some((now, empty)) = known else {
                    return Ok(());
                };
                let mut lines = now.iter().map(Hit::draw).collect::<Result<Vec<_>>>()?;
                if now.is_empty() && !typed.trim().is_empty() {
                    let line = ListViewItem::new()?;
                    line.SetContent(&label(&empty, Look::Body, Tone::Secondary)?)?;
                    name(&line, &empty)?;
                    lines.push(line);
                }
                there.replace(now);
                fill(field, lines)
            },
        )))?;
        // Return without a choice takes the first row. The list and the text of
        // the control can still be those of a moment before, so the field inside
        // it is read.
        keep(field.QuerySubmitted(handler(
            move |field: &AutoSuggestBox, event: &AutoSuggestBoxQuerySubmittedEventArgs| {
                let chosen = event.ChosenSuggestion().ok();
                eprintln!(
                    "DIAG submitted: chosen {}, control {:?}, inner {:?}",
                    chosen.is_some(),
                    field.Text()?,
                    inner(&field.cast()?).map(|inner| inner.Text().map(|t| t.to_string_lossy()))
                );
                let hit = match &chosen {
                    Some(line) => {
                        let key = key_of(line);
                        let found = found.borrow();
                        found.iter().find(|hit| Some(hit.key()) == key).cloned()
                    }
                    None => {
                        let inner = inner(&field.cast()?).map(|inner| inner.Text());
                        let typed = inner.unwrap_or_else(|| field.Text())?;
                        let typed = typed.to_string_lossy();
                        read(surface, |form| hits(form, &typed).into_iter().next())
                    }
                };
                let Some(hit) = hit else { return Ok(()) };
                field.SetText(&text(""))?;
                fill(field, Vec::new())?;
                found.borrow_mut().clear();
                // The field takes the keyboard back at the end of this event.
                on_main(move || go_to(surface, hit.page.0, hit.row.0));
                Ok(())
            },
        )))?;
        Ok(Finder { field })
    }

    /// Brings the texts to the state of the form.
    pub fn set(&self, form: &Form) -> Result<()> {
        show(&self.field, form.search.is_some())?;
        let Some(search) = &form.search else {
            return Ok(());
        };
        self.field.SetPlaceholderText(&text(&search.label))?;
        name(&self.field, &search.label)
    }
}
