//! The window that shows what happens to each link, step by step.
//!
//! The lines are in memory while the window is open. Closing it forgets them.

use std::collections::VecDeque;
use std::time::SystemTime;

use viareto_core::event::{Event, EventKind, Stage};
use viareto_core::modes::Why;
use viareto_core::ports::Calendar;
use viareto_core::request::{Channel, Confidence, RequestId, Source};
use viareto_core::say;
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
    const ALL: [(Filter, &'static str, super::Label); 7] = [
        (Filter::All, "all", || say!("log-all")),
        (Filter::Received, "received", || say!("log-received")),
        (Filter::Changed, "changed", || say!("log-changed")),
        (Filter::Console, "console", || say!("log-console")),
        (Filter::Decided, "decided", || say!("log-decided")),
        (Filter::Opened, "opened", || say!("log-opened")),
        (Filter::Problems, "problems", || say!("log-problems")),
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
            title: say!("log-title"),
            key: LIST.into(),
            label: say!("log-list"),
            tools: vec![
                Row::new(
                    FILTER,
                    say!("log-show"),
                    Control::Choice {
                        options: Filter::ALL
                            .map(|(_, key, label)| Choice::new(key, label()))
                            .to_vec(),
                        chosen: Some(self.filter.key().into()),
                    },
                ),
                search(&self.search),
            ],
            notes: self.note().into_iter().collect(),
            columns: vec![
                Column::new(say!("column-event"), Room::For(failed(Stage::RuleScript))),
                Column::new(say!("column-link"), Room::Rest),
                Column::new(say!("column-details"), Room::Rest),
            ],
            groups,
            selected,
            removes: false,
            empty: if self.count == 0 {
                say!("log-none")
            } else {
                say!("log-none-kind")
            },
            follows: true,
            buttons: vec![
                Button::new(CLEAR, say!("log-clear")).enabled(self.count > 0),
                Button::new(COPY, say!("log-copy")).enabled(!is_empty),
            ],
        })
    }

    fn note(&self) -> Option<Row> {
        (!self.is_explained).then(|| {
            Row::new(
                EXPLAINED,
                say!("log-note"),
                super::shell::note(
                    Tone::Info,
                    say!("log-note-text", count = MOST),
                    vec![Button::new("got-it", say!("ok"))],
                ),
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
    let label = [&line.what, &line.link, &line.details]
        .into_iter()
        .filter(|part| !part.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(&say!("list-comma"));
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
    let told = |kind: Filter, what: String, details: String| Told {
        kind,
        what,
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
            ..told(
                Filter::Received,
                say!("event-received"),
                origin(channel, &source),
            )
        },
        EventKind::InMode { name, why } => {
            let text = match why {
                Why::Nothing => name,
                Why::Chosen => say!("log-mode-chosen", mode = name),
                Why::Schedule => say!("log-mode-schedule", mode = name),
                Why::Focus => say!("log-mode-focus", mode = name),
            };
            told(Filter::Decided, say!("event-mode"), text)
        }
        EventKind::Changed {
            stage,
            before,
            after,
            how,
        } => {
            let before = before.to_string();
            let details = if how.is_empty() {
                say!("log-before", before = before)
            } else {
                say!("log-how-before", how = how, before = before)
            };
            Told {
                link: Some(after.to_string()),
                ..told(Filter::Changed, changed(stage), details)
            }
        }
        EventKind::StageFailed { stage, error } => told(Filter::Problems, failed(stage), error),
        EventKind::Console { line, .. } => {
            told(Filter::Console, say!("script-console-title"), line)
        }
        EventKind::KeptProtected { link } => Told {
            link: Some(link.to_string()),
            ..told(
                Filter::Changed,
                say!("event-protected"),
                say!("event-protected-text"),
            )
        },
        EventKind::RuleMatched {
            name,
            managed_by,
            value,
            ..
        } => told(Filter::Decided, say!("event-rule"), {
            match (value, managed_by) {
                (None, None) => name,
                (Some(value), None) => say!("log-rule-by", rule = name, value = value),
                (None, Some(by)) => say!("log-rule-managed", rule = name, organization = by),
                (Some(value), Some(by)) => say!(
                    "log-rule-by-managed",
                    rule = name,
                    value = value,
                    organization = by
                ),
            }
        }),
        EventKind::RuleSkipped { name, why, .. } => told(
            Filter::Decided,
            say!("event-rule-skipped"),
            say!("log-reason", name = name, why = why),
        ),
        EventKind::ServiceMatched { name, .. } => {
            told(Filter::Decided, say!("event-service"), name)
        }
        EventKind::ServiceSkipped { name, why, .. } => told(
            Filter::Decided,
            say!("event-service-skipped"),
            say!("log-reason", name = name, why = why),
        ),
        EventKind::OptionDropped { option, why } => told(
            Filter::Decided,
            say!("event-option"),
            say!("log-reason", name = option, why = why),
        ),
        EventKind::Picked { from, name, why } => told(
            Filter::Decided,
            say!("event-picked"),
            say!(
                "log-picked",
                from = capital(&from),
                name = name,
                why = why.to_string()
            ),
        ),
        EventKind::Decided {
            link,
            to,
            name,
            options,
            reason,
        } => {
            let reason = reason.to_string();
            let (what, text) = match to {
                Target::Nothing => (
                    say!("event-stays-closed"),
                    say!("log-because", reason = reason),
                ),
                Target::Copy => (
                    say!("event-is-copied"),
                    say!("log-because", reason = reason),
                ),
                _ => {
                    let place = name + &options.in_words();
                    let text = say!("log-goes-to", place = place, reason = reason);
                    (say!("event-goes-to"), text)
                }
            };
            Told {
                link: Some(link.to_string()),
                ..told(Filter::Decided, what, text)
            }
        }
        EventKind::Asked => told(Filter::Opened, say!("event-asked"), String::new()),
        EventKind::Opened { name } => told(Filter::Opened, say!("event-opened"), name),
        EventKind::Stayed { name } => told(Filter::Opened, say!("event-stayed"), name),
        EventKind::Ran { name } => told(
            Filter::Opened,
            say!("event-ran"),
            say!("log-ran-fine", name = name),
        ),
        EventKind::Dropped => told(Filter::Opened, say!("event-dropped"), String::new()),
        EventKind::Copied => told(Filter::Opened, say!("event-copied"), String::new()),
        EventKind::TargetFailed { name, error } => told(
            Filter::Problems,
            say!("event-failed"),
            say!("log-reason", name = name, why = error),
        ),
        EventKind::NotOpened { error } => told(Filter::Problems, say!("event-not-opened"), error),
    }
}

/// How a link arrived, and from where.
fn origin(channel: Channel, source: &Source) -> String {
    let way = match channel {
        Channel::Click => say!("log-way-click"),
        Channel::File => say!("log-way-file"),
        Channel::Handoff => say!("log-way-handoff"),
        Channel::Airdrop => say!("log-way-airdrop"),
        Channel::Share => say!("log-way-share"),
        Channel::Services => say!("log-way-services"),
        Channel::Clipboard => say!("log-way-clipboard"),
        Channel::Extension => say!("log-way-extension"),
        Channel::Page => say!("log-way-page"),
        Channel::UrlScheme => say!("log-way-scheme"),
        Channel::Automation => say!("log-way-automation"),
        Channel::CommandLine => say!("log-way-command"),
    };
    match source {
        Source::Known(app) if app.confidence == Confidence::Likely => {
            say!("log-from-likely", way = way, app = &app.name)
        }
        Source::Known(app) => say!("log-from", way = way, app = &app.name),
        // The clipboard has no sender.
        Source::Unknown(_) if channel == Channel::Clipboard => way,
        Source::Unknown(why) => say!("log-from-unknown", way = way, why = why),
    }
}

fn changed(stage: Stage) -> String {
    match stage {
        Stage::Unwrap => say!("event-unwrapped"),
        Stage::Expand => say!("event-expanded"),
        Stage::Clean => say!("event-cleaned"),
        Stage::Script => say!("event-script"),
        Stage::RuleScript => say!("event-rule-script"),
        Stage::Https => say!("event-https"),
        Stage::Edit => say!("event-edit"),
        Stage::Rules | Stage::Open => say!("event-changed"),
    }
}

fn failed(stage: Stage) -> String {
    match stage {
        Stage::Unwrap => say!("event-no-unwrap"),
        Stage::Expand => say!("event-no-expand"),
        Stage::Clean => say!("event-no-clean"),
        Stage::Script => say!("event-no-script"),
        Stage::RuleScript => say!("event-no-rule-script"),
        Stage::Rules => say!("event-no-rules"),
        Stage::Https => say!("event-no-https"),
        Stage::Edit => say!("event-no-edit"),
        Stage::Open => say!("event-no-open"),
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
