//! The window that writes a script and tries it.
//!
//! It serves both kinds: the script for every link, which it saves itself,
//! and the script of the rule in the rule editor, which goes back to that
//! window and is saved with the rule.

use viareto_core::feature::Platform;
use viareto_core::link::Link;
use viareto_core::request::SourceApp;
use viareto_core::say;
use viareto_core::script::Ran;
use viareto_ui_model::{
    Alert, Button, ButtonLook, ButtonRole, Change, Content, Control, Dialog, Form, Key, KeyName,
    Modifier, Page, Reveal, Row, Section, Shortcut, Size, TextField, TextKind, Tone,
};

use super::editor::{read_link, sentence};
use super::options::{CLOSE, failure};
use super::place::short;

const CODE: &str = "code";
const RESULT: &str = "result";
const CONSOLE: &str = "console";
const HELP: &str = "open-help";
const SAMPLE: &str = "test-link";
const RUN: &str = "run";
const COPY: &str = "copy-result";
const OPEN: &str = "open-result";
const CANCEL: &str = "cancel";
const KEEP: &str = "save";

// The question about changes.
const KEEP_FIRST: &str = "save-first";
const DISCARD: &str = "discard";
const DIALOG_CANCEL: &str = "dialog-cancel";

/// A script can write a thousand lines. The window shows the first ones.
const MOST_LINES: usize = 40;
const LONGEST_LINE: usize = 400;

const FIRST_SAMPLE: &str = "https://example.com/page?id=1";

/// Which script it is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Owner {
    EveryLink,
    /// The rule in the rule editor.
    Rule,
}

/// What the user wants beyond the window itself.
#[derive(Debug, PartialEq)]
pub enum Wish {
    Nothing,
    Close,
    /// The script is ready. It is empty when there should be none.
    Keep(String),
    Run {
        script: String,
        link: Link,
        source: Option<SourceApp>,
    },
    Copy(String),
    Open(Link),
    /// Shows the page about scripts.
    Help,
}

enum Asking {
    /// The window closes, and there are changes.
    Unsaved,
    Failed(String),
}

pub struct ScriptEditor {
    owner: Owner,
    start: String,
    code: String,
    sample: String,
    /// The user tried to run the script without a link.
    needs_link: bool,
    /// The app that the link comes from in a test.
    source: Option<SourceApp>,
    ran: Option<Ran>,
    /// The script or the link has changed since that run.
    is_old: bool,
    /// The same for the run that has no answer yet.
    has_moved_on: bool,
    /// Runs that have no answer yet. Only the last one counts.
    running: usize,
    /// Where the answer to the last "Run" is. The window can be too low for it.
    reveal: Option<Reveal>,
    open: Option<Asking>,
}

impl ScriptEditor {
    pub fn new(owner: Owner, script: &str, sample: &str, source: Option<SourceApp>) -> Self {
        let sample = sample.trim();
        ScriptEditor {
            owner,
            start: script.to_owned(),
            code: script.to_owned(),
            sample: if sample.is_empty() {
                FIRST_SAMPLE.to_owned()
            } else {
                sample.to_owned()
            },
            needs_link: false,
            source,
            ran: None,
            is_old: false,
            has_moved_on: false,
            running: 0,
            reveal: None,
            open: None,
        }
    }

    pub const fn owner(&self) -> Owner {
        self.owner
    }

    pub fn is_changed(&self) -> bool {
        self.code != self.start
    }

    /// Closes the dialog in front, or asks about changes. `false` when the
    /// window itself closes.
    pub fn dismiss(&mut self) -> bool {
        if self.open.take().is_some() {
            return true;
        }
        self.ask_about_changes()
    }

    /// Whether there are changes that the user has to decide about first.
    pub fn ask_about_changes(&mut self) -> bool {
        if self.is_changed() {
            self.open = Some(Asking::Unsaved);
        }
        self.is_changed()
    }

    pub fn fail(&mut self, problem: String) {
        self.open = Some(Asking::Failed(problem));
    }

    /// The answer to [`Wish::Run`].
    pub fn ran(&mut self, ran: Ran) {
        self.running = self.running.saturating_sub(1);
        if self.running == 0 {
            self.ran = Some(ran);
            self.is_old = self.has_moved_on;
            self.answer_in(&[RESULT, CONSOLE]);
        }
    }

    fn answer_in(&mut self, rows: &[&str]) {
        let last = self.reveal.as_ref().map_or(0, |reveal| reveal.turn);
        self.reveal = Some(Reveal {
            rows: rows.iter().map(|row| Key::new(*row)).collect(),
            turn: last + 1,
        });
    }

    // The description.

    pub fn describe(&self, platform: Platform) -> (Content, Option<Dialog>) {
        let page = Page::new(
            "script",
            say!("script"),
            vec![self.script(), self.test(platform)],
        );
        let form = Form {
            title: match self.owner {
                Owner::EveryLink => say!("script-title"),
                Owner::Rule => say!("script-title-rule"),
            },
            page: page.key.clone(),
            pages: vec![page],
            search: None,
            reveal: self.reveal.clone(),
            buttons: vec![
                Button::new(CANCEL, say!("cancel")).role(ButtonRole::Cancel),
                Button::new(KEEP, self.keep_word()).role(ButtonRole::Default),
            ],
        };
        let dialog = self.open.as_ref().map(|open| self.dialog(open));
        (Content::Form(form), dialog)
    }

    /// The script of a rule is saved with the rule.
    fn keep_word(&self) -> String {
        match self.owner {
            Owner::EveryLink => say!("save"),
            Owner::Rule => say!("script-use"),
        }
    }

    fn script(&self) -> Section {
        let when = match self.owner {
            Owner::EveryLink => say!("script-when"),
            Owner::Rule => say!("script-when-rule"),
        };
        Section::new(vec![
            Row::new(
                CODE,
                say!("script"),
                Control::Text(TextField {
                    text: self.code.clone(),
                    example: String::new(),
                    kind: TextKind::Code(Size::Large),
                }),
            ),
            Row::new(
                "help",
                say!("help"),
                Control::Buttons(vec![
                    Button::new(HELP, say!("script-help")).look(ButtonLook::Link),
                ]),
            ),
        ])
        .note(
            [
                [when, say!("script-language")].join(" "),
                say!("script-url"),
                say!("script-source"),
                say!("script-console"),
            ]
            .join("\n"),
        )
    }

    fn test(&self, platform: Platform) -> Section {
        let mut sample = Row::new(
            SAMPLE,
            say!("script-sample"),
            Control::Text(TextField {
                text: self.sample.clone(),
                example: "https://example.com/".to_owned(),
                kind: TextKind::Line,
            }),
        );
        if self.needs_link && read_link(self.sample.trim()).is_none() {
            sample = sample.problem(say!("script-sample-missing"));
        }
        let held = match platform {
            Platform::Macos => Modifier::Command,
            Platform::Windows | Platform::Linux => Modifier::Control,
        };
        let has_result = self.result().is_some();
        let run = Row::new(
            "test",
            say!("actions"),
            Control::Buttons(vec![
                Button::new(RUN, say!("script-run"))
                    .shortcut(Shortcut::new(&[held], KeyName::Return))
                    .enabled(!self.code.trim().is_empty()),
                Button::new(COPY, say!("script-copy")).enabled(has_result),
                Button::new(OPEN, say!("script-open")).enabled(has_result),
            ]),
        );
        let (result, tone) = self.outcome();
        let result = Row::new(
            RESULT,
            if self.is_old {
                say!("script-result-old")
            } else {
                say!("result")
            },
            Control::Value {
                text: result,
                tone: if self.is_old { Tone::Secondary } else { tone },
                code: false,
            },
        );
        let (console, tone) = self.console();
        let console = Row::new(
            CONSOLE,
            say!("script-console-title"),
            Control::Value {
                text: console,
                tone,
                code: true,
            },
        );
        let section = Section::new(vec![sample, run, result, console]).title(say!("test"));
        match &self.source {
            Some(app) => section.note(say!("script-sample-source", app = short(&app.name, 60))),
            None => section.note(say!("script-sample-no-source")),
        }
    }

    /// The link of the last run.
    fn result(&self) -> Option<&Link> {
        self.ran.as_ref()?.link.as_ref().ok()
    }

    fn outcome(&self) -> (String, Tone) {
        match self.ran.as_ref().map(|ran| &ran.link) {
            None => (say!("script-result-none"), Tone::Secondary),
            Some(Ok(link)) => (short(link.as_str(), 2000), Tone::Success),
            Some(Err(problem)) => (
                [sentence(&short(problem, 600)), say!("script-failed")].join(" "),
                Tone::Error,
            ),
        }
    }

    fn console(&self) -> (String, Tone) {
        let lines = self.ran.as_ref().map_or(&[][..], |ran| &ran.console);
        if lines.is_empty() {
            return (say!("script-console-none"), Tone::Secondary);
        }
        let mut shown: Vec<String> = lines
            .iter()
            .flat_map(|line| line.split('\n'))
            .take(MOST_LINES)
            .map(|line| short(line, LONGEST_LINE))
            .collect();
        let all: usize = lines.iter().map(|line| line.split('\n').count()).sum();
        if all > MOST_LINES {
            shown.push(say!("script-more-lines", count = all - MOST_LINES));
        }
        (shown.join("\n"), Tone::Plain)
    }

    fn dialog(&self, open: &Asking) -> Dialog {
        match open {
            Asking::Unsaved => {
                let (title, keep, discard) = match self.owner {
                    Owner::EveryLink => (say!("script-save"), say!("save"), say!("save-not")),
                    Owner::Rule => (
                        say!("script-use-changed"),
                        say!("script-use"),
                        say!("script-use-not"),
                    ),
                };
                Dialog::Alert(Alert {
                    title,
                    text: say!("script-lost"),
                    tone: Tone::Warning,
                    buttons: vec![
                        Button::new(KEEP_FIRST, keep).role(ButtonRole::Default),
                        Button::new(DIALOG_CANCEL, say!("cancel")).role(ButtonRole::Cancel),
                        Button::new(DISCARD, discard).role(ButtonRole::Destructive),
                    ],
                })
            }
            Asking::Failed(problem) => failure(say!("script-not-saved"), problem),
        }
    }

    // The changes. The application has checked that the control is there.

    pub fn used(&mut self, key: &Key, change: &Change) -> Wish {
        match change {
            Change::Typed(text) => {
                let field = match key.as_str() {
                    CODE => &mut self.code,
                    SAMPLE => &mut self.sample,
                    _ => return Wish::Nothing,
                };
                if field != text {
                    field.clone_from(text);
                    self.is_old = self.ran.is_some();
                    self.has_moved_on = true;
                }
                Wish::Nothing
            }
            Change::Pressed(_) => self.pressed(key.as_str()),
            _ => Wish::Nothing,
        }
    }

    fn pressed(&mut self, key: &str) -> Wish {
        match key {
            CANCEL | DISCARD => Wish::Close,
            KEEP | KEEP_FIRST => {
                self.open = None;
                let is_blank = self.code.trim().is_empty();
                Wish::Keep(if is_blank {
                    String::new()
                } else {
                    self.code.clone()
                })
            }
            DIALOG_CANCEL | CLOSE => {
                self.open = None;
                Wish::Nothing
            }
            HELP => Wish::Help,
            RUN => match read_link(self.sample.trim()) {
                Some(link) => {
                    self.running += 1;
                    self.has_moved_on = false;
                    Wish::Run {
                        script: self.code.clone(),
                        link,
                        source: self.source.clone(),
                    }
                }
                None => {
                    self.needs_link = true;
                    self.answer_in(&[SAMPLE]);
                    Wish::Nothing
                }
            },
            COPY => self
                .result()
                .map_or(Wish::Nothing, |link| Wish::Copy(link.to_string())),
            OPEN => self
                .result()
                .map_or(Wish::Nothing, |link| Wish::Open(link.clone())),
            _ => Wish::Nothing,
        }
    }
}
