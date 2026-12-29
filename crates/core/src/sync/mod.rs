//! Settings in a folder that a sync tool of the user keeps in step.
//!
//! The file in the folder is for every computer. Each computer also keeps
//! what it knows of that file in [`Record::Shared`]. Links are opened by that
//! copy: a folder can be slow, half written or not there, and no link waits
//! for it. [`exchange`] brings the two together.
//!
//! `docs/decisions/shared-settings.md` has the reasons, and
//! `docs/settings.md` the format.

mod document;
mod view;

#[cfg(test)]
mod tests;

use std::path::{Path as FilePath, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::prelude::{BASE64_STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use document::{Conflict, Document};
use document::{Fields, Path};
use view::{Allowed, View};

use crate::feature::Platform;
use crate::ports::{Aside, FolderGrant, Folders, PortError, Record, Store};
use crate::rules::file;
use crate::settings::{self, Loaded, SCHEMA_VERSION, Settings};
use crate::{say, word};

/// The name of the file in the folder.
pub const FILE_NAME: &str = "viareto.json";

/// How long a deletion is remembered. A computer that was away longer brings
/// its deleted rules back.
const REMEMBERS: Duration = Duration::from_secs(400 * 24 * 60 * 60);

fn milliseconds(at: SystemTime) -> u64 {
    let since = at.duration_since(UNIX_EPOCH).unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

/// What this computer knows of the shared settings, and what it keeps to
/// itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Local {
    pub folder: Folder,
    // This permission belongs to this copy alone, never to the document.
    grant: Option<FolderGrant>,
    /// Tells this computer from the others. It is a random number and says
    /// nothing about the computer.
    pub computer: String,
    pub system: Platform,
    document: Document,
    allowed: Allowed,
    /// What belongs to this computer alone.
    own: Fields,
    /// The file was not there the last time.
    is_missing: bool,
}

/// Where the shared settings are.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Folder {
    pub path: PathBuf,
    /// Why the file there could not be used the last time. The settings that
    /// this computer knows go on.
    pub trouble: Option<String>,
}

/// The same in the file.
#[derive(Deserialize, Serialize)]
struct Stored {
    folder: PathBuf,
    // A damaged or unrecognized grant must not cost us our local settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grant: Option<Value>,
    computer: String,
    system: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trouble: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    missing: bool,
    #[serde(default)]
    allowed: Allowed,
    #[serde(default)]
    own: Fields,
    document: Value,
}

impl Local {
    pub fn parse(content: &[u8]) -> Result<Local, String> {
        let stored: Stored = serde_json::from_slice(content)
            .map_err(|error| say!("shared-invalid", error = error.to_string()))?;
        let mut systems = Platform::ALL.into_iter();
        let system = systems.find(|system| system.key() == stored.system);
        let document = Document::read(stored.document.to_string().as_bytes())?;
        Ok(Local {
            folder: Folder {
                path: stored.folder,
                trouble: stored.trouble,
            },
            grant: stored
                .grant
                .as_ref()
                .and_then(Value::as_str)
                .and_then(|text| BASE64_STANDARD.decode(text).ok())
                .map(FolderGrant),
            computer: stored.computer,
            system: system.ok_or(word!("shared-other-system"))?,
            document,
            allowed: stored.allowed,
            own: stored.own,
            is_missing: stored.missing,
        })
    }

    pub fn write(&self) -> Vec<u8> {
        let document = serde_json::from_slice(&self.document.write());
        let stored = Stored {
            folder: self.folder.path.clone(),
            grant: self
                .grant
                .as_ref()
                .map(|grant| Value::String(BASE64_STANDARD.encode(&grant.0))),
            computer: self.computer.clone(),
            system: self.system.key().to_owned(),
            trouble: self.folder.trouble.clone(),
            missing: self.is_missing,
            allowed: self.allowed.clone(),
            own: self.own.clone(),
            document: document.expect("the document has just been written"),
        };
        let mut content = serde_json::to_vec_pretty(&stored).expect("only texts and numbers");
        content.push(b'\n');
        content
    }

    /// The settings of this computer.
    pub fn settings(&self) -> Loaded {
        let view = View {
            document: &self.document,
            system: self.system,
            allowed: &self.allowed,
        };
        let mut fields = view.fields(&self.own);
        let version = self.document.version.into();
        fields.insert("schema_version".to_owned(), version);
        settings::read(Value::Object(fields).to_string().as_bytes())
    }

    /// Takes a change that the user has made here. What is new gets another
    /// identity.
    pub fn change(&mut self, before: &Settings, after: &Settings, now: SystemTime) -> Vec<Renamed> {
        let (mut old, _, had) = view::split(before, self.system);
        let mut after = after.clone();
        let renamed = self.keep_apart(before, &mut after);
        let (new, own, allowed) = view::split(&after, self.system);
        if self.document.version < SCHEMA_VERSION {
            // The migration has changed more than the user.
            self.document.version = SCHEMA_VERSION;
            old.clear();
        }
        let now = milliseconds(now);
        view::apply(&mut self.document, &old, &new, &self.computer, now);
        // What is not in the settings any more is not allowed any more.
        self.allowed
            .retain(|line| allowed.contains(line) || !had.contains(line));
        self.allowed.extend(allowed);
        self.own = own;
        renamed
    }
}

/// The old identity of a rule or a mode, and the new one.
pub type Renamed = (String, String);

impl Local {
    /// Two computers count their new rules by themselves, and would give two
    /// rules one identity. So a new one gets the number of its computer. The
    /// same goes for modes.
    fn keep_apart(&self, before: &Settings, after: &mut Settings) -> Vec<Renamed> {
        let new_id = |id: &str, path: fn(String) -> Path| {
            let first = format!("{id}-{}", self.computer);
            let others = (2..).map(|number| format!("{first}-{number}"));
            // One that was deleted once does not come back.
            let is_free = |id: &String| !self.document.entries.contains_key(&path(id.clone()));
            let mut all = std::iter::once(first.clone()).chain(others);
            all.find(is_free).unwrap_or_default()
        };
        let mut renamed = Vec::new();
        for rule in &mut after.rules {
            if before.rules.iter().all(|old| old.id != rule.id) {
                let new = new_id(&rule.id, Path::Rule);
                renamed.push((std::mem::replace(&mut rule.id, new.clone()), new));
            }
        }
        for mode in &mut after.modes {
            if before.modes.iter().any(|old| old.id == mode.id) {
                continue;
            }
            let new = new_id(&mode.id, Path::Mode);
            let used = after.rules.iter_mut().flat_map(|rule| &mut rule.modes);
            for id in used.filter(|id| **id == mode.id) {
                id.clone_from(&new);
            }
            renamed.push((std::mem::replace(&mut mode.id, new.clone()), new));
        }
        renamed
    }
}

/// What this computer knows, when its settings are in a folder.
pub fn local(store: &(impl Store + ?Sized)) -> Result<Option<Local>, PortError> {
    let content = store.read(Record::Shared)?;
    let read = |content: Vec<u8>| {
        Local::parse(&content).map_err(|why| {
            let name = Record::Shared.file_name();
            PortError::new(say!("shared-read", name = name, why = why))
        })
    };
    content.map(read).transpose()
}

/// Why nobody can use what this computer knows, if that is so.
pub fn damage(store: &(impl Store + ?Sized)) -> Result<Option<String>, PortError> {
    let content = store.read(Record::Shared)?;
    Ok(content.and_then(|content| {
        let why = Local::parse(&content).err()?;
        Some(say!(
            "shared-read",
            name = Record::Shared.file_name(),
            why = why
        ))
    }))
}

/// What is in a folder that the user has chosen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Found {
    Nothing,
    /// Settings with so many rules.
    Settings {
        rules: usize,
    },
}

/// Looks into a folder before anything is changed.
pub fn look(folders: &(impl Folders + ?Sized), folder: &FilePath) -> Result<Found, PortError> {
    let Some(content) = folders.read(folder)? else {
        return Ok(Found::Nothing);
    };
    let document = usable(&content).map_err(PortError::new)?;
    let rules = document.order(&Path::RuleOrder).len();
    Ok(Found::Settings { rules })
}

/// The file in the folder, unless a newer Viareto has written it.
fn usable(content: &[u8]) -> Result<Document, String> {
    let document =
        Document::read(content).map_err(|why| say!("shared-read", name = FILE_NAME, why = why))?;
    match document.version {
        version if version > SCHEMA_VERSION => Err(say!(
            "shared-newer",
            file_name = FILE_NAME,
            version = version
        )),
        _ => Ok(document),
    }
}

/// What the user agreed to after inspecting the folder.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Start {
    /// Put this computer's settings into a folder that still has none.
    Create,
    /// Those of the folder take their place. A copy of the old ones is kept.
    Take,
    /// The same, and the rules of this computer come behind the others.
    TakeAndAdd,
}

/// Puts the settings into a folder, or uses the ones that are there. Returns
/// where the old settings of this computer are, if the others took their
/// place.
pub fn begin(
    store: &(impl Store + ?Sized),
    folders: &(impl Folders + ?Sized),
    folder: &FilePath,
    system: Platform,
    start: Start,
    now: SystemTime,
) -> Result<Option<String>, PortError> {
    let mut kept = None;
    let mut work = || {
        if store.read(Record::Shared)?.is_some() {
            return Err(PortError::new(say!("shared-already")));
        }
        let computer = folders.new_computer()?;
        let mine = match store.read(Record::Settings)? {
            Some(content) => settings::read(&content).settings,
            None => Settings::default(),
        };
        let found = folders.read(folder)?;
        if found.is_none() != (start == Start::Create) {
            return Err(PortError::new(say!("shared-changed")));
        }
        let mut local = Local {
            grant: folders.remember(folder)?,
            folder: Folder {
                path: folder.to_owned(),
                trouble: None,
            },
            computer: computer.clone(),
            system,
            document: Document::default(),
            allowed: Allowed::new(),
            own: Fields::new(),
            is_missing: false,
        };
        let is_new = found.is_none();
        match found {
            Some(content) => {
                local.document = usable(&content).map_err(PortError::new)?;
                // The history, a focus and what may run stay as they were.
                let (_, own, allowed) = view::split(&mine, system);
                (local.own, local.allowed) = (own, allowed);
                if start == Start::TakeAndAdd {
                    let before = local.settings().settings;
                    let mut after = before.clone();
                    add_rules(&mut after, mine.clone());
                    local.change(&before, &after, now);
                }
            }
            None => {
                // They stay as they are, because nobody else has any yet.
                let (parts, own, allowed) = view::split(&mine, system);
                (local.own, local.allowed) = (own, allowed);
                let none = view::Parts::new();
                view::apply(
                    &mut local.document,
                    &none,
                    &parts,
                    &computer,
                    milliseconds(now),
                );
            }
        }
        let document = local.document.write();
        if is_new {
            folders.create(folder, &document)?;
        } else {
            folders.replace(folder, &document)?;
        }
        store.replace(Record::Shared, &local.write())?;
        if is_new {
            store.remove(Record::Settings)?;
        } else if store.read(Record::Settings)?.is_some() {
            kept = Some(store.set_aside(Record::Settings, Aside::Replaced)?);
        }
        Ok(())
    };
    store.exclusive(&mut work)?;
    Ok(kept)
}

fn add_rules(there: &mut Settings, mut mine: Settings) {
    let mut names = Vec::new();
    for mut mode in mine.modes {
        let same = there.modes.iter().find(|other| other.name == mode.name);
        let id = match same {
            Some(same) => same.id.clone(),
            None => {
                let old = mode.id.clone();
                mode.id = crate::modes::fresh_id(&there.modes);
                let new = mode.id.clone();
                there.modes.push(mode);
                names.push((old, new));
                continue;
            }
        };
        names.push((mode.id, id));
    }
    for id in mine.rules.iter_mut().flat_map(|rule| &mut rule.modes) {
        if let Some((_, new)) = names.iter().find(|(old, _)| old == id) {
            id.clone_from(new);
        }
    }
    file::add(&mut there.rules, mine.rules);
}

/// Keeps the settings on this computer only. The file in the folder stays as
/// it is, for the others.
pub fn end(store: &(impl Store + ?Sized)) -> Result<(), PortError> {
    let mut work = || {
        let Some(local) = local(store)? else {
            return Ok(());
        };
        let settings = local.settings().settings;
        store.replace(Record::Settings, &settings::write(&settings))?;
        store.remove(Record::Shared)
    };
    store.exclusive(&mut work)
}

/// What an exchange has brought.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Exchanged {
    /// Something came from another computer.
    pub has_news: bool,
    pub conflicts: Vec<Conflict>,
    /// Why the folder cannot be used now. The next look can be better.
    pub trouble: Option<String>,
}

impl Local {
    /// This computer after a look at the file, and what two computers have
    /// changed at once.
    fn meet(
        &self,
        content: &Result<Option<Vec<u8>>, PortError>,
        new_computer: &str,
        now: SystemTime,
    ) -> (Local, Vec<Conflict>) {
        let mut new = self.clone();
        let (trouble, theirs) = match content {
            Err(error) => (Some(error.to_string()), None),
            // A sync tool can take the file away for a moment to replace it.
            Ok(None) if !self.is_missing => (None, None),
            Ok(None) => (None, Some(Document::default())),
            Ok(Some(content)) => match usable(content) {
                Ok(document) => (None, Some(document)),
                Err(why) => (Some(why), None),
            },
        };
        new.is_missing = matches!(content, Ok(None));
        new.folder.trouble = trouble;
        let Some(mut theirs) = theirs else {
            return (new, Vec::new());
        };
        let now = milliseconds(now);
        if new
            .document
            .part_from_twin(&theirs, &self.computer, new_computer)
        {
            new_computer.clone_into(&mut new.computer);
        }
        theirs.count_changes_by_hand(&new.document, &new.computer, now);
        let (mut merged, conflicts) = std::mem::take(&mut new.document).merge(theirs);
        let remembers = u64::try_from(REMEMBERS.as_millis()).unwrap_or(u64::MAX);
        merged.forget_old(now.saturating_sub(remembers));
        new.document = merged;
        (new, conflicts)
    }
}

/// The settings with what is in the folder now, for a program that only looks.
/// Nothing is written.
pub fn peek(
    store: &(impl Store + ?Sized),
    folders: &(impl Folders + ?Sized),
    now: SystemTime,
) -> Result<Option<(Loaded, Folder)>, PortError> {
    let Some(local) = local(store)? else {
        return Ok(None);
    };
    let content = folders
        .reopen(&local.folder.path, local.grant.as_ref())
        .and_then(|_access| folders.read(&local.folder.path));
    let (local, _) = local.meet(&content, &folders.new_computer()?, now);
    Ok(Some((local.settings(), local.folder)))
}

// Choosing the same path again starts a different exchange. The local
// computer number is new for each choice, even without a folder grant.
struct Choice {
    path: PathBuf,
    computer: String,
    grant: Option<FolderGrant>,
}

impl Choice {
    fn from_local(local: Local) -> Self {
        Self {
            path: local.folder.path,
            computer: local.computer,
            grant: local.grant,
        }
    }

    fn matches(&self, local: &Local) -> bool {
        self.path == local.folder.path
            && self.computer == local.computer
            && self.grant == local.grant
    }
}

/// Brings the file in the folder and what this computer knows together.
/// Nothing happens while the settings are not in a folder.
///
/// The folder can be slow, so no other program waits while it is read or
/// written.
pub fn exchange(
    store: &(impl Store + ?Sized),
    folders: &(impl Folders + ?Sized),
    now: SystemTime,
) -> Result<Exchanged, PortError> {
    let mut exchanged = Exchanged::default();
    let Some(choice) = local(store)?.map(Choice::from_local) else {
        return Ok(exchanged);
    };
    // Opening a folder may be slow. Hold its permission through the final
    // write, but never hold the local settings lock while opening it.
    let access = folders.reopen(&choice.path, choice.grant.as_ref());
    let content = match &access {
        Ok(_) => folders.read(&choice.path),
        Err(error) => Err(error.clone()),
    };
    let new_computer = folders.new_computer()?;
    let mut wanted = None;
    let mut work = || {
        let Some(old) = local(store)?.filter(|local| choice.matches(local)) else {
            return Ok(());
        };
        let (mut new, conflicts) = old.meet(&content, &new_computer, now);
        if let Ok(ref scope) = access
            && let Some(fresh) = scope.renewed()
        {
            new.grant = Some(fresh.clone());
        }
        exchanged.conflicts = conflicts;
        exchanged.has_news = new.document != old.document;
        exchanged.trouble.clone_from(&new.folder.trouble);
        if new != old {
            store.replace(Record::Shared, &new.write())?;
        }
        if new.folder.trouble.is_none() && (!new.is_missing || old.is_missing) {
            let there = content.as_ref().ok().and_then(Option::as_ref);
            let text = new.document.write();
            if Some(&text) != there {
                // Both the permission and the computer number can have
                // changed during the merge. Remember what we just saved.
                wanted = Some((Choice::from_local(new), text));
            }
        }
        Ok(())
    };
    store.exclusive(&mut work)?;
    if let Some((choice, text)) = wanted
        && let Err(error) = folders.replace(&choice.path, &text)
    {
        let problem = error.to_string();
        if !note(store, &choice, &problem)? {
            return Ok(Exchanged::default());
        }
        exchanged.trouble = Some(problem);
    }
    Ok(exchanged)
}

/// Returns whether the failure still belongs to the current choice.
fn note(store: &(impl Store + ?Sized), choice: &Choice, trouble: &str) -> Result<bool, PortError> {
    let mut noted = false;
    let mut work = || {
        if let Some(mut local) = local(store)?.filter(|local| choice.matches(local)) {
            local.folder.trouble = Some(trouble.to_owned());
            store.replace(Record::Shared, &local.write())?;
            noted = true;
        }
        Ok(())
    };
    store.exclusive(&mut work)?;
    Ok(noted)
}
