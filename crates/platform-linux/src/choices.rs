//! The entries of the picker: icons in rows, or a list of names.
//!
//! GTK has no control for either that a key, a click and a menu of its own
//! belong to for each entry, so both are flat buttons. The list looks like a
//! menu and scrolls. The entry that Return opens has the color of the button
//! that Return presses in a dialog.

use adw::prelude::*;
use gtk::{Align, graphene, pango};
use viareto_ui_model::{Layout, Picker, PickerEntry, Point, Size, Surface};

use crate::field::{has_focus, label, name, scaled};
use crate::menu::{self, Menu};
use crate::shell::press_with;
use crate::{images, keys};

const SURFACE: Surface = Surface::Picker;
pub const SPACE: i32 = 4;
/// The width of the list.
const WIDTH: i32 = 360;
/// So many entries of a list always show, on the smallest screen too.
const LEAST: i32 = 3;

pub struct Choices {
    pub view: gtk::Box,
    /// The rows of the list, which scroll.
    list: Option<(gtk::ScrolledWindow, gtk::Box)>,
    cells: Vec<gtk::Button>,
    pictures: Vec<gtk::Widget>,
    in_row: usize,
    /// The size with all entries. It stays when the user looks for one.
    full: (i32, i32),
}

impl Choices {
    pub fn new() -> Choices {
        let view = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .build();
        Choices {
            view,
            list: None,
            cells: Vec::new(),
            pictures: Vec::new(),
            in_row: 1,
            full: (-1, -1),
        }
    }

    pub fn cells(&self) -> &[gtk::Button] {
        &self.cells
    }

    /// How many entries stand side by side.
    pub fn in_row(&self) -> usize {
        self.in_row
    }

    pub fn focused(&self) -> Option<usize> {
        self.cells.iter().position(WidgetExt::has_focus)
    }

    /// The middle of the icon of an entry, in the coordinates of a widget
    /// around it. `None` before GTK has given the entry its place.
    pub fn middle(&self, at: usize, of: &impl IsA<gtk::Widget>) -> Option<Point> {
        let picture = self.pictures.get(at)?;
        let bounds = picture.compute_bounds(of)?;
        let is_there = bounds.width() > 0.0 && bounds.height() > 0.0;
        let middle = bounds.center();
        is_there.then(|| (f64::from(middle.x()), f64::from(middle.y())))
    }

    /// The entry at a point of a widget around it.
    pub fn at(&self, point: Point, of: &impl IsA<gtk::Widget>) -> Option<usize> {
        let point = graphene::Point::new(point.0 as f32, point.1 as f32);
        let has = |widget: &gtk::Widget| {
            let bounds = widget.compute_bounds(of);
            bounds.is_some_and(|bounds| bounds.contains_point(&point))
        };
        // An entry that is scrolled out of view is not there.
        has(self.view.upcast_ref()).then_some(())?;
        self.cells.iter().position(|cell| has(cell.upcast_ref()))
    }

    /// Shows the entries of a picker that may be `space` wide.
    pub fn fill(&mut self, picker: &Picker, old: Option<&Picker>, space: i32) {
        let width = scaled(icon_size(picker) + 20);
        let fitting = match picker.layout {
            Layout::Row => space / (width + SPACE),
            Layout::List => 1,
        };
        let in_row = usize::try_from(fitting).unwrap_or(1);
        let in_row = in_row.clamp(1, picker.entries.len().max(1));
        // A screen reader would read a new entry with the focus once more.
        let look = |picker: &Picker| (picker.icon_size, picker.show_names, picker.layout);
        let stays =
            old.is_some_and(|old| old.entries == picker.entries && look(old) == look(picker));
        if stays && self.in_row == in_row {
            return;
        }
        self.in_row = in_row;
        // GTK gives the focus of a removed control to the one after it. In a
        // hidden window it does so after the next picture, whatever has got
        // the focus since.
        if let Some(root) = self.view.root().filter(|_| has_focus(&self.view)) {
            root.set_focus(None::<&gtk::Widget>);
        }
        let cells = picker.entries.iter();
        let cells = cells.map(|entry| cell(entry, picker, width));
        (self.cells, self.pictures) = cells.unzip();
        match picker.layout {
            Layout::Row => self.fill_rows(),
            Layout::List => self.fill_list(space),
        }
    }

    fn clear(&mut self) {
        self.list = None;
        while let Some(child) = self.view.first_child() {
            self.view.remove(&child);
        }
    }

    fn fill_rows(&mut self) {
        self.clear();
        for cells in self.cells.chunks(self.in_row) {
            let row = gtk::Box::builder()
                .spacing(SPACE)
                .halign(Align::Center)
                .build();
            for cell in cells {
                row.append(cell);
            }
            self.view.append(&row);
        }
    }

    fn fill_list(&mut self, space: i32) {
        if self.list.is_none() {
            self.clear();
            let rows = gtk::Box::new(gtk::Orientation::Vertical, 0);
            // It follows the focus by the places from the last picture, and is
            // wrong when several keys come before the next one.
            let port = gtk::Viewport::builder()
                .scroll_to_focus(false)
                .child(&rows)
                .build();
            let scroll = gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .propagate_natural_height(true)
                .width_request(scaled(WIDTH).min(space))
                .child(&port)
                .build();
            // The arrows go from entry to entry and not to the scroll bar.
            scroll.set_focusable(false);
            self.view.append(&scroll);
            self.list = Some((scroll, rows));
        }
        if let Some((scroll, rows)) = &self.list {
            while let Some(child) = rows.first_child() {
                rows.remove(&child);
            }
            for cell in &self.cells {
                rows.append(cell);
            }
            scroll.vadjustment().set_value(0.0);
        }
    }

    /// Lets the view be as high as its entries are. While the user looks for
    /// one, the view keeps the size that it has with all of them, so that the
    /// window does not jump with every letter.
    pub fn stretch(&self, picker: &Picker) {
        let is_full = picker.entries.len() >= picker.room();
        let (width, height) = if is_full { (-1, -1) } else { self.full };
        self.view.set_size_request(width, height);
        if let Some((scroll, _)) = self.list.as_ref().filter(|_| is_full) {
            scroll.set_max_content_height(-1);
        }
    }

    /// Makes the list shorter by this much, as far as it can be.
    pub fn shrink(&self, by: i32) {
        if let Some((scroll, rows)) = &self.list {
            let height = rows.measure(gtk::Orientation::Vertical, -1).1;
            scroll.set_max_content_height((height - by).max(LEAST * self.line()));
        }
    }

    /// Notes the size with all entries.
    pub fn note_size(&mut self, picker: &Picker) {
        if picker.entries.len() >= picker.room() {
            let width = self.view.measure(gtk::Orientation::Horizontal, -1).1;
            let height = self.view.measure(gtk::Orientation::Vertical, width).1;
            self.full = (width, height);
        }
    }

    /// The height of an entry of the list.
    fn line(&self) -> i32 {
        let first = self.cells.first();
        let height = first.map(|cell| cell.measure(gtk::Orientation::Vertical, -1).1);
        height.unwrap_or(1).max(1)
    }

    /// Where the list has to stand so that this entry is in view. `None` when
    /// it is.
    pub fn scrolls_to(&self, at: usize) -> Option<(gtk::Adjustment, f64)> {
        let (scroll, _) = self.list.as_ref()?;
        comes_into_view(scroll, at, self.line())
    }
}

/// Where a list of lines with the same height has to stand so that one of them
/// is in view.
pub fn comes_into_view(
    scroll: &gtk::ScrolledWindow,
    line: usize,
    height: i32,
) -> Option<(gtk::Adjustment, f64)> {
    let place = scroll.vadjustment();
    let height = f64::from(height);
    let top = line as f64 * height;
    let (value, page) = (place.value(), place.page_size());
    let to = value.min(top).max(top + height - page);
    ((to - value).abs() > 0.5).then_some((place, to))
}

fn icon_size(picker: &Picker) -> i32 {
    match (picker.layout, picker.icon_size) {
        (Layout::Row, Size::Small) => 48,
        (Layout::Row, Size::Medium) => 64,
        (Layout::Row, Size::Large) => 96,
        (Layout::List, Size::Small) => 20,
        (Layout::List, Size::Medium) => 24,
        (Layout::List, Size::Large) => 32,
    }
}

/// An entry, and its icon.
fn cell(entry: &PickerEntry, picker: &Picker, width: i32) -> (gtk::Button, gtk::Widget) {
    let keys = entry.keys();
    let picture = images::picture(&entry.icon, entry.badge.as_ref(), icon_size(picker));
    let hint = gtk::Label::builder()
        .label(keys.join("  "))
        .css_classes(["caption", "dim-label"])
        .build();
    let text = gtk::Label::builder()
        .label(&entry.name)
        .ellipsize(pango::EllipsizeMode::End)
        // The button has the width, and not the name.
        .width_chars(1)
        .hexpand(true)
        .build();
    let button = gtk::Button::new();
    button.set_tooltip_text(picker.tooltip(entry));
    match picker.layout {
        Layout::Row => {
            let face = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(2)
                .build();
            // The pointer is on the icon, and the keys are not below it.
            face.append(&hint);
            picture.set_halign(Align::Center);
            face.append(&picture);
            if picker.show_names {
                text.set_max_width_chars(1);
                text.add_css_class("caption");
                face.append(&text);
            }
            button.set_child(Some(&face));
            button.set_width_request(width);
            button.set_css_classes(&["flat", "viareto-entry"]);
        }
        Layout::List => {
            let face = gtk::Box::builder().spacing(10).build();
            face.append(&picture);
            text.set_xalign(0.0);
            face.append(&text);
            if let Some(detail) = &entry.detail {
                let detail = gtk::Label::builder()
                    .label(detail)
                    .ellipsize(pango::EllipsizeMode::End)
                    .css_classes(["caption", "dim-label"])
                    .build();
                face.append(&detail);
            }
            hint.set_width_chars(4);
            hint.set_xalign(1.0);
            // Room for the scroll bar, which lies over the entries.
            hint.set_margin_end(6);
            face.append(&hint);
            button.set_child(Some(&face));
            button.set_css_classes(&["flat", "viareto-entry", "viareto-line"]);
        }
    }
    name(&button, &entry.key);
    label(&button, &entry.label);
    // A screen reader says the keys after the name.
    let spoken = keys.join(", ");
    button.update_property(&[gtk::accessible::Property::Description(&spoken)]);
    let key = entry.key.clone();
    button.connect_clicked(move |_| press_with(SURFACE, &key, keys::held()));
    if !entry.menu.is_empty() {
        let menu = Menu::new(SURFACE, &entry.menu, Vec::new());
        menu.attach(&button);
        menu::on_right_click(&button, &menu.model);
    }
    (button, picture)
}
