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
use viareto_ui_model::{Entry, Frame, Key, KeyName, Modifier, Shortcut, Signal, Surface, Tray};

use crate::images::{self, Sent};
use crate::shell::{on_main, press_with, report, with};
use crate::{keys, window};

const SURFACE: Surface = Surface::TrayMenu;

/// What the panel gets. It has no object of GTK in it, because another thread
/// answers the panel.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    icon: Sent,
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
        shortcut: Vec<Vec<String>>,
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

/// The names of the keys that the menu protocol has.
fn keys_of(shortcut: &Shortcut) -> Vec<Vec<String>> {
    let modifiers = shortcut.modifiers.iter().filter_map(|held| match held {
        Modifier::Control => Some("Control"),
        Modifier::Shift => Some("Shift"),
        Modifier::Alt => Some("Alt"),
        Modifier::Command => Some("Super"),
        Modifier::Fn => None,
    });
    let KeyName::Character(key) = shortcut.key else {
        return Vec::new();
    };
    let key = match key {
        ',' => "comma".to_owned(),
        key => key.to_string(),
    };
    vec![modifiers.map(str::to_owned).chain([key]).collect()]
}

fn lines(entries: &[Entry]) -> Vec<Line> {
    let line = |entry: &Entry| match entry {
        Entry::Command(command) => Line::Command {
            key: command.key.clone(),
            label: plain(&command.label),
            icon: images::sent(command.icon.as_ref(), command.badge.as_ref()),
            checked: command.checked,
            shortcut: command.shortcut.as_ref().map(keys_of).unwrap_or_default(),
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
        if token.is_some() {
            with(|state| state.token = token);
        }
        press_with(SURFACE, &key, keys::held());
    });
}

fn items(lines: &[Line]) -> Vec<MenuItem<Look>> {
    let item = |line: &Line| match line.clone() {
        Line::Command {
            key,
            label,
            icon,
            checked: Some(checked),
            shortcut,
            enabled,
        } => CheckmarkItem {
            label,
            enabled,
            checked,
            icon_name: icon.name,
            icon_data: icon.data,
            shortcut,
            activate: Box::new(move |_| chosen(&key)),
            ..CheckmarkItem::default()
        }
        .into(),
        Line::Command {
            key,
            label,
            icon,
            checked: None,
            shortcut,
            enabled,
        } => StandardItem {
            label,
            enabled,
            icon_name: icon.name,
            icon_data: icon.data,
            shortcut,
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
        on_main(|| set_shown(true));
    }

    fn watcher_offline(&self, _: OfflineReason) -> bool {
        on_main(|| set_shown(false));
        // The panel can come later, or again.
        true
    }
}

/// Talks to the panel. It has a thread of its own, because an answer from
/// another program can take its time.
fn serve(wanted: &Receiver<Option<Look>>) {
    let mut item: Option<Handle<Look>> = None;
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
                        eprintln!("viareto: there is no icon in the tray: {error}");
                        on_main(|| set_shown(false));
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
    sender: Sender<Option<Look>>,
    /// Whether a panel shows the icon.
    is_shown: bool,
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

pub fn show(frame: Frame) {
    let viareto_ui_model::Content::Tray(tray) = &frame.content else {
        return;
    };
    let look = tray.visible.then(|| Look {
        icon: images::sent(Some(&tray.icon), None),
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
    with(|state| {
        let is_shown = state.tray.as_ref().is_none_or(|item| item.is_shown);
        state.tray = Some(Item {
            frame,
            sender,
            is_shown,
        });
    });
    window::draw_main_menu();
}

/// Takes the icon away for good.
pub fn hide() {
    let item = with(|state| state.tray.take());
    drop(item);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_gets_the_keys_in_its_own_words() {
        let shortcut = |key| Shortcut::new(&[Modifier::Control], KeyName::Character(key));
        assert_eq!(keys_of(&shortcut('q')), [["Control", "q"]]);
        assert_eq!(keys_of(&shortcut(',')), [["Control", "comma"]]);
        assert_eq!(plain("my_profile"), "my__profile");
    }
}
