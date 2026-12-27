//! The window that shows what happens to each link, step by step.
//!
//! The lines are in memory while the window is open. Closing it forgets them.

use std::collections::VecDeque;
use std::time::SystemTime;

use viareto_core::event::{Event, EventKind, Stage};
use viareto_core::modes::Why;
use viareto_core::ports::Calendar;
use viareto_core::request::{Channel, Confidence, RequestId, Source};
use viareto_core::target::Target;
use viareto_ui_model::{
    Button, Cell, Change, Choice, Column, Content, Control, Group, Key, Record, Room, Row, Table,
    Tone,
};

use super::history::search;

/// The log holds this many lines. The oldest go first.
pub const MOST: usize = 1000;

const LIST: &str = "events";
const SEARCH: &str = "search";
const FILTER: &str = "filter";
const EXPLAINED: &str = "explained";
const COPY: &str = "copy-log";
const CLEAR: &str = "clear-log";

/// What the user can look for.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Filter {
    #[default]
    All,
    Received,
    Changed,
    Console,
    Decided,
    Opened,
    Problems,
}

impl Filter {
    const ALL: [(Filter, &'static str, &'static str); 7] = [
        (Filter::All, "all", "Everything"),
        (Filter::Received, "received", "Received links"),
        (Filter::Changed, "changed", "Changes of the link"),
        (Filter::Console, "console", "Output of scripts"),
        (Filter::Decided, "decided", "Rules and decisions"),
        (Filter::Opened, "opened", "Opened links"),
        (Filter::Problems, "problems", "Problems"),
    ];

    fn key(self) -> &'static str {
        let mut all = Filter::ALL.iter();
        all.find(|(filter, ..)| *filter == self)
            .map_or("all", |(_, key, _)| key)
    }
}

/// What the window wants the application to do.
#[derive(Debug, PartialEq)]
pub enum Wish {
    Nothing,
    Copy(String),
    /// The user has read what the log is.
    Explained,
}

struct Line {
    id: u64,
    kind: Filter,
    what: String,
    /// The link at that moment.
    link: String,
    details: String,
    tone: Tone,
}

/// The lines of one link.
struct Trace {
    of: (RequestId, usize),
    started: SystemTime,
    link: String,
    lines: VecDeque<Line>,
}

#[derive(Default)]
pub struct Log {
    traces: VecDeque<Trace>,
    /// How many lines there are.
    count: usize,
    next: u64,
    filter: Filter,
    search: String,
    selected: Vec<Key>,
    is_explained: bool,
}

fn line_key(line: &Line) -> Key {
    Key::from("event").part(&line.id.to_string())
}

impl Log {
    /// `is_explained` leaves out the note that says what the log is.
    pub fn new(is_explained: bool) -> Log {
        Log {
            is_explained,
            ..Log::default()
        }
    }

    pub fn add(&mut self, event: Event, now: SystemTime) {
        let of = (event.request, event.index);
        let at = match self.traces.iter().position(|trace| trace.of == of) {
            Some(at) => at,
            None => {
                self.traces.push_back(Trace {
                    of,
                    started: now,
                    link: String::new(),
                    lines: VecDeque::new(),
                });
                self.traces.len() - 1
            }
        };
        let trace = &mut self.traces[at];
        let told = tell(event.kind);
        if let Some(link) = told.link {
            trace.link = link;
        }
        trace.lines.push_back(Line {
            id: self.next,
            kind: told.kind,
            what: told.what,
            link: trace.link.clone(),
            details: told.details,
            tone: told.tone,
        });
        self.next += 1;
        self.count += 1;
        while self.count > MOST {
            let Some(oldest) = self.traces.front_mut() else {
                break;
            };
            self.count -= usize::from(oldest.lines.pop_front().is_some());
            if oldest.lines.is_empty() {
                self.traces.pop_front();
            }
        }
    }

    /// The lines that the filter and the search leave, by link.
    fn found(&self) -> impl Iterator<Item = (&Trace, Vec<&Line>)> {
        let wanted = self.search.trim().to_lowercase();
        self.traces.iter().filter_map(move |trace| {
            let lines: Vec<&Line> = trace
                .lines
                .iter()
                .filter(|line| self.filter == Filter::All || self.filter == line.kind)
                .filter(|line| {
                    [&line.what, &line.link, &line.details]
                        .iter()
                        .any(|text| text.to_lowercase().contains(&wanted))
                })
                .collect();
            (!lines.is_empty()).then_some((trace, lines))
        })
    }

    pub fn describe(&self, calendar: &dyn Calendar) -> Content {
        let groups: Vec<Group> = self
            .found()
            .map(|(trace, lines)| Group {
                label: Some(calendar.time(trace.started, true)),
                records: lines.into_iter().map(record).collect(),
            })
            .collect();
        let shown = |key: &&Key| {
            let mut records = groups.iter().flat_map(|group| &group.records);
            records.any(|record| record.key == **key)
        };
        let selected = self.selected.iter().filter(shown).cloned().collect();
        let is_empty = groups.is_empty();
        Content::Table(Table {
            title: "Log".to_owned(),
            key: LIST.into(),
            label: "What happened to each link".to_owned(),
            tools: vec![
                Row::new(
                    FILTER,
                    "Show",
                    Control::Choice {
                        options: Filter::ALL
                            .map(|(_, key, label)| Choice::new(key, label))
                            .to_vec(),
                        chosen: Some(self.filter.key().into()),
                    },
                ),
                search(&self.search),
            ],
            notes: self.note().into_iter().collect(),
            columns: vec![
                Column::new("Event", Room::For("Rule's script skipped".to_owned())),
                Column::new("Link", Room::Rest),
                Column::new("Details", Room::Rest),
            ],
            groups,
            selected,
            removes: false,
            empty: if self.count == 0 {
                "Click a link in another app to see what happens to it."
            } else {
                "Nothing of this kind has happened."
            }
            .to_owned(),
            follows: true,
            buttons: vec![
                Button::new(CLEAR, "Clear").enabled(self.count > 0),
                Button::new(COPY, "Copy as Text").enabled(!is_empty),
            ],
        })
    }

    fn note(&self) -> Option<Row> {
        (!self.is_explained).then(|| {
            Row::new(
                EXPLAINED,
                "The log exists only while this window is open",
                Control::Note {
                    tone: Tone::Info,
                    text: format!(
                        "It holds the last {MOST} lines, and nothing is written to a file."
                    ),
                    buttons: vec![Button::new("got-it", "OK")],
                },
            )
        })
    }

    pub fn used(&mut self, key: &Key, change: &Change, calendar: &dyn Calendar) -> Wish {
        match (key.as_str(), change) {
            (SEARCH, Change::Typed(text)) => self.search.clone_from(text),
            (FILTER, Change::Chosen(chosen)) => {
                let mut all = Filter::ALL.iter();
                if let Some((filter, ..)) = all.find(|(_, key, _)| *key == chosen.as_str()) {
                    self.filter = *filter;
                }
            }
            (LIST, Change::Selected(keys)) => self.selected.clone_from(keys),
            (LIST, Change::Copied(keys)) => {
                return Wish::Copy(self.text(calendar, |line| keys.contains(&line_key(line))));
            }
            (COPY, _) => return Wish::Copy(self.text(calendar, |_| true)),
            (CLEAR, _) => {
                self.traces.clear();
                self.count = 0;
            }
            ("got-it", _) => {
                self.is_explained = true;
                return Wish::Explained;
            }
            _ => {}
        }
        Wish::Nothing
    }

    /// The lines on the screen as text, with a tab between the columns.
    fn text(&self, calendar: &dyn Calendar, is_wanted: impl Fn(&Line) -> bool) -> String {
        let mut text = String::new();
        for (trace, lines) in self.found() {
            let time = calendar.time(trace.started, true);
            for line in lines.into_iter().filter(|line| is_wanted(line)) {
                let columns = [&time, &line.what, &line.link, &line.details];
                let columns = columns.map(|column| column.replace(['\n', '\t'], " "));
                text.push_str(columns.join("\t").trim_end());
                text.push('\n');
            }
        }
        text
    }
}

fn record(line: &Line) -> Record {
    let mut label = line.what.clone();
    for part in [&line.link, &line.details] {
        if !part.is_empty() {
            label.push_str(", ");
            label.push_str(part);
        }
    }
    Record {
        key: line_key(line),
        label,
        cells: vec![
            Cell::new(&line.what).tone(line.tone),
            Cell::new(&line.link),
            Cell::new(&line.details),
        ],
        menu: Vec::new(),
    }
}

/// An event in words.
struct Told {
    kind: Filter,
    what: String,
    /// The link, if the event says what it is now.
    link: Option<String>,
    details: String,
    tone: Tone,
}

fn tell(event: EventKind) -> Told {
    let told = |kind: Filter, what: &str, details: String| Told {
        kind,
        what: what.to_owned(),
        link: None,
        details,
        tone: if kind == Filter::Problems {
            Tone::Error
        } else {
            Tone::Plain
        },
    };
    match event {
        EventKind::Received {
            link,
            channel,
            source,
        } => Told {
            link: Some(link.to_string()),
            ..told(Filter::Received, "Received", origin(channel, &source))
        },
        EventKind::InMode { name, why } => {
            let why = match why {
                Why::Nothing => "",
                Why::Chosen => ", as you chose",
                Why::Schedule => ", by its schedule",
                Why::Focus => ", while the Focus is on",
            };
            told(Filter::Decided, "Mode", format!("{name}{why}"))
        }
        EventKind::Changed {
            stage,
            before,
            after,
            how,
        } => {
            let how = if how.is_empty() {
                String::new()
            } else {
                format!("{how}. ")
            };
            Told {
                link: Some(after.to_string()),
                ..told(
                    Filter::Changed,
                    &capital(stage.done()),
                    format!("{how}Before: {before}"),
                )
            }
        }
        EventKind::StageFailed { stage, error } => {
            told(Filter::Problems, &capital(failed(stage)), error)
        }
        EventKind::Console { line, .. } => told(Filter::Console, "Console", line),
        EventKind::KeptProtected { link } => Told {
            link: Some(link.to_string()),
            ..told(
                Filter::Changed,
                "Kept as it came",
                "The rules saw the destination, and the browser gets the redirect page.".to_owned(),
            )
        },
        EventKind::RuleMatched {
            name,
            managed_by,
            value,
            ..
        } => told(Filter::Decided, "Rule matched", {
            let value = value.map(|value| format!(", by {value}"));
            let managed = managed_by.map(|by| format!(" (managed by {by})"));
            format!(
                "{name}{}{}",
                value.unwrap_or_default(),
                managed.unwrap_or_default()
            )
        }),
        EventKind::RuleSkipped { name, why, .. } => told(
            Filter::Decided,
            "Rule passed over",
            format!("{name}: {why}"),
        ),
        EventKind::ServiceMatched { name, .. } => told(Filter::Decided, "Service matched", name),
        EventKind::ServiceSkipped { name, why, .. } => told(
            Filter::Decided,
            "Service passed over",
            format!("{name}: {why}"),
        ),
        EventKind::OptionDropped { option, why } => told(
            Filter::Decided,
            "Option left out",
            format!("{option}: {why}"),
        ),
        EventKind::Picked { from, name, why } => told(
            Filter::Decided,
            "One of several",
            format!("{}: {name}, because {why}", capital(&from)),
        ),
        EventKind::Decided {
            link,
            to,
            name,
            options,
            reason,
        } => {
            let (what, to) = match to {
                Target::Nothing => ("Stays closed", String::new()),
                Target::Copy => ("Is copied", String::new()),
                _ => ("Goes to", format!("{name}{}, ", options.in_words())),
            };
            Told {
                link: Some(link.to_string()),
                ..told(Filter::Decided, what, format!("{to}because {reason}"))
            }
        }
        EventKind::Asked => told(Filter::Opened, "Picker shown", String::new()),
        EventKind::Opened { name } => told(Filter::Opened, "Opened", name),
        EventKind::Stayed { name } => told(Filter::Opened, "Stayed in its tab", name),
        EventKind::Ran { name } => told(
            Filter::Opened,
            "Automation ended",
            format!("{name}, without an error"),
        ),
        EventKind::Dropped => told(Filter::Opened, "Kept closed", String::new()),
        EventKind::Copied => told(Filter::Opened, "Copied", String::new()),
        EventKind::TargetFailed { name, error } => told(
            Filter::Problems,
            "Cannot be used",
            format!("{name}: {error}"),
        ),
        EventKind::NotOpened { error } => told(Filter::Problems, "Did not open", error),
    }
}

/// How a link arrived, and from where.
fn origin(channel: Channel, source: &Source) -> String {
    let way = match channel {
        Channel::Click => "Clicked",
        Channel::File => "Opened as a file",
        Channel::Handoff => "Handed over from another device",
        Channel::Airdrop => "Received through AirDrop",
        Channel::Share => "Shared",
        Channel::Services => "Sent from the Services menu",
        Channel::Clipboard => "Taken from the clipboard",
        Channel::Extension => "Sent by the browser extension",
        Channel::Page => "Clicked on a page",
        Channel::UrlScheme => "Sent as a viareto: link",
        Channel::Automation => "Sent by an automation",
        Channel::CommandLine => "Sent from the command line",
    };
    match source {
        Source::Known(app) if app.confidence == Confidence::Likely => {
            format!("{way}, probably in {}", app.name)
        }
        Source::Known(app) => format!("{way} in {}", app.name),
        // The clipboard has no sender.
        Source::Unknown(_) if channel == Channel::Clipboard => way.to_owned(),
        Source::Unknown(why) => format!("{way}. App unknown: {why}"),
    }
}

const fn failed(stage: Stage) -> &'static str {
    match stage {
        Stage::Unwrap => "not unwrapped",
        Stage::Expand => "not expanded",
        Stage::Clean => "not cleaned",
        Stage::Script => "script skipped",
        Stage::RuleScript => "rule's script skipped",
        Stage::Rules => "rules skipped",
        Stage::Https => "not moved to HTTPS",
        Stage::Edit => "not changed",
        Stage::Open => "not opened",
    }
}

fn capital(words: &str) -> String {
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_core::event::Reason;
    use viareto_core::link::Link;
    use viareto_core::target::OpenOptions;

    const SHORT: &str = "https://short.example/a";
    const LONG: &str = "https://long.example/";

    fn link(text: &str) -> Link {
        Link::parse(text).unwrap()
    }

    fn check(event: EventKind, kind: Filter, words: [&str; 3]) {
        let told = tell(event);
        let link = told.link.unwrap_or_default();
        assert_eq!([&told.what, &link, &told.details], words);
        assert_eq!(told.kind, kind, "{words:?}");
        let is_problem = kind == Filter::Problems;
        assert_eq!(told.tone == Tone::Error, is_problem, "{words:?}");
    }

    #[test]
    fn every_change_of_a_link_shows_it_before_and_after() {
        let before = format!("Before: {SHORT}");
        for (stage, done) in [
            (Stage::Unwrap, "Unwrapped"),
            (Stage::Expand, "Expanded"),
            (Stage::Clean, "Cleaned"),
            (Stage::Script, "Changed by the script"),
            (Stage::RuleScript, "Changed by the rule's script"),
            (Stage::Https, "Moved to HTTPS"),
            (Stage::Edit, "Changed by you in the picker"),
        ] {
            let changed = |how: &str| EventKind::Changed {
                stage,
                before: link(SHORT),
                after: link(LONG),
                how: how.to_owned(),
            };
            check(changed(""), Filter::Changed, [done, LONG, &before]);
            let how = format!("over the network. {before}");
            check(
                changed("over the network"),
                Filter::Changed,
                [done, LONG, &how],
            );
        }
        check(
            EventKind::KeptProtected { link: link(SHORT) },
            Filter::Changed,
            [
                "Kept as it came",
                SHORT,
                "The rules saw the destination, and the browser gets the redirect page.",
            ],
        );
    }

    #[test]
    fn every_decision_says_why() {
        let (id, name, why) = ("id".to_owned(), "Wiki".to_owned(), "it is gone".to_owned());
        let decided = Filter::Decided;
        check(
            EventKind::RuleMatched {
                id: id.clone(),
                name: name.clone(),
                managed_by: None,
                value: None,
            },
            decided,
            ["Rule matched", "", "Wiki"],
        );
        check(
            EventKind::RuleMatched {
                id: id.clone(),
                name: name.clone(),
                managed_by: Some("Example Corp".to_owned()),
                value: Some("a.example".to_owned()),
            },
            decided,
            [
                "Rule matched",
                "",
                "Wiki, by a.example (managed by Example Corp)",
            ],
        );
        check(
            EventKind::RuleSkipped {
                id: id.clone(),
                name: name.clone(),
                why: why.clone(),
            },
            decided,
            ["Rule passed over", "", "Wiki: it is gone"],
        );
        check(
            EventKind::ServiceMatched {
                key: id.clone(),
                name: name.clone(),
            },
            decided,
            ["Service matched", "", "Wiki"],
        );
        check(
            EventKind::ServiceSkipped {
                key: id,
                name,
                why: why.clone(),
            },
            decided,
            ["Service passed over", "", "Wiki: it is gone"],
        );
        check(
            EventKind::OptionDropped {
                option: "new window",
                why,
            },
            decided,
            ["Option left out", "", "new window: it is gone"],
        );
        check(
            EventKind::Decided {
                link: link(LONG),
                to: Target::Prompt,
                name: "Chrome".to_owned(),
                options: OpenOptions {
                    background: true,
                    new_window: true,
                    ..OpenOptions::default()
                },
                reason: Reason::Chosen,
            },
            decided,
            [
                "Goes to",
                LONG,
                "Chrome, in the background, in a new window, because it was chosen",
            ],
        );
    }

    #[test]
    fn the_end_of_a_link_and_every_problem_are_told() {
        let (name, error) = ("Chrome".to_owned(), "no such file".to_owned());
        check(EventKind::Asked, Filter::Opened, ["Picker shown", "", ""]);
        check(
            EventKind::Ran {
                name: "the automation Save".to_owned(),
            },
            Filter::Opened,
            [
                "Automation ended",
                "",
                "the automation Save, without an error",
            ],
        );
        check(
            EventKind::Opened { name: name.clone() },
            Filter::Opened,
            ["Opened", "", "Chrome"],
        );
        check(
            EventKind::TargetFailed {
                name,
                error: error.clone(),
            },
            Filter::Problems,
            ["Cannot be used", "", "Chrome: no such file"],
        );
        check(
            EventKind::NotOpened {
                error: error.clone(),
            },
            Filter::Problems,
            ["Did not open", "", "no such file"],
        );
        for (stage, failed) in [
            (Stage::Expand, "Not expanded"),
            (Stage::Script, "Script skipped"),
            (Stage::RuleScript, "Rule's script skipped"),
        ] {
            check(
                EventKind::StageFailed {
                    stage,
                    error: error.clone(),
                },
                Filter::Problems,
                [failed, "", "no such file"],
            );
        }
        check(
            EventKind::Console {
                stage: Stage::Script,
                line: "moved /start".to_owned(),
            },
            Filter::Console,
            ["Console", "", "moved /start"],
        );
    }
}
