//! The icon in the tray and its menu. The panel of the desktop draws both, as
//! the interface `StatusNotifierItem` has it, so the shell only sends what
//! they consist of.
//!
//! A desktop may have no tray, as GNOME without an extension. The settings
//! have a button with the same menu then.

use viareto_ui_model::{Action, Change, Frame, Signal, Surface, Tray};

use crate::dialog::Front;
use crate::field::Late;
use crate::panel::{Message, Panel};
use crate::shell::{act_with, on_main, report, with};
use crate::{keys, tray_menu, window};

const SURFACE: Surface = Surface::TrayMenu;

pub(crate) fn post(message: Message) {
    on_main(move || match message {
        Message::Chosen(key, token) => {
            let action = Action::Used(key, Change::Pressed(keys::held()));
            act_with(SURFACE, action, token);
        }
        Message::Opening => report(Signal::Opening(SURFACE)),
        Message::Shown(shown) => set_shown(shown),
        Message::HasTray(available) => tell_whether(available),
    });
}

/// The tray as the application described it last.
pub struct Item {
    pub frame: Frame,
    /// The messages, which the menu opens.
    pub front: Option<Front>,
    panel: Panel,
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
    let panel =
        with(|state| state.tray.as_ref().map(|item| item.panel.clone())).unwrap_or_default();
    panel.show(tray);
    let mut front = with(|state| state.tray.as_mut()?.front.take());
    // Only a sheet has fields with something to report.
    let mut late = Late::new();
    let opens = Front::change(&mut front, SURFACE, frame.dialog.as_ref(), &mut late);
    with(|state| {
        let is_shown = state.tray.as_ref().is_none_or(|item| item.is_shown);
        state.tray = Some(Item {
            frame,
            front,
            panel,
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
