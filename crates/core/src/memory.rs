//! What Viareto remembers on its own, such as the page of the settings window
//! that was open last.
//!
//! None of it is a setting: an export does not have it, and nothing breaks
//! when the file is gone. So a file that cannot be read counts as empty.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ports::{PortError, Record, Store};
use crate::role::Roles;
use crate::target::{Extra, Target};

/// How many sites it knows a choice for.
const SITES: usize = 300;

/// What the user chose in the picker the last time for a site.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Chosen {
    pub host: String,
    pub target: Target,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Memory {
    /// The page of the settings window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings_page: Option<String>,
    /// The welcome window was open.
    pub welcomed: bool,
    /// The user has read what the log keeps.
    pub log_explained: bool,
    /// The user has answered the dialog of a desktop that assigns the keys of
    /// the shortcuts, so it gives them again without a question.
    pub answered_for_keys: bool,
    /// That dialog had the command for the modes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub answered_for_modes: bool,
    /// Which links came to Viareto, and who had them before.
    pub roles: Roles,
    /// The width and the height of a window by its name, where the system does
    /// not keep them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub windows: BTreeMap<String, (u32, u32)>,
    /// The latest choices, one for each site, the last one first. It is empty
    /// unless the user wants it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chosen: Vec<Chosen>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Memory {
    pub fn read(store: &impl Store) -> Memory {
        let content = store.read(Record::Memory).ok().flatten();
        content
            .and_then(|content| serde_json::from_slice(&content).ok())
            .unwrap_or_default()
    }

    pub fn write(&self, store: &impl Store) -> Result<(), PortError> {
        let content =
            serde_json::to_vec_pretty(self).map_err(|error| PortError::new(error.to_string()))?;
        store.exclusive(&mut || store.replace(Record::Memory, &content))
    }

    /// Where the user opened this site the last time.
    pub fn chosen_for(&self, host: &str) -> Option<&Target> {
        let mut chosen = self.chosen.iter();
        chosen
            .find(|chosen| chosen.host == host)
            .map(|chosen| &chosen.target)
    }

    /// The user has opened this site there. A private window leaves no trace,
    /// as in the history.
    pub fn choose(&mut self, host: &str, target: &Target) {
        if matches!(target, Target::Private(_)) {
            return;
        }
        self.chosen.retain(|chosen| chosen.host != host);
        self.chosen.insert(
            0,
            Chosen {
                host: host.to_owned(),
                target: target.clone(),
            },
        );
        self.chosen.truncate(SITES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::fake::FakeStore;

    #[test]
    fn it_comes_back_with_the_fields_of_another_version() {
        let store = FakeStore::default();
        assert_eq!(Memory::read(&store), Memory::default());
        store
            .replace(Record::Memory, br#"{"settings_page":"links","later":1}"#)
            .unwrap();
        let mut memory = Memory::read(&store);
        assert_eq!(memory.settings_page.as_deref(), Some("links"));
        memory.settings_page = Some("general".to_owned());
        memory.write(&store).unwrap();
        assert_eq!(Memory::read(&store), memory);
        assert_eq!(memory.extra.len(), 1);
    }

    #[test]
    fn the_last_choice_for_a_site_counts() {
        let mut memory = Memory::default();
        let (firefox, safari) = (Target::browser("firefox"), Target::browser("safari"));
        memory.choose("a.example", &firefox);
        memory.choose("b.example", &firefox);
        memory.choose("a.example", &safari);
        memory.choose("a.example", &Target::private("firefox"));
        assert_eq!(memory.chosen_for("a.example"), Some(&safari));
        assert_eq!(memory.chosen_for("b.example"), Some(&firefox));
        assert_eq!(memory.chosen_for("c.example"), None);
        assert_eq!(memory.chosen.len(), 2);

        let store = FakeStore::default();
        memory.write(&store).unwrap();
        assert_eq!(Memory::read(&store), memory);
        for site in 0..2 * SITES {
            memory.choose(&format!("{site}.example"), &firefox);
        }
        assert_eq!(memory.chosen.len(), SITES);
        assert_eq!(memory.chosen_for("a.example"), None);
    }

    #[test]
    fn a_broken_file_counts_as_empty() {
        let store = FakeStore::default();
        store.replace(Record::Memory, b"{").unwrap();
        assert_eq!(Memory::read(&store), Memory::default());
    }
}
