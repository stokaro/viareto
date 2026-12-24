//! The search of the settings. A button in the header bar of the pages opens
//! the field below it, and the rows that it finds take the place of the pages,
//! as in the settings of GNOME.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use viareto_ui_model::{Form, Key, Surface};

use crate::field;
use crate::form::mark;
use crate::window::{go_to, read};

/// The parts of the stack.
const PAGES: &str = "pages";
const ROWS: &str = "rows";
const NOTHING: &str = "nothing";

/// A row that was found, and the page that has it.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Hit {
    page: (Key, String),
    row: (Key, String),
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

pub struct Finder {
    pub root: adw::ToolbarView,
    pub button: gtk::ToggleButton,
    bar: gtk::SearchBar,
    entry: gtk::SearchEntry,
    list: Results,
}

/// What is below the field.
#[derive(Clone)]
struct Results {
    stack: gtk::Stack,
    rows: gtk::ListBox,
    nothing: adw::StatusPage,
    hits: Rc<RefCell<Vec<Hit>>>,
}

impl Finder {
    /// `pages` is what stands there while nobody searches.
    pub fn new(surface: Surface, pages: &gtk::ScrolledWindow) -> Finder {
        let button = gtk::ToggleButton::builder()
            .icon_name("system-search-symbolic")
            .build();
        mark(&button, "search");
        let header = adw::HeaderBar::new();
        header.pack_start(&button);
        let entry = gtk::SearchEntry::builder().hexpand(true).build();
        mark(&entry, "search-text");
        let bar = gtk::SearchBar::builder().child(&entry).build();
        bar.connect_entry(&entry);
        button
            .bind_property("active", &bar, "search-mode-enabled")
            .bidirectional()
            .build();

        let rows = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["navigation-sidebar"])
            .build();
        let scrolls = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&rows)
            .build();
        let nothing = adw::StatusPage::builder()
            .icon_name("system-search-symbolic")
            .css_classes(["compact"])
            .build();
        let stack = gtk::Stack::new();
        stack.add_named(pages, Some(PAGES));
        stack.add_named(&scrolls, Some(ROWS));
        stack.add_named(&nothing, Some(NOTHING));

        let root = adw::ToolbarView::builder().content(&stack).build();
        root.add_top_bar(&header);
        root.add_top_bar(&bar);
        // What is typed beside the list of the pages is a search.
        bar.set_key_capture_widget(Some(&root));
        let list = Results {
            stack,
            rows,
            nothing,
            hits: Rc::default(),
        };
        let look = {
            let list = list.clone();
            move |entry: &gtk::SearchEntry| {
                let text = entry.text();
                let found = read(surface, |form| Some(hits(form, &text)));
                list.set(&text, found.unwrap_or_default());
            }
        };
        entry.connect_search_changed(look.clone());
        // Return goes to the first row. The field tells about a new text only
        // after a moment, so the rows can still be those of the text before.
        entry.connect_activate({
            let rows = list.rows.clone();
            move |entry| {
                look(entry);
                if let Some(row) = rows.row_at_index(0) {
                    row.activate();
                }
            }
        });
        Finder {
            root,
            button,
            bar,
            entry,
            list,
        }
    }

    /// Connects the search with the pages beside it. In a narrow window only
    /// one of the two is there.
    pub fn connect(&self, surface: Surface, split: &adw::NavigationSplitView) {
        on_find(split, {
            let (split, bar, entry) = (split.clone(), self.bar.clone(), self.entry.clone());
            move || {
                split.set_show_content(false);
                bar.set_search_mode(true);
                entry.grab_focus();
            }
        });
        let (split, bar, hits) = (split.clone(), self.bar.clone(), self.list.hits.clone());
        self.list.rows.connect_row_activated(move |_, row| {
            let at = usize::try_from(row.index()).ok();
            let hit = at.and_then(|at| hits.borrow().get(at).cloned());
            let Some(hit) = hit else { return };
            split.set_show_content(true);
            bar.set_search_mode(false);
            go_to(surface, hit.page.0, hit.row.0);
        });
    }

    /// Brings the texts and the found rows to the state of the form.
    pub fn set(&self, form: &Form) {
        self.button.set_visible(form.search.is_some());
        let Some(search) = &form.search else { return };
        self.button.set_tooltip_text(Some(&search.label));
        field::label(&self.button, &search.label);
        self.entry.set_placeholder_text(Some(&search.label));
        field::label(&self.entry, &search.label);
        self.list
            .nothing
            .set_title(&glib::markup_escape_text(&search.empty));
        let text = self.entry.text();
        self.list.set(&text, hits(form, &text));
    }
}

impl Results {
    fn set(&self, text: &str, hits: Vec<Hit>) {
        self.stack.set_visible_child_name(match hits.is_empty() {
            _ if text.trim().is_empty() => PAGES,
            true => NOTHING,
            false => ROWS,
        });
        // The same rows stay, and with them the focus.
        if *self.hits.borrow() == hits {
            return;
        }
        self.rows.remove_all();
        for hit in &hits {
            let line = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .margin_top(6)
                .margin_bottom(6)
                .build();
            let label = |text: &str, classes: &[&str]| {
                let label = gtk::Label::builder()
                    .label(text)
                    .xalign(0.0)
                    .wrap(true)
                    .css_classes(classes.to_vec())
                    .build();
                line.append(&label);
            };
            label(&hit.row.1, &[]);
            label(&hit.page.1, &["caption", "dim-label"]);
            let row = gtk::ListBoxRow::builder().child(&line).build();
            mark(&row, &format!("found/{}", hit.row.0));
            field::label(&row, &format!("{}, {}", hit.row.1, hit.page.1));
            self.rows.append(&row);
        }
        self.hits.replace(hits);
    }
}

/// Runs the work at Ctrl+F.
pub fn on_find(root: &impl IsA<gtk::Widget>, work: impl Fn() + 'static) {
    let keys = gtk::ShortcutController::new();
    keys.set_scope(gtk::ShortcutScope::Managed);
    let action = gtk::CallbackAction::new(move |_, _| {
        work();
        glib::Propagation::Stop
    });
    let trigger = gtk::ShortcutTrigger::parse_string("<Control>f");
    keys.add_shortcut(gtk::Shortcut::new(trigger, Some(action)));
    root.add_controller(keys);
}
