//! The icon in the tray and its menu. The panel of the desktop draws both, as
//! the interface `StatusNotifierItem` has it, so the shell only sends what
//! they consist of.
//!
//! A desktop may have no tray, as GNOME without an extension. The settings
//! have a button with the same menu then.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use ksni::blocking::{Handle, TrayMethods as _};
use ksni::menu::{CheckmarkItem, MenuItem, StandardItem, SubMenu};
use ksni::{Category, OfflineReason, ToolTip};
use viareto_ui_model::{Action, Change, Entry, Frame, Key, Signal, Surface, Tray};

use crate::dialog::Front;
use crate::field::Late;
use crate::images::{self, Sent};
use crate::shell::{act_with, on_main, report, with};
use crate::{keys, tray_menu, window};

const SURFACE: Surface = Surface::TrayMenu;

/// What the panel gets. It has no object of GTK in it, because another thread
/// answers the panel.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    icon: images::Item,
    icons: String,
    label: String,
    lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq)]
enum Line {
    Command {
        key: Key,
        label: String,
        icon: Sent,
        checked: Option<bool>,
        enabled: bool,
    },
    Submenu {
        label: String,
        icon: Sent,
        enabled: bool,
        lines: Vec<Line>,
    },
    Heading(String),
    Separator,
}

/// An underscore marks the access key of an entry, and two are one.
fn plain(label: &str) -> String {
    label.replace('_', "__")
}

/// The protocol of the menu has shortcuts, but only for display: a press of the
/// keys did nothing in the panel of Xfce, so the entries leave them out.
fn lines(entries: &[Entry]) -> Vec<Line> {
    let line = |entry: &Entry| match entry {
        Entry::Command(command) => Line::Command {
            key: command.key.clone(),
            label: plain(&command.label),
            icon: images::sent(command.icon.as_ref(), command.badge.as_ref()),
            checked: command.checked,
            enabled: command.enabled,
        },
        Entry::Submenu(submenu) => Line::Submenu {
            label: plain(&submenu.label),
            icon: images::sent(submenu.icon.as_ref(), None),
            enabled: submenu.enabled,
            lines: lines(&submenu.entries),
        },
        Entry::Heading(text) => Line::Heading(plain(text)),
        Entry::Separator => Line::Separator,
    };
    entries.iter().map(line).collect()
}

/// Passes on what the user chose, with the token that lets a window come to
/// the front.
fn chosen(key: &Key) {
    // Plasma sends the token beside the event, and it can be a little late.
    let token = ksni::current_xdg_activation_token().or_else(|| {
        thread::sleep(Duration::from_millis(1));
        ksni::current_xdg_activation_token()
    });
    let key = key.clone();
    on_main(move || {
        let action = Action::Used(key, Change::Pressed(keys::held()));
        act_with(SURFACE, action, token);
    });
}

fn items(lines: &[Line]) -> Vec<MenuItem<Look>> {
    let item = |line: &Line| match line.clone() {
        Line::Command {
            key,
            label,
            icon,
            checked: Some(checked),
            enabled,
        } => CheckmarkItem {
            label,
            enabled,
            checked,
            icon_name: icon.name,
            icon_data: icon.data,
            activate: Box::new(move |_| chosen(&key)),
            ..CheckmarkItem::default()
        }
        .into(),
        Line::Command {
            key,
            label,
            icon,
            checked: None,
            enabled,
        } => StandardItem {
            label,
            enabled,
            icon_name: icon.name,
            icon_data: icon.data,
            activate: Box::new(move |_| chosen(&key)),
            ..StandardItem::default()
        }
        .into(),
        Line::Submenu {
            label,
            icon,
            enabled,
            lines,
        } => SubMenu {
            label,
            enabled,
            icon_name: icon.name,
            icon_data: icon.data,
            submenu: items(&lines),
            ..SubMenu::default()
        }
        .into(),
        // The protocol has no title for a part of a menu.
        Line::Heading(label) => StandardItem {
            label,
            enabled: false,
            ..StandardItem::default()
        }
        .into(),
        Line::Separator => MenuItem::Separator,
    };
    lines.iter().map(item).collect()
}

impl ksni::Tray for Look {
    /// A click with any button opens the menu.
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "viareto".to_owned()
    }

    fn category(&self) -> Category {
        Category::ApplicationStatus
    }

    fn title(&self) -> String {
        self.label.clone()
    }

    fn icon_name(&self) -> String {
        self.icon.name.clone()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let pictures = self.icon.pictures.iter();
        pictures
            .map(|(side, data)| ksni::Icon {
                width: *side,
                height: *side,
                data: data.clone(),
            })
            .collect()
    }

    fn icon_theme_path(&self) -> String {
        self.icons.clone()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.label.clone(),
            ..ToolTip::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        items(&self.lines)
    }

    fn menu_about_to_show(&mut self) {
        on_main(|| report(Signal::Opening(SURFACE)));
    }

    fn watcher_online(&self) {
        on_main(|| tell_whether(true));
    }

    fn watcher_offline(&self, _: OfflineReason) -> bool {
        on_main(|| tell_whether(false));
        // The panel can come later, or again.
        true
    }
}

/// Talks to the panel. It has a thread of its own, because an answer from
/// another program can take its time.
fn serve(wanted: &Receiver<Option<Look>>) {
    let mut item: Option<Handle<Look>> = None;
    let mut has_told = false;
    while let Ok(mut look) = wanted.recv() {
        // Only the last one counts.
        while let Ok(newer) = wanted.try_recv() {
            look = newer;
        }
        match (look, &item) {
            (Some(look), Some(shown)) if !shown.is_closed() => {
                shown.update(|now| *now = look);
            }
            (Some(look), _) => {
                // Before it, since a panel that is missing says so meanwhile.
                on_main(|| set_shown(true));
                item = match look.assume_sni_available(true).spawn() {
                    Ok(shown) => Some(shown),
                    Err(error) => {
                        if !std::mem::replace(&mut has_told, true) {
                            eprintln!("viareto: there is no icon in the tray: {error}");
                        }
                        on_main(|| tell_whether(false));
                        None
                    }
                };
            }
            (None, _) => {
                if let Some(shown) = item.take() {
                    shown.shutdown().wait();
                }
                on_main(|| set_shown(false));
            }
        }
    }
    if let Some(shown) = item {
        shown.shutdown().wait();
    }
}

/// The tray as the application described it last.
pub struct Item {
    pub frame: Frame,
    /// The messages, which the menu opens.
    pub front: Option<Front>,
    sender: Sender<Option<Look>>,
    /// Whether a panel shows the icon.
    is_shown: bool,
}

/// A panel has come or gone.
fn tell_whether(has_tray: bool) {
    set_shown(has_tray);
    report(Signal::HasTray(has_tray));
}

fn set_shown(is_shown: bool) {
    let has_changed = with(|state| {
        let item = state.tray.as_mut()?;
        Some(std::mem::replace(&mut item.is_shown, is_shown) != is_shown)
    });
    if has_changed == Some(true) {
        window::draw_main_menu();
    }
}

/// The entries that the user cannot reach through an icon.
pub fn missing() -> Option<Tray> {
    with(|state| {
        let item = state.tray.as_ref().filter(|item| !item.is_shown)?;
        match &item.frame.content {
            viareto_ui_model::Content::Tray(tray) => Some(tray.clone()),
            _ => None,
        }
    })
}

pub fn show(frame: Frame, token: Option<String>) {
    let viareto_ui_model::Content::Tray(tray) = &frame.content else {
        return;
    };
    let look = tray.visible.then(|| Look {
        icon: images::item(&tray.icon, tray.is_marked),
        icons: images::folder().to_string_lossy().into_owned(),
        label: tray.label.clone(),
        lines: lines(&tray.entries),
    });
    let sender = with(|state| state.tray.as_ref().map(|item| item.sender.clone()));
    let sender = sender.unwrap_or_else(|| {
        let (sender, wanted) = channel();
        thread::spawn(move || serve(&wanted));
        sender
    });
    // The thread listens as long as there is a sender.
    let _ = sender.send(look);
    let mut front = with(|state| state.tray.as_mut()?.front.take());
    // Only a sheet has fields with something to report.
    let mut late = Late::new();
    let opens = Front::change(&mut front, SURFACE, frame.dialog.as_ref(), &mut late);
    with(|state| {
        let is_shown = state.tray.as_ref().is_none_or(|item| item.is_shown);
        state.tray = Some(Item {
            frame,
            front,
            sender,
            is_shown,
        });
    });
    window::draw_main_menu();
    tray_menu::refresh();
    if let Some(opens) = opens {
        opens.begin(SURFACE, None, token.as_deref());
    }
}

/// Takes the icon away for good.
pub fn hide() {
    let front = with(|state| state.tray.take()).and_then(|item| item.front);
    if let Some(front) = front {
        front.end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_underscore_marks_no_access_key() {
        assert_eq!(plain("my_profile"), "my__profile");
    }
}
