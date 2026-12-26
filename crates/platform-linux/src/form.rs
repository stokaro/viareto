//! The rows of one page, in boxed lists as in the settings of GNOME.
//!
//! A list that the user edits cannot be a row of another list, so it is a
//! block of its own between the rows around it.

use adw::prelude::*;
use gtk::glib;
use viareto_ui_model::{Control, Items, Key, Row, Section, Surface};

use crate::field::{Field, Kind, Late, kind, name};
use crate::list::List;

/// What stands between two titles.
#[derive(Debug, PartialEq)]
enum Block<'a> {
    Rows(Vec<&'a Row>),
    List(&'a Row, &'a Items),
}

#[derive(Debug, PartialEq)]
struct Part<'a> {
    title: Option<&'a str>,
    note: Option<&'a str>,
    block: Block<'a>,
}

/// Divides the sections into blocks.
fn parts(sections: &[Section]) -> Vec<Part<'_>> {
    let mut parts: Vec<Part<'_>> = Vec::new();
    for section in sections {
        let mut title = section.title.as_deref();
        let mut note = section.note.as_deref();
        let mut is_open = false;
        for row in &section.rows {
            if let Control::Items(items) = &row.control {
                parts.push(Part {
                    title: title.take().or_else(|| {
                        let is_new = section.title.as_ref() != Some(&row.label);
                        is_new.then_some(row.label.as_str())
                    }),
                    note: note
                        .take()
                        .or(row.problem.as_deref())
                        .or(row.help.as_deref()),
                    block: Block::List(row, items),
                });
                is_open = false;
                continue;
            }
            if is_open
                && let Some(Part {
                    block: Block::Rows(rows),
                    ..
                }) = parts.last_mut()
            {
                rows.push(row);
                continue;
            }
            parts.push(Part {
                title: title.take(),
                note: note.take(),
                block: Block::Rows(vec![row]),
            });
            is_open = true;
        }
    }
    parts
}

/// The controls of a page. Two descriptions with the same shape are drawn by
/// the same widgets.
pub type Shape = Vec<Vec<(Key, Kind)>>;

pub fn shape(sections: &[Section]) -> Shape {
    let of = |row: &Row| (row.key.clone(), kind(&row.control));
    parts(sections)
        .iter()
        .map(|part| match &part.block {
            Block::Rows(rows) => rows.iter().map(|row| of(row)).collect(),
            Block::List(row, _) => vec![of(row)],
        })
        .collect()
}

enum Content {
    Rows(Vec<Field>),
    List(List),
}

/// A page, drawn.
pub struct Body {
    pub surface: Surface,
    pub root: gtk::ScrolledWindow,
    pub shape: Shape,
    groups: Vec<(adw::PreferencesGroup, Content)>,
}

impl Body {
    /// Draws the widgets. They have no values before [`Body::set`].
    pub fn new(surface: Surface, sections: &[Section]) -> Body {
        // The measures are those of `AdwPreferencesPage`, which cannot take a
        // group between two others.
        let all = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(24)
            .margin_top(24)
            .margin_bottom(24)
            .margin_start(12)
            .margin_end(12)
            .build();
        let groups: Vec<_> = parts(sections)
            .iter()
            .map(|part| {
                let group = adw::PreferencesGroup::new();
                all.append(&group);
                let content = match &part.block {
                    Block::Rows(rows) => {
                        let fields: Vec<Field> = rows
                            .iter()
                            .filter_map(|row| Field::new(surface, row))
                            .collect();
                        for field in &fields {
                            group.add(field.widget());
                        }
                        Content::Rows(fields)
                    }
                    Block::List(row, _) => {
                        let list = List::new(surface, row);
                        group.add(&list.root);
                        Content::List(list)
                    }
                };
                (group, content)
            })
            .collect();
        let clamp = adw::Clamp::builder()
            .maximum_size(640)
            .tightening_threshold(480)
            .child(&all)
            .build();
        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .vexpand(true)
            .child(&clamp)
            .build();
        Body {
            surface,
            root,
            shape: shape(sections),
            groups,
        }
    }

    /// Adds the rows that are new at the end of the page, and says whether that
    /// is all that differs. The widgets that are there stay: a screen reader
    /// would read a new one with the focus once more.
    pub fn grow(&mut self, sections: &[Section]) -> bool {
        let new = shape(sections);
        let parts = parts(sections);
        let (Some((short, above)), Some((long, same))) =
            (self.shape.split_last(), new.split_last())
        else {
            return false;
        };
        if above != same || !long.starts_with(short) {
            return false;
        }
        let (Some((group, Content::Rows(fields))), Some(Block::Rows(rows))) =
            (self.groups.last_mut(), parts.last().map(|part| &part.block))
        else {
            return false;
        };
        for row in &rows[short.len()..] {
            if let Some(field) = Field::new(self.surface, row) {
                group.add(field.widget());
                fields.push(field);
            }
        }
        self.shape = new;
        true
    }

    /// Brings a page of the same shape to the state of the description.
    pub fn set(&mut self, sections: &[Section], late: &mut Late) {
        for ((group, content), part) in self.groups.iter_mut().zip(parts(sections)) {
            group.set_title(&glib::markup_escape_text(part.title.unwrap_or_default()));
            let note = part.note.map(glib::markup_escape_text);
            group.set_description(note.as_deref());
            match (content, part.block) {
                (Content::Rows(fields), Block::Rows(rows)) => {
                    for (field, row) in fields.iter_mut().zip(rows) {
                        field.set(row, late);
                    }
                }
                (Content::List(list), Block::List(row, items)) => list.set(row, items, late),
                _ => {}
            }
        }
    }
}

/// Finds a control below a widget by its key.
pub fn find(root: &impl IsA<gtk::Widget>, key: &str) -> Option<gtk::Widget> {
    let root = root.as_ref();
    if root.widget_name() == key {
        return Some(root.clone());
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = find(&widget, key) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// The control with the focus: its key, and the cursor in a text.
pub struct Focus {
    key: String,
    cursor: Option<i32>,
}

impl Focus {
    pub fn of(root: &impl IsA<gtk::Root>) -> Option<Focus> {
        let widget = root.as_ref().focus()?;
        let cursor = widget
            .dynamic_cast_ref::<gtk::Editable>()
            .map(EditableExt::position);
        // The focus is on a part of the control, which has no name.
        let mut at = Some(widget);
        while let Some(widget) = at {
            let name = widget.widget_name();
            // A widget without a name of its own has that of its class.
            if name != widget.type_().name() && !name.is_empty() {
                return Some(Focus {
                    key: name.into(),
                    cursor,
                });
            }
            at = widget.parent();
        }
        None
    }

    #[cfg(feature = "probe")]
    pub fn into_parts(self) -> (String, Option<i32>) {
        (self.key, self.cursor)
    }

    pub fn restore(&self, root: &impl IsA<gtk::Widget>) {
        let Some(widget) = find(root, &self.key) else {
            return;
        };
        if let (Some(cursor), Some(text)) = (self.cursor, widget.dynamic_cast_ref::<gtk::Entry>()) {
            text.grab_focus_without_selecting();
            text.set_position(cursor);
        } else {
            widget.grab_focus();
        }
    }
}

/// Marks a widget that is not a control, for the shell itself.
pub fn mark(widget: &impl IsA<gtk::Widget>, text: &str) {
    name(widget, &Key::new(text));
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_ui_model::{Section, TextField};

    fn text(key: &str) -> Row {
        Row::new(key, key, Control::Text(TextField::default()))
    }

    fn list(key: &str) -> Row {
        Row::new(key, key, Control::Items(Items::default()))
    }

    #[test]
    fn a_list_stands_between_the_rows_around_it() {
        let sections = [
            Section::new(vec![text("a"), text("b"), list("c"), text("d")])
                .title("First")
                .note("About it"),
            Section::new(vec![list("e")]).title("Second"),
        ];
        let parts = parts(&sections);
        let seen: Vec<_> = parts
            .iter()
            .map(|part| {
                let keys: Vec<&str> = match &part.block {
                    Block::Rows(rows) => rows.iter().map(|row| row.key.as_str()).collect(),
                    Block::List(row, _) => vec![row.key.as_str()],
                };
                (part.title, part.note, keys)
            })
            .collect();
        assert_eq!(
            seen,
            [
                (Some("First"), Some("About it"), vec!["a", "b"]),
                (Some("c"), None, vec!["c"]),
                (None, None, vec!["d"]),
                (Some("Second"), None, vec!["e"]),
            ]
        );
    }

    #[test]
    fn the_shape_is_about_the_controls_and_not_their_values() {
        let one = [Section::new(vec![Row::new(
            "a",
            "A",
            Control::Switch(true),
        )])];
        let two = [Section::new(vec![
            Row::new("a", "Other", Control::Switch(false)).help("More"),
        ])];
        let three = [Section::new(vec![text("a")])];
        assert_eq!(shape(&one), shape(&two));
        assert_ne!(shape(&one), shape(&three));
    }
}
