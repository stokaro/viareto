//! The running application without its windows.
//!
//! [`App`] holds the settings, the open surfaces and the links that wait for
//! an answer. It gets one [`Message`] after the other and answers with
//! [`Effect`]s. It never waits: whatever takes time is a [`Job`] that somebody
//! else does, so the whole behavior can be tested without a window, a browser
//! or a thread.
//!
//! No link is lost on the way: every question ends in an answer, in the
//! user's Escape, or, when the program ends, in the default browser.

mod editor;
mod menu;
mod options;
mod picker;
mod place;
mod registration;
mod rules;
mod script;
mod services;
#[cfg(test)]
mod tests;
mod welcome;

use std::collections::VecDeque;
use std::path::PathBuf;

use viareto_core::feature::Platform;
use viareto_core::memory::Memory;
use viareto_core::ports::{AtLogin, Availability, NextStep, Store};
use viareto_core::request::{Channel, Confidence, Keys, Source, SourceApp};
use viareto_core::route::Question;
use viareto_core::rules::file::{EXTENSION, Import};
use viareto_core::rules::{HostRule, Rule, add_for_host, put};
use viareto_core::settings::{Settings, SettingsFile};
use viareto_core::target::{AppId, OpenOptions, Target};
use viareto_ui_model::{
    Action, Alert, Button, ButtonRole, Change, Content, Dialog, Event, Frame, Key, Modifier,
    Screen, Signal, Surface, Tone,
};

use crate::work::{Arrival, Asker, Job, Outcome, Routed, Seen, Standing};
use editor::Editor;
use menu::Entered;
use options::Window;
use picker::Wish;
use registration::Attempt;
use script::{Owner, ScriptEditor};

/// Where feedback goes. The page opens like any other link.
const FEEDBACK_PAGE: &str = "https://github.com/stokaro/viareto/issues/new";
/// Everything that a script gets, with examples.
const SCRIPTS_PAGE: &str = "https://github.com/stokaro/viareto/blob/main/docs/scripts.md";

/// Older messages go when there are more than this.
const MOST_MESSAGES: usize = 20;

/// Something the application has to react to.
#[derive(Debug)]
pub enum Message {
    /// From the shell, with the keys that were held then.
    Signal(Signal, Availability<Keys>),
    /// From a program that the system started for a click.
    Arrived(Arrival),
    /// A job is done.
    Done(Outcome),
    /// The time of [`Effect::Wake`] is over.
    Woke,
}

/// Something the application wants.
#[derive(Debug)]
pub enum Effect {
    Show(Box<Frame>),
    Hide(Surface),
    Do(Job),
    /// The shell asks the system for the default browser. If it cannot, the
    /// job [`Job::Register`] does.
    Claim,
    /// Sends [`Message::Woke`] after two seconds or so.
    Wake,
    /// For the log. The user sees it in the menu as well.
    Tell(String),
    Quit,
}

struct Asked {
    question: Question,
    screen: Screen,
}

pub struct App<S> {
    file: SettingsFile<S>,
    platform: Platform,
    seen: Seen,
    tray: Option<Screen>,
    asked: Option<Asked>,
    /// The settings window, while it is open.
    options: Option<(Window, Screen)>,
    /// The window with one rule, while it is open.
    editor: Option<(Editor, Screen)>,
    /// The window with one script, while it is open.
    script: Option<(ScriptEditor, Screen)>,
    /// The welcome window, while it is open.
    welcome: Option<Screen>,
    /// The welcome window opens as soon as the system has been looked at.
    is_first_start: bool,
    /// Why a change in the welcome window failed.
    welcome_failed: Option<String>,
    attempt: Attempt,
    /// [`Message::Woke`] is on its way.
    will_wake: bool,
    memory: Memory,
    /// Questions that came while another one was open.
    waiting: VecDeque<Question>,
    messages: Vec<String>,
    /// One of the messages is a problem, so the icon shows even when the
    /// user has hidden it.
    has_problem: bool,
    /// The messages are in front of the user now.
    shows_messages: bool,
    /// Jobs without an answer yet.
    jobs: usize,
    leaving: bool,
    effects: Vec<Effect>,
}

impl<S: Store> App<S> {
    pub fn new(store: S, platform: Platform) -> App<S> {
        let (file, problem) = SettingsFile::open(store);
        let memory = Memory::read(file.store());
        let mut app = App {
            file,
            platform,
            seen: Seen::default(),
            tray: None,
            asked: None,
            options: None,
            editor: None,
            script: None,
            welcome: None,
            is_first_start: false,
            welcome_failed: None,
            attempt: Attempt::None,
            will_wake: false,
            memory,
            waiting: VecDeque::new(),
            messages: Vec::new(),
            has_problem: false,
            shows_messages: false,
            jobs: 0,
            leaving: false,
            effects: Vec::new(),
        };
        if let Some(problem) = problem {
            app.tell(problem);
        }
        app
    }

    pub fn settings(&self) -> &Settings {
        self.file.settings()
    }

    /// Takes one message and returns what has to happen, in this order.
    pub fn handle(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Signal(signal, keys) => self.signal(signal, keys),
            Message::Arrived(arrival) => self.route(arrival),
            Message::Done(outcome) => {
                self.jobs = self.jobs.saturating_sub(1);
                self.done(outcome);
            }
            Message::Woke => {
                self.will_wake = false;
                if !self.leaving && self.watches() {
                    self.start(Job::LookAtDefault);
                }
            }
        }
        if self.leaving && self.jobs == 0 {
            self.effects.push(Effect::Quit);
        }
        std::mem::take(&mut self.effects)
    }

    fn signal(&mut self, signal: Signal, keys: Availability<Keys>) {
        match signal {
            Signal::Started => {
                self.is_first_start = !self.memory.welcomed;
                self.draw_tray();
                self.look();
            }
            Signal::Arrived(arrived) => {
                let source = match arrived.sender {
                    Some(sender) => Source::Known(SourceApp {
                        id: sender.id.as_str().into(),
                        name: sender.name,
                        confidence: Confidence::Certain,
                    }),
                    None => Source::Unknown("the system did not name the sender".to_owned()),
                };
                let (rules, files): (Vec<PathBuf>, Vec<PathBuf>) =
                    arrived.files.into_iter().partition(|file| {
                        file.extension()
                            .is_some_and(|name| name.eq_ignore_ascii_case(EXTENSION))
                    });
                // One preview is open at a time.
                if let Some(file) = rules.into_iter().next() {
                    self.open_options();
                    self.start(Job::ReadRules(file));
                }
                let files = files.iter().map(|file| file.to_string_lossy().into_owned());
                let texts: Vec<String> = arrived.links.into_iter().chain(files).collect();
                if !texts.is_empty() {
                    self.route(Arrival {
                        texts,
                        channel: Channel::Click,
                        keys,
                        source,
                    });
                }
            }
            Signal::Opening(_) => {
                self.refresh();
                self.look();
                self.draw_windows();
            }
            // Somebody who starts a program that has no window wants to see
            // one.
            Signal::Reopened if self.welcome.is_some() => self.open_welcome(),
            Signal::Reopened => self.open_options(),
            Signal::Used(event) => self.used(&event, keys),
            Signal::Ending => self.leave(),
            Signal::Claimed(Ok(())) => {
                self.attempt = Attempt::None;
                self.start(Job::LookAtDefault);
            }
            Signal::Claimed(Err(problem)) => self.not_claimed(problem),
            Signal::Failed(problem) => self.tell(problem),
        }
    }

    fn done(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Seen(seen) => {
                let standing = seen.standing.clone();
                self.seen = seen;
                self.stands(standing);
                if std::mem::take(&mut self.is_first_start) {
                    self.welcome();
                }
            }
            Outcome::Default(standing) => self.stands(standing),
            Outcome::Registered(result) => self.registered(result),
            Outcome::Routed(routed) => self.routed(routed),
            Outcome::AtLogin(result) => self.login_changed(result),
            Outcome::Named { result, by } => {
                match by {
                    Asker::Editor => {
                        if let Some((editor, _)) = &mut self.editor {
                            editor.named(result, &self.seen);
                        }
                    }
                    Asker::Settings => {
                        if let Some((window, _)) = &mut self.options
                            && let Some(edit) = window.named(result, &self.seen)
                            && let Err(error) = self.file.update(edit)
                        {
                            window.fail(error.to_string());
                        }
                    }
                }
                self.look_for_apps();
                self.draw_options();
                self.draw_editor();
            }
            Outcome::Tried(ran) => {
                if let Some((script, _)) = &mut self.script {
                    script.ran(ran);
                }
                self.draw_script();
            }
            Outcome::RulesRead(result) => self.rules_read(result),
            Outcome::RulesWritten(Ok(())) => {}
            Outcome::RulesWritten(Err(problem)) => {
                self.rules_failed("The rules were not exported", problem);
            }
            Outcome::Done(Ok(())) => self.draw_tray(),
            Outcome::Done(Err(problem)) => self.tell(problem),
        }
    }

    fn start(&mut self, job: Job) {
        self.jobs += 1;
        self.effects.push(Effect::Do(job));
    }

    fn look(&mut self) {
        if !self.leaving {
            let apps = self.apps();
            self.start(Job::Look { apps });
        }
    }

    /// The apps that the settings and the open windows name.
    fn apps(&self) -> Vec<AppId> {
        let mut apps: Vec<AppId> = rules::apps(&self.settings().rules).cloned().collect();
        apps.extend(services::apps(self.settings()));
        if let Some((window, _)) = &self.options {
            apps.extend(window.apps());
        }
        if let Some((editor, _)) = &self.editor {
            apps.extend(editor.apps());
        }
        let mut once = Vec::with_capacity(apps.len());
        for app in apps {
            if !once.contains(&app) {
                once.push(app);
            }
        }
        once
    }

    /// Looks again when a window names an app that nobody has looked for.
    fn look_for_apps(&mut self) {
        let is_known = |app: &AppId| self.seen.apps.iter().any(|(known, _)| known == app);
        if !self.apps().iter().all(is_known) {
            self.look();
        }
    }

    /// Reads the settings again if another program changed them.
    fn refresh(&mut self) {
        let (_, problem) = self.file.refresh();
        if let Some(problem) = problem {
            self.tell(problem);
        }
    }

    fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        if let Err(error) = self.file.update(change) {
            self.tell(format!("The settings were not saved: {error}"));
        }
        self.draw_tray();
        self.draw_windows();
    }

    /// Reports a problem.
    fn tell(&mut self, problem: String) {
        self.has_problem = true;
        self.inform(problem);
    }

    /// Leaves a message in the menu.
    fn inform(&mut self, message: String) {
        self.effects.push(Effect::Tell(message.clone()));
        if !self.messages.contains(&message) {
            self.messages.push(message);
        }
        if self.messages.len() > MOST_MESSAGES {
            self.messages.remove(0);
        }
        self.draw_tray();
    }

    fn draw_tray(&mut self) {
        let content = Content::Tray(menu::describe(
            self.file.settings(),
            &self.seen,
            self.messages.len(),
            self.has_problem,
            self.platform,
        ));
        let dialog = self.shows_messages.then(|| {
            Dialog::Alert(Alert {
                title: "Messages from Viareto".to_owned(),
                text: self.messages.join("\n\n"),
                tone: Tone::Info,
                buttons: vec![Button::new("close", "OK").role(ButtonRole::Default)],
            })
        });
        if self.tray.is_none() {
            self.tray = Screen::new(Surface::TrayMenu, content.clone());
            if let Some(screen) = &self.tray {
                self.effects
                    .push(Effect::Show(Box::new(screen.frame().clone())));
            }
        }
        if let Some(screen) = &mut self.tray
            && let Some(frame) = screen.update(content, dialog)
        {
            self.effects.push(Effect::Show(Box::new(frame.clone())));
        }
    }

    // Links.

    fn route(&mut self, arrival: Arrival) {
        self.refresh();
        let settings = Box::new(self.settings().clone());
        self.start(Job::Route { arrival, settings });
    }

    fn routed(&mut self, routed: Routed) {
        for message in routed.messages {
            self.tell(message);
        }
        if let Some(question) = routed.question {
            self.ask(question);
        }
    }

    fn ask(&mut self, question: Question) {
        // Without a choice there is nothing to ask, and a program that ends
        // cannot wait for an answer.
        if self.leaving || question.choices.is_empty() {
            self.answer(question, None);
            return;
        }
        if self.asked.is_some() {
            self.waiting.push_back(question);
            self.draw_picker();
            return;
        }
        let content = Content::Picker(picker::describe(
            &question,
            self.waiting.len(),
            self.file.settings(),
            self.platform,
        ));
        match Screen::new(Surface::Picker, content) {
            Some(screen) => {
                self.effects
                    .push(Effect::Show(Box::new(screen.frame().clone())));
                self.asked = Some(Asked { question, screen });
            }
            None => self.answer(question, None),
        }
    }

    fn draw_picker(&mut self) {
        let Some(asked) = &mut self.asked else {
            return;
        };
        let content = Content::Picker(picker::describe(
            &asked.question,
            self.waiting.len(),
            self.file.settings(),
            self.platform,
        ));
        if let Some(frame) = asked.screen.update(content, None) {
            self.effects.push(Effect::Show(Box::new(frame.clone())));
        }
    }

    fn answer(&mut self, question: Question, chosen: Option<(Target, OpenOptions)>) {
        let settings = Box::new(self.settings().clone());
        self.start(Job::Answer {
            question,
            chosen,
            settings,
        });
    }

    /// Takes the question off the screen and brings the next one.
    fn close_picker(&mut self) -> Option<Question> {
        let asked = self.asked.take()?;
        // The next question is a new window for the user: it appears at the
        // pointer and starts with its own focus.
        self.effects.push(Effect::Hide(Surface::Picker));
        if let Some(next) = self.waiting.pop_front() {
            self.ask(next);
        }
        Some(asked.question)
    }

    // What the user does.

    fn used(&mut self, event: &Event, keys: Availability<Keys>) {
        let screen = match event.surface {
            Surface::TrayMenu => self.tray.as_ref(),
            Surface::Picker => self.asked.as_ref().map(|asked| &asked.screen),
            Surface::Settings => self.options.as_ref().map(|(_, screen)| screen),
            Surface::Welcome => self.welcome.as_ref(),
            Surface::RuleEditor => self.editor.as_ref().map(|(_, screen)| screen),
            Surface::ScriptEditor => self.script.as_ref().map(|(_, screen)| screen),
            _ => None,
        };
        // A late click on something that has changed does nothing.
        if screen.is_none_or(|screen| screen.check(event).is_err()) {
            return;
        }
        match (event.surface, &event.action) {
            (Surface::TrayMenu, Action::Dismissed) => self.close_messages(),
            (Surface::TrayMenu, Action::Used(key, Change::Pressed(held))) => {
                self.menu_used(key, held, keys);
            }
            (Surface::Picker, Action::Dismissed) => {
                self.close_picker();
            }
            (Surface::Picker, Action::Used(key, Change::Pressed(held))) => {
                self.picker_used(key, held);
            }
            (Surface::Settings, Action::Dismissed) => self.close_options(),
            (Surface::Settings, Action::Used(key, change)) => self.options_used(key, change),
            (Surface::Welcome, Action::Dismissed) => self.close_welcome(),
            (Surface::Welcome, Action::Used(key, change)) => self.welcome_used(key, change),
            (Surface::RuleEditor, Action::Dismissed) => self.dismiss_editor(),
            (Surface::RuleEditor, Action::Used(key, change)) => self.editor_used(key, change),
            (Surface::ScriptEditor, Action::Dismissed) => self.dismiss_script(),
            (Surface::ScriptEditor, Action::Used(key, change)) => self.script_used(key, change),
            _ => {}
        }
    }

    fn close_messages(&mut self) {
        if self.shows_messages {
            self.shows_messages = false;
            self.messages.clear();
            self.has_problem = false;
            self.draw_tray();
        }
    }

    fn menu_used(&mut self, key: &Key, held: &[Modifier], keys: Availability<Keys>) {
        match key.as_str() {
            registration::BECOME_DEFAULT => self.claim(),
            menu::MESSAGES => {
                self.shows_messages = true;
                self.draw_tray();
            }
            // The only button of the messages.
            "close" => self.close_messages(),
            menu::OPEN_COPIED => {
                self.refresh();
                let settings = Box::new(self.settings().clone());
                self.start(Job::OpenCopied { settings, keys });
            }
            menu::SETTINGS => self.open_options(),
            menu::FEEDBACK => self.open_page(FEEDBACK_PAGE),
            menu::QUIT => self.leave(),
            _ => match menu::entered(key, self.file.settings(), &self.seen) {
                Some(Entered::Place(place)) if held.contains(&Modifier::Alt) => {
                    self.start(Job::Start(place));
                }
                Some(Entered::Place(place)) => {
                    self.change(|settings| settings.primary = Some(place.target()));
                }
                Some(Entered::Ask) => {
                    self.change(|settings| settings.primary = Some(Target::Prompt));
                }
                None => {}
            },
        }
    }

    /// Opens a page of Viareto like any other link.
    fn open_page(&mut self, page: &str) {
        self.route(own_arrival(page));
    }

    // The settings window.

    /// Opens the window, or brings the open one to the front.
    fn open_options(&mut self) {
        if self.leaving {
            return;
        }
        self.refresh();
        self.look();
        if self.options.is_none() {
            let window = Window::new(self.memory.settings_page.as_deref());
            let (content, _) = window.describe(
                self.file.settings(),
                &self.seen,
                &self.attempt,
                self.platform,
            );
            self.options = Screen::new(Surface::Settings, content).map(|screen| (window, screen));
        } else {
            self.draw_options();
        }
        self.show_options_again();
        self.watch();
    }

    /// Draws the window if something in it has changed. Returns whether it
    /// had.
    fn draw_options(&mut self) -> bool {
        let Some((window, screen)) = &mut self.options else {
            return false;
        };
        let (content, dialog) = window.describe(
            self.file.settings(),
            &self.seen,
            &self.attempt,
            self.platform,
        );
        match screen.update(content, dialog) {
            Some(frame) => {
                self.effects.push(Effect::Show(Box::new(frame.clone())));
                true
            }
            None => false,
        }
    }

    fn show_options_again(&mut self) {
        if let Some((_, screen)) = &self.options {
            self.effects
                .push(Effect::Show(Box::new(screen.frame().clone())));
        }
    }

    fn close_options(&mut self) {
        let Some((window, _)) = &mut self.options else {
            return;
        };
        if window.dismiss() {
            self.draw_options();
        } else {
            self.options = None;
            self.effects.push(Effect::Hide(Surface::Settings));
        }
    }

    fn options_used(&mut self, key: &Key, change: &Change) {
        let Some((window, _)) = &mut self.options else {
            return;
        };
        match window.used(key, change, self.file.settings(), &self.seen) {
            options::Wish::Nothing => {}
            options::Wish::Change(edit) => {
                if let Err(error) = self.file.update(edit) {
                    window.fail(error.to_string());
                }
            }
            options::Wish::DeleteAll => match self.file.reset() {
                Ok(_) => self.memory = Memory::default(),
                Err(error) => window.fail(error.to_string()),
            },
            options::Wish::BecomeDefault => self.claim(),
            options::Wish::StartAtLogin(on) => self.start_at_login(on),
            options::Wish::Feedback => self.open_page(FEEDBACK_PAGE),
            options::Wish::Welcome => self.open_welcome(),
            options::Wish::EditRule(id) => self.open_editor(id.as_deref()),
            options::Wish::EditScript => self.open_script(Owner::EveryLink),
            options::Wish::NameApp(path) => self.start(Job::NameApp {
                path,
                by: Asker::Settings,
            }),
            options::Wish::ReadRules(file) => self.start(Job::ReadRules(file)),
            options::Wish::WriteRules(path) => {
                let rules = self.settings().rules.clone();
                self.start(Job::WriteRules { path, rules });
            }
        }
        self.remember_page();
        self.look_for_apps();
        self.draw_tray();
        let is_drawn = self.draw_options();
        // The control has changed on the screen already. When the setting has
        // not, the window has to go back to it. A text field is different: it
        // keeps what the user types.
        if changes_itself(change) && !is_drawn {
            self.show_options_again();
        }
    }

    // The rules.

    fn rules_read(&mut self, result: Result<Import, String>) {
        match result {
            Ok(import) => {
                if let Some((window, _)) = &mut self.options {
                    window.preview(import);
                    self.look_for_apps();
                    self.draw_options();
                }
            }
            Err(problem) => self.rules_failed("The rules were not imported", problem),
        }
    }

    fn rules_failed(&mut self, title: &'static str, problem: String) {
        match &mut self.options {
            Some((window, _)) => window.fail_with(title, problem),
            None => self.tell(format!("{title}: {problem}")),
        }
        self.draw_options();
    }

    /// Opens the editor for a rule, or for a new one. There is one editor,
    /// and one with changes stays until the user has saved or left them.
    fn open_editor(&mut self, id: Option<&str>) {
        if self.asks_about_script() {
            return;
        }
        if let Some((editor, screen)) = &self.editor
            && editor.is_changed()
        {
            self.effects
                .push(Effect::Show(Box::new(screen.frame().clone())));
            return;
        }
        self.close_editor();
        let rule = match id {
            Some(id) => match self.settings().rules.iter().find(|rule| rule.id == id) {
                Some(rule) => Some(rule),
                None => return,
            },
            None => None,
        };
        let editor = Editor::new(rule, self.settings(), &self.seen);
        let (content, _) = editor.describe(self.settings(), &self.seen, self.platform);
        if let Some(screen) = Screen::new(Surface::RuleEditor, content) {
            self.effects
                .push(Effect::Show(Box::new(screen.frame().clone())));
            self.editor = Some((editor, screen));
        }
    }

    fn draw_editor(&mut self) -> bool {
        let Some((editor, screen)) = &mut self.editor else {
            return false;
        };
        let (content, dialog) = editor.describe(self.file.settings(), &self.seen, self.platform);
        match screen.update(content, dialog) {
            Some(frame) => {
                self.effects.push(Effect::Show(Box::new(frame.clone())));
                true
            }
            None => false,
        }
    }

    fn dismiss_editor(&mut self) {
        if self.asks_about_script() {
            return;
        }
        let stays = self
            .editor
            .as_mut()
            .is_some_and(|(editor, _)| editor.dismiss());
        if stays {
            self.draw_editor();
        } else {
            self.close_editor();
        }
    }

    fn close_editor(&mut self) {
        if self.editor.take().is_some() {
            self.effects.push(Effect::Hide(Surface::RuleEditor));
        }
        if self.has_script_of_rule() {
            self.close_script();
        }
    }

    fn editor_used(&mut self, key: &Key, change: &Change) {
        if editor::ends(key) && self.asks_about_script() {
            return;
        }
        let Some((editor, _)) = &mut self.editor else {
            return;
        };
        match editor.used(key, change, self.file.settings(), &self.seen) {
            editor::Wish::Nothing => {}
            editor::Wish::Close => return self.close_editor(),
            editor::Wish::Save(rule) => return self.save_rule(*rule),
            editor::Wish::NameApp(path) => self.start(Job::NameApp {
                path,
                by: Asker::Editor,
            }),
            editor::Wish::EditScript => self.open_script(Owner::Rule),
        }
        self.look_for_apps();
        if !self.draw_editor()
            && changes_itself(change)
            && let Some((_, screen)) = &self.editor
        {
            self.effects
                .push(Effect::Show(Box::new(screen.frame().clone())));
        }
    }

    fn save_rule(&mut self, rule: Rule) {
        let mut id = String::new();
        if let Err(error) = self
            .file
            .update(|settings| id = put(&mut settings.rules, rule))
        {
            if let Some((editor, _)) = &mut self.editor {
                editor.fail(error.to_string());
            }
            self.draw_editor();
            return;
        }
        self.close_editor();
        if let Some((window, _)) = &mut self.options {
            window.select_rule(&id);
        }
        self.look_for_apps();
        self.draw_windows();
    }

    // The scripts.

    fn has_script_of_rule(&self) -> bool {
        self.script
            .as_ref()
            .is_some_and(|(script, _)| script.owner() == Owner::Rule)
    }

    /// The rule goes away or is saved, and its script has changes in the
    /// other window. The user decides about them first.
    fn asks_about_script(&mut self) -> bool {
        let asks = self.has_script_of_rule()
            && self
                .script
                .as_mut()
                .is_some_and(|(script, _)| script.ask_about_changes());
        if asks && !self.draw_script() {
            self.show_script_again();
        }
        asks
    }

    /// Opens the window for a script. There is one, and one with changes
    /// stays until the user has decided about them.
    fn open_script(&mut self, owner: Owner) {
        if let Some((script, _)) = &self.script
            && (script.owner() == owner || script.is_changed())
        {
            return self.show_script_again();
        }
        self.close_script();
        let script = match (owner, &self.editor) {
            (Owner::EveryLink, _) => {
                ScriptEditor::new(owner, &self.settings().links.script, "", None)
            }
            (Owner::Rule, Some((editor, _))) => ScriptEditor::new(
                owner,
                editor.script(),
                editor.sample(),
                editor.source(&self.seen),
            ),
            (Owner::Rule, None) => return,
        };
        let (content, _) = script.describe(self.platform);
        self.script = Screen::new(Surface::ScriptEditor, content).map(|screen| (script, screen));
        self.show_script_again();
    }

    fn show_script_again(&mut self) {
        if let Some((_, screen)) = &self.script {
            self.effects
                .push(Effect::Show(Box::new(screen.frame().clone())));
        }
    }

    fn draw_script(&mut self) -> bool {
        let Some((script, screen)) = &mut self.script else {
            return false;
        };
        let (content, dialog) = script.describe(self.platform);
        match screen.update(content, dialog) {
            Some(frame) => {
                self.effects.push(Effect::Show(Box::new(frame.clone())));
                true
            }
            None => false,
        }
    }

    fn dismiss_script(&mut self) {
        let stays = self
            .script
            .as_mut()
            .is_some_and(|(script, _)| script.dismiss());
        if stays {
            self.draw_script();
        } else {
            self.close_script();
        }
    }

    fn close_script(&mut self) {
        if self.script.take().is_some() {
            self.effects.push(Effect::Hide(Surface::ScriptEditor));
        }
    }

    fn script_used(&mut self, key: &Key, change: &Change) {
        let Some((script, _)) = &mut self.script else {
            return;
        };
        let owner = script.owner();
        match script.used(key, change) {
            script::Wish::Nothing => {}
            script::Wish::Close => return self.close_script(),
            script::Wish::Keep(text) => return self.keep_script(owner, text),
            script::Wish::Run {
                script,
                link,
                source,
            } => self.start(Job::TryScript {
                script,
                link,
                source,
            }),
            script::Wish::Copy(text) => self.start(Job::Copy(text)),
            script::Wish::Open(link) => self.open_result(owner, link.as_str()),
            script::Wish::Help => self.open_page(SCRIPTS_PAGE),
        }
        self.draw_script();
    }

    fn keep_script(&mut self, owner: Owner, text: String) {
        match owner {
            Owner::Rule => {
                if let Some((editor, _)) = &mut self.editor {
                    editor.set_script(text);
                }
                self.draw_editor();
            }
            Owner::EveryLink => {
                let saved = self.file.update(|settings| {
                    let links = &mut settings.links;
                    // The first script starts to work at once. After that
                    // the switch is the user's.
                    if text.is_empty() {
                        links.run_script = false;
                    } else if links.script.trim().is_empty() {
                        links.run_script = true;
                    }
                    links.script = text;
                });
                if let Err(error) = saved {
                    if let Some((script, _)) = &mut self.script {
                        script.fail(error.to_string());
                    }
                    self.draw_script();
                    return;
                }
                self.draw_options();
            }
        }
        self.close_script();
    }

    /// Opens the result of a test the way it would open after the script: by
    /// the rules, or where the rule of the script opens its links. Nothing
    /// changes the link again.
    fn open_result(&mut self, owner: Owner, link: &str) {
        self.refresh();
        let mut settings = self.settings().clone();
        settings.links.unwrap = false;
        settings.links.expand = false;
        settings.links.clean = false;
        settings.links.run_script = false;
        if owner == Owner::Rule
            && let Some((editor, _)) = &self.editor
        {
            settings.rules = vec![editor.opener(&self.seen)];
        }
        self.start(Job::Route {
            arrival: own_arrival(link),
            settings: Box::new(settings),
        });
    }

    fn login_changed(&mut self, result: Result<AtLogin, String>) {
        match result {
            Ok(state) => self.seen.at_login = Some(state),
            Err(problem) => {
                let problem = format!("The system did not change the start at login: {problem}");
                if self.welcome.is_some() {
                    self.welcome_failed = Some(problem);
                } else if let Some((window, _)) = &mut self.options {
                    window.fail(problem);
                } else {
                    self.tell(problem);
                }
                self.look();
            }
        }
        self.draw_windows();
    }

    // The default browser.

    fn claim(&mut self) {
        self.attempt = Attempt::None;
        self.effects.push(Effect::Claim);
        self.draw_windows();
    }

    fn registered(&mut self, result: Result<NextStep, String>) {
        match result {
            Ok(NextStep::Done | NextStep::Consent) => {}
            Ok(NextStep::Settings) => self.attempt = Attempt::InSettings,
            Ok(NextStep::Command(command)) => {
                if !self.has_window() {
                    self.tell(format!(
                        "Run this command to make Viareto the default browser: {command}"
                    ));
                }
                self.attempt = Attempt::Command(command);
            }
            Err(problem) => self.not_claimed(problem),
        }
        self.start(Job::LookAtDefault);
        self.draw_windows();
    }

    fn not_claimed(&mut self, problem: String) {
        if self.has_window() {
            self.attempt = Attempt::Failed(problem);
        } else {
            self.tell(format!("Viareto is not the default browser: {problem}"));
        }
        self.start(Job::LookAtDefault);
        self.draw_windows();
    }

    fn stands(&mut self, standing: Standing) {
        if standing.is_viareto == Some(true) {
            self.attempt = Attempt::None;
        }
        self.seen.standing = standing;
        self.draw_tray();
        self.draw_windows();
        self.watch();
    }

    fn has_window(&self) -> bool {
        self.options.is_some() || self.welcome.is_some()
    }

    /// While a window says that Viareto is not the default browser, a change
    /// that the user makes elsewhere shows by itself.
    fn watches(&self) -> bool {
        self.has_window() && self.seen.standing.is_viareto == Some(false)
    }

    fn watch(&mut self) {
        if self.watches() && !self.will_wake && !self.leaving {
            self.will_wake = true;
            self.effects.push(Effect::Wake);
        }
    }

    fn start_at_login(&mut self, on: bool) {
        // The window shows it at once, and the system's answer corrects it.
        self.seen.at_login = Some(if on { AtLogin::On } else { AtLogin::Off });
        self.start(Job::StartAtLogin(on));
    }

    fn draw_windows(&mut self) {
        self.draw_options();
        self.draw_editor();
        self.draw_welcome();
    }

    // The welcome window.

    /// The first start. The browser that was the default one until now
    /// becomes the primary one.
    fn welcome(&mut self) {
        let before = self.seen.standing.current.as_ref();
        let before = self
            .seen
            .browsers
            .iter()
            .find(|browser| browser.is_browser && Some(&browser.id) == before)
            .map(|browser| Target::browser(browser.id.as_str()));
        if let Some(before) = before
            && self.settings().primary.is_none()
        {
            self.change(|settings| settings.primary = Some(before));
        }
        self.open_welcome();
        self.memory.welcomed = true;
        // Without the file the window opens once more, which does no harm.
        let _ = self.memory.write(self.file.store());
    }

    fn describe_welcome(&self) -> (Content, Option<Dialog>) {
        welcome::describe(
            self.file.settings(),
            &self.seen,
            &self.attempt,
            self.welcome_failed.as_deref(),
            self.platform,
        )
    }

    /// Opens the window, or brings the open one to the front.
    fn open_welcome(&mut self) {
        if self.leaving {
            return;
        }
        if self.welcome.is_none() {
            let (content, _) = self.describe_welcome();
            self.welcome = Screen::new(Surface::Welcome, content);
        }
        self.show_welcome_again();
        self.watch();
    }

    fn draw_welcome(&mut self) -> bool {
        let (content, dialog) = self.describe_welcome();
        let Some(frame) = self
            .welcome
            .as_mut()
            .and_then(|screen| screen.update(content, dialog))
        else {
            return false;
        };
        self.effects.push(Effect::Show(Box::new(frame.clone())));
        true
    }

    fn show_welcome_again(&mut self) {
        if let Some(screen) = &self.welcome {
            self.effects
                .push(Effect::Show(Box::new(screen.frame().clone())));
        }
    }

    fn close_welcome(&mut self) {
        if self.welcome_failed.take().is_some() {
            self.draw_welcome();
        } else if self.welcome.take().is_some() {
            self.effects.push(Effect::Hide(Surface::Welcome));
        }
    }

    fn welcome_used(&mut self, key: &Key, change: &Change) {
        if [welcome::DONE, options::CLOSE].contains(&key.as_str()) {
            return self.close_welcome();
        }
        match options::shared(key, change, self.file.settings(), &self.seen) {
            options::Wish::BecomeDefault => self.claim(),
            options::Wish::StartAtLogin(on) => self.start_at_login(on),
            options::Wish::Change(edit) => {
                if let Err(error) = self.file.update(edit) {
                    self.welcome_failed = Some(error.to_string());
                }
            }
            _ => {}
        }
        self.draw_tray();
        self.draw_options();
        if !self.draw_welcome() {
            self.show_welcome_again();
        }
    }

    fn remember_page(&mut self) {
        let Some((window, _)) = &self.options else {
            return;
        };
        let page = Some(window.page());
        if self.memory.settings_page.as_deref() == page {
            return;
        }
        self.memory.settings_page = page.map(str::to_owned);
        // Without the file the window opens at another page next time, which
        // is no reason to bother the user.
        let _ = self.memory.write(self.file.store());
    }

    fn picker_used(&mut self, key: &Key, held: &[Modifier]) {
        let Some(asked) = &self.asked else { return };
        match picker::wish(&asked.question, key, held, self.platform) {
            Some(Wish::Open {
                target,
                options,
                always,
            }) => {
                if always {
                    self.make_rule(&target);
                }
                if let Some(question) = self.close_picker() {
                    self.answer(question, Some((target, options)));
                }
            }
            Some(Wish::Copy(text)) => {
                self.start(Job::Copy(text));
                self.close_picker();
            }
            Some(Wish::Nothing) | None => {}
        }
    }

    fn make_rule(&mut self, target: &Target) {
        let Some(asked) = &self.asked else { return };
        let Some(host) = picker::host(&asked.question).map(str::to_owned) else {
            return;
        };
        let matched = picker::asking_rule(&asked.question).map(str::to_owned);
        let place = picker::name_of(&asked.question, target);
        let mut result = HostRule::Exists;
        let saved = self.file.update(|settings| {
            result = add_for_host(
                &mut settings.rules,
                &host,
                target.clone(),
                matched.as_deref(),
            );
        });
        match (saved, result) {
            (Err(error), _) => self.tell(format!("The rule for {host} was not saved: {error}")),
            (Ok(()), HostRule::Added) => {
                self.inform(format!("A new rule opens links to {host} in {place}."));
            }
            (Ok(()), HostRule::Exists) => {
                self.inform(format!("A rule opens links to {host} in {place} already."));
            }
        }
    }

    /// Ends the program once every job is done. Links that still wait for a
    /// choice open without one, except the one the user looks at: that is
    /// closed like with Escape.
    fn leave(&mut self) {
        self.leaving = true;
        if self.asked.take().is_some() {
            self.effects.push(Effect::Hide(Surface::Picker));
        }
        if self.options.take().is_some() {
            self.effects.push(Effect::Hide(Surface::Settings));
        }
        self.close_editor();
        self.close_script();
        if self.welcome.take().is_some() {
            self.effects.push(Effect::Hide(Surface::Welcome));
        }
        for question in std::mem::take(&mut self.waiting) {
            self.answer(question, None);
        }
    }
}

/// A link that Viareto opens for itself.
fn own_arrival(link: &str) -> Arrival {
    Arrival {
        texts: vec![link.to_owned()],
        channel: Channel::Click,
        keys: Availability::Available(Keys::NONE),
        source: Source::Unknown("Viareto itself".to_owned()),
    }
}

/// Whether a control shows the change on the screen before the application
/// has taken it.
const fn changes_itself(change: &Change) -> bool {
    matches!(
        change,
        Change::Switched(_) | Change::Chosen(_) | Change::Moved { .. } | Change::Removed(_)
    )
}
