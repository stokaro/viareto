//! Settings in a folder for several computers: the row on the page Advanced,
//! the questions around it, and the looks into the folder.
//!
//! A worker thread looks, because a folder can be slow. Links never wait for
//! it: they open by what this computer knows, see [`viareto_core::sync`].

use std::path::PathBuf;

use viareto_core::managed::Permission;
use viareto_core::ports::Store;
use viareto_core::sync::{self, Exchanged, Folder, Found, Start};
use viareto_ui_model::{
    Alert, Button, ButtonRole, Control, Dialog, FileDialog, FileUse, Row, Tone,
};

use super::{App, Effect, options};
use crate::work::Job;

pub const CHOOSE: &str = "choose-folder";
pub const LEAVE: &str = "leave-folder";
/// The answers to the question what happens to the own settings.
pub const TAKE: &str = "take-folder";
pub const TAKE_AND_ADD: &str = "take-folder-and-add";
/// The panel.
pub const FOLDER: &str = "folder";

const NOT_USED: &str = "The folder cannot be used";

/// A disk that comes later than Viareto, or a file that a sync tool is still
/// writing, is nobody's concern. After so many looks in a row it is.
const PATIENCE: u32 = 4;

/// Where the looks into the folder stand.
#[derive(Debug, Default)]
pub struct Looks {
    /// A job looks at the moment.
    runs: bool,
    /// Something has changed since it began.
    again: bool,
    /// [`super::Message::Look`] is on its way.
    waits: bool,
    /// How many of the last ones did not work.
    failed: u32,
}

/// A folder with settings in it, before the user has agreed.
pub struct Chosen {
    folder: PathBuf,
    rules: usize,
}

impl Chosen {
    pub fn answer(self, key: &str) -> Option<Job> {
        let start = match key {
            TAKE => Start::Take,
            TAKE_AND_ADD => Start::TakeAndAdd,
            _ => return None,
        };
        let folder = self.folder;
        Some(Job::UseFolder { folder, start })
    }

    /// `own` is how many rules this computer has.
    pub fn alert(&self, own: usize, cancel: Button) -> Dialog {
        let count = match self.rules {
            0 => "settings without a rule".to_owned(),
            1 => "settings with one rule".to_owned(),
            count => format!("settings with {count} rules"),
        };
        let mut buttons = vec![Button::new(TAKE, "Use Them").role(ButtonRole::Default)];
        if own > 0 {
            buttons.push(Button::new(TAKE_AND_ADD, "Use Them and Add My Rules"));
        }
        buttons.push(cancel);
        Dialog::Alert(Alert {
            title: "Use the settings that are in this folder?".to_owned(),
            text: format!(
                "{} has {count}. They take the place of the settings on this computer, and a copy \
                 of yours is kept.",
                self.folder.display()
            ),
            tone: Tone::Info,
            buttons,
        })
    }
}

pub fn panel() -> FileDialog {
    FileDialog {
        key: FOLDER.into(),
        title: "Choose the folder for the settings of your computers.".to_owned(),
        accept: "Use This Folder".to_owned(),
        purpose: FileUse::Folder,
        kinds: Vec::new(),
    }
}

pub fn row(folder: Option<&Folder>) -> Row {
    let words = [
        "sync",
        "share",
        "cloud",
        "icloud",
        "dropbox",
        "syncthing",
        "git",
        "dotfiles",
        "backup",
        "computers",
    ];
    let Some(folder) = folder else {
        let choose = Button::new(CHOOSE, "Choose a Folder…");
        return Row::new(
            "several-computers",
            "Settings for several computers",
            Control::Buttons(vec![choose]),
        )
        .help("Put them into a folder that iCloud Drive, Dropbox, Syncthing or Git keeps in step. Viareto itself sends nothing.")
        .words(&words);
    };
    let path = folder.path.display();
    let (tone, text) = match &folder.trouble {
        None => (
            Tone::Plain,
            format!("Your settings and rules are in {path}."),
        ),
        Some(why) => (
            Tone::Warning,
            format!(
                "The settings in {path} cannot be used at the moment: {why}. Viareto goes on \
                 with the ones it knows, and your changes wait on this computer."
            ),
        ),
    };
    let control = Control::Note {
        tone,
        text,
        buttons: vec![Button::new(LEAVE, "Stop Using the Folder")],
    };
    Row::new(
        "several-computers",
        "Settings for several computers",
        control,
    )
    .words(&words)
}

impl<S: Store> App<S> {
    /// Without a permission the folder is left alone, and this computer goes
    /// on with what it knows.
    fn may_share(&self) -> bool {
        self.settings().allows(Permission::SettingsFolder)
    }

    /// Looks into the folder now. A look that goes on already has not seen
    /// the last change.
    pub(super) fn look_into_folder(&mut self) {
        if self.leaving || self.file.folder().is_none() || !self.may_share() {
            return;
        }
        if self.looks.runs {
            self.looks.again = true;
            return;
        }
        self.looks.runs = true;
        // Nobody waits for it before Viareto ends: what this computer knows is
        // written already, and the next start goes on with it.
        self.effects.push(Effect::Do(Job::Exchange));
    }

    /// The time until the next look is over.
    pub(super) fn time_to_look(&mut self) {
        self.looks.waits = false;
        if self.looks.runs {
            // A folder on a network can take forever.
            self.has_failed("it does not answer");
        } else {
            self.look_into_folder();
        }
    }

    fn has_failed(&mut self, why: &str) {
        self.looks.failed = self.looks.failed.saturating_add(1);
        if self.looks.failed == PATIENCE {
            self.tell(format!(
                "The settings in the folder cannot be used: {why}. Viareto goes on with the ones \
                 it knows, and your changes wait on this computer."
            ));
        }
    }

    /// The folder gets the changes of this computer at once, and those of the
    /// others come after a while.
    pub(super) fn keep_in_step(&mut self) {
        if self.file.take_ahead() {
            self.look_into_folder();
        }
        let is_shared = self.file.folder().is_some() && !self.leaving && self.may_share();
        if is_shared && !self.looks.waits {
            self.looks.waits = true;
            self.effects.push(Effect::LookLater);
        }
    }

    pub(super) fn exchanged(&mut self, result: Result<Exchanged, String>) {
        self.looks.runs = false;
        let trouble = match result {
            Ok(exchanged) => {
                for conflict in exchanged.conflicts {
                    self.tell(conflict.to_string());
                }
                exchanged.trouble
            }
            Err(why) => Some(why),
        };
        match trouble {
            None => self.looks.failed = 0,
            Some(why) => self.has_failed(&why),
        }
        self.refresh();
        if std::mem::take(&mut self.looks.again) {
            self.look_into_folder();
        }
    }

    /// What is in the folder that the user has chosen.
    pub(super) fn folder_seen(&mut self, folder: PathBuf, found: Result<Found, String>) {
        let Some((window, _)) = &mut self.options else {
            return;
        };
        match found {
            Ok(Found::Nothing) => {
                let start = Start::Take;
                self.start(Job::UseFolder { folder, start });
            }
            Ok(Found::Settings { rules }) => window.ask_about_folder(Chosen { folder, rules }),
            Err(why) => window.fail_with(NOT_USED, why),
        }
        self.draw_options();
    }

    pub(super) fn folder_used(&mut self, result: Result<Option<String>, String>) {
        match result {
            Ok(kept) => {
                self.looks.failed = 0;
                if let Some(kept) = kept {
                    self.tell(format!("Your settings from before are kept as {kept}."));
                }
            }
            Err(why) => {
                if let Some((window, _)) = &mut self.options {
                    window.fail_with(NOT_USED, why);
                }
            }
        }
        self.refresh();
        self.draw_options();
    }

    pub(super) fn leave_folder(&mut self) {
        if let Err(error) = sync::end(self.file.store())
            && let Some((window, _)) = &mut self.options
        {
            window.fail_with(options::NOT_SAVED, error.to_string());
        }
        self.refresh();
    }
}
