//! The list of the waiting links in the picker: a check box for each, one for
//! all of them, and the buttons below. It stays the same list while links
//! come and go, so that neither the place in it nor the focus is lost.

use adw::prelude::*;
use gtk::{Align, pango};
use viareto_ui_model::{Change, Check, Key, Spot, Surface, Waiting, WaitingLink};

use crate::field::{Buttons, has_focus, label, name, scaled};
use crate::shell::change;

/// So many links show at once. The half says that there are more.
const MOST: f64 = 6.5;
/// So many always show, on the smallest screen too.
const LEAST: f64 = 2.0;
const WIDTH: i32 = 480;
/// The names of the buttons that fit next to each other, in characters.
const IN_ROW: usize = 56;

struct Line {
    key: Key,
    check: gtk::CheckButton,
    detail: gtk::Label,
}

pub struct Links {
    pub view: gtk::Box,
    all: gtk::CheckButton,
    scroll: gtk::ScrolledWindow,
    rows: gtk::Box,
    lines: Vec<Line>,
    buttons: Buttons,
}

impl Links {
    pub fn new(surface: Surface, all: &Key, room: i32) -> Links {
        let view = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .width_request(scaled(WIDTH).min(room))
            .build();
        view.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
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
            .child(&port)
            .build();
        // The arrows go from line to line and not to the scroll bar.
        scroll.set_focusable(false);
        let all = check_box(surface, all);
        view.append(&all);
        view.append(&scroll);
        let mut buttons = Buttons::new(surface, Align::Start);
        buttons.room = IN_ROW;
        view.append(&buttons.holder);
        Links {
            view,
            all,
            scroll,
            rows,
            lines: Vec::new(),
            buttons,
        }
    }

    pub fn update(&mut self, surface: Surface, waiting: &Waiting) {
        let (kept, gone) = std::mem::take(&mut self.lines)
            .into_iter()
            .partition(|line: &Line| waiting.links.iter().any(|link| link.check.key == line.key));
        self.lines = kept;
        for line in gone {
            self.rows.remove(&line.check);
        }
        // New links are always the last ones.
        for link in &waiting.links {
            if !self.lines.iter().any(|line| line.key == link.check.key) {
                let line = Line::new(surface, link);
                self.rows.append(&line.check);
                self.lines.push(line);
            }
        }
        for (line, link) in self.lines.iter().zip(&waiting.links) {
            line.update(link);
        }
        self.all.set_label(Some(&waiting.all.label));
        set(&self.all, &waiting.all);
        self.buttons.set(&waiting.buttons);
        self.limit(MOST);
    }

    fn line(&self) -> i32 {
        let first = self.lines.first();
        let height = |line: &Line| line.check.measure(gtk::Orientation::Vertical, -1).1;
        first.map_or(1, height).max(1)
    }

    fn limit(&self, lines: f64) {
        let height = lines * f64::from(self.line());
        self.scroll.set_max_content_height(height as i32);
    }

    /// Makes the list shorter by this much, as far as it can be.
    pub fn shrink(&self, by: i32) {
        let shown = (self.lines.len() as f64).min(MOST);
        let lines = shown - f64::from(by) / f64::from(self.line());
        self.limit(lines.max(LEAST));
    }

    /// Where the keyboard is, if it is in the list.
    pub fn focused(&self) -> Option<Spot> {
        if has_focus(&self.all) {
            return Some(Spot::Check(0));
        }
        let line = self.lines.iter().position(|line| has_focus(&line.check));
        if let Some(line) = line {
            return Some(Spot::Check(line + 1));
        }
        self.buttons.all().position(has_focus).map(Spot::Button)
    }

    /// Where the list has to stand so that this line is in view. `None` when it
    /// is.
    pub fn scrolls_to(&self, line: usize) -> Option<(gtk::Adjustment, f64)> {
        let place = self.scroll.vadjustment();
        let height = f64::from(self.line());
        let top = line as f64 * height;
        let (value, page) = (place.value(), place.page_size());
        let to = value.min(top).max(top + height - page);
        ((to - value).abs() > 0.5).then_some((place, to))
    }

    pub fn check(&self, at: usize) -> Option<gtk::CheckButton> {
        match at.checked_sub(1) {
            None => Some(self.all.clone()),
            Some(at) => self.lines.get(at).map(|line| line.check.clone()),
        }
    }

    pub fn button(&self, at: usize) -> Option<gtk::Button> {
        self.buttons.all().nth(at).cloned()
    }
}

impl Line {
    fn new(surface: Surface, link: &WaitingLink) -> Line {
        let title = gtk::Label::builder()
            .label(&link.check.label)
            .ellipsize(pango::EllipsizeMode::Middle)
            .xalign(0.0)
            .hexpand(true)
            // The list has the width, and not the link.
            .width_chars(1)
            .build();
        let detail = gtk::Label::builder()
            .ellipsize(pango::EllipsizeMode::End)
            .max_width_chars(30)
            .css_classes(["caption", "dim-label"])
            .build();
        let both = gtk::Box::builder().spacing(12).build();
        both.append(&title);
        both.append(&detail);
        let check = check_box(surface, &link.check.key);
        check.set_child(Some(&both));
        check.set_tooltip_text(Some(&link.check.label));
        // Room for the scroll bar, which lies over the lines.
        check.set_margin_end(12);
        Line {
            key: link.check.key.clone(),
            check,
            detail,
        }
    }

    fn update(&self, link: &WaitingLink) {
        self.detail.set_label(&link.detail);
        label(
            &self.check,
            &format!("{}, {}", link.check.label, link.detail),
        );
        set(&self.check, &link.check);
    }
}

fn check_box(surface: Surface, key: &Key) -> gtk::CheckButton {
    let check = gtk::CheckButton::new();
    name(&check, key);
    let key = key.clone();
    check.connect_toggled(move |check| {
        // Some of the links were checked, and now all of them are.
        check.set_inconsistent(false);
        change(surface, &key, Change::Switched(check.is_active()));
    });
    check
}

/// Shows whether it is checked. Nothing hears of it, because the picker has
/// no question in this moment.
fn set(button: &gtk::CheckButton, check: &Check) {
    button.set_active(check.on == Some(true));
    button.set_inconsistent(check.on.is_none());
}
