//! How the windows show what an organization has set, see
//! [`viareto_core::managed`].

use viareto_core::managed::Permission;
use viareto_core::settings::Settings;
use viareto_core::shortcuts::Command;
use viareto_ui_model::{Control, Key, Row, Section};

use super::{options, services, shortcuts};

/// The sentence beside everything that the user cannot change.
pub fn sentence(by: &str) -> String {
    format!("Managed by {by}.")
}

/// The option in the settings file that a row changes. The rows of a
/// destination with several browsers belong to it.
pub fn option_of(key: &Key) -> Option<String> {
    if let Some(service) = services::find(key) {
        return Some(format!("apps.{}", service.key));
    }
    if let Some(command) = shortcuts::command(key) {
        let option = match command {
            Command::OpenMenu => "shortcuts.menu",
            Command::OpenCopied => "shortcuts.open_copied",
            Command::OpenCopiedAlternative => "shortcuts.open_copied_alternative",
            Command::NextMode => "shortcuts.next_mode",
        };
        return Some(option.to_owned());
    }
    let key = key.as_str();
    let destination = key.split('/').next().unwrap_or(key);
    options::option_of(destination).map(str::to_owned)
}

/// Locks the rows whose options the organization has set.
pub fn lock(sections: &mut [Section], settings: &Settings) {
    let Some(by) = settings.managed_by() else {
        return;
    };
    for row in sections.iter_mut().flat_map(|section| &mut section.rows) {
        if option_of(&row.key).is_some_and(|option| settings.is_locked(&option)) {
            lock_row(row, by);
        }
    }
}

/// Locks these rows when the organization does not allow what they are for.
pub fn forbid(rows: &mut [Row], permission: Permission, settings: &Settings) {
    if let Some(by) = settings.managed_by()
        && !settings.allows(permission)
    {
        for row in rows {
            lock_row(row, by);
        }
    }
}

fn lock_row(row: &mut Row, by: &str) {
    // A line cannot be moved or removed in a list that is locked, and its
    // controls are off with it.
    if let Control::Items(items) = &mut row.control {
        items.remove = None;
        items.reorder = None;
    }
    row.enabled = false;
    row.is_managed = true;
    row.help = Some(sentence(by));
}
