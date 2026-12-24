//! What Viareto remembers on its own, such as the page of the settings window
//! that was open last.
//!
//! None of it is a setting: an export does not have it, and nothing breaks
//! when the file is gone. So a file that cannot be read counts as empty.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::browsers;
use crate::ports::{PortError, Record, Store};
use crate::target::{AppId, Extra};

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
    /// The default browser before Viareto. No system tells it afterwards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browser_before: Option<AppId>,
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

    /// Keeps the default browser while it is another one than Viareto. To be
    /// called with every answer of the system, because the user can also
    /// change it in the settings of the system.
    pub fn see_default(&mut self, current: Option<&AppId>) {
        if let Some(another) = current.filter(|id| !browsers::is_own(id)) {
            self.browser_before = Some(another.clone());
        }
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
    fn the_browser_before_viareto_stays_known() {
        let mut memory = Memory::default();
        memory.see_default(Some(&AppId::new("com.stokaro.viareto")));
        assert_eq!(memory.browser_before, None);
        // The last one names Viareto itself, and then the system names none.
        for id in ["firefox", "safari", "viareto"] {
            memory.see_default(Some(&AppId::new(id)));
        }
        memory.see_default(None);
        assert_eq!(memory.browser_before, Some(AppId::new("safari")));
    }

    #[test]
    fn a_broken_file_counts_as_empty() {
        let store = FakeStore::default();
        store.replace(Record::Memory, b"{").unwrap();
        assert_eq!(Memory::read(&store), Memory::default());
    }
}
