//! What stands in front of a window until the user answers.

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
    /// A folder. The user can make a new one in the panel.
    Folder,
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
