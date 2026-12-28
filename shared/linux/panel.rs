//! StatusNotifierItem and the panel's menu, shared by the two Linux shells.
//!
//! The toolkit supplies the icon pixels on its own thread. The protocol
//! thread gets only owned data. It posts the user's actions back to the
//! shell without waiting for a window to open.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use ksni::blocking::{Handle, TrayMethods as _};
use ksni::menu::{CheckmarkItem, MenuItem, StandardItem, SubMenu};
use ksni::{Category, OfflineReason, ToolTip};
use viareto_ui_model::{Entry, Key, Tray};

use crate::images;
use crate::post_panel;

/// A signal from the D-Bus service to the main loop.
pub(crate) enum Message {
    Opening,
    Chosen(Key, Option<String>),
    Shown(bool),
    HasTray(bool),
}

/// A picture for a panel or a menu that another program draws: the name of an
/// icon, or a file in the format PNG.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sent {
    pub name: String,
    pub data: Vec<u8>,
}

/// The icon of the application for a panel, which another program draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    /// A name in the theme or in [`images::folder`]. Empty when the pictures count.
    pub name: String,
    /// The sides, and four bytes for each pixel: the alpha, red, green and
    /// blue.
    pub pictures: Vec<(i32, Vec<u8>)>,
}

/// What the panel gets. The thread that answers the panel owns no controls.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    icon: Item,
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
    post_panel(Message::Chosen(key.clone(), token));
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
        post_panel(Message::Opening);
    }

    fn watcher_online(&self) {
        post_panel(Message::HasTray(true));
    }

    fn watcher_offline(&self, _: OfflineReason) -> bool {
        post_panel(Message::HasTray(false));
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
                post_panel(Message::Shown(true));
                item = match look.assume_sni_available(true).spawn() {
                    Ok(shown) => Some(shown),
                    Err(error) => {
                        if !std::mem::replace(&mut has_told, true) {
                            eprintln!("viareto: there is no icon in the tray: {error}");
                        }
                        post_panel(Message::HasTray(false));
                        None
                    }
                };
            }
            (None, _) => {
                if let Some(shown) = item.take() {
                    shown.shutdown().wait();
                }
                post_panel(Message::Shown(false));
            }
        }
    }
    if let Some(shown) = item {
        shown.shutdown().wait();
    }
}

/// The service runs while a shell holds a sender.
#[derive(Clone)]
pub(crate) struct Panel(Sender<Option<Look>>);

impl Default for Panel {
    fn default() -> Self {
        let (sender, wanted) = channel();
        thread::spawn(move || serve(&wanted));
        Self(sender)
    }
}

impl Panel {
    pub(crate) fn show(&self, tray: &Tray) {
        let look = tray.visible.then(|| Look {
            icon: images::item(&tray.icon, tray.is_marked),
            icons: images::folder().to_string_lossy().into_owned(),
            label: tray.label.clone(),
            lines: lines(&tray.entries),
        });
        let _ = self.0.send(look);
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
