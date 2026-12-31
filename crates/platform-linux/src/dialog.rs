//! What stands in front of a window: a question, a sheet with rows, or the
//! panel for a file or an app.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{Align, gio, glib};
use viareto_ui_model::{
    Action, Alert, Button, ButtonRole, Change, Dialog, FileDialog, FileUse, Key, Sheet, Surface,
};

use crate::field::{self, Late};
use crate::form::{self, Body, Focus};
use crate::images;
use crate::shell::{act, change, press};

/// The dialog of a window, or of the menu in the panel.
pub struct Front {
    dialog: Dialog,
    drawn: Drawn,
    /// The user or the application is done with it. It says nothing more.
    is_over: Rc<Cell<bool>>,
}

enum Drawn {
    Alert(adw::AlertDialog),
    Sheet(adw::Dialog, adw::ToolbarView, Body),
    App(adw::Dialog),
    File(gio::Cancellable),
}

/// A dialog that has to open once the window is back in the state.
pub struct Opens {
    drawn: Opening,
    is_over: Rc<Cell<bool>>,
}

enum Opening {
    Dialog(adw::Dialog),
    File(FileDialog, gio::Cancellable),
}

fn alert(surface: Surface, alert: &Alert, is_over: &Rc<Cell<bool>>) -> adw::AlertDialog {
    let dialog = adw::AlertDialog::builder()
        // The list of windows has it when the alert has its own.
        .title(&alert.title)
        .heading(&alert.title)
        .body(&alert.text)
        .build();
    // The desktop has the way out first and the main button last.
    let place = |button: &&Button| match button.role {
        ButtonRole::Cancel => 0,
        ButtonRole::Normal => 1,
        ButtonRole::Destructive => 2,
        ButtonRole::Default => 3,
    };
    let mut buttons: Vec<&Button> = alert.buttons.iter().collect();
    buttons.sort_by_key(place);
    for button in buttons {
        let id = button.key.as_str();
        // An underline would mark a key.
        dialog.add_response(id, &button.label.replace('_', "__"));
        dialog.set_response_enabled(id, button.enabled);
        match button.role {
            ButtonRole::Default => {
                dialog.set_response_appearance(id, adw::ResponseAppearance::Suggested);
                dialog.set_default_response(Some(id));
            }
            ButtonRole::Destructive => {
                dialog.set_response_appearance(id, adw::ResponseAppearance::Destructive);
            }
            ButtonRole::Normal | ButtonRole::Cancel => {}
        }
    }
    dialog.set_close_response(CLOSED);
    let is_over = is_over.clone();
    dialog.connect_response(None, move |_, answer| {
        if is_over.replace(true) {
            return;
        }
        if answer == CLOSED {
            act(surface, Action::Dismissed);
        } else {
            press(surface, &Key::new(answer));
        }
    });
    dialog
}

/// The answer of an alert that was closed. No key of a button looks like this.
const CLOSED: &str = "(closed)";

/// A dialog with a header bar that closes only when the application says so.
fn framed(
    surface: Surface,
    title: &str,
    is_over: &Rc<Cell<bool>>,
) -> (adw::Dialog, adw::ToolbarView, adw::HeaderBar) {
    let header = adw::HeaderBar::new();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    let dialog = adw::Dialog::builder()
        .title(title)
        .child(&view)
        .can_close(false)
        .content_width(field::scaled(560))
        .build();
    let is_over = is_over.clone();
    dialog.connect_close_attempt(move |_| {
        if !is_over.get() {
            act(surface, Action::Dismissed);
        }
    });
    (dialog, view, header)
}

fn sheet(
    surface: Surface,
    sheet: &Sheet,
    is_over: &Rc<Cell<bool>>,
    late: &mut Late,
) -> (adw::Dialog, adw::ToolbarView, Body) {
    let (dialog, view, header) = framed(surface, &sheet.title, is_over);
    let cancels = sheet.buttons.iter().any(|b| b.role == ButtonRole::Cancel);
    header.set_show_start_title_buttons(!cancels);
    header.set_show_end_title_buttons(!cancels);
    // The last place of the header bar belongs to the main button.
    let mut buttons: Vec<&Button> = sheet.buttons.iter().collect();
    buttons.sort_by_key(|button| button.role != ButtonRole::Default);
    for description in buttons {
        let button = field::button(surface, description);
        if description.role == ButtonRole::Cancel {
            header.pack_start(&button);
        } else {
            header.pack_end(&button);
        }
        if description.role == ButtonRole::Default {
            dialog.set_default_widget(Some(&button));
        }
    }
    let mut body = Body::new(surface, &sheet.sections);
    body.set(&sheet.sections, late);
    view.set_content(Some(&body.root));
    (dialog, view, body)
}

/// The installed apps in a list. Linux has no panel for them.
fn apps(surface: Surface, file: &FileDialog, is_over: &Rc<Cell<bool>>) -> adw::Dialog {
    let (dialog, view, header) = framed(surface, &file.title, is_over);
    let accept = gtk::Button::builder()
        .label(&file.accept)
        .css_classes(["suggested-action"])
        .sensitive(false)
        .build();
    form::mark(&accept, "accept");
    let search = gtk::SearchEntry::builder().hexpand(true).build();
    field::label(&search, &file.title);
    header.pack_end(&accept);
    let bar = adw::Clamp::builder()
        .maximum_size(560)
        .margin_start(12)
        .margin_end(12)
        .margin_bottom(6)
        .child(&search)
        .build();
    view.add_top_bar(&bar);
    dialog.set_content_height(field::scaled(560));
    dialog.set_default_widget(Some(&accept));
    let mut found: Vec<(String, PathBuf, gio::AppInfo)> = gio::AppInfo::all()
        .into_iter()
        .filter(AppInfoExt::should_show)
        .filter_map(|app| {
            let entry = app.downcast_ref::<gio_unix::DesktopAppInfo>()?;
            Some((app.display_name().into(), entry.filename()?, app))
        })
        .collect();
    found.sort_by_key(|(name, _, _)| name.to_lowercase());
    let list = gtk::ListBox::builder()
        .css_classes(["boxed-list"])
        .activate_on_single_click(false)
        .valign(Align::Start)
        .build();
    form::mark(&list, "apps");
    let mut files = Vec::new();
    for (name, path, app) in found {
        let row = adw::ActionRow::builder()
            .use_markup(false)
            .title(&name)
            .activatable(true)
            .build();
        let picture = app.icon().map_or_else(
            || gtk::Image::from_icon_name(images::symbol(viareto_ui_model::Symbol::App)),
            |icon| gtk::Image::from_gicon(&icon),
        );
        picture.set_pixel_size(images::LINE);
        row.add_prefix(&picture);
        list.append(&row);
        files.push((name.to_lowercase(), path));
    }
    let files = Rc::new(files);
    let choose = {
        let (files, key, is_over) = (files.clone(), file.key.clone(), is_over.clone());
        move |row: &gtk::ListBoxRow| {
            let at = usize::try_from(row.index()).ok();
            if let Some((_, path)) = at.and_then(|at| files.get(at))
                && !is_over.replace(true)
            {
                change(surface, &key, Change::Files(vec![path.clone().into()]));
            }
        }
    };
    list.connect_row_selected({
        let accept = accept.clone();
        move |_, row| accept.set_sensitive(row.is_some())
    });
    list.connect_row_activated({
        let choose = choose.clone();
        move |_, row| choose(row)
    });
    accept.connect_clicked({
        let list = list.clone();
        move |_| {
            if let Some(row) = list.selected_row() {
                choose(&row);
            }
        }
    });
    let wanted: Rc<RefCell<String>> = Rc::default();
    list.set_filter_func({
        let wanted = wanted.clone();
        move |row| {
            let at = usize::try_from(row.index()).ok();
            let name = at.and_then(|at| files.get(at)).map(|(name, _)| name);
            name.is_none_or(|name| name.contains(&*wanted.borrow()))
        }
    });
    search.connect_search_changed({
        let list = list.clone();
        move |search| {
            wanted.replace(search.text().to_lowercase());
            list.invalidate_filter();
        }
    });
    let clamp = adw::Clamp::builder()
        .maximum_size(560)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .child(&list)
        .build();
    let scrolls = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&clamp)
        .build();
    view.set_content(Some(&scrolls));
    dialog.set_focus(Some(&search));
    dialog
}

impl Front {
    /// Brings what stands in front to what is wanted. Returns a dialog that
    /// has to open.
    pub fn change(
        front: &mut Option<Front>,
        surface: Surface,
        wanted: Option<&Dialog>,
        late: &mut Late,
    ) -> Option<Opens> {
        if let (Some(front), Some(wanted)) = (&mut *front, wanted)
            && front.stays_for(wanted, late)
        {
            return None;
        }
        if let Some(old) = front.take() {
            old.end();
        }
        let (new, opens) = Front::new(surface, wanted?.clone(), late);
        *front = Some(new);
        Some(opens)
    }

    fn new(surface: Surface, dialog: Dialog, late: &mut Late) -> (Front, Opens) {
        let is_over: Rc<Cell<bool>> = Rc::default();
        let (drawn, opening) = match &dialog {
            Dialog::Alert(description) => {
                let alert = alert(surface, description, &is_over);
                (Drawn::Alert(alert.clone()), Opening::Dialog(alert.upcast()))
            }
            Dialog::Sheet(description) => {
                let (dialog, view, body) = sheet(surface, description, &is_over, late);
                (
                    Drawn::Sheet(dialog.clone(), view, body),
                    Opening::Dialog(dialog),
                )
            }
            Dialog::File(file) if file.purpose == FileUse::App => {
                let dialog = apps(surface, file, &is_over);
                (Drawn::App(dialog.clone()), Opening::Dialog(dialog))
            }
            Dialog::File(file) => {
                let stop = gio::Cancellable::new();
                (Drawn::File(stop.clone()), Opening::File(file.clone(), stop))
            }
        };
        let opens = Opens {
            drawn: opening,
            is_over: is_over.clone(),
        };
        let front = Front {
            dialog,
            drawn,
            is_over,
        };
        (front, opens)
    }

    /// Whether this dialog can show what is wanted now.
    fn stays_for(&mut self, wanted: &Dialog, late: &mut Late) -> bool {
        // The user has answered, and the application did not take it.
        if self.is_over.get() {
            return false;
        }
        if self.dialog == *wanted {
            return true;
        }
        let (Drawn::Sheet(dialog, view, body), Dialog::Sheet(old), Dialog::Sheet(new)) =
            (&mut self.drawn, &self.dialog, wanted)
        else {
            return false;
        };
        if old.title != new.title || old.buttons != new.buttons {
            return false;
        }
        let shape = form::shape(&new.sections);
        if body.shape == shape {
            body.set(&new.sections, late);
        } else {
            let focus = dialog.root().and_then(|root| Focus::of(&root));
            *body = Body::new(body.surface, &new.sections);
            body.set(&new.sections, late);
            view.set_content(Some(&body.root));
            if let Some(focus) = focus {
                focus.restore(view);
            }
        }
        self.dialog = wanted.clone();
        true
    }

    /// The application is done with it.
    pub fn end(self) {
        self.is_over.set(true);
        match self.drawn {
            Drawn::Alert(dialog) => dialog.force_close(),
            Drawn::Sheet(dialog, _, _) | Drawn::App(dialog) => dialog.force_close(),
            Drawn::File(stop) => stop.cancel(),
        }
    }

    #[cfg(feature = "probe")]
    pub fn widget(&self) -> Option<&adw::Dialog> {
        match &self.drawn {
            Drawn::Alert(dialog) => Some(dialog.upcast_ref()),
            Drawn::Sheet(dialog, _, _) | Drawn::App(dialog) => Some(dialog),
            Drawn::File(_) => None,
        }
    }
}

impl Opens {
    /// Opens the dialog over the window. Without one the dialog gets a window
    /// of its own, and the token brings that to the front.
    pub fn begin(
        self,
        surface: Surface,
        window: Option<&adw::ApplicationWindow>,
        token: Option<&str>,
    ) {
        match self.drawn {
            Opening::Dialog(dialog) => {
                dialog.present(window);
                if window.is_none()
                    && let Some(own) = dialog.root().and_downcast::<gtk::Window>()
                {
                    // libadwaita before 1.6.4 says nothing when such a window
                    // closes.
                    own.connect_close_request(move |_| {
                        if !self.is_over.replace(true) {
                            act(surface, Action::Dismissed);
                        }
                        glib::Propagation::Proceed
                    });
                    if let Some(token) = token {
                        own.set_startup_id(token);
                        own.present();
                    }
                }
            }
            Opening::File(file, stop) => {
                let is_over = self.is_over;
                let panel = panel(&file);
                let answer = move |result: Result<gio::File, glib::Error>| {
                    if is_over.replace(true) {
                        return;
                    }
                    match result.ok().and_then(|file| file.path()) {
                        Some(path) => change(surface, &file.key, Change::Files(vec![path.into()])),
                        None => act(surface, Action::Dismissed),
                    }
                };
                match file.purpose {
                    FileUse::Save { .. } => panel.save(window, Some(&stop), answer),
                    FileUse::Open | FileUse::App => panel.open(window, Some(&stop), answer),
                    FileUse::Folder { .. } => {
                        panel.select_folder(window, Some(&stop), answer);
                    }
                }
            }
        }
    }
}

/// The file panel of the desktop.
fn panel(file: &FileDialog) -> gtk::FileDialog {
    let panel = gtk::FileDialog::builder()
        .title(&file.title)
        .accept_label(&file.accept)
        .modal(true)
        .build();
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    for kind in &file.kinds {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(&kind.label));
        for extension in &kind.extensions {
            filter.add_suffix(extension);
        }
        filters.append(&filter);
    }
    if filters.n_items() > 0 {
        panel.set_filters(Some(&filters));
    }
    if let FileUse::Save { name } = &file.purpose {
        panel.set_initial_name(Some(name));
    }
    panel
}
