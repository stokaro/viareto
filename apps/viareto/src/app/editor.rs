//! The window that changes one rule.
//!
//! The editor works on a copy. Nothing reaches the settings before the user
//! saves, and a rule with a problem is not saved.

use std::path::PathBuf;

use viareto_core::catalog::is_built;
use viareto_core::choice;
use viareto_core::feature::Platform;
use viareto_core::link::Link;
use viareto_core::managed::Permission;
use viareto_core::ports::{App, Availability, Guesses, Place, Takes, TitleAccess};
use viareto_core::request::{Channel, Confidence, Keys, Source, SourceApp};
use viareto_core::rules::review::{Check, Finding, Fix, Never, review_one};
use viareto_core::rules::{
    About, Exceptions, Hit, Join, Matcher, MatcherKind, Miss, Position, Rule, RuleProblem, Rules,
    SourceMatch, Subject, move_above, put,
};
use viareto_core::senders;
use viareto_core::settings::{Level, Settings};
use viareto_core::target::{AppId, AutomationTarget, Extra, Launch, Target};
use viareto_ui_model::{
    Alert, Button, ButtonRole, Change, Choice, Content, Control, Dialog, Form, Icon, Item, Items,
    Key, Page, Row, Section, Sheet, Symbol, TextField, TextKind, Tone,
};

use super::automation::{self, Shortcuts};
use super::conditions::{self, Condition, Doubts, Here};
use super::options::{CLOSE, failure};
use super::place::{self, CHOOSE_APP, NOT_USABLE, short};
use super::rules::{app_name, apps_of};
use super::{launch, managed, modes, several};
use crate::work::{Asker, Seen};

const NAME: &str = "name";
const TARGET: &str = "target";
const MATCHERS: &str = "matchers";
const MATCHER_ADD: &str = "matcher-add";
const JOIN: &str = "join";
const SOURCES: &str = "sources";
/// Before the number of an app.
const SOURCE: &str = "source";
const EXCEPT_SOURCE: &str = "except-source";
const SOURCE_ADD: &str = "source-add";
const SOURCE_IDENTITY: &str = "source-identity";
const LIKELY: &str = "accept-likely-source";
const EXCEPTIONS: &str = "exceptions";
const EXCEPTION_ADD: &str = "exception-add";
const EXCEPTION_APP: &str = "exception-app";
const ALLOW_TITLES: &str = "allow-titles";
const BACKGROUND: &str = "background";
const NEW_WINDOW: &str = "new-window";
const APP_WINDOW: &str = "app-window";
/// The two choices that open nothing.
const NOTHING: &str = "nothing";
const COPY: &str = "copy";
const NOTICE: &str = "notice";
const POSITION: &str = "position";
const EDIT_SCRIPT: &str = "edit-script";
const REMOVE_SCRIPT: &str = "remove-script";
const SAMPLE: &str = "sample";
const SAMPLE_APP: &str = "sample-app";
const SAMPLE_KEYS: &str = "sample-keys";
const SAMPLE_WAY: &str = "sample-way";
const SAMPLE_TITLE: &str = "sample-title";
/// Stands for every app that the rule does not name.
const OTHER_APP: &str = "other-app";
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
    /// Lets the system ask whether Viareto may read the titles of windows.
    AskForTitles,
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
    Exception,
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

/// The click in the test. A part that the user has not chosen is as the rule
/// wants it.
#[derive(Default)]
struct Sample {
    link: String,
    /// The key of the choice.
    app: Option<Key>,
    keys: Option<Keys>,
    way: Option<Channel>,
    title: Option<String>,
}

/// What the user changes.
#[derive(Clone, Debug, PartialEq)]
struct Draft {
    name: String,
    target: Target,
    join: Join,
    conditions: Vec<Condition>,
    sources: Vec<SourceMatch>,
    accept_likely_source: bool,
    exceptions: Vec<Condition>,
    except_sources: Vec<SourceMatch>,
    background: bool,
    new_window: bool,
    app_window: bool,
    launch: Launch,
    quiet: bool,
    position: Position,
    /// The modes that the rule is limited to.
    modes: Vec<String>,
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
    /// How many lines the conditions and the exceptions have had.
    numbers: usize,
    /// The user has tried to save, so empty fields are problems now.
    tried: bool,
    sample: Sample,
    /// Of the browsers of the destination.
    selected_browsers: Vec<Key>,
    selected_conditions: Vec<Key>,
    selected_sources: Vec<Key>,
    selected_exceptions: Vec<Key>,
    /// What the app is for that the user has just chosen.
    naming: Option<Use>,
    open: Option<Open>,
    shortcuts: Shortcuts,
    /// Somebody looks for the shortcuts already.
    is_looking: bool,
    platform: Platform,
}

/// Where a rule can send its links: the browsers, and the workspaces of the
/// apps.
fn places(settings: &Settings, seen: &Seen) -> Vec<choice::Choice> {
    let mut places = choice::all(settings, &seen.browsers);
    places.extend(place::workspaces(seen));
    places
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
        let mut numbers = 0;
        // One value of a matcher has to fit. When every matcher has to, a
        // line for each value would mean more.
        let splits = matches!(rule.join, Join::Each | Join::Any);
        let mut conditions = conditions::read(&rule.matchers, splits, &mut numbers);
        if is_new {
            conditions.push(Condition::new(&mut numbers));
        }
        let draft = Draft {
            join: rule.join.clone(),
            name: rule.name.clone(),
            target: rule.target.clone(),
            sources: rule.sources.clone(),
            accept_likely_source: rule.accept_likely_source,
            exceptions: conditions::read(&rule.except.matchers, true, &mut numbers),
            except_sources: rule.except.sources.clone(),
            background: rule.background,
            new_window: rule.new_window,
            app_window: rule.app_window,
            launch: rule.launch.clone(),
            quiet: rule.quiet,
            position: rule.position,
            modes: rule.modes.clone(),
            script: rule.script.clone(),
            above: None,
            conditions,
        };
        Editor {
            rule,
            start: draft.clone(),
            numbers,
            draft,
            tried: false,
            sample: Sample::default(),
            selected_browsers: Vec::new(),
            selected_conditions: Vec::new(),
            selected_sources: Vec::new(),
            selected_exceptions: Vec::new(),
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
        let target = apps_of(&self.draft.target).cloned();
        let sources = self.draft.sources.iter().chain(&self.draft.except_sources);
        let sources = sources.map(|source| source.app.clone());
        target.chain(sources).collect()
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
        &self.sample.link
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
    /// `None` for one that opens nothing.
    pub fn opener(&self, seen: &Seen) -> Option<Rule> {
        let rule = self.result(seen);
        if matches!(rule.target, Target::Nothing | Target::Copy | Target::Absent) {
            return None;
        }
        let mut opener = Rule::new("", "", rule.target);
        opener.background = rule.background;
        opener.new_window = rule.new_window;
        opener.app_window = rule.app_window;
        opener.launch = rule.launch;
        let click = Matcher::new(MatcherKind::Channel, &[Channel::Click.key()]);
        opener.matchers = vec![click];
        Some(opener)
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
            Use::Source => add_source(&mut self.draft.sources, app.id, Some(app.name)),
            Use::Exception => {
                add_source(&mut self.draft.except_sources, app.id, Some(app.name));
            }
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
            join: draft.join.clone(),
            matchers: draft.conditions.iter().map(Condition::matcher).collect(),
            sources: draft.sources.clone(),
            accept_likely_source: draft.accept_likely_source,
            except: Exceptions {
                matchers: draft.exceptions.iter().map(Condition::matcher).collect(),
                sources: draft.except_sources.clone(),
                extra: self.rule.except.extra.clone(),
            },
            background: draft.background && takes.background,
            new_window: draft.new_window && takes.new_window,
            app_window: draft.app_window && takes.app_window,
            launch: match takes.arguments {
                true => launch::finished(&draft.launch),
                false => Launch::default(),
            },
            quiet: draft.quiet,
            position: draft.position,
            modes: draft.modes.clone(),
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
    fn doubts(&self, rule: &Rule, settings: &Settings, seen: &Seen) -> Vec<Finding> {
        let of = |rule: &Rule| {
            let (rules, id) = self.saved(rule.clone(), settings);
            review_one(&rules, &id, self.here(settings, seen).local)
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
        let here = self.here(settings, seen);
        let findings = review_one(&rules, &id, here.local);
        let mut sections = vec![
            self.what(settings, seen, &problems),
            self.conditions(&problems, &findings, &rules, here),
            self.apps_section(seen, platform),
            self.exceptions(&problems, &findings, here),
        ];
        sections.extend(modes::limits(&self.draft.modes, settings));
        sections.push(self.options(settings, seen));
        sections.push(self.test(here));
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
        let places = places(settings, seen);
        let target = &self.draft.target;
        let runs = match target {
            Target::Automation(automation) => Some(automation),
            _ => None,
        };
        let is_place = !matches!(
            target,
            Target::Automation(_) | Target::Nothing | Target::Copy | Target::Absent
        );
        let (mut options, mut chosen) = several::choices(&places, is_place.then_some(target), seen);
        options.push(place::another_app());
        let can_run = settings.allows(Permission::Automations);
        options.push(automation::choice(self.platform).enabled(can_run));
        options.push(Choice::new(COPY, "Copy the link").icon(Icon::Symbol(Symbol::Copy)));
        options.push(Choice::new(NOTHING, "Do not open").icon(Icon::Symbol(Symbol::Nothing)));
        match target {
            Target::Nothing => chosen = Some(NOTHING.into()),
            Target::Copy => chosen = Some(COPY.into()),
            _ => {}
        }
        if let Some(runs) = runs {
            chosen = Some(automation::CHOICE.into());
            let row = Row::new(TARGET, "Open in", Control::Choice { options, chosen });
            let mut rows = vec![name, row];
            let mut own = automation::rows(
                runs,
                &self.shortcuts,
                self.needs_consent(),
                self.tried,
                self.platform,
            );
            managed::forbid(&mut own, Permission::Automations, settings);
            rows.extend(own);
            return Section::new(rows);
        }
        let mut row = Row::new(TARGET, "Open in", Control::Choice { options, chosen });
        let stored = place::stored(target, seen);
        row.problem = stored.problem;
        let mut rows = vec![name, row];
        let selected = self.selected_browsers.clone();
        rows.extend(several::rows(target_field(target), &list, selected, seen));
        if let Some(Place::App { app, .. }) = stored.place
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

    fn here<'a>(&self, settings: &'a Settings, seen: &'a Seen) -> Here<'a> {
        Here::new(settings, seen, self.platform)
    }

    fn conditions(
        &self,
        problems: &[RuleProblem],
        findings: &[Finding],
        rules: &[Rule],
        here: Here<'_>,
    ) -> Section {
        let draft = &self.draft;
        let doubts = Doubts {
            problems,
            findings,
            tried: self.tried,
            in_exceptions: false,
        };
        let conditions = draft.conditions.iter().enumerate();
        let mut row = Row::new(
            MATCHERS,
            "Conditions",
            Control::Items(Items {
                items: conditions
                    .map(|(index, condition)| condition.item(index, &doubts, here))
                    .collect(),
                selected: self.selected_conditions.clone(),
                empty: if draft.sources.is_empty() {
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
        let mut rows = Vec::new();
        // One condition needs no join.
        let count = draft.conditions.len() + usize::from(!draft.sources.is_empty());
        if count > 1 || draft.join != Join::Each {
            rows.push(self.join());
        }
        rows.push(row);
        let dead = findings.iter().find(|finding| {
            matches!(finding.check, Check::CannotMatch(_)) && finding.place.is_none()
        });
        let is_whole =
            |why: &&Finding| !matches!(&why.check, Check::CannotMatch(Never::Problem(_)));
        if let Some(Check::CannotMatch(why)) = dead.filter(is_whole).map(|one| &one.check) {
            rows.push(note(
                "dead",
                "This rule matches no link".to_owned(),
                Tone::Warning,
                &sentence(&why.to_string()),
            ));
        }
        rows.extend(self.permission(here));
        rows.extend(self.order(findings, rules));
        let mut words = conditions::explain(&draft.conditions, here);
        if count > 1 {
            words.insert(0, self.explain_join().to_owned());
        }
        Section::new(rows)
            .title("Conditions")
            .note(words.join("\n"))
    }

    fn join(&self) -> Row {
        let join = &self.draft.join;
        let mut options: Vec<Choice> = Join::KNOWN
            .iter()
            .map(|join| Choice::new(join.key(), conditions::join_name(join)))
            .collect();
        if !Join::KNOWN.contains(join) {
            let mut unknown = Choice::new(join.key(), conditions::join_name(join));
            unknown.enabled = false;
            options.push(unknown);
        }
        let chosen = Some(join.key().into());
        let mut row = Row::new(JOIN, "Needed", Control::Choice { options, chosen });
        if matches!(join, Join::Unknown(_)) {
            row = row.problem("This version does not know this choice, so the rule never matches.");
        }
        row
    }

    fn explain_join(&self) -> &'static str {
        let draft = &self.draft;
        let mut kinds: Vec<About> = draft.conditions.iter().map(Condition::about).collect();
        kinds.sort();
        kinds.dedup();
        match draft.join {
            Join::Each if kinds.len() == 1 => "One of the conditions has to match.",
            Join::Each if kinds.is_empty() => "One of the apps below has to match.",
            Join::Each => {
                "Of the conditions about the link one has to match. Of the held keys, the ways and \
                 the titles one has to match as well, if there are any."
            }
            Join::All if draft.sources.is_empty() => "Every condition has to match.",
            Join::All => {
                "Every condition has to match, and the click has to be in one of the apps below."
            }
            Join::Any if draft.sources.is_empty() => "One of the conditions is enough.",
            Join::Any => "One of the conditions is enough, or a click in one of the apps below.",
            Join::Unknown(_) => "",
        }
    }

    /// Whether a condition or an exception is about this.
    fn looks_at(&self, about: About) -> bool {
        let mut all = self.draft.conditions.iter().chain(&self.draft.exceptions);
        all.any(|condition| condition.about() == about)
    }

    /// The system asks before a program can read the titles of other windows.
    fn permission(&self, here: Here<'_>) -> Option<Row> {
        let TitleAccess::Asks(name) = here.seen.titles else {
            return None;
        };
        let row = Row::new(
            "titles",
            "Viareto cannot read the titles of windows yet",
            Control::Note {
                tone: Tone::Warning,
                text: format!(
                    "Allow it in System Settings, under “Privacy & Security” and “{name}”. \
                     Viareto reads the title only when a link comes, and stores it nowhere."
                ),
                buttons: vec![Button::new(ALLOW_TITLES, "Allow…")],
            },
        );
        self.looks_at(About::Title).then_some(row)
    }

    /// What the rule leaves out.
    fn exceptions(
        &self,
        problems: &[RuleProblem],
        findings: &[Finding],
        here: Here<'_>,
    ) -> Section {
        let draft = &self.draft;
        let doubts = Doubts {
            problems,
            findings,
            tried: self.tried,
            in_exceptions: true,
        };
        let conditions = draft.exceptions.iter().enumerate();
        let conditions = conditions.map(|(index, one)| one.item(index, &doubts, here));
        let apps = app_items(&draft.except_sources, EXCEPT_SOURCE, here.seen);
        let list = Row::new(
            EXCEPTIONS,
            "Exceptions",
            Control::Items(Items {
                items: conditions.chain(apps).collect(),
                selected: self.selected_exceptions.clone(),
                empty: "There are no exceptions.".to_owned(),
                remove: Some("Remove".to_owned()),
                buttons: vec![
                    Button::new(EXCEPTION_ADD, "Add Exception").icon(Icon::Symbol(Symbol::Add)),
                    Button::new(EXCEPTION_APP, "Add App…"),
                ],
                ..Items::default()
            }),
        );
        let mut words = conditions::explain(&draft.exceptions, here);
        words.insert(
            0,
            "A link that matches an exception goes past this rule.".to_owned(),
        );
        Section::new(vec![list])
            .title("Exceptions")
            .note(words.join("\n"))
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

    fn apps_section(&self, seen: &Seen, platform: Platform) -> Section {
        let list = Row::new(
            SOURCES,
            "Apps",
            Control::Items(Items {
                items: app_items(&self.draft.sources, SOURCE, seen).collect(),
                selected: self.selected_sources.clone(),
                empty: "A click in any app counts.".to_owned(),
                remove: Some("Remove".to_owned()),
                buttons: vec![
                    Button::new(SOURCE_ADD, "Add App…").icon(Icon::Symbol(Symbol::Add)),
                    Button::new(SOURCE_IDENTITY, "Add by Identity…"),
                ],
                ..Items::default()
            }),
        );
        let mut rows = vec![list];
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
        let what = if self.draft.join == Join::Any && !self.draft.conditions.is_empty() {
            "A click in one of these apps is enough for the rule."
        } else {
            "The rule then applies only to clicks in these apps."
        };
        let unnamed = if can_guess {
            "When the system does not name the app, Viareto takes the one in front as a guess."
        } else {
            "When the desktop does not name the app, the rule does not match."
        };
        Section::new(rows)
            .title("Clicked In")
            .note(format!("{what} {unnamed}"))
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
        if takes.app_window {
            let control = Control::Switch(self.draft.app_window);
            rows.push(
                Row::new(APP_WINDOW, "Open as an app window", control)
                    .help("A window without tabs and an address bar."),
            );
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
        if takes.arguments {
            let needs_consent = self.rule.launch.waits_for_consent();
            let mut own = launch::rows(&self.draft.launch, needs_consent, "The rule comes");
            managed::forbid(&mut own, Permission::LaunchArguments, settings);
            rows.extend(own);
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
        let mut script = [Row::new("script", "Script", Control::Buttons(buttons))
            .help("It changes the link after the rule has matched.")];
        managed::forbid(&mut script, Permission::Scripts, settings);
        rows.extend(script);
        Section::new(rows).title("Options")
    }

    /// The apps that the rule names, once each.
    fn named_apps(&self) -> Vec<&SourceMatch> {
        let mut apps: Vec<&SourceMatch> = Vec::new();
        for one in self.draft.sources.iter().chain(&self.draft.except_sources) {
            if !apps.iter().any(|app| app.app == one.app) {
                apps.push(one);
            }
        }
        apps
    }

    /// The first value of a condition about this. A test begins with it, so
    /// that the link alone decides.
    fn wanted(&self, about: About) -> Option<&str> {
        let mut conditions = self.draft.conditions.iter();
        let first = conditions.find(|condition| condition.about() == about)?;
        Some(first.first())
    }

    fn sample_keys(&self) -> Keys {
        let wanted = || Keys::parse(self.wanted(About::Keys)?);
        self.sample.keys.or_else(wanted).unwrap_or(Keys::NONE)
    }

    fn sample_way(&self) -> Channel {
        let wanted = || Channel::from_key(self.wanted(About::Channel)?);
        self.sample.way.or_else(wanted).unwrap_or(Channel::Click)
    }

    fn sample_title(&self) -> &str {
        let title = self.sample.title.as_deref();
        title
            .or_else(|| self.wanted(About::Title))
            .unwrap_or_default()
    }

    /// The key of the app in the test. It is the first of the rule, unless
    /// the user has chosen another one.
    fn sample_app(&self) -> Key {
        let apps = self.named_apps();
        let key = |index: usize| Key::from(SAMPLE_APP).part(&index.to_string());
        let chosen = self.sample.app.clone();
        let is_there = |chosen: &Key| (0..apps.len()).any(|index| key(index) == *chosen);
        chosen
            .filter(|chosen| chosen.as_str() == OTHER_APP || is_there(chosen))
            .unwrap_or_else(|| match self.draft.sources.is_empty() {
                true => OTHER_APP.into(),
                false => key(0),
            })
    }

    /// The parts of a click that the rule looks at, and what it says to them.
    fn test(&self, here: Here<'_>) -> Section {
        let mut rows = vec![line(
            SAMPLE,
            "Try a link",
            &self.sample.link,
            "https://example.com/",
        )];
        let apps = self.named_apps();
        if !apps.is_empty() {
            let apps = apps.iter().enumerate().map(|(index, one)| {
                let name = app_name(&one.app, one.label.as_deref(), here.seen);
                Choice::new(Key::from(SAMPLE_APP).part(&index.to_string()), name)
            });
            let options = apps.chain([Choice::new(OTHER_APP, "Another app")]);
            let options = options.collect();
            let chosen = Some(self.sample_app());
            let control = Control::Choice { options, chosen };
            rows.push(Row::new(SAMPLE_APP, "Clicked in", control));
        }
        if self.looks_at(About::Keys) {
            let keys = self.sample_keys().to_string();
            let control = here.choice(&MatcherKind::Keys, &keys);
            rows.push(Row::new(SAMPLE_KEYS, "Held keys", control));
        }
        if self.looks_at(About::Channel) {
            let control = here.choice(&MatcherKind::Channel, self.sample_way().key());
            rows.push(Row::new(SAMPLE_WAY, "Way it came", control));
        }
        if self.looks_at(About::Title) {
            let title = self.sample_title();
            rows.push(line(SAMPLE_TITLE, "Window title", title, "Team Acme"));
        }
        let (text, tone) = self.tried_click(here);
        rows.push(Row::new(
            "sample-result",
            "Result",
            Control::Value {
                text,
                tone,
                code: false,
            },
        ));
        Section::new(rows).title("Test")
    }

    /// What the rule says about the click in the test.
    fn tried_click(&self, here: Here<'_>) -> (String, Tone) {
        let typed = self.sample.link.trim();
        if typed.is_empty() {
            let text = "Type a link to see whether the rule matches it.";
            return (text.to_owned(), Tone::Secondary);
        }
        let Some(link) = read_link(typed) else {
            return ("This is not a link.".to_owned(), Tone::Error);
        };
        let draft = &self.draft;
        // The others can be tried while one has a mistake.
        let fine = |conditions: &[Condition]| -> Vec<Matcher> {
            let matchers = conditions.iter().map(Condition::matcher);
            matchers.filter(Matcher::is_fine).collect()
        };
        let mut rule = Rule::new("", "test", Target::Prompt);
        rule.join = draft.join.clone();
        rule.matchers = fine(&draft.conditions);
        rule.sources.clone_from(&draft.sources);
        rule.except.matchers = fine(&draft.exceptions);
        rule.except.sources.clone_from(&draft.except_sources);
        if rule.matchers.is_empty() && rule.sources.is_empty() {
            let text = "The rule has no condition.";
            return (text.to_owned(), Tone::Secondary);
        }
        let way = self.sample_way();
        let app = self.sample_app();
        let apps = self.named_apps();
        let index = app.as_str().rsplit('/').next();
        let index = index.and_then(|index| index.parse::<usize>().ok());
        let named = index.and_then(|index| apps.get(index));
        let source = match named {
            _ if !way.has_app() => Source::Unknown("this is a test".to_owned()),
            Some(one) => Source::Known(SourceApp {
                id: one.app.clone(),
                name: app_name(&one.app, one.label.as_deref(), here.seen),
                confidence: Confidence::Certain,
            }),
            None => Source::Known(SourceApp {
                id: AppId::new(OTHER_APP),
                name: String::new(),
                confidence: Confidence::Certain,
            }),
        };
        let subject = Subject::new(&link, &source, way)
            .with_keys(Availability::Available(self.sample_keys()))
            .with_title(Availability::Available(self.sample_title().to_owned()));
        let left_out = draft.conditions.len() - rule.matchers.len();
        let rules = Rules::compile(std::slice::from_ref(&rule));
        let Some((_, result)) = rules.explain(&subject).next() else {
            return (String::new(), Tone::Plain);
        };
        let text = match result {
            Ok(_) if left_out > 0 && draft.join == Join::All => {
                let text = "The link matches the conditions without a mistake.";
                return (text.to_owned(), Tone::Plain);
            }
            Ok(_) if draft.join == Join::All => {
                "The rule matches by all of its conditions.".to_owned()
            }
            Ok(Hit::Value { matcher, value }) => {
                let matcher = &rule.matchers[matcher];
                let value = here.name(&matcher.kind, &matcher.values[value]);
                let by = conditions::hit_words(&matcher.kind);
                format!("The rule matches by {by} {value}.")
            }
            Ok(Hit::Origin) => "The rule matches by the app.".to_owned(),
            Err(Miss::Link) => {
                let text = "The rule does not match this link.";
                return (text.to_owned(), Tone::Plain);
            }
            Err(why) => return (format!("The rule does not match: {why}."), Tone::Plain),
        };
        (text, Tone::Success)
    }

    // The changes. The application has checked that the control is there.

    pub fn used(&mut self, key: &Key, change: &Change, settings: &Settings, seen: &Seen) -> Wish {
        let list = choice::all(settings, &seen.browsers);
        match several::used(target_field(&self.draft.target), &list, key, change) {
            Some(several::Used::Selected(keys)) => {
                self.selected_browsers = keys;
                return Wish::Nothing;
            }
            Some(several::Used::Changed(target, keys)) => {
                self.draft.target = target;
                self.selected_browsers = keys;
                return Wish::Nothing;
            }
            None => {}
        }
        match change {
            Change::Pressed(_) => return self.pressed(key.as_str(), settings, seen),
            Change::Typed(text) => self.typed(key, text),
            Change::Chosen(chosen) => self.choose(key, chosen, settings, seen),
            Change::Switched(on) => match key.as_str() {
                LIKELY => self.draft.accept_likely_source = *on,
                BACKGROUND => self.draft.background = *on,
                automation::ALLOW => self.run(|runs| runs.confirmed = *on),
                NEW_WINDOW => self.draft.new_window = *on,
                APP_WINDOW => self.draft.app_window = *on,
                launch::ALLOW => self.draft.launch.confirmed = *on,
                NOTICE => self.draft.quiet = !*on,
                _ => {
                    let limited = modes::limited(key, *on, &self.draft.modes, settings);
                    self.draft.modes = limited.unwrap_or_else(|| self.draft.modes.clone());
                }
            },
            Change::Selected(keys) => match key.as_str() {
                MATCHERS => self.selected_conditions.clone_from(keys),
                SOURCES => self.selected_sources.clone_from(keys),
                EXCEPTIONS => self.selected_exceptions.clone_from(keys),
                _ => {}
            },
            Change::Removed(keys) if key.as_str() == MATCHERS => {
                self.draft
                    .conditions
                    .retain(|condition| !keys.contains(&condition.key()));
                self.selected_conditions.clear();
            }
            Change::Removed(keys) if key.as_str() == SOURCES => {
                remove_apps(&mut self.draft.sources, SOURCE, keys);
                self.selected_sources.clear();
            }
            Change::Removed(keys) if key.as_str() == EXCEPTIONS => {
                self.draft
                    .exceptions
                    .retain(|condition| !keys.contains(&condition.key()));
                remove_apps(&mut self.draft.except_sources, EXCEPT_SOURCE, keys);
                self.selected_exceptions.clear();
            }
            Change::Files(files) => {
                if let Some(Open::App(wanted)) = self.open.take()
                    && let Some(file) = files.first()
                {
                    self.naming = Some(wanted);
                    let by = match wanted {
                        Use::Target => Asker::Editor,
                        Use::Source | Use::Exception => Asker::Sources,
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
                let local = self.here(settings, seen).local;
                let fixes = review_one(&rules, &id, local)
                    .into_iter()
                    .map(|one| one.fix);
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
                self.draft
                    .conditions
                    .push(Condition::new(&mut self.numbers));
            }
            EXCEPTION_ADD => {
                self.draft
                    .exceptions
                    .push(Condition::new(&mut self.numbers));
            }
            EXCEPTION_APP => self.open = Some(Open::App(Use::Exception)),
            ALLOW_TITLES => return Wish::AskForTitles,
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
                        add_source(&mut self.draft.sources, id, None);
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
            if let (Some(Fix::Text(text)), Some(place)) = (&finding.fix, finding.place) {
                let conditions = match place.in_exceptions {
                    true => &mut self.draft.exceptions,
                    false => &mut self.draft.conditions,
                };
                if let Some(condition) = conditions.get_mut(place.matcher) {
                    condition.correct(text);
                }
            }
        }
    }

    fn save(&mut self, settings: &Settings, seen: &Seen, is_sure: bool) -> Wish {
        self.open = None;
        let mut rule = self.result(seen);
        // A rule from another system can stay without a destination here.
        let problems = rule.problems();
        if problems
            .iter()
            .any(|problem| *problem != RuleProblem::NoTarget)
        {
            self.tried = true;
            return Wish::Nothing;
        }
        if !is_sure {
            let doubts = self.doubts(&rule, settings, seen);
            if !doubts.is_empty() {
                self.tried = true;
                self.open = Some(Open::Doubt(doubts));
                return Wish::Nothing;
            }
        }
        for source in rule.sources.iter_mut().chain(&mut rule.except.sources) {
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
            SAMPLE => text.clone_into(&mut self.sample.link),
            SAMPLE_TITLE => self.sample.title = Some(text.to_owned()),
            automation::RUN => self.run(|runs| text.clone_into(&mut runs.run)),
            automation::ARGUMENTS => {
                self.run(|runs| runs.arguments = automation::split(text));
            }
            launch::ARGUMENTS => {
                let needs_consent = self.rule.launch.waits_for_consent();
                launch::typed(&mut self.draft.launch, text, needs_consent);
            }
            IDENTITY => {
                self.open = Some(Open::Identity {
                    typed: text.to_owned(),
                    problem: None,
                });
            }
            _ => {
                let draft = &mut self.draft;
                let mut all = draft.conditions.iter_mut().chain(&mut draft.exceptions);
                all.any(|condition| condition.typed(key, text));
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
            } else if chosen.as_str() == NOTHING {
                self.draft.target = Target::Nothing;
            } else if chosen.as_str() == COPY {
                self.draft.target = Target::Copy;
            } else if chosen.as_str() == automation::CHOICE {
                if !matches!(self.draft.target, Target::Automation(_)) {
                    self.draft.target = Target::Automation(automation::new(self.platform));
                }
            } else {
                let list = places(settings, seen);
                let old = &self.draft.target;
                if let Some(target) = several::chosen(&list, chosen, Some(old), false) {
                    self.draft.target = target;
                    self.selected_browsers.clear();
                }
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
        match key.as_str() {
            JOIN => {
                let join = Join::from(chosen.as_str().to_owned());
                if Join::KNOWN.contains(&join) {
                    self.draft.join = join;
                }
            }
            SAMPLE_APP => self.sample.app = Some(chosen.clone()),
            SAMPLE_KEYS => self.sample.keys = Keys::parse(chosen.as_str()),
            SAMPLE_WAY => self.sample.way = Channel::from_key(chosen.as_str()),
            _ => {
                let here = self.here(settings, seen);
                let draft = &mut self.draft;
                let mut all = draft.conditions.iter_mut().chain(&mut draft.exceptions);
                all.any(|condition| condition.choose(key, chosen.as_str(), here));
            }
        }
    }
}

/// A new rule starts with a browser that is not the primary one, because
/// links go to that one without a rule.
fn first_target(settings: &Settings, seen: &Seen) -> Target {
    let primary = place::primary(settings, settings.primary.as_ref(), &seen.browsers);
    let shown = choice::shown(settings, &seen.browsers);
    shown
        .iter()
        .find(|choice| Some(&choice.place) != primary.as_ref().map(|primary| &primary.place))
        .map_or(Target::Prompt, |choice| choice.place.target())
}

const fn target_field(target: &Target) -> several::Field<'_> {
    several::Field {
        key: TARGET,
        label: "Browsers",
        target,
        is_primary: false,
    }
}

/// The options that the destination has. Where that is not known, all of
/// them can be set, and the ones without an effect are left out later.
fn takes(target: &Target, seen: &Seen) -> Takes {
    if matches!(
        target,
        Target::Automation(_) | Target::Nothing | Target::Copy | Target::Absent
    ) {
        return Takes::default();
    }
    match place::stored(target, seen).place {
        Some(place) => place.takes(),
        None => {
            let is_browser =
                matches!(target, Target::Browser(_) | Target::Prompt) || target.several().is_some();
            Takes {
                background: true,
                new_window: is_browser,
                ..Takes::default()
            }
        }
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

fn app_key(before: &str, index: usize) -> Key {
    Key::from(before).part(&index.to_string())
}

/// The lines for apps that a click can come from.
fn app_items<'a>(
    apps: &'a [SourceMatch],
    before: &'a str,
    seen: &'a Seen,
) -> impl Iterator<Item = Item> + 'a {
    apps.iter().enumerate().map(move |(index, source)| {
        let id = source.app.as_str();
        let name = app_name(&source.app, source.label.as_deref(), seen);
        let mut item = Item::new(app_key(before, index), &name);
        item.icon = Some(place::app_icon(&source.app, seen));
        item.detail = (name != id).then(|| short(id, 80));
        item
    })
}

fn add_source(apps: &mut Vec<SourceMatch>, app: AppId, label: Option<String>) {
    if apps.iter().all(|source| source.app != app) {
        apps.push(SourceMatch {
            app,
            label,
            extra: Extra::new(),
        });
    }
}

fn remove_apps(apps: &mut Vec<SourceMatch>, before: &str, keys: &[Key]) {
    let mut index = 0;
    apps.retain(|_| {
        index += 1;
        !keys.contains(&app_key(before, index - 1))
    });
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
                Use::Exception => "Choose the app whose links go past this rule.",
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
