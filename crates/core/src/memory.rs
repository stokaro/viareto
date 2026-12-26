//! What Viareto remembers on its own, such as the page of the settings window
//! that was open last.
//!
//! None of it is a setting: an export does not have it, and nothing breaks
//! when the file is gone. So a file that cannot be read counts as empty.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ports::{PortError, Record, Store};
use crate::role::Roles;
use crate::target::Extra;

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
    fn a_broken_file_counts_as_empty() {
        let store = FakeStore::default();
        store.replace(Record::Memory, b"{").unwrap();
        assert_eq!(Memory::read(&store), Memory::default());
    }
}
