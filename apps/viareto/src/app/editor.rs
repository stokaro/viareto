//! The window that changes one rule.
//!
//! The editor works on a copy. Nothing reaches the settings before the user
//! saves, and a rule with a problem is not saved.

use std::path::PathBuf;

use viareto_core::catalog::is_built;
use viareto_core::choice;
use viareto_core::feature::Platform;
use viareto_core::link::Link;
use viareto_core::ports::{App, Availability, Guesses, Place};
use viareto_core::request::{Channel, Confidence, Source, SourceApp};
use viareto_core::rules::review::{Check, Finding, Fix, Never, review_one};
use viareto_core::rules::{
    Hit, Matcher, MatcherKind, Position, Rule, RuleProblem, Rules, SourceMatch, Subject,
    move_above, put,
};
use viareto_core::senders;
use viareto_core::settings::{Level, Settings};
use viareto_core::target::{AppId, AutomationTarget, Extra, OpenOptions, Target};
use viareto_ui_model::{
    Alert, Button, ButtonRole, Change, Choice, Content, Control, Dialog, Form, Icon, Item, Items,
    Key, Page, Row, Section, Sheet, Symbol, TextField, TextKind, Tone,
};

use super::automation::{self, Shortcuts};
use super::options::{CLOSE, failure};
use super::place::{self, CHOOSE_APP, NOT_USABLE, short};
use super::rules::{app_name, arrival};
use crate::work::{Asker, Seen};

const NAME: &str = "name";
const TARGET: &str = "target";
const MATCHERS: &str = "matchers";
const MATCHER_ADD: &str = "matcher-add";
const KIND: &str = "kind";
const VALUE: &str = "value";
const SOURCES: &str = "sources";
const SOURCE_ADD: &str = "source-add";
const SOURCE_IDENTITY: &str = "source-identity";
const LIKELY: &str = "accept-likely-source";
const AIRDROP: &str = "airdrop";
const BACKGROUND: &str = "background";
const NEW_WINDOW: &str = "new-window";
const NOTICE: &str = "notice";
const POSITION: &str = "position";
const EDIT_SCRIPT: &str = "edit-script";
const REMOVE_SCRIPT: &str = "remove-script";
const SAMPLE: &str = "sample";
const CANCEL: &str = "cancel";
const SAVE: &str = "save";

// The dialogs.
const APP_FILE: &str = "app-file";
const IDENTITY: &str = "identity";
const IDENTITY_ADD: &str = "identity-add";
const DIALOG_CANCEL: &str = "dialog-cancel";
const SAVE_FIRST: &str = "save-first";
const SAVE_ANYWAY: &str = "save-anyway";
const CORRECT: &str = "correct";
const MOVE_ABOVE: &str = "move-above";
const KEEP_PLACE: &str = "keep-place";
const DISCARD: &str = "discard";

/// What the user wants beyond the window itself.
#[derive(Debug, PartialEq)]
pub enum Wish {
    Nothing,
    Close,
    /// Saves the rule, and puts it above the one with this identity.
    Save(Box<Rule>, Option<String>),
    /// Finds out which app is at this path.
    NameApp(PathBuf, Asker),
    EditScript,
}

/// Whether the control ends the work on the rule.
pub fn ends(key: &Key) -> bool {
    [CANCEL, DISCARD, SAVE, SAVE_FIRST, SAVE_ANYWAY, CORRECT].contains(&key.as_str())
}

/// What an app from the panel is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Use {
    Target,
    Source,
}

enum Open {
    App(Use),
    Identity {
        typed: String,
        problem: Option<&'static str>,
    },
    /// The window closes, and there are changes.
    Unsaved,
    /// The rule can be saved, but the user probably means something else.
    Doubt(Vec<Finding>),
    Failed {
        title: &'static str,
        text: String,
    },
}

/// One line of the conditions. It stands for a matcher with one value, or
/// with several hosts.
#[derive(Clone, Debug, PartialEq)]
struct Condition {
    /// Names the line while the window is open.
    number: usize,
    kind: MatcherKind,
    text: String,
    extra: Extra,
}

impl Condition {
    fn key(&self) -> Key {
        Key::from("matcher").part(&self.number.to_string())
    }

    fn matcher(&self) -> Matcher {
        let text = self.text.trim();
        let values = if takes_several(&self.kind) {
            text.split(|letter: char| letter.is_whitespace() || [',', ';'].contains(&letter))
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect()
        } else if text.is_empty() {
            Vec::new()
        } else if self.kind == MatcherKind::Regex {
            // A space at the end can be meant.
            vec![self.text.clone()]
        } else {
            vec![text.to_owned()]
        };
        Matcher {
            kind: self.kind.clone(),
            values,
            extra: self.extra.clone(),
        }
    }
}

/// Hosts have no space and no comma, so several fit into one field. The
/// other kinds can have both.
fn takes_several(kind: &MatcherKind) -> bool {
    matches!(kind, MatcherKind::Domain | MatcherKind::Hostname)
}

/// What the user changes.
#[derive(Clone, Debug, PartialEq)]
struct Draft {
    name: String,
    target: Target,
    conditions: Vec<Condition>,
    sources: Vec<SourceMatch>,
    accept_likely_source: bool,
    channel: Option<Channel>,
    background: bool,
    new_window: bool,
    quiet: bool,
    position: Position,
    script: Option<String>,
    /// The rule that this one goes above, with the position it had before.
    above: Option<(String, Position)>,
}

pub struct Editor {
    /// The rule with everything that the window does not show. A new one has
    /// no identity yet.
    rule: Rule,
    /// The draft of the beginning.
    start: Draft,
    draft: Draft,
    /// How many lines the conditions have had.
    numbers: usize,
    /// The user has tried to save, so empty fields are problems now.
    tried: bool,
    sample: String,
    selected_conditions: Vec<Key>,
    selected_sources: Vec<Key>,
    /// What the app is for that the user has just chosen.
    naming: Option<Use>,
    open: Option<Open>,
    shortcuts: Shortcuts,
    /// Somebody looks for the shortcuts already.
    is_looking: bool,
    platform: Platform,
}

impl Editor {
    /// An editor for this rule, or for a new one.
    pub fn new(
        rule: Option<&Rule>,
        settings: &Settings,
        seen: &Seen,
        platform: Platform,
    ) -> Editor {
        let is_new = rule.is_none();
        let rule = rule
            .cloned()
            .unwrap_or_else(|| Rule::new("", "", first_target(settings, seen)));
        let mut conditions = Vec::new();
        let mut add = |kind: &MatcherKind, text: String, extra: &Extra| {
            conditions.push(Condition {
                number: conditions.len(),
                kind: kind.clone(),
                text,
                extra: extra.clone(),
            });
        };
        for matcher in &rule.matchers {
            if takes_several(&matcher.kind) || matcher.values.len() < 2 {
                add(&matcher.kind, matcher.values.join(", "), &matcher.extra);
            } else {
                // One of the values has to fit, and one of the matchers has
                // to as well. So a line for each value means the same.
                for value in &matcher.values {
                    add(&matcher.kind, value.clone(), &matcher.extra);
                }
            }
        }
        if is_new {
            add(&MatcherKind::Domain, String::new(), &Extra::new());
        }
        let draft = Draft {
            name: rule.name.clone(),
            target: rule.target.clone(),
            sources: rule.sources.clone(),
            accept_likely_source: rule.accept_likely_source,
            channel: rule.channel,
            background: rule.background,
            new_window: rule.new_window,
            quiet: rule.quiet,
            position: rule.position,
            script: rule.script.clone(),
            above: None,
            conditions,
        };
        Editor {
            rule,
            start: draft.clone(),
            numbers: draft.conditions.len(),
            draft,
            tried: false,
            sample: String::new(),
            selected_conditions: Vec::new(),
            selected_sources: Vec::new(),
            naming: None,
            open: None,
            shortcuts: None,
            is_looking: false,
            platform,
        }
    }

    /// Whether the application has to look for the user's shortcuts now.
    pub fn wants_shortcuts(&mut self) -> bool {
        let wants = self.platform == Platform::Macos
            && matches!(self.draft.target, Target::Automation(_))
            && self.shortcuts.is_none()
            && !self.is_looking;
        self.is_looking |= wants;
        wants
    }

    pub fn listed(&mut self, shortcuts: Availability<Vec<String>>) {
        self.shortcuts = Some(shortcuts);
        self.is_looking = false;
    }

    /// The rule runs something that nobody has allowed.
    fn needs_consent(&self) -> bool {
        self.rule.waits_for_consent() && matches!(self.draft.target, Target::Automation(_))
    }

    pub fn is_changed(&self) -> bool {
        self.draft != self.start
    }

    /// The apps in the window, to be looked for.
    pub fn apps(&self) -> Vec<AppId> {
        let target = match &self.draft.target {
            Target::App(target) => Some(target.app.clone()),
            _ => None,
        };
        let sources = self.draft.sources.iter().map(|source| source.app.clone());
        target.into_iter().chain(sources).collect()
    }

    /// The script, for its own window.
    pub fn script(&self) -> &str {
        self.draft.script.as_deref().unwrap_or_default()
    }

    /// Without a text the rule has no script.
    pub fn set_script(&mut self, script: String) {
        self.draft.script = (!script.is_empty()).then_some(script);
    }

    /// The link in the test field.
    pub fn sample(&self) -> &str {
        &self.sample
    }

    /// The first app that the rule is for.
    pub fn source(&self, seen: &Seen) -> Option<SourceApp> {
        let source = self.draft.sources.first()?;
        Some(SourceApp {
            id: source.app.clone(),
            name: app_name(&source.app, source.label.as_deref(), seen),
            confidence: Confidence::Certain,
        })
    }

    /// A rule that opens every clicked link where this one does and leaves
    /// the link as it is.
    pub fn opener(&self, seen: &Seen) -> Rule {
        let rule = self.result(seen);
        let mut opener = Rule::new("", "", rule.target);
        opener.background = rule.background;
        opener.new_window = rule.new_window;
        opener.channel = Some(Channel::Click);
        opener
    }

    pub fn fail(&mut self, problem: String) {
        self.open = Some(Open::Failed {
            title: "The rule was not saved",
            text: problem,
        });
    }

    /// Closes the dialog in front, or asks about changes. `false` when the
    /// window itself closes.
    pub fn dismiss(&mut self) -> bool {
        if self.open.take().is_some() {
            return true;
        }
        if self.is_changed() {
            self.open = Some(Open::Unsaved);
            return true;
        }
        false
    }

    /// The app that the user has chosen in the panel.
    pub fn named(&mut self, found: Result<App, String>, seen: &Seen) {
        let Some(wanted) = self.naming.take() else {
            return;
        };
        let app = match found {
            Ok(app) => app,
            Err(text) => {
                self.open = Some(Open::Failed {
                    title: NOT_USABLE,
                    text,
                });
                return;
            }
        };
        match wanted {
            Use::Source => self.add_source(app.id, Some(app.name)),
            Use::Target => match place::target_for(app, seen) {
                Ok(target) => self.draft.target = target,
                Err(text) => {
                    self.open = Some(Open::Failed {
                        title: NOT_USABLE,
                        text,
                    });
                }
            },
        }
    }

    fn add_source(&mut self, app: AppId, label: Option<String>) {
        if self.draft.sources.iter().any(|source| source.app == app) {
            return;
        }
        self.draft.sources.push(SourceMatch {
            app,
            label,
            extra: Extra::new(),
        });
    }

    fn is_for_airdrop(&self) -> bool {
        self.draft.channel == Some(Channel::Airdrop)
    }

    /// The rule as the window has it now.
    fn result(&self, seen: &Seen) -> Rule {
        let draft = &self.draft;
        let takes = takes(&draft.target, seen);
        let mut target = draft.target.clone();
        if let Target::Automation(automation) = &mut target
            && draft.target != self.start.target
        {
            let is_text = |argument: &String| !argument.trim().is_empty();
            automation.arguments.retain(is_text);
        }
        Rule {
            name: draft.name.trim().to_owned(),
            target,
            matchers: draft.conditions.iter().map(Condition::matcher).collect(),
            sources: draft.sources.clone(),
            accept_likely_source: draft.accept_likely_source,
            channel: draft.channel,
            background: draft.background && takes.background,
            new_window: draft.new_window && takes.new_window,
            quiet: draft.quiet,
            position: draft.position,
            script: draft.script.clone(),
            ..self.rule.clone()
        }
    }

    /// The rules as they are after saving, and the identity of this one.
    fn saved(&self, rule: Rule, settings: &Settings) -> (Vec<Rule>, String) {
        let mut rules = settings.rules.clone();
        let id = put(&mut rules, rule);
        if let Some((above, _)) = &self.draft.above {
            move_above(&mut rules, &id, above);
        }
        (rules, id)
    }

    /// What the user has to say yes to before the rule is saved. A rule that
    /// was like that before needs no second yes.
    fn doubts(&self, rule: &Rule, settings: &Settings) -> Vec<Finding> {
        let of = |rule: &Rule| {
            let (rules, id) = self.saved(rule.clone(), settings);
            review_one(&rules, &id)
        };
        let before: Vec<Check> = match self.rule.id.is_empty() {
            true => Vec::new(),
            false => of(&self.rule).into_iter().map(|one| one.check).collect(),
        };
        let mut found = of(rule);
        found.retain(|one| one.check.needs_consent() && !before.contains(&one.check));
        found
    }

    // The description.

    pub fn describe(
        &self,
        settings: &Settings,
        seen: &Seen,
        platform: Platform,
    ) -> (Content, Option<Dialog>) {
        let result = self.result(seen);
        let problems = result.problems();
        let (rules, id) = self.saved(result, settings);
        let findings = review_one(&rules, &id);
        let sections = vec![
            self.what(settings, seen, &problems),
            self.links(&problems, &findings, &rules),
            self.apps_section(seen, platform),
            self.options(settings, seen),
            self.test(),
        ];
        let page = Page::new("rule", "Rule", sections);
        let form = Form {
            title: if self.rule.id.is_empty() {
                "New Rule".to_owned()
            } else {
                "Edit Rule".to_owned()
            },
            page: page.key.clone(),
            pages: vec![page],
            search: None,
            buttons: vec![
                Button::new(CANCEL, "Cancel").role(ButtonRole::Cancel),
                Button::new(SAVE, "Save").role(ButtonRole::Default),
            ],
            reveal: None,
        };
        let dialog = self
            .open
            .as_ref()
            .map(|open| dialog(open, &self.draft.name, platform));
        (Content::Form(form), dialog)
    }

    fn what(&self, settings: &Settings, seen: &Seen, problems: &[RuleProblem]) -> Section {
        let mut name = line(NAME, "Name", &self.draft.name, "Work links");
        if self.tried && problems.contains(&RuleProblem::NoName) {
            name = name.problem("Type a name.");
        }
        let list = choice::all(settings, &seen.browsers);
        let target = &self.draft.target;
        let runs = match target {
            Target::Automation(automation) => Some(automation),
            _ => None,
        };
        let (mut options, mut chosen) =
            place::choices(&list, runs.is_none().then_some(target), seen);
        options.push(place::another_app());
        options.push(automation::choice(self.platform));
        if let Some(runs) = runs {
            chosen = Some(automation::CHOICE.into());
            let row = Row::new(TARGET, "Open in", Control::Choice { options, chosen });
            let mut rows = vec![name, row];
            rows.extend(automation::rows(
                runs,
                &self.shortcuts,
                self.needs_consent(),
                self.tried,
                self.platform,
            ));
            return Section::new(rows);
        }
        let mut row = Row::new(TARGET, "Open in", Control::Choice { options, chosen });
        let stored = place::stored(target, seen);
        row.problem = stored.problem;
        let mut rows = vec![name, row];
        if let Some(Place::App { app }) = stored.place
            && app.is_web_app
        {
            rows.push(note(
                "web-app",
                format!("{} is an app made from a web page", app.name),
                Tone::Warning,
                "It takes links of its own site only.",
            ));
        }
        Section::new(rows)
    }

    fn links(&self, problems: &[RuleProblem], findings: &[Finding], rules: &[Rule]) -> Section {
        let items = self
            .draft
            .conditions
            .iter()
            .enumerate()
            .map(|(index, condition)| self.condition(index, condition, problems, findings))
            .collect();
        let mut row = Row::new(
            MATCHERS,
            "Conditions",
            Control::Items(Items {
                items,
                selected: self.selected_conditions.clone(),
                empty: if self.is_for_airdrop() {
                    "Every link from AirDrop matches."
                } else if self.draft.sources.is_empty() {
                    "Add a condition, or an app below."
                } else {
                    "Every link from the apps below matches."
                }
                .to_owned(),
                remove: Some("Remove".to_owned()),
                buttons: vec![
                    Button::new(MATCHER_ADD, "Add Condition").icon(Icon::Symbol(Symbol::Add)),
                ],
                ..Items::default()
            }),
        );
        if self.tried && problems.contains(&RuleProblem::NoCondition) {
            row = row.problem("A rule needs a condition or an app.");
        }
        let mut rows = vec![row];
        rows.extend(self.order(findings, rules));
        Section::new(rows).title("Links").note(self.explain())
    }

    /// Notes about the place of the rule among the others.
    fn order(&self, findings: &[Finding], rules: &[Rule]) -> Vec<Row> {
        let note = |key: &str, label, tone, text: &str, button: Option<(&str, &str)>| {
            let mut row = note(key, label, tone, text);
            if let Control::Note { buttons, .. } = &mut row.control {
                buttons.extend(button.map(|(key, label)| Button::new(key, label)));
            }
            row
        };
        let mut rows = Vec::new();
        for finding in findings {
            match &finding.check {
                Check::Hidden { name, .. } => rows.push(note(
                    "hidden",
                    format!("“{}” comes first", short(name, 60)),
                    Tone::Warning,
                    "It matches the same links, so this rule does not get them.",
                    Some((MOVE_ABOVE, "Move Above It")),
                )),
                Check::Equal { name, .. } => rows.push(note(
                    "equal",
                    format!("“{}” does the same", short(name, 60)),
                    Tone::Info,
                    "It comes first, so nothing is left for this rule.",
                    None,
                )),
                _ => {}
            }
        }
        let above = self.draft.above.as_ref();
        if let Some(other) = above.and_then(|(id, _)| rules.iter().find(|rule| rule.id == *id)) {
            rows.push(note(
                "above",
                format!("This rule goes above “{}”", short(&other.name, 60)),
                Tone::Info,
                "The order changes when you save the rule.",
                Some((KEEP_PLACE, "Keep the Order")),
            ));
        }
        rows
    }

    fn condition(
        &self,
        index: usize,
        condition: &Condition,
        problems: &[RuleProblem],
        findings: &[Finding],
    ) -> Item {
        let key = condition.key();
        let label = format!("Condition {}", index + 1);
        let mut options: Vec<Choice> = MatcherKind::KNOWN
            .iter()
            .map(|kind| Choice::new(kind.key(), kind_name(kind)))
            .collect();
        if let MatcherKind::Unknown(kind) = &condition.kind {
            let mut unknown = Choice::new("unknown", short(kind, 40));
            unknown.enabled = false;
            options.push(unknown);
        }
        let chosen = match &condition.kind {
            MatcherKind::Unknown(_) => "unknown",
            kind => kind.key(),
        };
        let mut value = line(
            key.part(VALUE),
            &format!("Value of condition {}", index + 1),
            &condition.text,
            example(&condition.kind),
        );
        value.problem = problems.iter().find_map(|problem| match problem {
            RuleProblem::NoValue { matcher } if *matcher == index && self.tried => {
                Some("Type a value, or remove the condition.".to_owned())
            }
            RuleProblem::BadValue { matcher, why, .. } if *matcher == index => {
                Some(sentence(&short(why, 160)))
            }
            RuleProblem::UnknownMatcher { matcher, .. } if *matcher == index => {
                Some("This version does not know this kind of condition.".to_owned())
            }
            _ => None,
        });
        // Half of a word is always short, so that waits until the user saves.
        let is_time = |check: &Check| match check {
            Check::OnlyInside | Check::CannotMatch(Never::Start) | Check::ValueCannotMatch(_) => {
                true
            }
            Check::PublicSuffix(_) | Check::ShortText(_) => self.tried,
            _ => false,
        };
        let doubt = findings.iter().find(|finding| {
            finding.place.is_some_and(|(matcher, _)| matcher == index) && is_time(&finding.check)
        });
        value.problem = value
            .problem
            .or_else(|| doubt.map(|finding| finding.check.to_string()));
        let mut item = Item::new(key.clone(), &label);
        item.rows = vec![
            Row::new(
                key.part(KIND),
                format!("Kind of condition {}", index + 1),
                Control::Choice {
                    options,
                    chosen: Some(chosen.into()),
                },
            ),
            value,
        ];
        item
    }

    /// What the kinds of conditions in the window mean.
    fn explain(&self) -> String {
        let kinds = MatcherKind::KNOWN;
        let used = kinds.iter().filter(|kind| {
            let mut conditions = self.draft.conditions.iter();
            conditions.any(|condition| condition.kind == **kind)
        });
        let mut words: Vec<String> = used
            .map(|kind| format!("{}: {}", kind_name(kind), meaning(kind)))
            .collect();
        if self.draft.conditions.len() > 1 {
            words.insert(0, "One of the conditions has to match.".to_owned());
        }
        words.join("\n")
    }

    fn apps_section(&self, seen: &Seen, platform: Platform) -> Section {
        let items = self
            .draft
            .sources
            .iter()
            .enumerate()
            .map(|(index, source)| {
                let id = source.app.as_str();
                let name = app_name(&source.app, source.label.as_deref(), seen);
                let mut item = Item::new(source_key(index), &name);
                item.icon = Some(place::app_icon(&source.app, seen));
                item.detail = (name != id).then(|| short(id, 80));
                item
            })
            .collect();
        let is_for_airdrop = self.is_for_airdrop();
        let list = Row::new(
            SOURCES,
            "Apps",
            Control::Items(Items {
                items,
                selected: self.selected_sources.clone(),
                empty: if is_for_airdrop {
                    "A link from AirDrop comes from no app."
                } else {
                    "A click in any app counts."
                }
                .to_owned(),
                remove: Some("Remove".to_owned()),
                buttons: vec![
                    Button::new(SOURCE_ADD, "Add App…").icon(Icon::Symbol(Symbol::Add)),
                    Button::new(SOURCE_IDENTITY, "Add by Identity…"),
                ],
                ..Items::default()
            }),
        );
        // Apps that are there can be removed.
        let mut rows = vec![list.enabled(!is_for_airdrop || !self.draft.sources.is_empty())];
        let can_guess = seen.guesses != Guesses::Never;
        if can_guess {
            rows.push(
                Row::new(
                    LIKELY,
                    "Also when Viareto only guesses the app",
                    Control::Switch(self.draft.accept_likely_source),
                )
                .enabled(!self.draft.sources.is_empty()),
            );
        }
        if !(can_guess && self.draft.accept_likely_source) {
            rows.extend(self.unsure(seen, platform));
        }
        Section::new(rows).title("Clicked In").note(if can_guess {
            "The rule then applies only to clicks in these apps. When the system does not name \
             the app, Viareto takes the one in front as a guess."
        } else {
            "The rule then applies only to clicks in these apps. When the desktop does not name \
             the app, the rule does not match."
        })
    }

    /// Notes about the apps that the rule can miss.
    fn unsure(&self, seen: &Seen, platform: Platform) -> Vec<Row> {
        if seen.guesses == Guesses::Mostly && !self.draft.sources.is_empty() {
            return vec![note(
                "unsure",
                "Links from most apps may not match".to_owned(),
                Tone::Warning,
                senders::WHY_MOSTLY,
            )];
        }
        let sources = self.draft.sources.iter().enumerate();
        let notes = sources.filter_map(|(index, source)| {
            let file = seen.app(&source.app).map(|app| app.path.as_path());
            let why = senders::why_unsure(&source.app, file, platform)?;
            let name = app_name(&source.app, source.label.as_deref(), seen);
            Some(note(
                &format!("unsure/{index}"),
                format!("Links from {name} may not match"),
                Tone::Warning,
                why,
            ))
        });
        notes.collect()
    }

    fn options(&self, settings: &Settings, seen: &Seen) -> Section {
        let takes = takes(&self.draft.target, seen);
        let mut rows = Vec::new();
        // The draft keeps a choice that the destination has no use for. It
        // counts again with another destination.
        if takes.background {
            let control = Control::Switch(self.draft.background);
            rows.push(Row::new(BACKGROUND, "Open in the background", control));
        }
        if takes.new_window {
            let control = Control::Switch(self.draft.new_window);
            rows.push(Row::new(NEW_WINDOW, "Open in a new window", control));
        }
        // The user knows where a link goes that asks.
        if is_built("routing.notices", self.platform) && self.draft.target != Target::Prompt {
            let control = Control::Switch(!self.draft.quiet);
            let row = Row::new(NOTICE, "Say where its links went", control);
            rows.push(match settings.notices.links {
                Level::Rules | Level::Every => row,
                Level::Never | Level::Failures => row.help(
                    "This has no effect now. On the page General of the settings, choose “When a \
                     rule opened it”.",
                ),
            });
        }
        rows.push(
            Row::new(
                POSITION,
                "Order",
                Control::Choice {
                    options: POSITIONS
                        .map(|position| {
                            Choice::new(position_key(position), position_name(position))
                        })
                        .to_vec(),
                    chosen: Some(position_key(self.draft.position).into()),
                },
            )
            .help(
                "Links of a service such as Zoom open in its desktop app. A rule for the same \
                 links has to come before that.",
            ),
        );
        let has_switch = self.platform == Platform::Macos;
        let is_for_airdrop = self.is_for_airdrop();
        if has_switch {
            let control = Control::Switch(is_for_airdrop);
            rows.push(Row::new(AIRDROP, "Only links from AirDrop", control));
        }
        if has_switch && is_for_airdrop && !self.draft.sources.is_empty() {
            rows.push(note(
                "airdrop-and-apps",
                "This rule matches no link".to_owned(),
                Tone::Warning,
                "A link from AirDrop comes from no app. Remove the apps, or let the rule apply to \
                 other links.",
            ));
        }
        let hidden = |channel: &Channel| !(has_switch && *channel == Channel::Airdrop);
        if let Some(channel) = self.draft.channel.filter(hidden) {
            rows.push(note(
                "channel",
                format!("Only for links {}", arrival(channel)),
                Tone::Info,
                "This window does not change that.",
            ));
        }
        let mut buttons = vec![Button::new(
            EDIT_SCRIPT,
            if self.draft.script.is_some() {
                "Edit Script…"
            } else {
                "Write Script…"
            },
        )];
        if self.draft.script.is_some() {
            buttons.push(Button::new(REMOVE_SCRIPT, "Remove Script"));
        }
        rows.push(
            Row::new("script", "Script", Control::Buttons(buttons))
                .help("It changes the link after the rule has matched."),
        );
        Section::new(rows).title("Options")
    }

    fn test(&self) -> Section {
        let (text, tone) = self.tried_link();
        Section::new(vec![
            line(SAMPLE, "Try a link", &self.sample, "https://example.com/"),
            Row::new(
                "sample-result",
                "Result",
                Control::Value {
                    text,
                    tone,
                    code: false,
                },
            ),
        ])
        .title("Test")
    }

    /// What the conditions say about the link in the test field.
    fn tried_link(&self) -> (String, Tone) {
        let typed = self.sample.trim();
        if typed.is_empty() {
            let text = "Type a link to see whether the rule matches it.";
            return (text.to_owned(), Tone::Secondary);
        }
        let Some(link) = read_link(typed) else {
            return ("This is not a link.".to_owned(), Tone::Error);
        };
        let from = if self.is_for_airdrop() {
            " The link has to come through AirDrop, too."
        } else if self.draft.sources.is_empty() {
            ""
        } else {
            " The click has to come from one of the apps, too."
        };
        if self.draft.conditions.is_empty() {
            return if self.is_for_airdrop() {
                let text = "The rule matches every link from AirDrop.";
                (text.to_owned(), Tone::Success)
            } else if self.draft.sources.is_empty() {
                let text = "The rule has no condition.";
                (text.to_owned(), Tone::Secondary)
            } else {
                let text = "The rule matches every link from the apps above.";
                (text.to_owned(), Tone::Success)
            };
        }
        let source = Source::Unknown("this is a test".to_owned());
        let subject = Subject::new(&link, &source, Channel::Click);
        // Each condition alone, so that a mistake in one does not hide what
        // the others do.
        for condition in &self.draft.conditions {
            let matcher = condition.matcher();
            let mut rule = Rule::new("", "", Target::Prompt);
            rule.matchers = vec![matcher.clone()];
            let rules = Rules::compile(&[rule]);
            let hit = rules.explain(&subject).next();
            if let Some((_, Ok(Hit::Link { value, .. }))) = hit {
                let value = short(&matcher.values[value], 60);
                let by = hit_words(&matcher.kind);
                return (
                    format!("The rule matches by {by} {value}.{from}"),
                    Tone::Success,
                );
            }
        }
        let text = "The rule does not match this link.";
        (text.to_owned(), Tone::Plain)
    }

    // The changes. The application has checked that the control is there.

    pub fn used(&mut self, key: &Key, change: &Change, settings: &Settings, seen: &Seen) -> Wish {
        match change {
            Change::Pressed(_) => return self.pressed(key.as_str(), settings, seen),
            Change::Typed(text) => self.typed(key, text),
            Change::Chosen(chosen) => self.choose(key, chosen, settings, seen),
            Change::Switched(on) => match key.as_str() {
                LIKELY => self.draft.accept_likely_source = *on,
                AIRDROP => {
                    let before = self.start.channel;
                    self.draft.channel = if *on {
                        Some(Channel::Airdrop)
                    } else {
                        before.filter(|channel| *channel != Channel::Airdrop)
                    };
                }
                BACKGROUND => self.draft.background = *on,
                automation::ALLOW => self.run(|runs| runs.confirmed = *on),
                NEW_WINDOW => self.draft.new_window = *on,
                NOTICE => self.draft.quiet = !*on,
                _ => {}
            },
            Change::Selected(keys) => match key.as_str() {
                MATCHERS => self.selected_conditions.clone_from(keys),
                SOURCES => self.selected_sources.clone_from(keys),
                _ => {}
            },
            Change::Removed(keys) if key.as_str() == MATCHERS => {
                self.draft
                    .conditions
                    .retain(|condition| !keys.contains(&condition.key()));
                self.selected_conditions.clear();
            }
            Change::Removed(keys) if key.as_str() == SOURCES => {
                let mut index = 0;
                self.draft.sources.retain(|_| {
                    index += 1;
                    !keys.contains(&source_key(index - 1))
                });
                self.selected_sources.clear();
            }
            Change::Files(files) => {
                if let Some(Open::App(wanted)) = self.open.take()
                    && let Some(file) = files.first()
                {
                    self.naming = Some(wanted);
                    let by = match wanted {
                        Use::Target => Asker::Editor,
                        Use::Source => Asker::Sources,
                    };
                    return Wish::NameApp(file.clone(), by);
                }
            }
            _ => {}
        }
        Wish::Nothing
    }

    fn pressed(&mut self, key: &str, settings: &Settings, seen: &Seen) -> Wish {
        match key {
            CANCEL | DISCARD => return Wish::Close,
            SAVE | SAVE_FIRST => return self.save(settings, seen, false),
            SAVE_ANYWAY => return self.save(settings, seen, true),
            CORRECT => {
                if let Some(Open::Doubt(findings)) = self.open.take() {
                    self.correct(&findings);
                }
                return self.save(settings, seen, false);
            }
            MOVE_ABOVE => {
                let (rules, id) = self.saved(self.result(seen), settings);
                let fixes = review_one(&rules, &id).into_iter().map(|one| one.fix);
                let above = fixes.flatten().find_map(|fix| match fix {
                    Fix::MoveAbove(above) => Some(above),
                    Fix::Text(_) => None,
                });
                if let Some(other) = above.and_then(|id| rules.iter().find(|rule| rule.id == id)) {
                    let before = match self.draft.above.take() {
                        Some((_, before)) => before,
                        None => self.draft.position,
                    };
                    self.draft.above = Some((other.id.clone(), before));
                    // The window has a control for it.
                    self.draft.position = other.position;
                }
            }
            KEEP_PLACE => {
                if let Some((_, before)) = self.draft.above.take() {
                    self.draft.position = before;
                }
            }
            DIALOG_CANCEL | CLOSE => self.open = None,
            MATCHER_ADD => {
                self.draft.conditions.push(Condition {
                    number: self.numbers,
                    kind: MatcherKind::Domain,
                    text: String::new(),
                    extra: Extra::new(),
                });
                self.numbers += 1;
            }
            EDIT_SCRIPT => return Wish::EditScript,
            REMOVE_SCRIPT => self.draft.script = None,
            SOURCE_ADD => self.open = Some(Open::App(Use::Source)),
            automation::LOOK_AGAIN => self.shortcuts = None,
            SOURCE_IDENTITY => {
                self.open = Some(Open::Identity {
                    typed: String::new(),
                    problem: None,
                });
            }
            IDENTITY_ADD => {
                if let Some(Open::Identity { typed, problem }) = &mut self.open {
                    let id = typed.trim();
                    if id.is_empty() {
                        *problem = Some("Type the identity of an app.");
                    } else {
                        let id = AppId::new(id);
                        self.open = None;
                        self.add_source(id, None);
                    }
                }
            }
            _ => {}
        }
        Wish::Nothing
    }

    /// Puts the texts that the findings offer into the conditions.
    fn correct(&mut self, findings: &[Finding]) {
        for finding in findings {
            if let (Some(Fix::Text(text)), Some((matcher, _))) = (&finding.fix, finding.place)
                && let Some(condition) = self.draft.conditions.get_mut(matcher)
            {
                text.clone_into(&mut condition.text);
            }
        }
    }

    fn save(&mut self, settings: &Settings, seen: &Seen, is_sure: bool) -> Wish {
        self.open = None;
        let mut rule = self.result(seen);
        if !rule.problems().is_empty() {
            self.tried = true;
            return Wish::Nothing;
        }
        if !is_sure {
            let doubts = self.doubts(&rule, settings);
            if !doubts.is_empty() {
                self.tried = true;
                self.open = Some(Open::Doubt(doubts));
                return Wish::Nothing;
            }
        }
        for source in &mut rule.sources {
            // The name helps when the app is gone.
            let found = seen.apps.iter().find(|(app, _)| *app == source.app);
            if let Some((_, Some(app))) = found {
                source.label = Some(app.name.clone());
            }
        }
        let above = self.draft.above.take().map(|(above, _)| above);
        Wish::Save(Box::new(rule), above)
    }

    fn typed(&mut self, key: &Key, text: &str) {
        match key.as_str() {
            NAME => text.clone_into(&mut self.draft.name),
            SAMPLE => text.clone_into(&mut self.sample),
            automation::RUN => self.run(|runs| text.clone_into(&mut runs.run)),
            automation::ARGUMENTS => {
                self.run(|runs| runs.arguments = automation::split(text));
            }
            IDENTITY => {
                self.open = Some(Open::Identity {
                    typed: text.to_owned(),
                    problem: None,
                });
            }
            _ => {
                let mut conditions = self.draft.conditions.iter_mut();
                if let Some(condition) =
                    conditions.find(|condition| condition.key().part(VALUE) == *key)
                {
                    text.clone_into(&mut condition.text);
                }
            }
        }
    }

    /// Changes what the rule runs.
    fn run(&mut self, change: impl FnOnce(&mut AutomationTarget)) {
        if let Target::Automation(automation) = &mut self.draft.target {
            change(automation);
        }
    }

    fn choose(&mut self, key: &Key, chosen: &Key, settings: &Settings, seen: &Seen) {
        if key.as_str() == automation::RUN {
            if let Some(name) = automation::chosen(&self.shortcuts, chosen).cloned() {
                self.run(|runs| runs.run = name);
            }
            return;
        }
        if key.as_str() == TARGET {
            if chosen.as_str() == CHOOSE_APP {
                self.open = Some(Open::App(Use::Target));
            } else if chosen.as_str() == automation::CHOICE {
                if !matches!(self.draft.target, Target::Automation(_)) {
                    self.draft.target = Target::Automation(automation::new(self.platform));
                }
            } else if let Some(target) =
                place::chosen(&choice::all(settings, &seen.browsers), chosen)
            {
                self.draft.target = target;
            }
            return;
        }
        if key.as_str() == POSITION {
            let mut positions = POSITIONS.into_iter();
            if let Some(position) = positions.find(|one| position_key(*one) == chosen.as_str()) {
                self.draft.position = position;
            }
            return;
        }
        let mut conditions = self.draft.conditions.iter_mut();
        let condition = conditions.find(|condition| condition.key().part(KIND) == *key);
        let kind = MatcherKind::from(chosen.as_str().to_owned());
        if let Some(condition) = condition
            && MatcherKind::KNOWN.contains(&kind)
        {
            condition.kind = kind;
        }
    }
}

/// A new rule starts with a browser that is not the primary one, because
/// links go to that one without a rule.
fn first_target(settings: &Settings, seen: &Seen) -> Target {
    let primary = place::primary(settings, &seen.browsers);
    let shown = choice::shown(settings, &seen.browsers);
    shown
        .iter()
        .find(|choice| Some(&choice.place) != primary.as_ref().map(|primary| &primary.place))
        .map_or(Target::Prompt, |choice| choice.place.target())
}

/// The options that the destination has. Where that is not known, all of
/// them can be set, and the ones without an effect are left out later.
fn takes(target: &Target, seen: &Seen) -> OpenOptions {
    if matches!(target, Target::Automation(_)) {
        return OpenOptions::default();
    }
    match place::stored(target, seen).place {
        Some(place) => place.takes(),
        None => OpenOptions {
            background: true,
            new_window: matches!(target, Target::Browser(_) | Target::Prompt),
        },
    }
}

/// People leave out the scheme when they type a link. A local page has a path.
pub fn read_link(typed: &str) -> Option<Link> {
    Link::from_argument(typed)
        .ok()
        .filter(|link| link.host().is_some() || link.is_file())
        .or_else(|| {
            // https://http:// would be a link to a host named http.
            let has_scheme = typed
                .split_once("://")
                .is_some_and(|(scheme, _)| scheme.bytes().all(|byte| byte.is_ascii_alphanumeric()));
            (!has_scheme).then(|| Link::parse(&format!("https://{typed}")).ok())?
        })
}

fn source_key(index: usize) -> Key {
    Key::from("source").part(&index.to_string())
}

fn kind_name(kind: &MatcherKind) -> &str {
    match kind {
        MatcherKind::Domain => "Domain",
        MatcherKind::Hostname => "Exact host",
        MatcherKind::Prefix => "Start of the link",
        MatcherKind::Contains => "Text in the link",
        MatcherKind::Regex => "Regular expression",
        MatcherKind::Unknown(kind) => kind,
    }
}

const POSITIONS: [Position; 2] = [Position::BeforeApps, Position::AfterApps];

const fn position_key(position: Position) -> &'static str {
    match position {
        Position::BeforeApps => "before",
        Position::AfterApps => "after",
    }
}

const fn position_name(position: Position) -> &'static str {
    match position {
        Position::BeforeApps => "Before the desktop apps",
        Position::AfterApps => "After the desktop apps",
    }
}

const fn example(kind: &MatcherKind) -> &'static str {
    match kind {
        MatcherKind::Domain => "example.com, example.org",
        MatcherKind::Hostname => "www.example.com",
        MatcherKind::Prefix => "example.com/docs/",
        MatcherKind::Contains => "/issues/",
        MatcherKind::Regex => r"example\.com/\d+",
        MatcherKind::Unknown(_) => "",
    }
}

const fn meaning(kind: &MatcherKind) -> &'static str {
    match kind {
        MatcherKind::Domain => {
            "example.com matches the site and everything below it, such as docs.example.com. \
             Put a comma between several domains."
        }
        MatcherKind::Hostname => "example.com matches this host, but not docs.example.com.",
        MatcherKind::Prefix => {
            "example.com/docs/ matches every page below it. Leave out https:// and www."
        }
        MatcherKind::Contains => "/issues/ matches anywhere in the link.",
        MatcherKind::Regex => {
            r"example\.com/\d+ matches a page with a number. Upper and lower case differ, unless the expression starts with (?i)."
        }
        MatcherKind::Unknown(_) => "",
    }
}

const fn hit_words(kind: &MatcherKind) -> &'static str {
    match kind {
        MatcherKind::Domain => "the domain",
        MatcherKind::Hostname => "the host",
        MatcherKind::Prefix => "the start",
        MatcherKind::Contains => "the text",
        MatcherKind::Regex => "the expression",
        MatcherKind::Unknown(_) => "",
    }
}

pub fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    let mut text: String = first.chain(letters).collect();
    if !text.ends_with(['.', '…']) {
        text.push('.');
    }
    text
}

fn line(key: impl Into<Key>, label: &str, text: &str, example: &str) -> Row {
    Row::new(
        key,
        label,
        Control::Text(TextField {
            text: text.to_owned(),
            example: example.to_owned(),
            kind: TextKind::Line,
        }),
    )
}

fn note(key: &str, label: String, tone: Tone, text: &str) -> Row {
    Row::new(
        key,
        label,
        Control::Note {
            tone,
            text: text.to_owned(),
            buttons: Vec::new(),
        },
    )
}

fn dialog(open: &Open, name: &str, platform: Platform) -> Dialog {
    let cancel = || Button::new(DIALOG_CANCEL, "Cancel").role(ButtonRole::Cancel);
    match open {
        Open::App(wanted) => Dialog::File(place::app_panel(
            APP_FILE,
            match wanted {
                Use::Target => "Choose the app that opens the links.",
                Use::Source => "Choose the app that the links come from.",
            },
        )),
        Open::Identity { typed, problem } => {
            let (example, help) = match platform {
                Platform::Macos => (
                    "com.example.chat",
                    "The bundle identifier of the app, as its Info.plist has it.",
                ),
                Platform::Windows => (
                    "chat.exe",
                    "The name that the app registers for links, or its program.",
                ),
                Platform::Linux => (
                    "org.example.Chat",
                    "The name of the app's desktop entry, without .desktop at the end.",
                ),
            };
            let mut row = line(IDENTITY, "Identity", typed, example).help(help);
            row.problem = problem.map(str::to_owned);
            Dialog::Sheet(Sheet {
                title: "Add an App by Its Identity".to_owned(),
                sections: vec![Section::new(vec![row])],
                buttons: vec![
                    cancel(),
                    Button::new(IDENTITY_ADD, "Add").role(ButtonRole::Default),
                ],
            })
        }
        Open::Unsaved => {
            let name = name.trim();
            Dialog::Alert(Alert {
                title: if name.is_empty() {
                    "Save the new rule?".to_owned()
                } else {
                    format!("Save the changes to “{}”?", short(name, 60))
                },
                text: "Without saving, your changes are lost.".to_owned(),
                tone: Tone::Warning,
                buttons: vec![
                    Button::new(SAVE_FIRST, "Save").role(ButtonRole::Default),
                    cancel(),
                    Button::new(DISCARD, "Don’t Save").role(ButtonRole::Destructive),
                ],
            })
        }
        Open::Doubt(findings) => Dialog::Alert(doubt(findings)),
        Open::Failed { title, text } => failure(title, text),
    }
}

/// Asks before a rule is saved that the user probably means otherwise.
fn doubt(findings: &[Finding]) -> Alert {
    let is_dead = |finding: &Finding| matches!(finding.check, Check::CannotMatch(_));
    let sentences: Vec<String> = findings
        .iter()
        .take(3)
        .map(|finding| {
            let sentence = short(&finding.check.to_string(), 200);
            match &finding.fix {
                Some(Fix::Text(text)) => {
                    format!("{sentence} Viareto can use “{}” instead.", short(text, 80))
                }
                _ => sentence,
            }
        })
        .collect();
    let can_correct = findings.iter().any(|finding| finding.fix.is_some());
    let mut buttons = vec![
        Button::new(SAVE_ANYWAY, "Save Anyway"),
        Button::new(DIALOG_CANCEL, "Cancel").role(ButtonRole::Cancel),
    ];
    if can_correct {
        let correct = Button::new(CORRECT, "Correct and Save");
        buttons.insert(0, correct.role(ButtonRole::Default));
    }
    Alert {
        title: if findings.iter().any(is_dead) {
            "This rule will never match".to_owned()
        } else {
            "Do you want to save this rule?".to_owned()
        },
        text: sentences.join("\n"),
        tone: Tone::Warning,
        buttons,
    }
}
