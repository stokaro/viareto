//! Settings in a folder for several computers: the row on the page Advanced,
//! the questions around it, and the looks into the folder.
//!
//! A worker thread looks, because a folder can be slow. Links never wait for
//! it: they open by what this computer knows, see [`viareto_core::sync`].

use std::sync::Arc;

use viareto_core::managed::Permission;
use viareto_core::ports::Store;
use viareto_core::say;
use viareto_core::sync::{self, Exchanged, Folder, Found, Start};
use viareto_ui_model::{
    Alert, Button, ButtonRole, Control, Dialog, FileDialog, FileUse, Row, SelectedPath, Tone,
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

fn not_used() -> String {
    say!("folder-not-used")
}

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
    folder: SelectedPath,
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
        let mut buttons = vec![Button::new(TAKE, say!("folder-take")).role(ButtonRole::Default)];
        if own > 0 {
            buttons.push(Button::new(TAKE_AND_ADD, say!("folder-take-and-add")));
        }
        buttons.push(cancel);
        Dialog::Alert(Alert {
            title: say!("folder-found"),
            text: say!(
                "folder-has",
                folder = self.folder.display().to_string(),
                count = self.rules
            ),
            tone: Tone::Info,
            buttons,
        })
    }
}

pub fn panel() -> FileDialog {
    FileDialog {
        key: FOLDER.into(),
        title: say!("folder-choose-title"),
        accept: say!("folder-choose-now"),
        purpose: FileUse::Folder { start: None },
        kinds: Vec::new(),
    }
}

pub fn row(folder: Option<&Folder>) -> Row {
    let Some(folder) = folder else {
        let choose = Button::new(CHOOSE, say!("folder-choose"));
        return Row::new(
            "several-computers",
            say!("folder"),
            Control::Buttons(vec![choose]),
        )
        .help(say!("folder-help"))
        .words(&say!("folder-search"));
    };
    let path = folder.path.display().to_string();
    let (tone, text) = match &folder.trouble {
        None => (Tone::Plain, say!("folder-in-use", folder = path)),
        Some(why) => (
            Tone::Warning,
            say!("folder-trouble", folder = path, why = why),
        ),
    };
    let control = super::shell::note(tone, text, vec![Button::new(LEAVE, say!("folder-leave"))]);
    Row::new("several-computers", say!("folder"), control).words(&say!("folder-search"))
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
            self.has_failed(&say!("folder-silent"));
        } else {
            self.look_into_folder();
        }
    }

    fn has_failed(&mut self, why: &str) {
        self.looks.failed = self.looks.failed.saturating_add(1);
        if self.looks.failed == PATIENCE {
            self.tell(say!("folder-trouble-now", why = why));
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
    pub(super) fn folder_seen(&mut self, folder: Arc<SelectedPath>, found: Result<Found, String>) {
        if self.leaving || !self.may_share() || self.file.folder().is_some() {
            return;
        }
        let Some((window, _)) = &mut self.options else {
            return;
        };
        if !window.finish_inspection(&folder) {
            return;
        }
        let folder = Arc::unwrap_or_clone(folder);
        match found {
            Ok(Found::Nothing) => {
                let start = Start::Create;
                self.start(Job::UseFolder { folder, start });
            }
            Ok(Found::Settings { rules }) => window.ask_about_folder(Chosen { folder, rules }),
            Err(why) => window.fail_with(not_used(), why),
        }
        self.draw_options();
    }

    pub(super) fn folder_used(&mut self, result: Result<Option<String>, String>) {
        match result {
            Ok(kept) => {
                self.looks.failed = 0;
                if let Some(kept) = kept {
                    self.tell(say!("folder-kept", file = kept));
                }
            }
            Err(why) => {
                if let Some((window, _)) = &mut self.options {
                    window.fail_with(not_used(), why);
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
            window.fail_with(options::not_saved(), error.to_string());
        }
        self.refresh();
    }
}
