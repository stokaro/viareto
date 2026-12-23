//! The window with the links that opened lately.

use viareto_core::catalog::is_built;
use viareto_core::choice::{self, Choice};
use viareto_core::feature::Platform;
use viareto_core::history::{Entry as Kept, MOST};
use viareto_core::ports::Calendar;
use viareto_core::settings::Settings;
use viareto_core::target::{AppId, Target};
use viareto_ui_model::{
    Alert, Button, ButtonRole, Cell, Change, Column, Command, Content, Control, Dialog, Entry,
    Group, Icon, Key, Record, Room, Row, Submenu, Symbol, Table, TextField, TextKind, Tone,
};

use super::{options, place};
use crate::work::Seen;

const LIST: &str = "opened";
const SEARCH: &str = "search";
/// Turns the history on.
const KEEP: &str = "keep";
const AGAIN: &str = "open-again";
const COPY: &str = "copy";
const CLEAR: &str = "clear";
const CLEAR_ALL: &str = "clear-all";
const CANCEL: &str = "cancel";
// The commands of one line, after its key.
const LINE_AGAIN: &str = "again";
const LINE_COPY: &str = "copy";
const LINE_REMOVE: &str = "remove";
const LINE_OPEN: &str = "open/";
/// The place of the app that a link came from, among the columns.
const FROM: usize = 2;

/// What the window wants the application to do.
#[derive(Debug, PartialEq)]
pub enum Wish {
    Nothing,
    /// Keep the links from now on.
    Keep,
    /// The links take the way they took before.
    Again(Vec<Kept>),
    /// Open the link here, whatever the rules say.
    OpenIn(String, Target),
    Copy(String),
    Remove(Vec<u64>),
    Clear,
}

enum Front {
    AskToClear,
    Failed { title: &'static str, text: String },
}

/// The window. The links come from the file, the newest first.
#[derive(Default)]
pub struct History {
    kept: Vec<Kept>,
    search: String,
    selected: Vec<u64>,
    front: Option<Front>,
}

fn line_key(kept: &Kept) -> Key {
    Key::from(LIST).part(&kept.id.to_string())
}

impl History {
    /// The links have changed.
    pub fn set(&mut self, kept: Vec<Kept>) {
        self.kept = kept;
        let kept = &self.kept;
        self.selected
            .retain(|id| kept.iter().any(|kept| kept.id == *id));
    }

    /// The apps that the lines name, so that their icons can be found.
    pub fn apps(&self) -> impl Iterator<Item = AppId> {
        self.kept.iter().flat_map(|kept| {
            let source = kept.source.iter().map(|source| source.id.clone());
            let target = match &kept.target {
                Some(Target::App(target)) => Some(target.app.clone()),
                _ => None,
            };
            source.chain(target)
        })
    }

    pub fn fail(&mut self, title: &'static str, text: String) {
        self.front = Some(Front::Failed { title, text });
    }

    /// The user closed the dialog or the window. Returns whether the window
    /// stays.
    pub fn dismiss(&mut self) -> bool {
        self.front.take().is_some()
    }

    fn found(&self) -> impl Iterator<Item = &Kept> {
        let wanted = self.search.trim().to_lowercase();
        self.kept.iter().filter(move |kept| {
            let source = kept.source.as_ref().map(|source| source.name.as_str());
            [kept.link.as_str(), kept.name.as_str(), source.unwrap_or("")]
                .iter()
                .any(|text| text.to_lowercase().contains(&wanted))
        })
    }

    /// The selected links that are on the screen, in the order of the list.
    fn chosen(&self) -> Vec<&Kept> {
        self.found()
            .filter(|kept| self.selected.contains(&kept.id))
            .collect()
    }

    pub fn describe(
        &self,
        settings: &Settings,
        seen: &Seen,
        calendar: &dyn Calendar,
        platform: Platform,
    ) -> (Content, Option<Dialog>) {
        let choices = choice::shown(settings, &seen.browsers);
        let mut groups: Vec<Group> = Vec::new();
        for kept in self.found() {
            let day = Some(calendar.day(kept.time()));
            let record = line(kept, &choices, seen, calendar);
            match groups.last_mut().filter(|group| group.label == day) {
                Some(group) => group.records.push(record),
                None => groups.push(Group {
                    label: day,
                    records: vec![record],
                }),
            }
        }
        let mut columns = vec![
            Column::new("Time", Room::For("10:00 PM".to_owned())),
            Column::new("Link", Room::Rest),
            Column::new("From", Room::For("Microsoft Outlook".to_owned())),
            Column::new("Opened in", Room::For("Google Chrome, Work".to_owned())),
        ];
        // The column would be empty where Viareto does not see the app.
        if !is_built("rules.source-apps", platform) {
            columns.remove(FROM);
            let records = groups.iter_mut().flat_map(|group| &mut group.records);
            records.for_each(|record| drop(record.cells.remove(FROM)));
        }
        let has_chosen = !self.chosen().is_empty();
        let table = Table {
            title: "History".to_owned(),
            key: LIST.into(),
            label: "Opened links".to_owned(),
            tools: vec![search(&self.search)],
            notes: self.note(settings).into_iter().collect(),
            columns,
            groups,
            selected: self.chosen().into_iter().map(line_key).collect(),
            removes: true,
            empty: if self.kept.is_empty() {
                "No links yet."
            } else {
                "No link has this text."
            }
            .to_owned(),
            follows: false,
            buttons: vec![
                Button::new(CLEAR, "Clear History…")
                    .role(ButtonRole::Destructive)
                    .enabled(!self.kept.is_empty()),
                Button::new(COPY, "Copy Link").enabled(has_chosen),
                Button::new(AGAIN, "Open Again").enabled(has_chosen),
            ],
        };
        let dialog = self.front.as_ref().map(|front| match front {
            Front::AskToClear => Dialog::Alert(Alert {
                title: match self.kept.len() {
                    1 => "Remove the link from the history?".to_owned(),
                    count => format!("Remove all {count} links from the history?"),
                },
                text: "This cannot be undone.".to_owned(),
                tone: Tone::Warning,
                buttons: vec![
                    Button::new(CLEAR_ALL, "Clear History").role(ButtonRole::Destructive),
                    Button::new(CANCEL, "Cancel").role(ButtonRole::Cancel),
                ],
            }),
            Front::Failed { title, text } => options::failure(title, text),
        });
        (Content::Table(table), dialog)
    }

    /// Says that nothing is kept, with the button that changes it.
    fn note(&self, settings: &Settings) -> Option<Row> {
        (!settings.history.keep).then(|| {
            let rest = if self.kept.is_empty() {
                ""
            } else {
                " The links below are from before."
            };
            Row::new(
                "off",
                "Viareto does not keep the links that it opens",
                Control::Note {
                    tone: Tone::Info,
                    text: format!(
                        "The history holds the last {MOST} links and never leaves this \
                         computer.{rest}"
                    ),
                    buttons: vec![Button::new(KEEP, "Keep Links")],
                },
            )
        })
    }

    pub fn used(&mut self, key: &Key, change: &Change, settings: &Settings, seen: &Seen) -> Wish {
        let ids = |keys: &[Key]| -> Vec<u64> {
            let of = |key: &Key| self.kept.iter().find(|kept| line_key(kept) == *key);
            keys.iter().filter_map(|key| Some(of(key)?.id)).collect()
        };
        match (key.as_str(), change) {
            (SEARCH, Change::Typed(text)) => self.search.clone_from(text),
            (LIST, Change::Selected(keys)) => self.selected = ids(keys),
            (LIST, Change::Opened(key)) => {
                let kept = self.kept.iter().find(|kept| line_key(kept) == *key);
                return kept.map_or(Wish::Nothing, |kept| Wish::Again(vec![kept.clone()]));
            }
            (LIST, Change::Removed(keys)) => return Wish::Remove(ids(keys)),
            (LIST, Change::Copied(keys)) => {
                let ids = ids(keys);
                return copy(self.kept.iter().filter(|kept| ids.contains(&kept.id)));
            }
            (KEEP, _) => return Wish::Keep,
            (AGAIN, _) => {
                return Wish::Again(self.chosen().into_iter().cloned().collect());
            }
            (COPY, _) => return copy(self.chosen().into_iter()),
            (CLEAR, _) => self.front = Some(Front::AskToClear),
            (CLEAR_ALL, _) => {
                self.front = None;
                return Wish::Clear;
            }
            (CANCEL | options::CLOSE, _) => self.front = None,
            (key, Change::Pressed(_)) => return self.pressed(key, settings, seen),
            _ => {}
        }
        Wish::Nothing
    }

    /// A command from the menu of a line.
    fn pressed(&self, key: &str, settings: &Settings, seen: &Seen) -> Wish {
        let found = self.kept.iter().find_map(|kept| {
            let command = key.strip_prefix(line_key(kept).as_str())?;
            Some((kept, command.strip_prefix('/')?))
        });
        let Some((kept, command)) = found else {
            return Wish::Nothing;
        };
        match command {
            LINE_AGAIN => Wish::Again(vec![kept.clone()]),
            LINE_COPY => Wish::Copy(kept.link.to_string()),
            LINE_REMOVE => Wish::Remove(vec![kept.id]),
            _ => command
                .strip_prefix(LINE_OPEN)
                .and_then(|wanted| {
                    choice::shown(settings, &seen.browsers)
                        .into_iter()
                        .find(|choice| place::key(&choice.place) == wanted)
                })
                .map_or(Wish::Nothing, |choice| {
                    Wish::OpenIn(kept.link.to_string(), choice.place.target())
                }),
        }
    }
}

pub fn search(text: &str) -> Row {
    Row::new(
        SEARCH,
        "Search",
        Control::Text(TextField {
            text: text.to_owned(),
            example: "Search".to_owned(),
            kind: TextKind::Search,
        }),
    )
}

/// One link per line.
fn copy<'a>(links: impl Iterator<Item = &'a Kept>) -> Wish {
    let links: Vec<&str> = links.map(|kept| kept.link.as_str()).collect();
    if links.is_empty() {
        Wish::Nothing
    } else {
        Wish::Copy(links.join("\n"))
    }
}

fn line(kept: &Kept, choices: &[Choice], seen: &Seen, calendar: &dyn Calendar) -> Record {
    let key = line_key(kept);
    let time = calendar.time(kept.time(), false);
    let link = kept.link.as_str();
    let mut source = Cell::default();
    let mut from = String::new();
    if let Some(app) = &kept.source {
        source = Cell::new(&app.name).icon(place::app_icon(&app.id, seen));
        from = format!(" from {}", app.name);
    }
    let mut destination = Cell::new(&kept.name);
    destination.icon = match &kept.target {
        Some(target) => place::stored(target, seen).icon,
        None => None,
    }
    .or(Some(Icon::Symbol(Symbol::App)));
    let open = choices.iter().map(|choice| {
        let key = key.part("open").part(&place::key(&choice.place));
        Command::new(key, &choice.name)
            .icon(place::icon(&choice.place))
            .badge(place::badge(&choice.place))
            .into()
    });
    Record {
        label: format!("{link}{from}, opened in {} at {time}", kept.name),
        cells: vec![
            Cell::new(time).tone(Tone::Secondary),
            Cell::new(link),
            source,
            destination,
        ],
        menu: vec![
            Command::new(key.part(LINE_AGAIN), "Open Again").into(),
            Entry::Submenu(Submenu {
                label: "Open In".to_owned(),
                icon: None,
                enabled: !choices.is_empty(),
                entries: open.collect(),
            }),
            Command::new(key.part(LINE_COPY), "Copy Link").into(),
            Entry::Separator,
            Command::new(key.part(LINE_REMOVE), "Remove from History").into(),
        ],
        key,
    }
}
