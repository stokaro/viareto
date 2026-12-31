//! What stands in front of a window until the user answers.

use std::fmt;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{Button, Key, Section, Tone};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dialog {
    Alert(Alert),
    Sheet(Sheet),
    File(FileDialog),
}

/// A question in the platform's own alert.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Alert {
    pub title: String,
    /// What happens with each answer.
    pub text: String,
    pub tone: Tone,
    pub buttons: Vec<Button>,
}

/// Rows in front of a window, such as the preview of an import.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Sheet {
    pub title: String,
    pub sections: Vec<Section>,
    pub buttons: Vec<Button>,
}

/// The platform's panel for a file or an app.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileDialog {
    pub key: Key,
    pub title: String,
    /// The label of the button that accepts.
    pub accept: String,
    pub purpose: FileUse,
    pub kinds: Vec<FileKind>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FileUse {
    Open,
    /// An installed app. The shell offers the apps the way its platform does:
    /// the folder with the applications, or a list of them.
    App,
    /// A folder. The user can make a new one in the panel, unless the
    /// application names the one that the panel starts in.
    Folder {
        start: Option<PathBuf>,
    },
    /// With the name the file gets unless the user changes it.
    Save {
        name: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileKind {
    pub label: String,
    /// Without the dot.
    pub extensions: Vec<String>,
}

/// A file, folder or application chosen in a system panel. Some platforms
/// grant access only for the lifetime of a resource supplied by the panel.
/// The last copy releases that resource, including on cancellation or error.
#[derive(Clone)]
pub struct SelectedPath {
    path: PathBuf,
    _access: Option<Arc<dyn Send + Sync>>,
}

impl SelectedPath {
    /// Keep a platform resource with the selection while a worker uses it.
    /// No consumer of the path needs to know how access is released.
    pub fn holding(path: PathBuf, access: impl Send + Sync + 'static) -> Self {
        Self {
            path,
            _access: Some(Arc::new(access)),
        }
    }
}

impl<P: Into<PathBuf>> From<P> for SelectedPath {
    fn from(path: P) -> Self {
        Self {
            path: path.into(),
            _access: None,
        }
    }
}

impl Deref for SelectedPath {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

// Events compare the user's choice. The resource is private to the shell.
impl PartialEq for SelectedPath {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path
    }
}

impl Eq for SelectedPath {}

impl fmt::Debug for SelectedPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SelectedPath").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_copy_releases_the_panel_resource() {
        let permit = Arc::new(());
        let observer = Arc::downgrade(&permit);
        let picked = SelectedPath::holding("chosen/private".into(), permit);
        let plain = SelectedPath::from("chosen/private");
        assert_eq!(picked, plain);
        assert!(picked.ends_with("private"));
        assert!(!format!("{picked:?}").contains("private"));
        let work = picked.clone();
        drop(picked);
        assert!(observer.upgrade().is_some());
        drop(work);
        assert!(observer.upgrade().is_none());
    }
}
